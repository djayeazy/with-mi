//! Widget 資料來源（M2 2.4–2.9）與場景規則。每個來源是一個背景 task，把最新值丟進 `AgentState::ui`。
//!
//! 設定每輪重新讀 `Store`，電腦端設定視窗改完不用重啟。資料來源失敗時送 `{"error": "..."}`，
//! 手機顯示原因，不讓整張卡片空白。

mod calendar;
#[cfg(target_os = "macos")]
mod eventkit;
mod gpu;
mod media;
#[cfg(not(windows))]
mod mediaremote;
mod photos;
mod scenes;
#[cfg(windows)]
mod smtc;
mod stocks;
mod sysmon;
mod weather;

use crate::server::AgentState;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;

pub use calendar::parse_ics;
pub use scenes::edits as layout_edits;
pub use stocks::parse_mis;
pub use weather::parse_cwa;

/// 手機端支援的 Widget id（packages/web/app.js 的 WIDGETS）
pub const WIDGET_IDS: &[&str] = &["clock", "weather", "sysmon", "media", "calendar", "stocks", "photos", "cast"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneConfig {
    pub id: String,
    pub name: String,
    /// [大卡, 小卡, 小卡]
    pub slots: [String; 3],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetSettings {
    pub scenes: Vec<SceneConfig>,
    /// 中央氣象署開放資料 API key（https://opendata.cwa.gov.tw 會員取得）
    pub cwa_api_key: String,
    /// 縣市名稱，例如「桃園市」
    pub weather_county: String,
    /// ICS 行事曆網址（Google 日曆「私人網址」等），可多個
    pub ics_urls: Vec<String>,
    /// 讀 macOS 行事曆（EventKit）。預設關，開啟時系統才會跳權限詢問
    pub eventkit: bool,
    /// 自選股代號；上櫃股加 `otc:` 前綴，例如 `otc:6488`
    pub stocks: Vec<String>,
    /// 相簿資料夾
    pub photos_dir: String,
    pub photos_interval_s: u64,
}

impl Default for WidgetSettings {
    fn default() -> Self {
        let scene = |id: &str, name: &str, s: [&str; 3]| SceneConfig {
            id: id.into(),
            name: name.into(),
            slots: s.map(String::from),
        };
        WidgetSettings {
            scenes: vec![
                scene("work", "工作", ["cast", "calendar", "sysmon"]),
                scene("leisure", "休閒", ["media", "weather", "stocks"]),
                scene("compute", "運算", ["sysmon", "media", "clock"]),
                scene("photos", "相簿", ["photos", "clock", "weather"]),
            ],
            cwa_api_key: String::new(),
            weather_county: "桃園市".into(),
            ics_urls: Vec::new(),
            eventkit: false,
            stocks: vec!["2330".into(), "0050".into()],
            photos_dir: String::new(),
            photos_interval_s: 30,
        }
    }
}

impl WidgetSettings {
    /// 檢查設定視窗送來的值：場景 id 不重複、每格都是已知 Widget
    pub fn validate(&self) -> Result<(), String> {
        if self.scenes.is_empty() {
            return Err("至少要有一個場景".into());
        }
        let mut ids = std::collections::HashSet::new();
        for s in &self.scenes {
            if s.id.is_empty() || !ids.insert(&s.id) {
                return Err(format!("場景 id 空白或重複：{}", s.id));
            }
            if let Some(w) = s.slots.iter().find(|w| !WIDGET_IDS.contains(&w.as_str())) {
                return Err(format!("不認得的 Widget：{w}"));
            }
        }
        Ok(())
    }

    pub fn layout_json(&self) -> serde_json::Value {
        serde_json::json!({ "scenes": self.scenes })
    }
}

pub(crate) async fn settings(state: &AgentState) -> WidgetSettings {
    state.store.lock().await.settings.widgets.clone()
}

/// 各資料來源共用的 HTTP client（逾時 10 秒）
pub(crate) fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(concat!("WithMi-Agent/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("reqwest client")
}

/// 失敗退避：5 秒起跳、每次加倍，上限 5 分鐘
pub(crate) fn backoff(failures: u32) -> Duration {
    Duration::from_secs((5u64 << failures.min(6)).min(300))
}

/// 啟動所有資料來源與場景規則
pub fn spawn(state: Arc<AgentState>) {
    tokio::spawn(scenes::run(state.clone()));
    tokio::spawn(layout_edits(state.clone()));
    tokio::spawn(sysmon::run(state.clone()));
    tokio::spawn(stocks::run(state.clone()));
    tokio::spawn(weather::run(state.clone()));
    tokio::spawn(calendar::run(state.clone()));
    tokio::spawn(photos::run(state.clone()));
    tokio::spawn(media::run(state));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 預設設定合法_錯誤設定被擋() {
        let mut s = WidgetSettings::default();
        assert!(s.validate().is_ok());
        s.scenes[1].id = "work".into();
        assert!(s.validate().is_err());
        let mut s = WidgetSettings::default();
        s.scenes[0].slots[2] = "nope".into();
        assert!(s.validate().is_err());
    }

    #[test]
    fn 退避上限五分鐘() {
        assert_eq!(backoff(0), Duration::from_secs(5));
        assert_eq!(backoff(2), Duration::from_secs(20));
        assert_eq!(backoff(30), Duration::from_secs(300));
    }
}
