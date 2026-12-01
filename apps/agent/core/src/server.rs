//! WebSocket 伺服器（axum）：交握、配對、心跳。
//!
//! 連線流程：
//!   1. 手機在 `HANDSHAKE_TIMEOUT` 內送第一則訊息，只能是 `hello` 或 `pair_request`，否則回 `bad_request` 並關閉。
//!   2. 版本協商：沒有共同版本 → `unsupported_version`（附 Agent 支援區間）並關閉。
//!   3. `pair_request`：兌換一次性密鑰，成功回 `pair_ok`（含 token）後關閉，手機改用 `hello` 重連。
//!      `hello`：token 驗證，成功回 `hello_ack` 進入連線狀態。
//!   4. 連線狀態：回應 `ping`；收 `telemetry` 轉成事件；超過 3 個心跳間隔沒收到任何訊息就斷線。
//!      裝置在電腦端被移除時，立即回 `unauthorized` 並斷線（不等手機自己斷）。

use crate::pairing::{self, Pairing, RedeemError};
use crate::store::{PairedDevice, Store};
use axum::extract::ws::{Message as WsMessage, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{broadcast, Mutex};
use withmi_protocol::{AgentInfo, ClientInfo, ErrorCode, Message, VersionRange};

pub const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
pub const HEARTBEAT: Duration = Duration::from_secs(5);
/// 幾個心跳間隔沒收到訊息就視為斷線
const MISSED_HEARTBEATS: u32 = 3;

pub const AGENT_CAPS: &[&str] = &["pairing", "telemetry", "ui", "cast"];
/// 單則 WebSocket 訊息上限。交握前也適用，避免未驗證的連線送超大訊息吃記憶體（axum 預設 64 MiB）
pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;

/// 給 UI／log 用的事件
#[derive(Debug, Clone)]
pub enum Event {
    Paired { device_id: String, device_name: String },
    Connected { session_id: String, client: ClientInfo, protocol: u32 },
    Disconnected { session_id: String, reason: String },
    Rejected { reason: ErrorCode, detail: String },
    Telemetry { session_id: String, data: serde_json::Value },
    /// 手機上的 Widget 操作（媒體控制等），由對應的資料來源處理
    WidgetAction { session_id: String, widget: String, action: String, args: serde_json::Value },
}

pub struct AgentState {
    pub store: Mutex<Store>,
    pub pairing: Mutex<Pairing>,
    pub events: broadcast::Sender<Event>,
    /// 被移除的 device_id，連線中的 session 收到後斷線
    revoked: broadcast::Sender<String>,
    pub agent_version: String,
    pub heartbeat: Duration,
    /// 畫面資料（M2）：Widget 資料來源寫入，送給 caps 含 `ui` 的手機
    pub ui: crate::ui::UiHub,
    /// 視窗投射（M3）
    pub cast: crate::cast::CastHub,
}

impl AgentState {
    pub fn new(store: Store, pairing: Pairing, agent_version: &str) -> Arc<Self> {
        let (events, _) = broadcast::channel(256);
        let (revoked, _) = broadcast::channel(16);
        Arc::new(AgentState {
            store: Mutex::new(store),
            pairing: Mutex::new(pairing),
            events,
            revoked,
            agent_version: agent_version.to_string(),
            heartbeat: HEARTBEAT,
            ui: crate::ui::UiHub::default(),
            cast: crate::cast::CastHub::default(),
        })
    }

    async fn agent_info(&self) -> AgentInfo {
        let s = self.store.lock().await;
        AgentInfo {
            agent_id: s.settings.agent_id.clone(),
            agent_name: s.settings.agent_name.clone(),
            agent_version: self.agent_version.clone(),
        }
    }

    /// 移除已配對裝置；它若正連線中會立即被斷線。UI 一律走這裡，不要直接改 store。
    pub async fn remove_device(&self, device_id: &str) -> Result<bool, crate::store::StoreError> {
        let removed = self.store.lock().await.remove_device(device_id)?;
        if removed {
            let _ = self.revoked.send(device_id.to_string());
        }
        Ok(removed)
    }

    /// 電腦端設定視窗改版面／Widget 設定：檢查、存檔，版面立刻推給手機（資料來源下一輪就會讀到新設定）
    pub async fn set_widgets(&self, w: crate::widgets::WidgetSettings) -> Result<(), String> {
        w.validate()?;
        let layout = w.layout_json();
        {
            let mut store = self.store.lock().await;
            store.settings.widgets = w;
            store.save().map_err(|e| e.to_string())?;
        }
        self.ui.set_layout(layout);
        Ok(())
    }

    fn emit(&self, e: Event) {
        // 沒人訂閱時 send 會失敗，這是正常情況
        let _ = self.events.send(e);
    }
}

pub fn router(state: Arc<AgentState>) -> Router {
    Router::new().route("/ws", get(ws_upgrade)).with_state(state)
}

async fn ws_upgrade(ws: WebSocketUpgrade, State(state): State<Arc<AgentState>>) -> impl IntoResponse {
    ws.max_message_size(MAX_MESSAGE_BYTES).on_upgrade(move |socket| handle(socket, state))
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

async fn send(socket: &mut WebSocket, msg: &Message) -> bool {
    socket.send(WsMessage::Text(msg.to_json().into())).await.is_ok()
}

/// 回錯誤並關閉。
async fn reject(socket: &mut WebSocket, state: &AgentState, msg: Message) {
    if let Message::Error { code, message, .. } = &msg {
        tracing::warn!(?code, %message, "拒絕連線");
        state.emit(Event::Rejected { reason: *code, detail: message.clone() });
    }
    send(socket, &msg).await;
    let _ = socket.send(WsMessage::Close(None)).await;
}

/// 讀下一則文字訊息；連線關閉回 None，非 JSON／未知 type 回 Some(Err)。
async fn recv(socket: &mut WebSocket) -> Option<Result<Message, String>> {
    loop {
        match socket.recv().await? {
            Ok(WsMessage::Text(t)) => return Some(Message::from_json(&t).map_err(|e| e.to_string())),
            Ok(WsMessage::Binary(_)) => return Some(Err("不接受二進位訊息".into())),
            Ok(WsMessage::Close(_)) | Err(_) => return None,
            Ok(_) => continue, // WebSocket 層的 ping/pong 由 axum 處理
        }
    }
}

async fn handle(mut socket: WebSocket, state: Arc<AgentState>) {
    let first = match tokio::time::timeout(HANDSHAKE_TIMEOUT, recv(&mut socket)).await {
        Ok(Some(Ok(m))) => m,
        Ok(Some(Err(e))) => {
            return reject(&mut socket, &state, Message::error(ErrorCode::BadRequest, e)).await;
        }
        Ok(None) => return,
        Err(_) => {
            return reject(&mut socket, &state, Message::error(ErrorCode::BadRequest, "交握逾時")).await;
        }
    };

    let (range, client) = match &first {
        Message::Hello { protocol, client, .. } | Message::PairRequest { protocol, client, .. } => {
            (*protocol, client.clone())
        }
        _ => {
            let m = Message::error(ErrorCode::BadRequest, "第一則訊息必須是 hello 或 pair_request");
            return reject(&mut socket, &state, m).await;
        }
    };
    let Some(protocol) = VersionRange::AGENT.negotiate(range) else {
        let m = Message::Error {
            code: ErrorCode::UnsupportedVersion,
            message: format!("沒有共同的協定版本（手機 {}–{}）", range.min, range.max),
            supported: Some(VersionRange::AGENT),
        };
        return reject(&mut socket, &state, m).await;
    };

    match first {
        Message::PairRequest { secret, .. } => pair(socket, &state, protocol, client, &secret).await,
        Message::Hello { token, caps, .. } => {
            let ok = {
                let store = state.store.lock().await;
                store.device(&client.device_id).is_some_and(|d| pairing::token_matches(&token, &d.token_sha256))
            };
            if !ok {
                let m = Message::error(ErrorCode::Unauthorized, "token 無效或裝置未配對");
                return reject(&mut socket, &state, m).await;
            }
            session(socket, &state, protocol, client, caps.iter().any(|c| c == "ui")).await;
        }
        _ => unreachable!(),
    }
}

async fn pair(mut socket: WebSocket, state: &AgentState, protocol: u32, client: ClientInfo, secret: &str) {
    let redeemed = state.pairing.lock().await.redeem(secret);
    if let Err(e) = redeemed {
        let detail = match e {
            RedeemError::Expired => "配對碼已過期，請在電腦上重新產生 QR",
            RedeemError::Invalid => "配對碼無效或已使用",
        };
        return reject(&mut socket, state, Message::error(ErrorCode::PairingRejected, detail)).await;
    }
    let token = pairing::new_token();
    let saved = state.store.lock().await.upsert_device(PairedDevice {
        device_id: client.device_id.clone(),
        device_name: client.device_name.clone(),
        platform: client.platform,
        token_sha256: pairing::token_sha256(&token),
        paired_at_ms: now_ms(),
    });
    if let Err(e) = saved {
        tracing::error!(%e, "配對資料寫入失敗");
        return reject(&mut socket, state, Message::error(ErrorCode::Internal, "配對資料寫入失敗")).await;
    }
    tracing::info!(device_id = %client.device_id, device_name = %client.device_name, "配對成功");
    state.emit(Event::Paired { device_id: client.device_id, device_name: client.device_name });
    let agent = state.agent_info().await;
    send(&mut socket, &Message::PairOk { protocol, agent, token }).await;
    let _ = socket.send(WsMessage::Close(None)).await;
}

async fn session(mut socket: WebSocket, state: &AgentState, protocol: u32, client: ClientInfo, wants_ui: bool) {
    let session_id = uuid::Uuid::new_v4().to_string();
    let ack = Message::HelloAck {
        protocol,
        agent: state.agent_info().await,
        caps: AGENT_CAPS.iter().map(|s| s.to_string()).collect(),
        session_id: session_id.clone(),
        heartbeat_ms: state.heartbeat.as_millis() as u64,
    };
    if !send(&mut socket, &ack).await {
        return;
    }
    tracing::info!(%session_id, device_id = %client.device_id, protocol, "連線建立");
    let device_id = client.device_id.clone();
    // 先訂閱再宣告連線，避免中間被移除卻收不到
    let mut revoked = state.revoked.subscribe();
    // 畫面資料：先訂閱再送快照，中間的更新不會漏（頂多重複一筆）
    let mut ui = state.ui.subscribe();
    if wants_ui {
        for v in state.ui.snapshot() {
            if !send(&mut socket, &Message::Ui { data: v }).await {
                return;
            }
        }
    }
    state.emit(Event::Connected { session_id: session_id.clone(), client, protocol });
    // 投射信令：peer 回給這支手機的訊息
    let (cast_tx, mut cast_rx) = tokio::sync::mpsc::channel(32);

    let idle_limit = state.heartbeat * MISSED_HEARTBEATS;
    let reason = loop {
        let next = tokio::select! {
            r = tokio::time::timeout(idle_limit, recv(&mut socket)) => r,
            id = revoked.recv() => {
                let hit = match id {
                    Ok(id) => id == device_id,
                    // 落後時直接查 store 確認自己還在不在
                    Err(broadcast::error::RecvError::Lagged(_)) => state.store.lock().await.device(&device_id).is_none(),
                    Err(broadcast::error::RecvError::Closed) => false,
                };
                if hit {
                    reject(&mut socket, state, Message::error(ErrorCode::Unauthorized, "裝置已在電腦端移除")).await;
                    break "裝置已移除".to_string();
                }
                continue;
            }
            Some(data) = cast_rx.recv() => {
                if !send(&mut socket, &Message::Cast { data }).await {
                    break "送出失敗".to_string();
                }
                continue;
            }
            v = ui.recv(), if wants_ui => {
                let batch = match v {
                    Ok(v) => vec![v],
                    // 落後就整份重送
                    Err(broadcast::error::RecvError::Lagged(_)) => state.ui.snapshot(),
                    Err(broadcast::error::RecvError::Closed) => continue,
                };
                for data in batch {
                    if !send(&mut socket, &Message::Ui { data }).await {
                        break;
                    }
                }
                continue;
            }
        };
        let msg = match next {
            Err(_) => break format!("{} ms 沒收到訊息", idle_limit.as_millis()),
            Ok(None) => break "手機關閉連線".to_string(),
            Ok(Some(Err(e))) => {
                tracing::warn!(%session_id, %e, "忽略無法解析的訊息");
                continue;
            }
            Ok(Some(Ok(m))) => m,
        };
        match msg {
            Message::Ping { t } => {
                if !send(&mut socket, &Message::Pong { t, peer_t: now_ms() }).await {
                    break "送出失敗".to_string();
                }
            }
            Message::Pong { .. } => {}
            Message::Telemetry { data } => state.emit(Event::Telemetry { session_id: session_id.clone(), data }),
            Message::Cast { data } => state.cast.handle(&session_id, data, &cast_tx),
            Message::WidgetAction { widget, action, args } => {
                state.emit(Event::WidgetAction { session_id: session_id.clone(), widget, action, args })
            }
            other => tracing::warn!(%session_id, ?other, "連線狀態下不處理這種訊息"),
        }
    };
    state.cast.end(&session_id);
    tracing::info!(%session_id, %reason, "連線結束");
    state.emit(Event::Disconnected { session_id, reason });
}

/// 以 TLS 提供服務（正式路徑）。listener 由呼叫端綁好，方便測試用隨機埠。
pub async fn serve_tls(
    listener: std::net::TcpListener,
    identity: &crate::tls::Identity,
    state: Arc<AgentState>,
) -> std::io::Result<()> {
    listener.set_nonblocking(true)?;
    let config = axum_server::tls_rustls::RustlsConfig::from_config(Arc::new(identity.server_config()));
    axum_server::from_tcp_rustls(listener, config)?.serve(router(state).into_make_service()).await
}
