//! 手機找到 Agent 的兩條路：配對 QR（含所有資訊）與 mDNS（IP 變更後重新解析用）。

use crate::pairing::SECRET_TTL;
use std::net::IpAddr;

pub const SERVICE_TYPE: &str = "_withmi._tcp.local.";

/// QR 內容：`withmi://pair?v=1&id=..&n=..&h=ip1,ip2&p=..&fp=..&s=..`
///
/// 放所有區網 IP（手機逐一嘗試），手機以 `fp` pinning 憑證，所以 IP 被冒用也連不上。
pub struct PairingQr<'a> {
    pub agent_id: &'a str,
    pub agent_name: &'a str,
    pub hosts: &'a [IpAddr],
    pub port: u16,
    pub fingerprint: &'a str,
    pub secret: &'a str,
}

impl PairingQr<'_> {
    pub fn uri(&self) -> String {
        let hosts: Vec<String> = self.hosts.iter().map(|h| h.to_string()).collect();
        format!(
            "withmi://pair?v=1&id={}&n={}&h={}&p={}&fp={}&s={}&ttl={}",
            enc(self.agent_id),
            enc(self.agent_name),
            enc(&hosts.join(",")),
            self.port,
            self.fingerprint,
            enc(self.secret),
            SECRET_TTL.as_secs(),
        )
    }

}

/// 終端機顯示用（無頭模式與開發時）
pub fn render_terminal(uri: &str) -> String {
    let code = qrcode::QrCode::new(uri.as_bytes()).expect("QR 內容在容量內");
    // 半格字元：一個字元上下各代表一格，面積約為「兩字元一格」的四分之一，手機較好對焦
    code.render::<qrcode::render::unicode::Dense1x2>()
        .quiet_zone(true)
        .dark_color(qrcode::render::unicode::Dense1x2::Dark)
        .light_color(qrcode::render::unicode::Dense1x2::Light)
        .build()
}

/// percent-encoding（RFC 3986 unreserved 以外全部編碼）
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// 本機可用的區網 IPv4（排除 loopback、link-local）
pub fn lan_addresses() -> Vec<IpAddr> {
    let Ok(ifaces) = if_addrs::get_if_addrs() else { return Vec::new() };
    let mut v: Vec<IpAddr> = ifaces
        .into_iter()
        .map(|i| i.ip())
        .filter(|ip| match ip {
            IpAddr::V4(v4) => !v4.is_loopback() && !v4.is_link_local() && !v4.is_unspecified(),
            IpAddr::V6(_) => false,
        })
        .collect();
    v.sort();
    v.dedup();
    v
}

/// mDNS 廣播。TXT 帶 id、fp、v，手機以 id 找到「已配對的那台」，再以 fp 確認。
pub struct Advertiser {
    daemon: mdns_sd::ServiceDaemon,
    fullname: String,
}

impl Advertiser {
    pub fn start(agent_id: &str, agent_name: &str, port: u16, fingerprint: &str) -> Result<Self, mdns_sd::Error> {
        let daemon = mdns_sd::ServiceDaemon::new()?;
        let host = format!("withmi-{}.local.", &agent_id.to_lowercase()[..8]);
        let props = [("id", agent_id), ("fp", fingerprint), ("v", "1"), ("n", agent_name)];
        let info = mdns_sd::ServiceInfo::new(SERVICE_TYPE, agent_id, &host, "", port, &props[..])?
            .enable_addr_auto();
        let fullname = info.get_fullname().to_string();
        daemon.register(info)?;
        Ok(Advertiser { daemon, fullname })
    }

    pub fn stop(self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_內容可解析且有編碼() {
        let hosts = ["192.168.50.108".parse().unwrap(), "10.0.0.2".parse().unwrap()];
        let qr = PairingQr {
            agent_id: "A1",
            agent_name: "Wei 的 Mac",
            hosts: &hosts,
            port: 47800,
            fingerprint: "ab",
            secret: "Xy3",
        };
        let uri = qr.uri();
        assert_eq!(
            uri,
            "withmi://pair?v=1&id=A1&n=Wei%20%E7%9A%84%20Mac&h=192.168.50.108%2C10.0.0.2&p=47800&fp=ab&s=Xy3&ttl=120"
        );
        assert!(!render_terminal(&uri).is_empty());
    }
}
