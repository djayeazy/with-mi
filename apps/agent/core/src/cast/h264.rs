//! H.264 Annex-B 切成存取單元（AU），一個 AU 是一幀。
//!
//! 依 H.264 §7.4.1.2.3：VCL NAL 之後出現 NAL 類型 6～9、14～18，或 first_mb_in_slice 為 0 的 slice，就是新的一幀。
//! M0 曾經把 IDR 前的 SPS／PPS／SEI 黏在上一個 P 幀尾巴，WebKit 解不出來（977420b）。
//! IDR 前面一律補上最近的 SPS／PPS，手機從任何一個關鍵幀開始看都解得出來。

pub struct AccessUnit {
    pub data: Vec<u8>,
    pub key: bool,
}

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

/// 每個 NAL 的內容（不含 start code）
fn nals(stream: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let Some((p, l)) = find_start_code(stream, 0) else { return out };
    let mut cur = p + l;
    loop {
        match find_start_code(stream, cur) {
            Some((pos, len)) => {
                out.push(&stream[cur..pos]);
                cur = pos + len;
            }
            None => {
                out.push(&stream[cur..]);
                return out.into_iter().filter(|n| !n.is_empty()).collect();
            }
        }
    }
}

pub fn split(stream: &[u8]) -> Vec<AccessUnit> {
    let (mut sps, mut pps): (Option<&[u8]>, Option<&[u8]>) = (None, None);
    let mut units = Vec::new();
    let mut au: Vec<&[u8]> = Vec::new();
    let (mut has_vcl, mut idr) = (false, false);
    let mut finish = |au: &mut Vec<&[u8]>, idr: bool, sps: Option<&[u8]>, pps: Option<&[u8]>| {
        let mut data = Vec::new();
        if idr {
            for p in [sps, pps].into_iter().flatten() {
                if !au.contains(&p) {
                    data.extend_from_slice(&[0, 0, 0, 1]);
                    data.extend_from_slice(p);
                }
            }
        }
        for n in au.drain(..) {
            data.extend_from_slice(&[0, 0, 0, 1]);
            data.extend_from_slice(n);
        }
        units.push(AccessUnit { data, key: idr });
    };
    for nal in nals(stream) {
        let t = nal[0] & 0x1f;
        let new_frame = has_vcl
            && match t {
                6..=9 | 14..=18 => true,
                1..=5 => nal.len() >= 2 && nal[1] & 0x80 != 0,
                _ => false,
            };
        if new_frame {
            finish(&mut au, idr, sps, pps);
            has_vcl = false;
            idr = false;
        }
        match t {
            7 => sps = Some(nal),
            8 => pps = Some(nal),
            _ => {}
        }
        au.push(nal);
        if (1..=5).contains(&t) {
            has_vcl = true;
            idr |= t == 5;
        }
    }
    if has_vcl {
        finish(&mut au, idr, sps, pps);
    }
    units
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(nals: &[&[u8]]) -> Vec<u8> {
        nals.iter().flat_map(|n| [&[0u8, 0, 0, 1][..], n].concat()).collect()
    }
    const SPS: &[u8] = &[0x67, 0x42, 0x00, 0x0a];
    const PPS: &[u8] = &[0x68, 0xce, 0x3c, 0x80];
    const IDR: &[u8] = &[0x65, 0x88, 0x84, 0x00];
    const P: &[u8] = &[0x41, 0x9a, 0x00, 0x00];

    #[test]
    fn 每幀一個_au_關鍵幀前有參數集() {
        let u = split(&stream(&[SPS, PPS, IDR, P, P]));
        assert_eq!(u.iter().map(|u| u.key).collect::<Vec<_>>(), [true, false, false]);
        assert_eq!(u[0].data.windows(4).filter(|w| *w == SPS).count(), 1, "SPS 不重複");
    }

    #[test]
    fn 第二個_idr_前的參數集與_sei_不黏在前一幀() {
        let sei: &[u8] = &[0x06, 0x05, 0x01, 0xff, 0x80];
        let u = split(&stream(&[SPS, PPS, IDR, P, P, SPS, PPS, sei, IDR]));
        assert_eq!(u.len(), 4);
        assert!(!u[2].data.windows(5).any(|w| w == [0, 0, 0, 1, 0x06] || w == [0, 0, 0, 1, 0x67]));
        assert!(u[3].key && u[3].data.windows(5).any(|w| w == [0, 0, 0, 1, 0x06]));
    }

    #[test]
    fn 三位元組_start_code_與後來才出現的參數集() {
        let mut s = vec![0, 0, 1];
        s.extend_from_slice(P);
        s.extend(stream(&[SPS, PPS, IDR]));
        let u = split(&s);
        assert_eq!(u.len(), 2);
        assert!(!u[0].key && u[1].key);
    }
}
