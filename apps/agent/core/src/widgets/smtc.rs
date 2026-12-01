//! 2.6 Windows 媒體控制：SMTC（GlobalSystemMediaTransportControlsSessionManager）。
//! 所有支援系統媒體控制的 App（Spotify、瀏覽器、音樂播放器）都讀得到，不需要權限。
//! 同步呼叫，由 media.rs 放在 spawn_blocking 裡跑。

use base64::Engine;
use serde_json::{json, Value};
use windows::core::{Result, HSTRING};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Storage::Streams::{DataReader, IRandomAccessStreamReference};

/// 封面超過這個大小就不送（走 WebSocket，避免塞住其他資料）
const MAX_ART: u32 = 512 * 1024;

fn session() -> Result<Session> {
    Manager::RequestAsync()?.join()?.GetCurrentSession()
}

pub fn poll() -> Value {
    read().unwrap_or_else(|_| json!({"playing": false}))
}

fn read() -> Result<Value> {
    let s = session()?;
    let props = s.TryGetMediaPropertiesAsync()?.join()?;
    let playing = s.GetPlaybackInfo()?.PlaybackStatus()? == Status::Playing;
    let timeline = s.GetTimelineProperties()?;
    // TimeSpan 單位是 100 ns
    let secs = |ticks: i64| (ticks / 10_000_000) as f64;
    let text = |h: Result<HSTRING>| h.map(|s| s.to_string()).unwrap_or_default();
    let art = props.Thumbnail().ok().and_then(|t| art(&t).ok()).flatten();
    Ok(json!({
        "app": short_name(&text(s.SourceAppUserModelId())),
        "playing": playing,
        "title": text(props.Title()),
        "artist": text(props.Artist()),
        "position": secs(timeline.Position()?.Duration),
        "duration": secs(timeline.EndTime()?.Duration),
        "art": art,
    }))
}

fn art(thumb: &IRandomAccessStreamReference) -> Result<Option<String>> {
    let stream = thumb.OpenReadAsync()?.join()?;
    let size = stream.Size()? as u32;
    if size == 0 || size > MAX_ART {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&stream)?;
    reader.LoadAsync(size)?.join()?;
    let mut bytes = vec![0u8; size as usize];
    reader.ReadBytes(&mut bytes)?;
    let mime = stream.ContentType().map(|s| s.to_string()).ok().filter(|m| m.starts_with("image/")).unwrap_or_else(|| "image/jpeg".into());
    Ok(Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))))
}

/// App 識別碼（`Spotify.exe`、`SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify`）→ 顯示名稱
fn short_name(id: &str) -> String {
    let tail = id.rsplit('!').next().unwrap_or(id);
    tail.strip_suffix(".exe").or_else(|| tail.strip_suffix(".EXE")).unwrap_or(tail).to_string()
}

pub fn command(action: &str) {
    let r = session().and_then(|s| {
        match action {
            "toggle" => s.TryTogglePlayPauseAsync(),
            "prev" => s.TrySkipPreviousAsync(),
            "next" => s.TrySkipNextAsync(),
            _ => return Ok(()),
        }?
        .join()
        .map(|_| ())
    });
    if let Err(e) = r {
        tracing::debug!(%e, "SMTC 指令失敗");
    }
}
