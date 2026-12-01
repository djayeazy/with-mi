//! 2.6 媒體控制（每 2 秒查一次），手機的 toggle／prev／next 轉成指令。Windows 用 SMTC（`smtc.rs`）；
//! macOS 先用 mediaremote-adapter（`mediaremote.rs`，可讀所有 App 含瀏覽器），找不到或測試沒過才用
//! AppleScript 讀寫 Spotify／Music。
//!
//! AppleScript 第一次對 App 下指令時 macOS 會跳「自動化」權限（要 Wei 允許）。
//! 先用 pgrep 確認 App 在執行才下 AppleScript，不會把沒開的 App 叫起來。

use crate::server::{AgentState, Event};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

pub async fn run(state: Arc<AgentState>) {
    if !cfg!(any(target_os = "macos", windows)) {
        state.ui.publish("media", json!({"error": "這個平台的媒體控制尚未支援"}));
        return;
    }
    let backend = backend().await;
    let mut events = state.events.subscribe();
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            e = events.recv() => match e {
                Ok(Event::WidgetAction { widget, action, .. }) if widget == "media" => {
                    command(&backend, action).await;
                    tokio::time::sleep(Duration::from_millis(300)).await;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                _ => continue,
            },
        }
        state.ui.publish("media", poll(&backend).await);
    }
}

#[cfg(windows)]
type Backend = ();
#[cfg(windows)]
async fn backend() -> Backend {}

#[cfg(not(windows))]
type Backend = Option<super::mediaremote::Adapter>;
#[cfg(not(windows))]
async fn backend() -> Backend {
    super::mediaremote::start().await
}

#[cfg(windows)]
async fn poll(_: &Backend) -> Value {
    tokio::task::spawn_blocking(super::smtc::poll).await.unwrap_or_else(|_| json!({"playing": false}))
}

#[cfg(windows)]
async fn command(_: &Backend, action: String) {
    let _ = tokio::task::spawn_blocking(move || super::smtc::command(&action)).await;
}

#[cfg(not(windows))]
async fn poll(backend: &Backend) -> Value {
    if let Some(a) = backend.as_ref().filter(|a| a.alive()) {
        return a.widget();
    }
    let out = match running_player().await {
        Some("Spotify") => osascript(SPOTIFY).await,
        Some(_) => osascript(MUSIC).await,
        None => None,
    }
    .unwrap_or_default();
    parse(&out)
}

#[cfg(not(windows))]
async fn command(backend: &Backend, action: String) {
    if let Some(a) = backend.as_ref().filter(|a| a.alive()) {
        return a.command(&action).await;
    }
    let cmd = match action.as_str() {
        "toggle" => "playpause",
        "prev" => "previous track",
        "next" => "next track",
        _ => return,
    };
    if let Some(app) = running_player().await {
        let _ = osascript(&format!("tell application \"{app}\" to {cmd}")).await;
    }
}

#[cfg(not(windows))]
/// 一行輸出：app␟狀態␟曲名␟演出者␟位置秒␟長度秒␟封面網址。
/// 每個 App 一段獨立腳本：沒安裝 Spotify 的電腦上，含 Spotify 專用詞彙的腳本連編譯都過不了。
const SPOTIFY: &str = r#"set sep to (ASCII character 31)
tell application "Spotify"
  if player state is stopped then return "Spotify" & sep & "stopped"
  return "Spotify" & sep & (player state as text) & sep & (name of current track) & sep & (artist of current track) & sep & (player position as text) & sep & ((duration of current track) / 1000 as text) & sep & (artwork url of current track)
end tell"#;
#[cfg(not(windows))]
const MUSIC: &str = r#"set sep to (ASCII character 31)
tell application "Music"
  if player state is stopped then return "Music" & sep & "stopped"
  return "Music" & sep & (player state as text) & sep & (name of current track) & sep & (artist of current track) & sep & (player position as text) & sep & (duration of current track as text)
end tell"#;

#[cfg(not(windows))]
/// 正在執行的播放 App（Spotify 優先）。用 pgrep 判斷，不會把沒開的 App 叫起來
async fn running_player() -> Option<&'static str> {
    for app in ["Spotify", "Music"] {
        let ok = tokio::process::Command::new("pgrep").args(["-xq", app]).status().await.is_ok_and(|s| s.success());
        if ok {
            return Some(app);
        }
    }
    None
}

#[cfg(not(windows))]
async fn osascript(script: &str) -> Option<String> {
    let out = tokio::process::Command::new("osascript").arg("-e").arg(script).output().await.ok()?;
    if !out.status.success() {
        tracing::debug!(err = %String::from_utf8_lossy(&out.stderr), "osascript");
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

#[cfg(not(windows))]
/// AppleScript 的數字在中文地區可能用逗號當小數點
fn secs(s: Option<&str>) -> Option<f64> {
    s?.trim().replace(',', ".").parse().ok()
}

#[cfg(not(windows))]
fn parse(out: &str) -> Value {
    let f: Vec<&str> = out.split('\u{1f}').collect();
    if out.is_empty() || f.len() < 3 {
        return json!({"playing": false, "app": f.first().filter(|s| !s.is_empty())});
    }
    json!({
        "app": f[0],
        "playing": f[1] == "playing",
        "title": f.get(2),
        "artist": f.get(3),
        "position": secs(f.get(4).copied()).map(f64::round),
        "duration": secs(f.get(5).copied()).map(f64::round),
        "art": f.get(6).filter(|s| s.starts_with("https://")),
    })
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;

    #[test]
    fn 解析輸出_逗號小數點與沒在播放() {
        let d = parse("Spotify\u{1f}playing\u{1f}夜曲\u{1f}周杰倫\u{1f}83,5\u{1f}226,0\u{1f}https://i.scdn.co/x");
        assert_eq!(d["playing"], true);
        assert_eq!(d["position"], 84.0);
        assert_eq!(d["duration"], 226.0);
        assert_eq!(d["art"], "https://i.scdn.co/x");
        assert_eq!(parse("")["playing"], false);
        assert_eq!(parse("Music\u{1f}stopped")["app"], "Music");
    }
}
