//! 用模擬客戶端跑交握與配對（M1 驗收「安全」：錯誤 token、過期密鑰都被拒）。

use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use withmi_agent_core::pairing::{Pairing, SECRET_TTL};
use withmi_agent_core::store::Store;
use withmi_agent_core::{router, AgentState};
use withmi_protocol::{ClientInfo, ErrorCode, Message, Platform, VersionRange};

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Agent {
    url: String,
    state: Arc<AgentState>,
    _dir: tempfile::TempDir,
}

async fn start(ttl: Duration) -> Agent {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path(), "測試 Mac").unwrap();
    let state = AgentState::new(store, Pairing::new(ttl), "0.1.0-test");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let app = router(state.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Agent { url, state, _dir: dir }
}

fn client(device_id: &str) -> ClientInfo {
    ClientInfo {
        platform: Platform::Test,
        app_version: "test".into(),
        device_id: device_id.into(),
        device_name: "模擬手機".into(),
    }
}

const V1: VersionRange = VersionRange { min: 1, max: 1 };

async fn connect(url: &str) -> Ws {
    tokio_tungstenite::connect_async(url).await.unwrap().0
}

async fn send(ws: &mut Ws, m: &Message) {
    ws.send(WsMessage::Text(m.to_json().into())).await.unwrap();
}

async fn next(ws: &mut Ws) -> Message {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("等回覆逾時");
        match m.expect("連線提早關閉").unwrap() {
            WsMessage::Text(t) => return Message::from_json(&t).unwrap(),
            WsMessage::Close(_) => panic!("收到 Close，沒有回覆"),
            _ => continue,
        }
    }
}

/// 回覆之後伺服器應該主動關閉
async fn expect_closed(ws: &mut Ws) {
    loop {
        match tokio::time::timeout(Duration::from_secs(5), ws.next()).await.expect("伺服器沒有關閉連線") {
            None | Some(Err(_)) | Some(Ok(WsMessage::Close(_))) => return,
            Some(Ok(_)) => continue,
        }
    }
}

fn error_code(m: &Message) -> ErrorCode {
    match m {
        Message::Error { code, .. } => *code,
        other => panic!("預期 error，收到 {other:?}"),
    }
}

/// 配對並回傳 token
async fn pair(agent: &Agent, device_id: &str) -> String {
    let secret = agent.state.pairing.lock().await.issue_secret();
    let mut ws = connect(&agent.url).await;
    send(&mut ws, &Message::PairRequest { protocol: V1, client: client(device_id), secret }).await;
    let token = match next(&mut ws).await {
        Message::PairOk { token, protocol, .. } => {
            assert_eq!(protocol, 1);
            token
        }
        other => panic!("預期 pair_ok，收到 {other:?}"),
    };
    expect_closed(&mut ws).await;
    token
}

async fn hello(agent: &Agent, device_id: &str, token: &str, protocol: VersionRange) -> (Ws, Message) {
    let mut ws = connect(&agent.url).await;
    let m = Message::Hello { protocol, client: client(device_id), token: token.into(), caps: vec![] };
    send(&mut ws, &m).await;
    let reply = next(&mut ws).await;
    (ws, reply)
}

#[tokio::test]
async fn 配對後用_token_交握成功() {
    let agent = start(SECRET_TTL).await;
    let token = pair(&agent, "D1").await;
    let (mut ws, reply) = hello(&agent, "D1", &token, V1).await;
    match reply {
        Message::HelloAck { protocol, heartbeat_ms, agent: info, caps, .. } => {
            assert_eq!(protocol, 1);
            assert_eq!(heartbeat_ms, 5000);
            assert_eq!(info.agent_name, "測試 Mac");
            assert!(caps.contains(&"pairing".to_string()));
        }
        other => panic!("預期 hello_ack，收到 {other:?}"),
    }
    send(&mut ws, &Message::Ping { t: 42 }).await;
    match next(&mut ws).await {
        Message::Pong { t, peer_t } => {
            assert_eq!(t, 42);
            assert!(peer_t > 0);
        }
        other => panic!("預期 pong，收到 {other:?}"),
    }
}

#[tokio::test]
async fn 錯誤_token_被拒() {
    let agent = start(SECRET_TTL).await;
    let _ = pair(&agent, "D1").await;
    let (mut ws, reply) = hello(&agent, "D1", "不是這個", V1).await;
    assert_eq!(error_code(&reply), ErrorCode::Unauthorized);
    expect_closed(&mut ws).await;
}

#[tokio::test]
async fn 未配對裝置被拒() {
    let agent = start(SECRET_TTL).await;
    let token = pair(&agent, "D1").await;
    // 拿別支手機的 token 也不行
    let (_, reply) = hello(&agent, "D2", &token, V1).await;
    assert_eq!(error_code(&reply), ErrorCode::Unauthorized);
}

#[tokio::test]
async fn 重新配對後舊_token_失效() {
    let agent = start(SECRET_TTL).await;
    let old = pair(&agent, "D1").await;
    let new = pair(&agent, "D1").await;
    let (_, reply) = hello(&agent, "D1", &old, V1).await;
    assert_eq!(error_code(&reply), ErrorCode::Unauthorized);
    let (_, reply) = hello(&agent, "D1", &new, V1).await;
    assert!(matches!(reply, Message::HelloAck { .. }));
}

#[tokio::test]
async fn 過期密鑰被拒() {
    let agent = start(Duration::from_millis(50)).await;
    let secret = agent.state.pairing.lock().await.issue_secret();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut ws = connect(&agent.url).await;
    send(&mut ws, &Message::PairRequest { protocol: V1, client: client("D1"), secret }).await;
    assert_eq!(error_code(&next(&mut ws).await), ErrorCode::PairingRejected);
    expect_closed(&mut ws).await;
}

#[tokio::test]
async fn 密鑰不能重複使用() {
    let agent = start(SECRET_TTL).await;
    let secret = agent.state.pairing.lock().await.issue_secret();
    for (i, expect_ok) in [(0, true), (1, false)] {
        let mut ws = connect(&agent.url).await;
        let m = Message::PairRequest { protocol: V1, client: client(&format!("D{i}")), secret: secret.clone() };
        send(&mut ws, &m).await;
        let reply = next(&mut ws).await;
        if expect_ok {
            assert!(matches!(reply, Message::PairOk { .. }));
        } else {
            assert_eq!(error_code(&reply), ErrorCode::PairingRejected);
        }
    }
}

#[tokio::test]
async fn 沒有共同版本回報支援區間() {
    let agent = start(SECRET_TTL).await;
    let token = pair(&agent, "D1").await;
    let (mut ws, reply) = hello(&agent, "D1", &token, VersionRange { min: 2, max: 3 }).await;
    match reply {
        Message::Error { code, supported, .. } => {
            assert_eq!(code, ErrorCode::UnsupportedVersion);
            assert_eq!(supported, Some(VersionRange::AGENT));
        }
        other => panic!("預期 error，收到 {other:?}"),
    }
    expect_closed(&mut ws).await;
}

#[tokio::test]
async fn 第一則不是交握訊息被拒() {
    let agent = start(SECRET_TTL).await;
    let mut ws = connect(&agent.url).await;
    send(&mut ws, &Message::Ping { t: 1 }).await;
    assert_eq!(error_code(&next(&mut ws).await), ErrorCode::BadRequest);
    expect_closed(&mut ws).await;

    let mut ws = connect(&agent.url).await;
    ws.send(WsMessage::Text("不是 JSON".into())).await.unwrap();
    assert_eq!(error_code(&next(&mut ws).await), ErrorCode::BadRequest);
}

#[tokio::test]
async fn 配對資料重啟後仍有效() {
    let dir = tempfile::tempdir().unwrap();
    let token = {
        let store = Store::open(dir.path(), "Mac").unwrap();
        let state = AgentState::new(store, Pairing::new(SECRET_TTL), "t");
        let secret = state.pairing.lock().await.issue_secret();
        state.pairing.lock().await.redeem(&secret).unwrap();
        let token = withmi_agent_core::pairing::new_token();
        state
            .store
            .lock()
            .await
            .upsert_device(withmi_agent_core::store::PairedDevice {
                device_id: "D1".into(),
                device_name: "x".into(),
                platform: Platform::Test,
                token_sha256: withmi_agent_core::pairing::token_sha256(&token),
                paired_at_ms: 0,
            })
            .unwrap();
        token
    };
    let store = Store::open(dir.path(), "Mac").unwrap();
    assert!(withmi_agent_core::pairing::token_matches(&token, &store.device("D1").unwrap().token_sha256));
}

#[tokio::test]
async fn 電腦端移除裝置後連線立即中斷() {
    let agent = start(SECRET_TTL).await;
    let token = pair(&agent, "D1").await;
    let (mut ws, reply) = hello(&agent, "D1", &token, V1).await;
    assert!(matches!(reply, Message::HelloAck { .. }));
    // 另一支手機不受影響
    let token2 = pair(&agent, "D2").await;
    let (mut ws2, _) = hello(&agent, "D2", &token2, V1).await;

    assert!(agent.state.remove_device("D1").await.unwrap());
    assert_eq!(error_code(&next(&mut ws).await), ErrorCode::Unauthorized);
    expect_closed(&mut ws).await;
    let (_, reply) = hello(&agent, "D1", &token, V1).await;
    assert_eq!(error_code(&reply), ErrorCode::Unauthorized);

    send(&mut ws2, &Message::Ping { t: 1 }).await;
    assert!(matches!(next(&mut ws2).await, Message::Pong { t: 1, .. }));
}

#[tokio::test]
async fn 交握前的超大訊息被拒() {
    let agent = start(SECRET_TTL).await;
    let mut ws = connect(&agent.url).await;
    let big = "x".repeat(withmi_agent_core::server::MAX_MESSAGE_BYTES + 1);
    let _ = ws.send(WsMessage::Text(big.into())).await;
    expect_closed(&mut ws).await;
}

fn ui_of(m: Message) -> serde_json::Value {
    match m {
        Message::Ui { data } => data,
        other => panic!("預期 ui，收到 {other:?}"),
    }
}

#[tokio::test]
async fn 帶_ui_cap_先收快照再收更新_不帶就不送() {
    let agent = start(SECRET_TTL).await;
    agent.state.ui.set_layout(serde_json::json!({"scenes": []}));
    agent.state.ui.publish("sysmon", serde_json::json!({"cpu": 10}));
    let token = pair(&agent, "D1").await;

    let mut ws = connect(&agent.url).await;
    let m = Message::Hello { protocol: V1, client: client("D1"), token: token.clone(), caps: vec!["ui".into()] };
    send(&mut ws, &m).await;
    assert!(matches!(next(&mut ws).await, Message::HelloAck { .. }));
    assert_eq!(ui_of(next(&mut ws).await)["type"], "layout");
    assert_eq!(ui_of(next(&mut ws).await)["data"]["cpu"], 10);
    agent.state.ui.publish("sysmon", serde_json::json!({"cpu": 11}));
    assert_eq!(ui_of(next(&mut ws).await)["data"]["cpu"], 11);

    // 舊版 App（caps 不含 ui）只會收到 pong
    let (mut old, _) = hello(&agent, "D1", &token, V1).await;
    agent.state.ui.publish("sysmon", serde_json::json!({"cpu": 12}));
    send(&mut old, &Message::Ping { t: 1 }).await;
    assert!(matches!(next(&mut old).await, Message::Pong { .. }));

    // 手機的 Widget 操作變成事件
    let mut events = agent.state.events.subscribe();
    send(&mut ws, &Message::WidgetAction { widget: "media".into(), action: "toggle".into(), args: serde_json::Value::Null }).await;
    loop {
        if let withmi_agent_core::Event::WidgetAction { widget, action, .. } = events.recv().await.unwrap() {
            assert_eq!((widget.as_str(), action.as_str()), ("media", "toggle"));
            break;
        }
    }
}

#[tokio::test]
async fn 手機長按換_widget_存檔並推給其他手機() {
    let agent = start(SECRET_TTL).await;
    tokio::spawn(withmi_agent_core::widgets::layout_edits(agent.state.clone()));
    let token = pair(&agent, "D1").await;
    let mut ws = connect(&agent.url).await;
    let m = Message::Hello { protocol: V1, client: client("D1"), token, caps: vec!["ui".into()] };
    send(&mut ws, &m).await;
    assert!(matches!(next(&mut ws).await, Message::HelloAck { .. }));
    let args = serde_json::json!({"scene": "work", "slot": 2, "widget": "stocks"});
    send(&mut ws, &Message::WidgetAction { widget: "layout".into(), action: "set_slot".into(), args }).await;
    let v = ui_of(next(&mut ws).await);
    assert_eq!(v["type"], "layout");
    assert_eq!(v["layout"]["scenes"][0]["slots"][2], "stocks");
    assert_eq!(agent.state.store.lock().await.settings.widgets.scenes[0].slots[2], "stocks");
}
