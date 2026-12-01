//! H.264 Annex-B 存取單元（access unit）切分器
//!
//! 把 ffmpeg 產生的 `.h264` elementary stream 切成「一幀一個 Buffer」，
//! 餵給 WebRTC 堆疊的 packetizer。
//!
//! 切幀判定（標準做法）：
//!   掃描 start code（`00 00 01` 或 `00 00 00 01`）取出每個 NAL；
//!   當遇到 VCL NAL（nal_unit_type 1..=5）且其 `first_mb_in_slice == 0`，
//!   而且本存取單元中已經有過 VCL NAL 時 → 這裡是新一幀的開頭。
//!
//!   `first_mb_in_slice` 是 slice header 的第一個 ue(v)。ue(v) 的值 0
//!   編碼成單一個 `1` bit，所以只要看 NAL header 後第一個 byte 的最高位元
//!   是不是 1 就能判斷，不需要完整的 exp-golomb 解析器。
//!
//! SPS(7)/PPS(8) 會被快取下來，並在每個 IDR(5) 幀前面重新插入一份。
//! ffmpeg 的 h264 muxer 不保證每個 IDR 都重複參數集，而 WebRTC 接收端
//! 若在中途加入（或 2 小時測試中途重連）就會因為缺參數集而整段解不出來。

/// 單一存取單元（一幀）
pub struct AccessUnit {
    /// Annex-B 格式（含 start code），直接交給 packetizer
    pub data: Vec<u8>,
    /// 是否為 IDR（關鍵幀）
    pub is_keyframe: bool,
}

pub struct AnnexBSplitter {
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
}

/// 回傳 (start_code_len, nal_start_index) 的迭代器用輔助函式。
/// 找出 `buf[from..]` 中下一個 start code 的位置與長度。
fn find_start_code(buf: &[u8], from: usize) -> Option<(usize, usize)> {
    let mut i = from;
    while i + 3 <= buf.len() {
        if buf[i] == 0 && buf[i + 1] == 0 {
            if buf[i + 2] == 1 {
                return Some((i, 3));
            }
            if i + 4 <= buf.len() && buf[i + 2] == 0 && buf[i + 3] == 1 {
                return Some((i, 4));
            }
        }
        i += 1;
    }
    None
}

impl AnnexBSplitter {
    pub fn new() -> Self {
        AnnexBSplitter { sps: None, pps: None }
    }

    /// 把整個 elementary stream 切成存取單元清單。
    ///
    /// P0 的素材是 30 分鐘 720p（約 550 MB），一次全讀進記憶體是刻意的：
    /// 2 小時記憶體測試要量的是 WebRTC 堆疊的 RSS 成長，素材本身的記憶體
    /// 必須是固定的常數，否則「邊讀檔邊 buffer」的行為會混進量測結果。
    /// 實際產品不會這樣做。
    pub fn split_all(&mut self, stream: &[u8]) -> Result<Vec<AccessUnit>, String> {
        let mut units: Vec<AccessUnit> = Vec::new();

        // 先把所有 NAL 的範圍掃出來
        let mut nals: Vec<(usize, usize)> = Vec::new(); // (payload_start, payload_end)
        let first = find_start_code(stream, 0)
            .ok_or_else(|| "找不到任何 Annex-B start code，輸入不是 H.264 elementary stream".to_string())?;
        let mut cur = first.0 + first.1;
        loop {
            match find_start_code(stream, cur) {
                Some((pos, len)) => {
                    nals.push((cur, pos));
                    cur = pos + len;
                }
                None => {
                    nals.push((cur, stream.len()));
                    break;
                }
            }
        }

        let mut au: Vec<u8> = Vec::new();
        let mut au_has_vcl = false;
        let mut au_is_idr = false;

        for (s, e) in nals {
            if s >= e {
                continue;
            }
            let nal = &stream[s..e];
            let nal_type = nal[0] & 0x1f;

            // 參數集快取；不單獨成幀
            match nal_type {
                7 => { self.sps = Some(nal.to_vec()); }
                8 => { self.pps = Some(nal.to_vec()); }
                _ => {}
            }

            let is_vcl = (1..=5).contains(&nal_type);
            // H.264 7.4.1.2.3：VCL 之後出現 AUD/SPS/PPS/SEI（9/7/8/6）或 14–18，代表下一個 AU 開始。
            // 漏判會把下一個 IDR 前的 SPS/PPS/SEI 黏在前一個 P 幀尾巴：Chrome 容忍，
            // 但 iOS WebKit 的 VideoToolbox 解碼器會回 -12348 並停到下一個可用關鍵幀（實機 fps 掉到 ~10）
            let starts_new_frame = au_has_vcl && match nal_type {
                6..=9 | 14..=18 => true,
                // first_mb_in_slice == 0 ⇔ NAL header 後第一個 byte 最高位元為 1
                1..=5 => nal.len() >= 2 && (nal[1] & 0x80) != 0,
                _ => false,
            };

            if starts_new_frame {
                units.push(self.finish_au(std::mem::take(&mut au), au_is_idr));
                au_has_vcl = false;
                au_is_idr = false;
            }

            // 一律用 4-byte start code 輸出，packetizer 兩種都吃，統一比較省事
            au.extend_from_slice(&[0, 0, 0, 1]);
            au.extend_from_slice(nal);

            if is_vcl {
                au_has_vcl = true;
                if nal_type == 5 {
                    au_is_idr = true;
                }
            }
        }

        if au_has_vcl {
            units.push(self.finish_au(au, au_is_idr));
        }

        if units.is_empty() {
            return Err("切不出任何存取單元（檔案裡沒有 VCL NAL）".to_string());
        }
        Ok(units)
    }

    /// 收尾一個存取單元；IDR 幀前面補上 SPS/PPS。
    fn finish_au(&self, au: Vec<u8>, is_idr: bool) -> AccessUnit {
        if !is_idr {
            return AccessUnit { data: au, is_keyframe: false };
        }
        let mut out = Vec::with_capacity(au.len() + 64);
        for p in [self.sps.as_ref(), self.pps.as_ref()] {
            if let Some(nal) = p {
                // 只有當這個 AU 自己沒帶參數集時才補，避免重複
                let already = au.windows(nal.len()).any(|w| w == nal.as_slice());
                if !already {
                    out.extend_from_slice(&[0, 0, 0, 1]);
                    out.extend_from_slice(nal);
                }
            }
        }
        out.extend_from_slice(&au);
        AccessUnit { data: out, is_keyframe: true }
    }

    pub fn have_parameter_sets(&self) -> bool {
        self.sps.is_some() && self.pps.is_some()
    }
}

/// 存取單元裡有沒有 IDR（NAL type 5）
pub fn contains_idr(au: &[u8]) -> bool {
    let mut i = 0;
    while let Some((pos, len)) = find_start_code(au, i) {
        let h = pos + len;
        if h < au.len() && au[h] & 0x1f == 5 { return true; }
        i = h;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 組一個最小的 Annex-B 串流：SPS, PPS, IDR, P, P
    fn build_stream() -> Vec<u8> {
        let mut v = Vec::new();
        let push = |v: &mut Vec<u8>, nal: &[u8]| {
            v.extend_from_slice(&[0, 0, 0, 1]);
            v.extend_from_slice(nal);
        };
        push(&mut v, &[0x67, 0x42, 0x00, 0x0a]);       // SPS
        push(&mut v, &[0x68, 0xce, 0x3c, 0x80]);       // PPS
        push(&mut v, &[0x65, 0x88, 0x84, 0x00]);       // IDR, first_mb=0 (0x88 的最高位元=1)
        push(&mut v, &[0x41, 0x9a, 0x00, 0x00]);       // P,   first_mb=0 (0x9a 最高位元=1)
        push(&mut v, &[0x41, 0x9e, 0x11, 0x22]);       // P,   first_mb=0
        v
    }

    #[test]
    fn 切出三幀() {
        let mut s = AnnexBSplitter::new();
        let units = s.split_all(&build_stream()).unwrap();
        assert_eq!(units.len(), 3, "應切出 IDR + 2 個 P 幀");
        assert!(units[0].is_keyframe);
        assert!(!units[1].is_keyframe);
        assert!(!units[2].is_keyframe);
        assert!(s.have_parameter_sets());
    }

    #[test]
    fn 第二個_idr_前的參數集與_sei_不黏在前一幀() {
        let mut v = build_stream();
        let push = |v: &mut Vec<u8>, nal: &[u8]| {
            v.extend_from_slice(&[0, 0, 0, 1]);
            v.extend_from_slice(nal);
        };
        push(&mut v, &[0x67, 0x42, 0x00, 0x0a]);       // SPS
        push(&mut v, &[0x68, 0xce, 0x3c, 0x80]);       // PPS
        push(&mut v, &[0x06, 0x05, 0x01, 0xff, 0x80]); // SEI（VideoToolbox 每個 IDR 前都會插）
        push(&mut v, &[0x65, 0x88, 0x84, 0x00]);       // IDR
        let mut s = AnnexBSplitter::new();
        let units = s.split_all(&v).unwrap();
        assert_eq!(units.len(), 4);
        let last_p = &units[2].data;
        assert!(!last_p.windows(5).any(|w| w == [0, 0, 0, 1, 0x06]), "SEI 不應在前一個 P 幀裡");
        assert!(!last_p.windows(5).any(|w| w == [0, 0, 0, 1, 0x67]), "SPS 不應在前一個 P 幀裡");
        assert!(units[3].is_keyframe);
        assert!(units[3].data.windows(5).any(|w| w == [0, 0, 0, 1, 0x06]), "SEI 應留在 IDR 的 AU 裡");
    }

    #[test]
    fn idr_幀前面帶有參數集() {
        let mut s = AnnexBSplitter::new();
        let units = s.split_all(&build_stream()).unwrap();
        // 第一幀本來就含 SPS/PPS（它們在同一個 AU 內），不應重複插入
        let sps_count = units[0].data.windows(4).filter(|w| *w == [0x67, 0x42, 0x00, 0x0a]).count();
        assert_eq!(sps_count, 1, "SPS 不應重複");
    }

    #[test]
    fn 三位元組_start_code_也要能切() {
        let mut v = Vec::new();
        v.extend_from_slice(&[0, 0, 1, 0x65, 0x88, 0x00]);
        v.extend_from_slice(&[0, 0, 1, 0x41, 0x9a, 0x00]);
        let mut s = AnnexBSplitter::new();
        let units = s.split_all(&v).unwrap();
        assert_eq!(units.len(), 2);
    }

    #[test]
    fn 判斷存取單元是否含_idr() {
        assert!(contains_idr(&[0, 0, 0, 1, 0x67, 0x42, 0, 0, 0, 1, 0x65, 0x88]));
        assert!(!contains_idr(&[0, 0, 0, 1, 0x41, 0x9a, 0x00]));
    }

    #[test]
    fn 非_h264_輸入要回報錯誤而不是_panic() {
        let mut s = AnnexBSplitter::new();
        assert!(s.split_all(b"this is not h264 at all").is_err());
    }
}
