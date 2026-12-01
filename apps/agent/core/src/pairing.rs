//! 配對：QR 裡的一次性密鑰換長效 token。
//!
//! - 密鑰一次只有一組有效，預設 120 秒失效，用過即作廢（重新顯示 QR 會換新密鑰）。
//! - token 是 32 bytes 隨機值（base64url），只回給手機一次；Agent 端只存 SHA-256。
//! - 比對一律用常數時間比較，避免從回應時間猜出內容。

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;

pub const SECRET_TTL: Duration = Duration::from_secs(120);

/// 密鑰用的字元：去掉 0/O、1/l/I 這類容易看錯的字（萬一要手動輸入）
const SECRET_ALPHABET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZabcdefghijkmnpqrstuvwxyz23456789";
const SECRET_LEN: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedeemError {
    /// 沒有有效密鑰、密鑰不符或已用過（不區分，避免洩漏狀態）
    Invalid,
    Expired,
}

struct Pending {
    secret: String,
    expires_at: Instant,
}

pub struct Pairing {
    ttl: Duration,
    pending: Option<Pending>,
}

impl Pairing {
    pub fn new(ttl: Duration) -> Self {
        Pairing { ttl, pending: None }
    }

    /// 產生新密鑰，舊的立即作廢。回傳密鑰（放進 QR）。
    pub fn issue_secret(&mut self) -> String {
        let secret: String = random_bytes::<SECRET_LEN>()
            .iter()
            .map(|b| SECRET_ALPHABET[*b as usize % SECRET_ALPHABET.len()] as char)
            .collect();
        self.pending = Some(Pending { secret: secret.clone(), expires_at: Instant::now() + self.ttl });
        secret
    }

    /// 兌換密鑰。成功或過期都會讓密鑰作廢；密鑰不符則保留（避免別人亂猜就讓正主的 QR 失效）。
    pub fn redeem(&mut self, secret: &str) -> Result<(), RedeemError> {
        let Some(p) = &self.pending else { return Err(RedeemError::Invalid) };
        if !bool::from(p.secret.as_bytes().ct_eq(secret.as_bytes())) {
            return Err(RedeemError::Invalid);
        }
        let expired = Instant::now() >= p.expires_at;
        self.pending = None;
        if expired { Err(RedeemError::Expired) } else { Ok(()) }
    }
}

pub fn new_token() -> String {
    URL_SAFE_NO_PAD.encode(random_bytes::<32>())
}

pub fn token_sha256(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// token 與已存的雜湊是否相符（常數時間）。
pub fn token_matches(token: &str, stored_sha256: &str) -> bool {
    token_sha256(token).as_bytes().ct_eq(stored_sha256.as_bytes()).into()
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).expect("系統亂數來源無法使用");
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 密鑰只能用一次() {
        let mut p = Pairing::new(SECRET_TTL);
        let s = p.issue_secret();
        assert_eq!(s.len(), SECRET_LEN);
        assert_eq!(p.redeem(&s), Ok(()));
        assert_eq!(p.redeem(&s), Err(RedeemError::Invalid));
    }

    #[test]
    fn 猜錯不會讓正確密鑰失效() {
        let mut p = Pairing::new(SECRET_TTL);
        let s = p.issue_secret();
        assert_eq!(p.redeem("wrong"), Err(RedeemError::Invalid));
        assert_eq!(p.redeem(&s), Ok(()));
    }

    #[test]
    fn 過期密鑰被拒且作廢() {
        let mut p = Pairing::new(Duration::from_millis(1));
        let s = p.issue_secret();
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(p.redeem(&s), Err(RedeemError::Expired));
        assert_eq!(p.redeem(&s), Err(RedeemError::Invalid));
    }

    #[test]
    fn 換發新密鑰後舊的失效() {
        let mut p = Pairing::new(SECRET_TTL);
        let old = p.issue_secret();
        let new = p.issue_secret();
        assert_eq!(p.redeem(&old), Err(RedeemError::Invalid));
        assert_eq!(p.redeem(&new), Ok(()));
    }

    #[test]
    fn token_雜湊比對() {
        let t = new_token();
        assert_eq!(t.len(), 43);
        let h = token_sha256(&t);
        assert!(token_matches(&t, &h));
        assert!(!token_matches(&new_token(), &h));
    }
}
