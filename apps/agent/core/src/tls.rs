//! TLS：Agent 第一次啟動時產生自簽憑證，之後沿用。
//!
//! 手機端不走 CA 驗證，而是比對 QR／mDNS 帶過來的憑證 SHA-256 指紋（pinning）。
//! 換憑證等於換身分：所有手機都要重新配對，所以憑證不自動輪替。

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use sha2::{Digest, Sha256};
use std::path::Path;

pub struct Identity {
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
}

impl Identity {
    /// 讀取 `cert.der`／`key.der`；不存在就產生並寫入（金鑰檔權限 0600）。
    pub fn load_or_create(dir: &Path, agent_id: &str) -> std::io::Result<Self> {
        let cert_path = dir.join("cert.der");
        let key_path = dir.join("key.der");
        if cert_path.exists() && key_path.exists() {
            return Ok(Identity { cert_der: std::fs::read(cert_path)?, key_der: std::fs::read(key_path)? });
        }
        // SAN 放 agent_id：手機用 IP 連線，不驗主機名，SAN 只是讓憑證內容可辨識
        let names = vec![format!("{}.withmi.local", agent_id.to_lowercase())];
        let ck = rcgen::generate_simple_self_signed(names).map_err(std::io::Error::other)?;
        let id = Identity { cert_der: ck.cert.der().to_vec(), key_der: ck.signing_key.serialize_der() };
        std::fs::create_dir_all(dir)?;
        write_private(&key_path, &id.key_der)?;
        std::fs::write(cert_path, &id.cert_der)?;
        Ok(id)
    }

    /// 憑證 DER 的 SHA-256（小寫 hex，64 字元），寫在 QR 與 mDNS TXT 裡。
    pub fn fingerprint(&self) -> String {
        fingerprint(&self.cert_der)
    }

    pub fn server_config(&self) -> rustls::ServerConfig {
        let provider = std::sync::Arc::new(rustls::crypto::ring::default_provider());
        let mut cfg = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("ring 支援預設 TLS 版本")
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from(self.cert_der.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_der.clone())),
            )
            .expect("自己產生的憑證與金鑰一定相符");
        cfg.alpn_protocols = vec![b"http/1.1".to_vec()];
        cfg
    }
}

pub fn fingerprint(cert_der: &[u8]) -> String {
    Sha256::digest(cert_der).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(unix)]
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(data)
}

#[cfg(not(unix))]
fn write_private(path: &Path, data: &[u8]) -> std::io::Result<()> {
    std::fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 憑證只產生一次() {
        let dir = tempfile::tempdir().unwrap();
        let a = Identity::load_or_create(dir.path(), "A1").unwrap();
        let b = Identity::load_or_create(dir.path(), "A1").unwrap();
        assert_eq!(a.fingerprint(), b.fingerprint());
        assert_eq!(a.fingerprint().len(), 64);
        let _ = a.server_config();
    }

    #[cfg(unix)]
    #[test]
    fn 金鑰檔只有擁有者可讀() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        Identity::load_or_create(dir.path(), "A1").unwrap();
        let mode = std::fs::metadata(dir.path().join("key.der")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}
