//! 2.6 媒體（macOS）：mediaremote-adapter（`scripts/p2/build-mediaremote.sh`）。
//!
//! 系統的 `/usr/bin/perl` 有 MediaRemote 權限，載入 adapter framework 就能讀所有 App（含瀏覽器）的播放狀態，
//! 不用「自動化」權限。啟動時先跑一次 `test`，通過才常駐 `stream`；`stream` 結束後不重開（adapter 文件建議），
//! 由 `media.rs` 退回 AppleScript。
//!
//! framework 位置：環境變數 `WITHMI_MEDIAREMOTE`，否則找 App 內的 `Contents/Frameworks/`。

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncBufReadExt;
use tokio::process::Command;

/// `stream` 外面包一層 sh：Agent 被強制結束（kill -9、Tauri 直接 exit）時 tokio 來不及收子行程，
/// 而 adapter 只在輸出時才會因 SIGPIPE 結束，暫停中會一直留著。sh 每 5 秒看一次 Agent 還在不在。
const WATCH_PARENT: &str = r#""$@" & p=$!
while kill -0 "$PPID" 2>/dev/null && kill -0 "$p" 2>/dev/null; do sleep 5; done
kill "$p" 2>/dev/null; wait "$p""#;

/// 封面超過這個長度（base64）就不送，和 Windows SMTC 的 512 KB 上限相當
const MAX_ART_B64: usize = 700_000;

#[derive(Default)]
struct Latest {
    payload: Value,
    alive: bool,
}

pub struct Adapter {
    framework: PathBuf,
    latest: Arc<Mutex<Latest>>,
}

fn locate() -> Option<PathBuf> {
    let p = match std::env::var_os("WITHMI_MEDIAREMOTE") {
        Some(p) => PathBuf::from(p),
        None => std::env::current_exe().ok()?.parent()?.join("../Frameworks/MediaRemoteAdapter.framework"),
    };
    p.canonicalize().ok()
}

fn perl(framework: &Path) -> Command {
    let mut c = Command::new("/usr/bin/perl");
    c.args(script_args(framework)).stdin(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true);
    c
}

fn script_args(framework: &Path) -> [PathBuf; 3] {
    let res = framework.join("Resources");
    [res.join("mediaremote-adapter.pl"), framework.into(), res.join("MediaRemoteAdapterTestClient")]
}

/// 找得到 framework 且 `test` 通過才回傳，並開始常駐 `stream`
pub async fn start() -> Option<Adapter> {
    let framework = locate()?;
    let ok = tokio::time::timeout(Duration::from_secs(15), perl(&framework).arg("test").stdout(Stdio::null()).status())
        .await
        .is_ok_and(|s| s.is_ok_and(|s| s.success()));
    if !ok {
        tracing::warn!(path = %framework.display(), "mediaremote-adapter 測試沒通過，改用 AppleScript");
        return None;
    }
    let mut child = Command::new("/bin/sh")
        .args(["-c", WATCH_PARENT, "sh", "/usr/bin/perl"])
        .args(script_args(&framework))
        .args(["stream", "--no-diff", "--micros", "--debounce=200"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut lines = tokio::io::BufReader::new(child.stdout.take()?).lines();
    let latest = Arc::new(Mutex::new(Latest { payload: Value::Null, alive: true }));
    let l = latest.clone();
    tokio::spawn(async move {
        while let Ok(Some(line)) = lines.next_line().await {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                l.lock().unwrap().payload = v["payload"].clone();
            }
        }
        let status = child.wait().await;
        tracing::warn!(?status, "mediaremote-adapter stream 結束，改用 AppleScript");
        l.lock().unwrap().alive = false;
    });
    tracing::info!(path = %framework.display(), "媒體來源：mediaremote-adapter");
    Some(Adapter { framework, latest })
}

impl Adapter {
    pub fn alive(&self) -> bool {
        self.latest.lock().unwrap().alive
    }

    pub fn widget(&self) -> Value {
        let now = chrono::Utc::now().timestamp_micros();
        to_widget(&self.latest.lock().unwrap().payload, now)
    }

    pub async fn command(&self, action: &str) {
        // MRCommand：2 播放／暫停、4 下一首、5 上一首
        let id = match action {
            "toggle" => "2",
            "next" => "4",
            "prev" => "5",
            _ => return,
        };
        let _ = perl(&self.framework).args(["send", id]).stdout(Stdio::null()).status().await;
    }
}

/// bundle id 轉成手機上顯示的名稱
fn app_name(id: &str) -> String {
    match id {
        "com.spotify.client" => "Spotify".into(),
        "com.apple.Music" => "音樂".into(),
        "com.apple.Safari" => "Safari".into(),
        "com.google.Chrome" => "Chrome".into(),
        "com.apple.TV" => "TV".into(),
        "com.apple.podcasts" => "Podcast".into(),
        _ => id.rsplit('.').next().unwrap_or(id).into(),
    }
}

/// adapter 的 payload（`--micros`）轉成手機的媒體卡資料，格式同 AppleScript／SMTC
fn to_widget(p: &Value, now_us: i64) -> Value {
    let Some(title) = p["title"].as_str() else {
        return json!({"playing": false});
    };
    let playing = p["playing"].as_bool().unwrap_or(false);
    let id = p["parentApplicationBundleIdentifier"].as_str().or(p["bundleIdentifier"].as_str()).unwrap_or("");
    let duration = p["durationMicros"].as_f64().map(|d| d / 1e6);
    // elapsedTime 是 timestamp 那一刻的位置，播放中要加上經過的時間
    let position = p["elapsedTimeMicros"].as_f64().map(|e| {
        let since = match (playing, p["timestampEpochMicros"].as_i64()) {
            (true, Some(ts)) => (now_us - ts).max(0) as f64 * p["playbackRate"].as_f64().unwrap_or(1.0),
            _ => 0.0,
        };
        let s = (e + since) / 1e6;
        duration.map_or(s, |d| s.min(d)).round()
    });
    let art = match (p["artworkMimeType"].as_str(), p["artworkData"].as_str()) {
        (Some(m), Some(d)) if d.len() <= MAX_ART_B64 => Some(format!("data:{m};base64,{d}")),
        _ => None,
    };
    json!({
        "app": app_name(id),
        "playing": playing,
        "title": title,
        "artist": p["artist"].as_str().filter(|s| !s.is_empty()),
        "position": position,
        "duration": duration.map(f64::round),
        "art": art,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 播放中位置加上經過時間_瀏覽器顯示上層_app() {
        let p = json!({
            "bundleIdentifier": "com.apple.WebKit.GPU", "parentApplicationBundleIdentifier": "com.apple.Safari",
            "title": "影片", "artist": "", "playing": true, "playbackRate": 1.0,
            "durationMicros": 100_000_000.0, "elapsedTimeMicros": 10_000_000.0, "timestampEpochMicros": 1_000_000_000,
            "artworkMimeType": "image/jpeg", "artworkData": "AAAA",
        });
        let w = to_widget(&p, 1_005_000_000);
        assert_eq!(w["app"], "Safari");
        assert_eq!(w["position"], 15.0);
        assert_eq!(w["duration"], 100.0);
        assert_eq!(w["artist"], Value::Null);
        assert_eq!(w["art"], "data:image/jpeg;base64,AAAA");
        // 超過長度不會超過總長
        assert_eq!(to_widget(&p, 9_000_000_000)["position"], 100.0);
    }

    #[test]
    fn 暫停時位置不動_沒有播放() {
        let p = json!({"bundleIdentifier": "com.spotify.client", "title": "夜曲", "playing": false,
            "elapsedTimeMicros": 83_400_000.0, "timestampEpochMicros": 0});
        let w = to_widget(&p, 9_000_000_000);
        assert_eq!(w["app"], "Spotify");
        assert_eq!(w["position"], 83.0);
        assert_eq!(to_widget(&Value::Null, 0)["playing"], false);
    }
}
