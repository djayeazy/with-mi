//! Agent 啟動流程：讀設定、載入憑證、綁埠、TLS 服務、mDNS、事件紀錄。
//! 無頭版（withmi-agentd）與 Tauri App 共用。

use crate::discovery::{lan_addresses, Advertiser, PairingQr};
use crate::pairing::{Pairing, SECRET_TTL};
use crate::server::{serve_tls, AgentState, Event};
use crate::store::Store;
use crate::tls::Identity;
use std::collections::BTreeMap;
use std::io::Write;
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use withmi_protocol::ClientInfo;

pub const DEFAULT_PORT: u16 = 47800;

pub struct AgentConfig {
    pub data_dir: PathBuf,
    pub port: u16,
    pub default_name: String,
    /// QR 裡放的 IP；None 時自動列出區網 IP
    pub hosts_override: Option<Vec<IpAddr>>,
    /// 事件逐行寫成 JSONL（驗收腳本分析用）
    pub event_log: Option<PathBuf>,
    pub version: String,
}

pub struct Agent {
    pub state: Arc<AgentState>,
    pub agent_id: String,
    pub agent_name: String,
    pub port: u16,
    pub fingerprint: String,
    /// 目前連線中的手機（session_id → 裝置），給 UI 顯示
    pub sessions: Arc<Mutex<BTreeMap<String, ClientInfo>>>,
    hosts_override: Option<Vec<IpAddr>>,
    advertiser: Option<Advertiser>,
    server: tokio::task::JoinHandle<()>,
}

#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Store(#[from] crate::store::StoreError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("mDNS 啟動失敗：{0}")]
    Mdns(#[from] mdns_sd::Error),
}

impl Agent {
    pub async fn start(cfg: AgentConfig) -> Result<Agent, StartError> {
        let store = Store::open(&cfg.data_dir, &cfg.default_name)?;
        let agent_id = store.settings.agent_id.clone();
        let agent_name = store.settings.agent_name.clone();
        let identity = Identity::load_or_create(&cfg.data_dir, &agent_id)?;
        let fingerprint = identity.fingerprint();
        let state = AgentState::new(store, Pairing::new(SECRET_TTL), &cfg.version);

        let listener = std::net::TcpListener::bind(("0.0.0.0", cfg.port))?;
        let port = listener.local_addr()?.port();
        let s = state.clone();
        let server = tokio::spawn(async move {
            if let Err(e) = serve_tls(listener, &identity, s).await {
                tracing::error!(%e, "TLS 服務結束");
            }
        });
        let advertiser = Some(Advertiser::start(&agent_id, &agent_name, port, &fingerprint)?);

        crate::widgets::spawn(state.clone());
        *state.cast.hosts_override.lock().unwrap() = cfg.hosts_override.clone();
        crate::cast::spawn(state.clone());

        let sessions = Arc::new(Mutex::new(BTreeMap::new()));
        spawn_event_task(&state, sessions.clone(), cfg.event_log)?;
        tracing::info!(%agent_id, port, %fingerprint, "Agent 啟動");

        Ok(Agent { state, agent_id, agent_name, port, fingerprint, sessions, hosts_override: cfg.hosts_override, advertiser, server })
    }

    /// 產生新的一次性密鑰並回傳配對 QR 內容（舊密鑰作廢）
    pub async fn new_pairing_uri(&self) -> String {
        let secret = self.state.pairing.lock().await.issue_secret();
        let hosts = self.hosts_override.clone().unwrap_or_else(lan_addresses);
        PairingQr {
            agent_id: &self.agent_id,
            agent_name: &self.agent_name,
            hosts: &hosts,
            port: self.port,
            fingerprint: &self.fingerprint,
            secret: &secret,
        }
        .uri()
    }

    pub fn stop(mut self) {
        self.server.abort();
        if let Some(a) = self.advertiser.take() {
            a.stop();
        }
    }
}

fn spawn_event_task(
    state: &AgentState,
    sessions: Arc<Mutex<BTreeMap<String, ClientInfo>>>,
    log_path: Option<PathBuf>,
) -> std::io::Result<()> {
    let mut log = match log_path {
        Some(p) => Some(std::fs::OpenOptions::new().create(true).append(true).open(p)?),
        None => None,
    };
    let mut rx = state.events.subscribe();
    tokio::spawn(async move {
        loop {
            let e = match rx.recv().await {
                Ok(e) => e,
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    tracing::warn!(n, "事件紀錄落後，略過 {n} 筆");
                    continue;
                }
                Err(_) => return,
            };
            match &e {
                Event::Connected { session_id, client, .. } => {
                    sessions.lock().unwrap().insert(session_id.clone(), client.clone());
                }
                Event::Disconnected { session_id, .. } => {
                    sessions.lock().unwrap().remove(session_id);
                }
                _ => {}
            }
            if let Some(f) = log.as_mut() {
                let _ = writeln!(f, "{}", event_json(&e));
            }
        }
    });
    Ok(())
}

pub fn event_json(e: &Event) -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    let mut v = match e {
        Event::Paired { device_id, device_name } => {
            serde_json::json!({"event":"paired","device_id":device_id,"device_name":device_name})
        }
        Event::Connected { session_id, client, protocol } => serde_json::json!({
            "event":"connected","session_id":session_id,"device_id":client.device_id,
            "platform":client.platform,"protocol":protocol
        }),
        Event::Disconnected { session_id, reason } => {
            serde_json::json!({"event":"disconnected","session_id":session_id,"reason":reason})
        }
        Event::Rejected { reason, detail } => serde_json::json!({"event":"rejected","code":reason,"detail":detail}),
        Event::Telemetry { session_id, data } => {
            serde_json::json!({"event":"telemetry","session_id":session_id,"data":data})
        }
        Event::WidgetAction { session_id, widget, action, args } => serde_json::json!({
            "event":"widget_action","session_id":session_id,"widget":widget,"action":action,"args":args
        }),
    };
    v["t"] = t.into();
    v.to_string()
}
