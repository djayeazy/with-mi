//! 投射畫面來源。macOS 可用 `WITHMI_CAST_SYNTH=1` 合成畫面＋硬體編碼；其餘是測試檔（`WITHMI_CAST_FILE`，H.264 Annex-B，例如 M0 的 `artifacts/pattern-720p30.h264`），
//! 3.1／3.2 的視窗擷取接上後也從這裡送。
//!
//! 沒有人在看（frames 沒有訂閱者）就不送，擷取接上後也照這個規則停。

use super::{Frame, SourceInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, watch};

pub async fn run(frames: broadcast::Sender<Frame>, keyframe: Arc<AtomicBool>, info: watch::Sender<Option<SourceInfo>>) {
    #[cfg(target_os = "macos")]
    if std::env::var_os("WITHMI_CAST_SYNTH").is_some() {
        return super::mac::synth::run(frames, keyframe, info);
    }
    let Some(path) = std::env::var_os("WITHMI_CAST_FILE") else { return };
    let units = match tokio::fs::read(&path).await {
        Ok(b) => super::h264::split(&b),
        Err(e) => {
            tracing::warn!(?path, %e, "讀不到投射測試檔");
            return;
        }
    };
    let Some(first_key) = units.iter().position(|u| u.key) else {
        tracing::warn!(?path, "投射測試檔裡沒有關鍵幀");
        return;
    };
    let units: Vec<Frame> = units.into_iter().map(|u| Frame { data: u.data.into(), key: u.key }).collect();
    tracing::info!(?path, frames = units.len(), "投射來源：測試檔");
    info.send_replace(Some(SourceInfo { window: "測試畫面".into(), fmt: "30 fps".into() }));

    let mut tick = tokio::time::interval(Duration::from_millis(1000 / 30));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut i = first_key;
    loop {
        tick.tick().await;
        if frames.receiver_count() == 0 {
            continue;
        }
        if keyframe.swap(false, Ordering::Relaxed) {
            // 跳到下一個關鍵幀（沒有就從頭），手機不用等整個 GOP
            i = (i..units.len()).find(|&j| units[j].key).unwrap_or(first_key);
        }
        let _ = frames.send(units[i].clone());
        i = if i + 1 < units.len() { i + 1 } else { first_key };
    }
}
