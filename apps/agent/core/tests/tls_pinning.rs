//! TLS 指紋 pinning（M1 驗收「安全」：指紋不符被拒）。
//!
//! 這裡的 `PinnedVerifier` 就是手機端要做的事的 Rust 版：
//! 不看 CA，只比對伺服器憑證的 SHA-256 是否等於 QR 裡的 `fp`。iOS 版在 apps/ios 有對應實作與測試。

use futures_util::{SinkExt, StreamExt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::Connector;
use withmi_agent_core::pairing::{Pairing, SECRET_TTL};
use withmi_agent_core::store::Store;
use withmi_agent_core::tls::{fingerprint, Identity};
use withmi_agent_core::AgentState;
use withmi_protocol::{ClientInfo, Message, Platform, VersionRange};

#[derive(Debug)]
struct PinnedVerifier {
    expected: String,
    provider: Arc<rustls::crypto::CryptoProvider>,
}

impl ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if fingerprint(end_entity) == self.expected {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General("憑證指紋不符".into()))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

fn pinned_connector(expected: &str) -> Connector {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(PinnedVerifier { expected: expected.into(), provider }))
        .with_no_client_auth();
    Connector::Rustls(Arc::new(cfg))
}

async fn start() -> (String, String, Arc<AgentState>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path(), "Mac").unwrap();
    let id = Identity::load_or_create(dir.path(), &store.settings.agent_id).unwrap();
    let fp = id.fingerprint();
    let state = AgentState::new(store, Pairing::new(SECRET_TTL), "t");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("wss://{}/ws", listener.local_addr().unwrap());
    let s = state.clone();
    tokio::spawn(async move { withmi_agent_core::server::serve_tls(listener, &id, s).await.unwrap() });
    tokio::time::sleep(Duration::from_millis(50)).await;
    (url, fp, state, dir)
}

#[tokio::test]
async fn 指紋相符可配對() {
    let (url, fp, state, _dir) = start().await;
    let secret = state.pairing.lock().await.issue_secret();
    let (mut ws, _) = tokio_tungstenite::connect_async_tls_with_config(&url, None, false, Some(pinned_connector(&fp)))
        .await
        .expect("指紋相符應該連得上");
    let client = ClientInfo {
        platform: Platform::Test,
        app_version: "t".into(),
        device_id: "D1".into(),
        device_name: "x".into(),
    };
    let m = Message::PairRequest { protocol: VersionRange { min: 1, max: 1 }, client, secret };
    ws.send(WsMessage::Text(m.to_json().into())).await.unwrap();
    let reply = tokio::time::timeout(Duration::from_secs(5), ws.next()).await.unwrap().unwrap().unwrap();
    let reply = Message::from_json(reply.to_text().unwrap()).unwrap();
    assert!(matches!(reply, Message::PairOk { .. }), "{reply:?}");
}

#[tokio::test]
async fn 指紋不符被拒() {
    let (url, fp, _state, _dir) = start().await;
    let wrong: String = fp.chars().rev().collect();
    let r = tokio_tungstenite::connect_async_tls_with_config(&url, None, false, Some(pinned_connector(&wrong))).await;
    let err = r.expect_err("指紋不符必須在 TLS 階段就失敗").to_string();
    assert!(err.contains("憑證指紋不符"), "{err}");
}

#[tokio::test]
async fn 換一組憑證就連不上() {
    // 模擬攻擊者在同一個 IP 用別的自簽憑證冒充 Agent
    let (_url, fp_a, _s, _d) = start().await;
    let (url_b, _fp_b, _s2, _d2) = start().await;
    let r = tokio_tungstenite::connect_async_tls_with_config(&url_b, None, false, Some(pinned_connector(&fp_a))).await;
    assert!(r.is_err());
}
