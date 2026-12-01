//! M3 視窗投射：每支在看的手機一條 WebRTC 連線（`peer.rs`），畫面來源共用（`source.rs`）。
//!
//! 信令走既有的 WebSocket（`cast` 訊息，PROTOCOL.md「視窗投射」）。手機送 `start` 才建立連線，
//! 送 `stop` 或 WebSocket 斷線就收掉。

mod h264;
#[cfg(target_os = "macos")]
mod mac;
mod peer;
mod source;

use serde_json::Value;
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tokio::sync::{broadcast, mpsc, watch};

/// 一幀 H.264（Annex-B，關鍵幀前已有 SPS／PPS）
#[derive(Clone)]
pub struct Frame {
    pub data: Arc<[u8]>,
    pub key: bool,
}

/// 目前的畫面來源，顯示在手機的投射卡片上
#[derive(Clone, Debug, PartialEq)]
pub struct SourceInfo {
    pub window: String,
    pub fmt: String,
}

pub struct CastHub {
    viewers: Mutex<HashMap<String, mpsc::Sender<Value>>>,
    frames: broadcast::Sender<Frame>,
    keyframe: Arc<AtomicBool>,
    info: watch::Sender<Option<SourceInfo>>,
    /// 對外宣告的位址（`--hosts`）；沒設就每次列區網 IP
    pub hosts_override: Mutex<Option<Vec<IpAddr>>>,
    #[cfg(target_os = "macos")]
    capture: std::sync::OnceLock<mac::capture::Capture>,
}

impl Default for CastHub {
    fn default() -> Self {
        CastHub {
            viewers: Mutex::default(),
            frames: broadcast::channel(60).0,
            keyframe: Arc::default(),
            info: watch::channel(None).0,
            hosts_override: Mutex::default(),
            #[cfg(target_os = "macos")]
            capture: std::sync::OnceLock::new(),
        }
    }
}

impl CastHub {
    /// 手機送來的 `cast.data`；`out` 是回給這支手機的通道
    pub fn handle(&self, session_id: &str, data: Value, out: &mpsc::Sender<Value>) {
        let mut viewers = self.viewers.lock().unwrap();
        tracing::debug!(%session_id, kind = ?data["type"], "投射信令");
        if data["type"] == "stop" {
            tracing::info!(%session_id, reason = ?data["reason"], "手機停止投射");
        }
        match data["type"].as_str() {
            Some("start") => {
                let (tx, signals) = mpsc::channel(32);
                viewers.insert(session_id.to_string(), tx);
                let advertise = self.hosts_override.lock().unwrap().clone().unwrap_or_else(crate::discovery::lan_addresses);
                tokio::spawn(peer::run(peer::Peer {
                    advertise,
                    signals,
                    out: out.clone(),
                    frames: self.frames.subscribe(),
                    keyframe: self.keyframe.clone(),
                    info: self.info.subscribe(),
                }));
            }
            Some("stop") => {
                viewers.remove(session_id);
            }
            _ => {
                if let Some(tx) = viewers.get(session_id) {
                    let _ = tx.try_send(data);
                }
            }
        }
    }

    /// 設定視窗「選擇視窗」：叫出系統的視窗選取器（已在投射時是重新選取）。要在主執行緒呼叫
    #[cfg(target_os = "macos")]
    pub fn pick_window(&self) -> Result<(), String> {
        let mtm = objc2::MainThreadMarker::new().ok_or("要在主執行緒呼叫")?;
        self.capture().pick(mtm);
        Ok(())
    }

    /// 設定視窗「停止投射」
    #[cfg(target_os = "macos")]
    pub fn stop_window(&self) {
        if let Some(c) = self.capture.get() {
            c.stop();
        }
    }

    /// 目前的投射來源（設定視窗顯示用）
    pub fn source(&self) -> Option<SourceInfo> {
        self.info.borrow().clone()
    }

    #[cfg(target_os = "macos")]
    fn capture(&self) -> &mac::capture::Capture {
        self.capture.get_or_init(|| mac::capture::Capture::new(self.frames.clone(), self.keyframe.clone(), self.info.clone()))
    }

    /// WebSocket 斷線
    pub fn end(&self, session_id: &str) {
        self.viewers.lock().unwrap().remove(session_id);
    }
}

pub fn spawn(state: Arc<crate::AgentState>) {
    let hub = &state.cast;
    tokio::spawn(source::run(hub.frames.clone(), hub.keyframe.clone(), hub.info.clone()));
    // 投射卡片顯示來源名稱
    let mut info = hub.info.subscribe();
    let s = state.clone();
    tokio::spawn(async move {
        loop {
            let v = match info.borrow_and_update().clone() {
                Some(i) => serde_json::json!({"window": i.window, "fmt": i.fmt}),
                None => serde_json::json!({}),
            };
            s.ui.publish("cast", v);
            if info.changed().await.is_err() {
                return;
            }
        }
    });
}
