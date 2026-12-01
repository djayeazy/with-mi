//! 合成畫面（`WITHMI_CAST_SYNTH=1`）：程式畫的移動條紋，經 VideoToolbox 編碼。
//! 用來在沒有 Picker 選取（要 Wei 本人）時，自動驗證「編碼器 → str0m → 手機」整條路。

use super::encoder::Encoder;
use crate::cast::{Frame, SourceInfo};
use objc2_core_foundation::CFRetained;
use objc2_core_video::*;
use std::ptr::{null_mut, NonNull};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, watch};

const W: usize = 1280;
const H: usize = 720;
const FPS: i32 = 30;

fn pixel_buffer() -> Option<CFRetained<CVPixelBuffer>> {
    let mut out: *mut CVPixelBuffer = null_mut();
    let st = unsafe { CVPixelBufferCreate(None, W, H, kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, None, NonNull::from(&mut out)) };
    (st == 0).then(|| NonNull::new(out)).flatten().map(|p| unsafe { CFRetained::from_raw(p) })
}

/// 畫第 n 幀：灰階斜紋往右移，加一個往下掉的彩色方塊。`WITHMI_CAST_SYNTH=static` 時斜紋不動（只有方塊動）
fn draw(pb: &CVPixelBuffer, n: usize) {
    let shift = if std::env::var("WITHMI_CAST_SYNTH").is_ok_and(|v| v == "static") { 0 } else { n * 8 };
    unsafe { CVPixelBufferLockBaseAddress(pb, CVPixelBufferLockFlags(0)) };
    let y = CVPixelBufferGetBaseAddressOfPlane(pb, 0) as *mut u8;
    let ys = CVPixelBufferGetBytesPerRowOfPlane(pb, 0);
    let uv = CVPixelBufferGetBaseAddressOfPlane(pb, 1) as *mut u8;
    let uvs = CVPixelBufferGetBytesPerRowOfPlane(pb, 1);
    let (bx, by) = ((n * 7) % (W - 160), (n * 5) % (H - 160));
    unsafe {
        for r in 0..H {
            let row = std::slice::from_raw_parts_mut(y.add(r * ys), W);
            for (c, px) in row.iter_mut().enumerate() {
                let inside = (bx..bx + 160).contains(&c) && (by..by + 160).contains(&r);
                *px = if inside { 160 } else { 16 + (((c + r + shift) / 4) % 220) as u8 };
            }
        }
        for r in 0..H / 2 {
            let row = std::slice::from_raw_parts_mut(uv.add(r * uvs), W);
            for c in 0..W / 2 {
                let inside = (bx / 2..(bx + 160) / 2).contains(&c) && (by / 2..(by + 160) / 2).contains(&r);
                row[c * 2] = if inside { 60 } else { 128 };
                row[c * 2 + 1] = if inside { 220 } else { 128 };
            }
        }
        CVPixelBufferUnlockBaseAddress(pb, CVPixelBufferLockFlags(0));
    }
}

/// 在自己的執行緒跑（VideoToolbox 是同步 API）；沒人在看就不畫不編
pub fn run(frames: broadcast::Sender<Frame>, keyframe: Arc<AtomicBool>, info: watch::Sender<Option<SourceInfo>>) {
    std::thread::Builder::new()
        .name("cast-synth".into())
        .spawn(move || {
            // WITHMI_CAST_BITRATE（bps）：比較不同位元率；預設 2.5 Mbps（M0 720p30）
            let bitrate = std::env::var("WITHMI_CAST_BITRATE").ok().and_then(|v| v.parse().ok()).unwrap_or(2_500_000);
            let mut enc = match Encoder::new(W as i32, H as i32, FPS, bitrate, frames.clone()) {
                Ok(e) => e,
                Err(e) => return tracing::warn!(%e, "投射編碼器建立失敗"),
            };
            // 編碼器非同步讀 buffer，輪流用 3 塊，避免下一幀蓋掉還沒編完的
            let Some(pbs) = (0..3).map(|_| pixel_buffer()).collect::<Option<Vec<_>>>() else {
                return tracing::warn!("CVPixelBufferCreate 失敗");
            };
            tracing::info!(hardware = enc.hardware, bitrate, "投射來源：合成畫面＋VideoToolbox");
            info.send_replace(Some(SourceInfo { window: "合成畫面".into(), fmt: format!("{FPS} fps") }));
            let period = Duration::from_secs(1) / FPS as u32;
            let mut next = Instant::now();
            let mut n = 0usize;
            loop {
                next += period;
                std::thread::sleep(next.saturating_duration_since(Instant::now()));
                if frames.receiver_count() == 0 {
                    next = Instant::now();
                    continue;
                }
                let pb = &pbs[n % pbs.len()];
                draw(pb, n);
                n += 1;
                enc.encode(pb, keyframe.swap(false, Ordering::Relaxed));
            }
        })
        .expect("spawn cast-synth");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_annex_b_with_parameter_sets() {
        let (tx, mut rx) = broadcast::channel(64);
        let mut enc = Encoder::new(W as i32, H as i32, FPS, 2_500_000, tx).unwrap();
        let pb = pixel_buffer().unwrap();
        for n in 0..30 {
            draw(&pb, n);
            enc.encode(&pb, n == 20);
        }
        drop(enc); // complete_frames：等全部吐出來
        let got: Vec<Frame> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(got.len() >= 28, "只收到 {} 幀", got.len());
        let first = &got[0];
        assert!(first.key);
        assert_eq!(&first.data[..4], &[0, 0, 0, 1]);
        // SPS（7）、PPS（8）、IDR（5）都要在
        let nal_types: Vec<u8> = first.data.windows(5).filter(|w| w[..4] == [0, 0, 0, 1]).map(|w| w[4] & 0x1f).collect();
        assert_eq!(nal_types[..2], [7, 8], "{nal_types:?}");
        assert!(nal_types.contains(&5));
        assert!(got.iter().skip(1).any(|f| f.key), "強制關鍵幀沒有生效");
    }
}

/// `cargo test --release -- --ignored synth_cost --nocapture`：分開量畫圖與編碼的 CPU 時間
#[cfg(test)]
#[test]
#[ignore]
fn synth_cost() {
    let (tx, _rx) = broadcast::channel(512);
    let mut enc = Encoder::new(W as i32, H as i32, FPS, 2_500_000, tx).unwrap();
    let pbs: Vec<_> = (0..3).map(|_| pixel_buffer().unwrap()).collect();
    let (mut draw_t, mut enc_t) = (Duration::ZERO, Duration::ZERO);
    for n in 0..300 {
        let t = Instant::now();
        draw(&pbs[n % 3], n);
        draw_t += t.elapsed();
        let t = Instant::now();
        enc.encode(&pbs[n % 3], false);
        enc_t += t.elapsed();
    }
    println!("300 幀：畫圖 {:?}／幀，送編碼 {:?}／幀", draw_t / 300, enc_t / 300);
}
