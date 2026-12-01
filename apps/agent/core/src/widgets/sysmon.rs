//! 2.5 系統監控：CPU、記憶體、網路、磁碟（sysinfo），每秒送一次。
//!
//! GPU 見 `gpu.rs`。溫度取 sysinfo 的感測器裡 CPU／GPU 相關的最大值，取不到是 null（手機顯示 N/A）。

use crate::server::AgentState;
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;
use sysinfo::{Components, Disks, Networks, System};

pub async fn run(state: Arc<AgentState>) {
    let host = System::host_name().unwrap_or_default();
    let mut sys = System::new();
    let mut nets = Networks::new_with_refreshed_list();
    let mut disks = Disks::new_with_refreshed_list();
    let mut comps = Components::new_with_refreshed_list();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    let mut n: u64 = 0;
    let mut temp = None;
    let mut gpu_temp = None;
    let gpu = super::gpu::start();
    loop {
        tick.tick().await;
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        nets.refresh(true);
        // 磁碟與溫度變化慢、讀取又比較貴，每 10 秒一次
        if n.is_multiple_of(10) {
            disks.refresh(true);
            comps.refresh(true);
            temp = sensor_temp(&comps, &["cpu", "tdie", "package"]);
            gpu_temp = sensor_temp(&comps, &["gpu"]);
        }
        n += 1;
        if n == 1 {
            continue; // 第一次的 CPU 使用率沒有前一次可比，數值不準
        }
        let (rx, tx) = nets.iter().filter(|(name, _)| !name.starts_with("lo")).fold((0u64, 0u64), |(r, t), (_, d)| {
            (r + d.received(), t + d.transmitted())
        });
        let root = disks.iter().find(|d| d.mount_point() == std::path::Path::new("/"));
        let g = *gpu.lock().unwrap();
        state.ui.publish(
            "sysmon",
            json!({
                "host": host,
                "cpu": round1(sys.global_cpu_usage() as f64),
                "cores": sys.cpus().len(),
                "temp": temp,
                "gpu": g.usage,
                "gpuTemp": g.temp.or(gpu_temp),
                "ramUsed": sys.used_memory(),
                "ramTotal": sys.total_memory(),
                "netRx": rx,
                "netTx": tx,
                "diskTotal": root.map(|d| d.total_space()),
                "diskFree": root.map(|d| d.available_space()),
            }),
        );
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn sensor_temp(comps: &Components, keys: &[&str]) -> Option<f64> {
    comps
        .iter()
        .filter(|c| {
            let l = c.label().to_lowercase();
            keys.iter().any(|k| l.contains(k))
        })
        .filter_map(|c| c.temperature())
        .filter(|t| t.is_finite() && *t > 0.0)
        .map(|t| t as f64)
        .reduce(f64::max)
        .map(round1)
}
