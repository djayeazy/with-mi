//! 無頭 Agent：開發、CI 與實機配對測試用（正式版由 Tauri App 包裝同一套核心）。
//!
//! 用法：withmi-agentd [--data <資料夾>] [--port 47800] [--pair] [--hosts ip1,ip2] [--log <jsonl>]
//!   --pair  啟動時產生配對 QR（終端機顯示），120 秒內有效
//!   --hosts QR 裡放的 IP（預設自動列出區網 IP）；模擬器測試用 127.0.0.1
//!   --log   事件（配對、連線、斷線、遙測）逐行寫成 JSONL，供驗收腳本分析

use std::path::PathBuf;
use withmi_agent_core::discovery::render_terminal;
use withmi_agent_core::runtime::{Agent, AgentConfig, DEFAULT_PORT};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let mut args = std::env::args().skip(1);
    let mut cfg = AgentConfig {
        data_dir: default_data_dir(),
        port: DEFAULT_PORT,
        default_name: hostname(),
        hosts_override: None,
        event_log: None,
        version: env!("CARGO_PKG_VERSION").into(),
    };
    let mut want_pair = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--data" => cfg.data_dir = PathBuf::from(args.next().ok_or("--data 需要路徑")?),
            "--port" => cfg.port = args.next().ok_or("--port 需要數字")?.parse()?,
            "--pair" => want_pair = true,
            "--hosts" => {
                let list = args.next().ok_or("--hosts 需要 IP 清單")?;
                cfg.hosts_override = Some(list.split(',').map(str::parse).collect::<Result<_, _>>()?);
            }
            "--log" => cfg.event_log = Some(PathBuf::from(args.next().ok_or("--log 需要路徑")?)),
            other => return Err(format!("不認得的參數：{other}").into()),
        }
    }

    let data = cfg.data_dir.display().to_string();
    let agent = Agent::start(cfg).await?;
    println!("WITHMI_AGENT_READY id={} port={} fp={} data={data}", agent.agent_id, agent.port, agent.fingerprint);
    if want_pair {
        let uri = agent.new_pairing_uri().await;
        println!("{}", render_terminal(&uri));
        println!("WITHMI_PAIR_URI {uri}");
    }

    tokio::signal::ctrl_c().await?;
    println!("WITHMI_AGENT_STOP");
    agent.stop();
    Ok(())
}

fn hostname() -> String {
    std::process::Command::new("scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "With Mi Agent".into())
}

fn default_data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| ".".into());
    home.join("Library/Application Support/tw.withmi.agent")
}
