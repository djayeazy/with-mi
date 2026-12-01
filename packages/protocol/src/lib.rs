//! With Mi 訊息格式（schema 版本 1）
//!
//! 所有訊息都是單一 JSON 物件，以 `type` 欄位區分種類（snake_case）。
//! 手機端（Swift／JS）用 `fixtures/` 底下同一組 JSON 範例做相容性測試，
//! 改動任何欄位都要同步更新 fixtures 與 `PROTOCOL.md`。
//!
//! 版本協商：手機在 `hello` 帶上自己支援的區間 `[min, max]`，
//! Agent 取雙方交集的最大值回在 `hello_ack.protocol`；沒有交集就回 `error`
//! （code = `unsupported_version`）並關閉連線。

use serde::{Deserialize, Serialize};

/// 這一版 Agent 支援的 schema 版本區間。
pub const PROTOCOL_MIN: u32 = 1;
pub const PROTOCOL_MAX: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionRange {
    pub min: u32,
    pub max: u32,
}

impl VersionRange {
    pub const AGENT: VersionRange = VersionRange { min: PROTOCOL_MIN, max: PROTOCOL_MAX };

    /// 雙方都支援的最高版本；沒有交集回 None。
    pub fn negotiate(self, other: VersionRange) -> Option<u32> {
        let lo = self.min.max(other.min);
        let hi = self.max.min(other.max);
        (lo <= hi).then_some(hi)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    Ios,
    Android,
    Macos,
    Windows,
    /// 測試用的模擬客戶端
    Test,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientInfo {
    pub platform: Platform,
    /// App 版本字串，例如 "1.0.0 (42)"
    pub app_version: String,
    /// 手機端第一次啟動時產生的 UUID，配對後用它對應 token
    pub device_id: String,
    pub device_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentInfo {
    /// Agent 第一次啟動時產生的 UUID，寫在配對 QR 裡
    pub agent_id: String,
    pub agent_name: String,
    pub agent_version: String,
}

/// 錯誤碼。手機端依此決定要不要重試（見 `ErrorCode::retryable`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// 第一則訊息不是 hello／pair_request，或訊息無法解析
    BadRequest,
    UnsupportedVersion,
    /// token 錯誤或已撤銷：手機要回到配對畫面，不要重試
    Unauthorized,
    /// 一次性配對密鑰錯誤、已用過或已過期
    PairingRejected,
    Internal,
}

impl ErrorCode {
    pub fn retryable(self) -> bool {
        matches!(self, ErrorCode::Internal)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// 手機 → Agent：已配對裝置的連線開場
    Hello {
        protocol: VersionRange,
        client: ClientInfo,
        token: String,
        /// 手機端能力，例如 "webrtc_h264"、"telemetry"
        #[serde(default)]
        caps: Vec<String>,
    },
    /// Agent → 手機：交握成功
    HelloAck {
        protocol: u32,
        agent: AgentInfo,
        #[serde(default)]
        caps: Vec<String>,
        /// 這次連線的 ID，log 與遙測用
        session_id: String,
        /// 建議心跳間隔
        heartbeat_ms: u64,
    },
    /// 手機 → Agent：用 QR 裡的一次性密鑰換長效 token
    PairRequest {
        protocol: VersionRange,
        client: ClientInfo,
        secret: String,
    },
    /// Agent → 手機：配對成功。token 只出現這一次，手機要存進 Keychain／Keystore
    PairOk {
        protocol: u32,
        agent: AgentInfo,
        token: String,
    },
    Ping {
        /// 送出端的 epoch ms
        t: u64,
    },
    Pong {
        /// 原樣帶回 ping 的 t
        t: u64,
        /// 回覆端的 epoch ms（時鐘校正用）
        peer_t: u64,
    },
    /// 手機 → Agent：遙測（內容由 debug 面板解讀，Agent 不驗證欄位）
    Telemetry {
        data: serde_json::Value,
    },
    /// Agent → 手機：畫面資料（M2）。只送給 hello caps 含 `ui` 的手機；
    /// 原生層不解讀 `data`，原樣交給網頁的 `WithMi.onMessage`。
    /// `data.type` 為 `layout`、`scene`、`widget_data`，欄位見 PROTOCOL.md。
    Ui {
        data: serde_json::Value,
    },
    /// 雙向：視窗投射的 WebRTC 信令（M3）。手機 hello caps 帶 `cast` 才會收到；
    /// 原生層不解讀 `data`，兩個方向都原樣轉送。`data.type` 見 PROTOCOL.md「視窗投射」。
    Cast {
        data: serde_json::Value,
    },
    /// 手機 → Agent：使用者在 Widget 上的操作（例如媒體的 toggle／prev／next）
    WidgetAction {
        widget: String,
        action: String,
        #[serde(default, skip_serializing_if = "serde_json::Value::is_null")]
        args: serde_json::Value,
    },
    Error {
        code: ErrorCode,
        message: String,
        /// unsupported_version 時附上 Agent 的支援區間
        #[serde(default, skip_serializing_if = "Option::is_none")]
        supported: Option<VersionRange>,
    },
}

impl Message {
    pub fn error(code: ErrorCode, message: impl Into<String>) -> Self {
        Message::Error { code, message: message.into(), supported: None }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).expect("Message 一定可以序列化")
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 版本協商取交集最大值() {
        let a = VersionRange { min: 1, max: 3 };
        assert_eq!(a.negotiate(VersionRange { min: 2, max: 5 }), Some(3));
        assert_eq!(a.negotiate(VersionRange { min: 1, max: 1 }), Some(1));
        assert_eq!(a.negotiate(VersionRange { min: 4, max: 5 }), None);
    }

    /// fixtures/ 是跨語言的相容性基準：每個檔案都要能解析，再序列化後語意不變。
    #[test]
    fn fixtures_來回轉換不變() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures");
        let mut n = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let msg = Message::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let original: serde_json::Value = serde_json::from_str(&text).unwrap();
            let roundtrip: serde_json::Value = serde_json::from_str(&msg.to_json()).unwrap();
            assert_eq!(original, roundtrip, "{}", path.display());
            n += 1;
        }
        assert!(n >= 12, "fixtures 太少：{n}");
    }

    #[test]
    fn 未知_type_解析失敗() {
        assert!(Message::from_json(r#"{"type":"nope"}"#).is_err());
    }
}
