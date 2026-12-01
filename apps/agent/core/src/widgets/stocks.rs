//! 2.8 台股：證交所 MIS 端點（mis.twse.com.tw），加權指數＋自選股。
//!
//! 盤中（台灣時間平日 09:00–13:35）每 5 秒輪詢；盤後每 10 分鐘取一次收盤資料，開盤前最晚在 09:00 醒來。
//! 失敗依 `backoff` 退避。國定假日沒有判斷，平日一律當交易日。
//! 成交價 `z` 在兩筆成交之間可能是 "-"，此時用最佳買價，再不行用昨收。

use super::{backoff, http, settings};
use crate::server::AgentState;
use chrono::{DateTime, Datelike, FixedOffset, Timelike, Utc, Weekday};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const URL: &str = "https://mis.twse.com.tw/stock/api/getStockInfo.jsp";

pub async fn run(state: Arc<AgentState>) {
    let client = http();
    let mut failures = 0;
    loop {
        let codes = settings(&state).await.stocks;
        let ex_ch = std::iter::once("tse_t00.tw".to_string())
            .chain(codes.iter().map(|c| match c.strip_prefix("otc:") {
                Some(c) => format!("otc_{c}.tw"),
                None => format!("tse_{c}.tw"),
            }))
            .collect::<Vec<_>>()
            .join("|");
        let (session, idle) = session(Utc::now());
        let r = async {
            let v: Value = client
                .get(URL)
                .query(&[("ex_ch", ex_ch.as_str()), ("json", "1"), ("delay", "0")])
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            Ok::<_, reqwest::Error>(v)
        }
        .await;
        let wait = match r.map_err(|e| e.to_string()).and_then(|v| parse_mis(&v, session)) {
            Ok(data) => {
                failures = 0;
                state.ui.publish("stocks", data);
                idle
            }
            Err(e) => {
                tracing::warn!(%e, "台股資料取得失敗");
                if state.ui.latest("stocks").is_none() {
                    state.ui.publish("stocks", json!({"error": "暫時取不到報價"}));
                }
                failures += 1;
                backoff(failures)
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// 交易時段（`pre` 開盤前／`open` 盤中／`closed` 收盤後與週末）與下次輪詢的間隔
fn session(now: DateTime<Utc>) -> (&'static str, Duration) {
    let tw = now.with_timezone(&FixedOffset::east_opt(8 * 3600).unwrap());
    let s = tw.hour() * 3600 + tw.minute() * 60 + tw.second();
    let (open, close) = (9 * 3600, 13 * 3600 + 35 * 60);
    if matches!(tw.weekday(), Weekday::Sat | Weekday::Sun) || s > close {
        ("closed", Duration::from_secs(600))
    } else if s < open {
        // 開盤前也是 10 分鐘一次，但不要睡過 09:00
        ("pre", Duration::from_secs(u64::from(open - s).clamp(1, 600)))
    } else {
        ("open", Duration::from_secs(5))
    }
}

fn num(v: &Value) -> Option<f64> {
    v.as_str()?.split('_').next()?.parse().ok()
}

/// 把 MIS 回應轉成手機的 stocks 資料（`index` 為加權指數，其餘依設定順序）
pub fn parse_mis(v: &Value, session: &str) -> Result<Value, String> {
    if v["rtcode"] != "0000" {
        return Err(format!("rtcode {}", v["rtcode"]));
    }
    let arr = v["msgArray"].as_array().ok_or("缺 msgArray")?;
    let mut index = Value::Null;
    let mut quotes = vec![];
    let mut updated: Option<u64> = None;
    for m in arr {
        let prev = num(&m["y"]);
        let price = num(&m["z"]).or_else(|| num(&m["b"])).or(prev);
        let (Some(price), Some(prev)) = (price, prev) else { continue };
        let change = ((price - prev) * 100.0).round() / 100.0;
        let pct = if prev > 0.0 { ((price - prev) / prev * 10000.0).round() / 100.0 } else { 0.0 };
        if let Some(t) = m["tlong"].as_str().and_then(|s| s.parse().ok()) {
            updated = Some(updated.map_or(t, |u: u64| u.max(t)));
        }
        let code = m["c"].as_str().unwrap_or_default();
        if code == "t00" {
            index = json!({"value": price, "change": change, "changePct": pct});
        } else {
            quotes.push(json!({"code": code, "name": m["n"], "price": price, "change": change, "changePct": pct}));
        }
    }
    Ok(json!({"session": session, "marketOpen": session == "open", "index": index, "quotes": quotes, "updatedAt": updated}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 解析實際回應_成交價空白時用買價() {
        let v: Value = serde_json::from_str(include_str!("../../tests/data/mis.json")).unwrap();
        let d = parse_mis(&v, "closed").unwrap();
        assert_eq!(d["marketOpen"], false);
        assert_eq!(d["index"]["value"], 46368.33);
        assert_eq!(d["index"]["changePct"], -1.42);
        let q = &d["quotes"][0];
        assert_eq!(q["name"], "台積電");
        assert_eq!(q["price"], 2410.0); // z 為 "-"，取最佳買價
        assert_eq!(q["change"], -15.0);
        assert_eq!(d["quotes"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn 交易時段_開盤前不睡過九點() {
        // 台灣時間 = UTC+8；2026-11-03 是星期二
        let at = |h, m| DateTime::parse_from_rfc3339(&format!("2026-11-03T{h:02}:{m:02}:00+08:00")).unwrap().to_utc();
        assert_eq!(session(at(8, 0)), ("pre", Duration::from_secs(600)));
        assert_eq!(session(at(8, 55)), ("pre", Duration::from_secs(300)));
        assert_eq!(session(at(9, 0)).0, "open");
        assert_eq!(session(at(13, 35)).0, "open");
        assert_eq!(session(at(13, 36)).0, "closed");
        let sat = DateTime::parse_from_rfc3339("2026-11-07T08:00:00+08:00").unwrap().to_utc();
        assert_eq!(session(sat).0, "closed");
    }
}
