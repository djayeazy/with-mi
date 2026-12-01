//! 版面與場景規則：版面照設定送；場景每 5 秒依規則判斷一次（線框：「場景由電腦端自動切換」）。
//!
//! 優先序：運算（CPU 持續 > 70% 超過 1 分鐘）→ 休閒（偵測到音樂播放，停止後保留 10 分鐘）→ 工作（平日 09:00–18:00）→ 相簿（沒有就第一個非工作場景）。
//! 規則指到的場景不在版面裡就跳過。會議前 10 分鐘的「事件升級」在手機端做（只換大卡，不換場景）。

use super::settings;
use crate::server::{AgentState, Event};
use chrono::{Datelike, Local, Timelike, Weekday};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CPU_HIGH: f64 = 70.0;
const CPU_HIGH_FOR: Duration = Duration::from_secs(60);
/// 停止播放後「休閒」再保留這麼久：不然手機按暫停，5 秒內媒體大卡就換掉，沒辦法再按播放
const LEISURE_HOLD: Duration = Duration::from_secs(600);

/// 手機長按換 Widget（D-25）：`widget_action {widget:"layout", action:"set_slot", args:{scene, slot, widget}}`。
/// 存進設定並推給所有手機；設定視窗下次開啟就看得到。
pub async fn edits(state: Arc<AgentState>) {
    let mut rx = state.events.subscribe();
    loop {
        let (action, args) = match rx.recv().await {
            Ok(Event::WidgetAction { widget, action, args, .. }) if widget == "layout" => (action, args),
            Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
            _ => continue,
        };
        if action != "set_slot" {
            continue;
        }
        let mut w = settings(&state).await;
        let (Some(scene), Some(slot), Some(id)) = (args["scene"].as_str(), args["slot"].as_u64(), args["widget"].as_str()) else {
            tracing::warn!(%args, "set_slot 參數不完整");
            continue;
        };
        let Some(sc) = w.scenes.iter_mut().find(|s| s.id == scene) else { continue };
        let Some(cell) = sc.slots.get_mut(slot as usize) else { continue };
        *cell = id.to_string();
        if let Err(e) = state.set_widgets(w).await {
            tracing::warn!(%e, "手機換 Widget 失敗");
        }
    }
}

pub async fn run(state: Arc<AgentState>) {
    let mut high_since: Option<Instant> = None;
    let mut last_played: Option<Instant> = None;
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    loop {
        tick.tick().await;
        let s = settings(&state).await;
        state.ui.set_layout(s.layout_json());

        let cpu = state.ui.latest("sysmon").and_then(|v| v["cpu"].as_f64());
        high_since = match cpu {
            Some(c) if c > CPU_HIGH => high_since.or(Some(Instant::now())),
            _ => None,
        };
        let playing = state.ui.latest("media").is_some_and(|v| v["playing"] == true);
        if playing {
            last_played = Some(Instant::now());
        }
        let leisure = last_played.is_some_and(|t| t.elapsed() < LEISURE_HOLD);
        let now = Local::now();
        let work = !matches!(now.weekday(), Weekday::Sat | Weekday::Sun) && (9..18).contains(&now.hour());
        let has = |id: &str| s.scenes.iter().any(|x| x.id == id);

        let pick = [
            ("compute", high_since.is_some_and(|t| t.elapsed() >= CPU_HIGH_FOR), "自動切換 · CPU 持續 > 70% 超過 1 分鐘"),
            ("leisure", leisure, if playing { "自動切換 · 偵測到音樂播放" } else { "自動切換 · 停止播放後保留 10 分鐘" }),
            ("work", work, "自動切換 · 平日 09:00–18:00"),
        ]
        .into_iter()
        .find(|(id, hit, _)| *hit && has(id))
        .map(|(id, _, why)| (id.to_string(), why));
        let (active, why) = pick.unwrap_or_else(|| {
            // 非工作時間：優先相簿，沒有就第一個非工作場景
            let id = s.scenes.iter().find(|x| x.id == "photos")
                .or_else(|| s.scenes.iter().find(|x| x.id != "work"))
                .or(s.scenes.first())
                .map(|x| x.id.clone())
                .unwrap_or_default();
            (id, "自動切換 · 非工作時間")
        });
        state.ui.set_scene(&active, why);
    }
}
