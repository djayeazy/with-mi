//! 2.7 行事曆：ICS 網址（跨平台）與 macOS EventKit（`eventkit.rs`，設定開啟才用），每 10 分鐘取一次，送未來 7 天的行程。
//!
//! 簡化：TZID 一律當成電腦本地時間（台灣使用者幾乎都是 Asia/Taipei）；重複規則只支援
//! FREQ=DAILY／WEEKLY（含 BYDAY、INTERVAL、COUNT、UNTIL）與 EXDATE。

use super::{backoff, http, settings};
use crate::server::AgentState;
use chrono::{DateTime, Datelike, Duration as CDuration, Local, NaiveDate, NaiveDateTime, TimeZone, Utc, Weekday};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

pub async fn run(state: Arc<AgentState>) {
    let client = http();
    let mut failures = 0;
    loop {
        let s = settings(&state).await;
        let urls = s.ics_urls;
        let local = s.eventkit && cfg!(target_os = "macos");
        if urls.is_empty() && !local {
            state.ui.publish("calendar", json!({"error": "尚未設定行事曆（電腦端設定）"}));
            tokio::time::sleep(Duration::from_secs(30)).await;
            continue;
        }
        let mut events = vec![];
        let mut err = None;
        for u in &urls {
            let u = u.replacen("webcal://", "https://", 1);
            match client.get(&u).send().await.and_then(|r| r.error_for_status()) {
                Ok(r) => match r.text().await {
                    Ok(t) => events.extend(parse_ics(&t, Utc::now())),
                    Err(e) => err = Some(e.to_string()),
                },
                Err(e) => err = Some(e.to_string()),
            }
        }
        #[cfg(target_os = "macos")]
        if local {
            match tokio::task::spawn_blocking(super::eventkit::fetch).await {
                Ok(Ok(v)) => events.extend(v),
                Ok(Err(e)) => err = Some(e),
                Err(e) => err = Some(e.to_string()),
            }
        }
        events.sort_by_key(|e| e["start"].as_i64());
        events.truncate(30);
        let wait = match err {
            Some(e) if events.is_empty() => {
                tracing::warn!(%e, "行事曆取得失敗");
                let msg = if local { e.as_str() } else { "暫時取不到行事曆" };
                state.ui.publish("calendar", json!({"error": msg}));
                failures += 1;
                backoff(failures)
            }
            _ => {
                failures = 0;
                state.ui.publish("calendar", json!({"events": events}));
                Duration::from_secs(600)
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// ICS 文字 → 手機的行程陣列（`now` 前 1 天到後 7 天，start／end 為 epoch ms）
pub fn parse_ics(text: &str, now: DateTime<Utc>) -> Vec<Value> {
    // 反摺行：以空白或 tab 開頭的行接回上一行
    let mut lines: Vec<String> = vec![];
    for raw in text.lines() {
        let l = raw.trim_end_matches('\r');
        if (l.starts_with(' ') || l.starts_with('\t')) && !lines.is_empty() {
            lines.last_mut().unwrap().push_str(&l[1..]);
        } else {
            lines.push(l.to_string());
        }
    }
    let from = now - CDuration::days(1);
    let to = now + CDuration::days(7);
    let mut out = vec![];
    let mut ev: Option<Vec<(String, String)>> = None;
    for l in lines {
        if l == "BEGIN:VEVENT" {
            ev = Some(vec![]);
        } else if l == "END:VEVENT" {
            if let Some(props) = ev.take() {
                out.extend(expand(&props, from, to));
            }
        } else if let (Some(props), Some((k, v))) = (ev.as_mut(), l.split_once(':')) {
            props.push((k.to_string(), v.to_string()));
        }
    }
    out
}

fn prop<'a>(props: &'a [(String, String)], name: &str) -> Option<(&'a str, &'a str)> {
    props
        .iter()
        .find(|(k, _)| k == name || k.starts_with(&format!("{name};")))
        .map(|(k, v)| (k.as_str(), v.as_str()))
}

/// 解析 DTSTART／DTEND；回傳（時間, 是否整天）
fn when(key: &str, v: &str) -> Option<(DateTime<Utc>, bool)> {
    if key.contains("VALUE=DATE") || v.len() == 8 {
        let d = NaiveDate::parse_from_str(v, "%Y%m%d").ok()?;
        return Some((Local.from_local_datetime(&d.and_hms_opt(0, 0, 0)?).earliest()?.with_timezone(&Utc), true));
    }
    if let Some(z) = v.strip_suffix('Z') {
        let t = NaiveDateTime::parse_from_str(z, "%Y%m%dT%H%M%S").ok()?;
        return Some((Utc.from_utc_datetime(&t), false));
    }
    let t = NaiveDateTime::parse_from_str(v, "%Y%m%dT%H%M%S").ok()?;
    Some((Local.from_local_datetime(&t).earliest()?.with_timezone(&Utc), false))
}

fn unescape(s: &str) -> String {
    s.replace("\\n", " ").replace("\\N", " ").replace("\\,", ",").replace("\\;", ";").replace("\\\\", "\\")
}

fn expand(props: &[(String, String)], from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Value> {
    let Some((sk, sv)) = prop(props, "DTSTART") else { return vec![] };
    let Some((start, all_day)) = when(sk, sv) else { return vec![] };
    let end = prop(props, "DTEND").and_then(|(k, v)| when(k, v)).map(|x| x.0);
    let dur = end.map(|e| e - start).unwrap_or(if all_day { CDuration::days(1) } else { CDuration::hours(1) });
    let title = prop(props, "SUMMARY").map(|(_, v)| unescape(v)).unwrap_or_else(|| "（無標題）".into());
    let location = prop(props, "LOCATION").map(|(_, v)| unescape(v)).filter(|s| !s.is_empty());
    let exdates: Vec<DateTime<Utc>> = props
        .iter()
        .filter(|(k, _)| k == "EXDATE" || k.starts_with("EXDATE;"))
        .flat_map(|(k, v)| v.split(',').filter_map(|x| when(k, x).map(|w| w.0)).collect::<Vec<_>>())
        .collect();
    let mk = |s: DateTime<Utc>| {
        json!({"title": title, "start": s.timestamp_millis(), "end": (s + dur).timestamp_millis(),
               "allDay": all_day, "location": location})
    };
    let in_window = |s: DateTime<Utc>| s + dur > from && s < to;

    let Some((_, rrule)) = prop(props, "RRULE") else {
        return if in_window(start) { vec![mk(start)] } else { vec![] };
    };
    let rule: std::collections::HashMap<&str, &str> = rrule.split(';').filter_map(|p| p.split_once('=')).collect();
    let step = match rule.get("FREQ") {
        Some(&"DAILY") => 1,
        Some(&"WEEKLY") => 7,
        _ => return if in_window(start) { vec![mk(start)] } else { vec![] }, // 其他頻率只顯示第一次
    };
    let interval: i64 = rule.get("INTERVAL").and_then(|s| s.parse().ok()).unwrap_or(1).max(1);
    let count: Option<usize> = rule.get("COUNT").and_then(|s| s.parse().ok());
    let until = rule.get("UNTIL").and_then(|v| when("", v)).map(|x| x.0);
    let days: Vec<Weekday> = rule
        .get("BYDAY")
        .map(|s| s.split(',').filter_map(|d| d.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-').parse().ok()).collect())
        .unwrap_or_default();

    let start_day = start.with_timezone(&Local).date_naive();
    let start_monday = start_day - CDuration::days(start_day.weekday().num_days_from_monday() as i64);
    let mut out = vec![];
    let mut n = 0usize;
    // 逐日往後走（最多 3 年），符合規則的那天就是一次
    for i in 0..(366 * 3) {
        let s = start + CDuration::days(i);
        if s >= to || until.is_some_and(|u| s > u) || count.is_some_and(|c| n >= c) {
            break;
        }
        let d = s.with_timezone(&Local).date_naive();
        let hit = if step == 1 {
            i % interval == 0
        } else {
            // 週數從 DTSTART 所在週（週一起算）的第 0 週開始
            let week = (d - start_monday).num_days() / 7;
            let wd_ok = if days.is_empty() { d.weekday() == start_day.weekday() } else { days.contains(&d.weekday()) };
            wd_ok && week % interval == 0
        };
        if !hit {
            continue;
        }
        n += 1;
        if in_window(s) && !exdates.contains(&s) {
            out.push(mk(s));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261030T063000Z\r\nDTEND:20261030T070000Z\r\nSUMMARY:設計審查\r\nLOCATION:會議室 B\\, 3F\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261101\r\nSUMMARY:家庭日\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261001T010000Z\r\nDTEND:20261001T020000Z\r\nRRULE:FREQ=WEEKLY;COUNT=10\r\nEXDATE:20261029T010000Z\r\nSUMMARY:週\r\n 會\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20250101T000000Z\r\nSUMMARY:很久以前\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn 單次_整天_每週重複_排除日與摺行() {
        let now = Utc.with_ymd_and_hms(2026, 10, 30, 0, 0, 0).unwrap();
        let ev = parse_ics(ICS, now);
        let titles: Vec<_> = ev.iter().map(|e| e["title"].as_str().unwrap().to_string()).collect();
        assert!(titles.contains(&"設計審查".to_string()));
        assert!(titles.contains(&"家庭日".to_string()));
        assert!(!titles.contains(&"很久以前".to_string()));
        let weekly: Vec<_> = ev.iter().filter(|e| e["title"] == "週會").collect();
        // 10/1 起每週四共 10 次：窗內（10/29–11/6）有 10/29（被 EXDATE 排除）與 11/5
        assert_eq!(weekly.len(), 1);
        assert_eq!(weekly[0]["start"], Utc.with_ymd_and_hms(2026, 11, 5, 1, 0, 0).unwrap().timestamp_millis());
        let m = ev.iter().find(|e| e["title"] == "設計審查").unwrap();
        assert_eq!(m["location"], "會議室 B, 3F");
        assert_eq!(m["allDay"], false);
    }
}
