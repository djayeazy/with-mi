//! 2.4 天氣：中央氣象署開放資料，每 15 分鐘取一次（規格 10–30 分鐘快取）。
//!
//! - F-C0032-001（縣市 36 小時預報）：天氣現象、降雨機率、最低／最高溫
//! - O-A0003-001（局屬氣象站觀測）：同縣市第一個有氣溫的測站當「現在溫度」；取不到就用預報高低溫的平均
//!
//! API key 從設定讀（電腦端設定視窗填）。手機卡片必須註明「資料來源：中央氣象署」，在 app.js。
//! 欄位格式依官方文件撰寫；2026-10-30 尚無 API key，只用自製樣本測過解析（見 m2-report）。

use super::{backoff, http, settings};
use crate::server::AgentState;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

const BASE: &str = "https://opendata.cwa.gov.tw/api/v1/rest/datastore";

pub async fn run(state: Arc<AgentState>) {
    let client = http();
    let mut failures = 0;
    loop {
        let s = settings(&state).await;
        if s.cwa_api_key.trim().is_empty() {
            state.ui.publish("weather", json!({"error": "尚未設定中央氣象署 API key（電腦端設定）"}));
            tokio::time::sleep(Duration::from_secs(30)).await;
            continue;
        }
        let key = s.cwa_api_key.trim();
        let county = s.weather_county.as_str();
        let get = |id: &str, extra: Vec<(&'static str, String)>| {
            let mut q = vec![("Authorization", key.to_string()), ("format", "JSON".to_string())];
            q.extend(extra);
            client.get(format!("{BASE}/{id}")).query(&q).send()
        };
        let r = async {
            let fc: Value = get("F-C0032-001", vec![("locationName", county.to_string())]).await?.error_for_status()?.json().await?;
            // 觀測失敗不影響預報
            let obs: Value = match get("O-A0003-001", vec![]).await {
                Ok(r) => r.json().await.unwrap_or(Value::Null),
                Err(_) => Value::Null,
            };
            Ok::<_, reqwest::Error>((fc, obs))
        }
        .await;
        let wait = match r.map_err(|e| e.to_string()).and_then(|(fc, obs)| parse_cwa(&fc, &obs, county)) {
            Ok(mut d) => {
                failures = 0;
                d["updatedAt"] = json!(chrono::Utc::now().timestamp_millis());
                state.ui.publish("weather", d);
                Duration::from_secs(15 * 60)
            }
            Err(e) => {
                tracing::warn!(%e, "天氣資料取得失敗");
                if state.ui.latest("weather").is_none_or(|v| v.get("error").is_some()) {
                    state.ui.publish("weather", json!({"error": "暫時取不到天氣資料"}));
                }
                failures += 1;
                backoff(failures)
            }
        };
        tokio::time::sleep(wait).await;
    }
}

/// 合併預報與觀測成手機的 weather 資料
pub fn parse_cwa(forecast: &Value, obs: &Value, county: &str) -> Result<Value, String> {
    let locs = forecast["records"]["location"].as_array().ok_or("預報缺 records.location")?;
    let loc = locs.iter().find(|l| l["locationName"] == county).ok_or_else(|| format!("預報沒有「{county}」"))?;
    let first = |name: &str| -> Option<String> {
        loc["weatherElement"].as_array()?.iter().find(|e| e["elementName"] == name)?["time"][0]["parameter"]["parameterName"]
            .as_str()
            .map(String::from)
    };
    let n = |name: &str| first(name).and_then(|s| s.parse::<f64>().ok());
    let (low, high) = (n("MinT"), n("MaxT"));
    let station = obs["records"]["Station"].as_array().and_then(|a| {
        a.iter().find(|s| {
            s["GeoInfo"]["CountyName"] == county
                && s["WeatherElement"]["AirTemperature"].as_f64().is_some_and(|t| t > -50.0)
        })
    });
    let temp = station
        .and_then(|s| s["WeatherElement"]["AirTemperature"].as_f64())
        .or_else(|| Some((low? + high?) / 2.0));
    Ok(json!({
        "location": county,
        "station": station.map(|s| s["StationName"].clone()),
        "temp": temp,
        "desc": first("Wx"),
        "pop": n("PoP"),
        "low": low,
        "high": high,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn forecast() -> Value {
        let el = |name: &str, v: &str| json!({"elementName": name, "time": [{"parameter": {"parameterName": v}}]});
        json!({"success": "true", "records": {"location": [
            {"locationName": "臺北市", "weatherElement": [el("Wx", "晴")]},
            {"locationName": "桃園市", "weatherElement": [el("Wx", "多雲"), el("PoP", "20"), el("MinT", "21"), el("MaxT", "27")]}
        ]}})
    }

    #[test]
    fn 有觀測用測站氣溫_略過缺值測站() {
        let obs = json!({"records": {"Station": [
            {"StationName": "壞站", "GeoInfo": {"CountyName": "桃園市"}, "WeatherElement": {"AirTemperature": -99}},
            {"StationName": "新屋", "GeoInfo": {"CountyName": "桃園市"}, "WeatherElement": {"AirTemperature": 24.3}}
        ]}});
        let d = parse_cwa(&forecast(), &obs, "桃園市").unwrap();
        assert_eq!(d["temp"], 24.3);
        assert_eq!(d["station"], "新屋");
        assert_eq!(d["desc"], "多雲");
        assert_eq!(d["pop"], 20.0);
    }

    #[test]
    fn 沒觀測用高低溫平均_找不到縣市報錯() {
        let d = parse_cwa(&forecast(), &Value::Null, "桃園市").unwrap();
        assert_eq!(d["temp"], 24.0);
        assert!(parse_cwa(&forecast(), &Value::Null, "花蓮縣").is_err());
    }
}
