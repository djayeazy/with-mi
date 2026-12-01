//! mDNS：廣播後能在本機瀏覽到，TXT 帶 id／fp／v。
//! 需要網路介面支援 multicast；CI 環境沒有時以 WITHMI_SKIP_MDNS=1 跳過。

use std::time::{Duration, Instant};
use withmi_agent_core::discovery::{Advertiser, SERVICE_TYPE};

#[test]
fn 廣播後瀏覽得到() {
    if std::env::var_os("WITHMI_SKIP_MDNS").is_some() {
        eprintln!("WITHMI_SKIP_MDNS：跳過");
        return;
    }
    let id = uuid_like();
    let adv = Advertiser::start(&id, "測試 Mac", 47999, "ab".repeat(32).as_str()).unwrap();
    let browser = mdns_sd::ServiceDaemon::new().unwrap();
    let rx = browser.browse(SERVICE_TYPE).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut found = None;
    while Instant::now() < deadline {
        if let Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) = rx.recv_timeout(Duration::from_millis(500)) {
            if info.get_property_val_str("id") == Some(id.as_str()) {
                found = Some(info);
                break;
            }
        }
    }
    let info = found.expect("10 秒內沒有瀏覽到自己廣播的服務");
    assert_eq!(info.get_port(), 47999);
    assert_eq!(info.get_property_val_str("v"), Some("1"));
    assert_eq!(info.get_property_val_str("fp").map(str::len), Some(64));
    let _ = browser.shutdown();
    adv.stop();
}

fn uuid_like() -> String {
    format!("{:08X}-TEST", std::process::id())
}
