//! With Mi 電腦端 Agent（M1 1.1）
//!
//! - 只住在系統匣（macOS 不顯示 Dock 圖示），關掉設定視窗只是隱藏
//! - 開機自啟：tauri-plugin-autostart（macOS 用 LaunchAgent）
//! - 設定與配對資料：app_data_dir（macOS：~/Library/Application Support/tw.withmi.agent）
//! - 事件紀錄（1.8）：app_log_dir/events.jsonl，與 withmi-agentd 的 --log 格式相同
//! - 測試用環境變數：WITHMI_DATA_DIR、WITHMI_HOSTS、WITHMI_EVENT_LOG（見 setup）

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use withmi_agent_core::runtime::{Agent, AgentConfig, DEFAULT_PORT};

#[derive(Serialize)]
struct DeviceView {
    device_id: String,
    device_name: String,
    platform: String,
    connected: bool,
}

#[derive(Serialize)]
struct StatusView {
    agent_name: String,
    agent_id: String,
    port: u16,
    fingerprint: String,
    devices: Vec<DeviceView>,
}

#[derive(Serialize)]
struct PairingView {
    uri: String,
    svg: String,
    ttl_secs: u64,
}

#[tauri::command]
async fn status(agent: State<'_, Agent>) -> Result<StatusView, String> {
    let connected: Vec<String> = agent.sessions.lock().unwrap().values().map(|c| c.device_id.clone()).collect();
    let store = agent.state.store.lock().await;
    let devices = store
        .settings
        .devices
        .iter()
        .map(|d| DeviceView {
            device_id: d.device_id.clone(),
            device_name: d.device_name.clone(),
            platform: serde_json::to_value(d.platform).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default(),
            connected: connected.contains(&d.device_id),
        })
        .collect();
    Ok(StatusView {
        agent_name: agent.agent_name.clone(),
        agent_id: agent.agent_id.clone(),
        port: agent.port,
        fingerprint: agent.fingerprint.clone(),
        devices,
    })
}

#[tauri::command]
async fn start_pairing(agent: State<'_, Agent>) -> Result<PairingView, String> {
    let uri = agent.new_pairing_uri().await;
    let svg = qrcode::QrCode::new(uri.as_bytes())
        .map_err(|e| e.to_string())?
        .render::<qrcode::render::svg::Color>()
        .min_dimensions(320, 320)
        .quiet_zone(true)
        .build();
    Ok(PairingView { uri, svg, ttl_secs: withmi_agent_core::pairing::SECRET_TTL.as_secs() })
}

#[tauri::command]
async fn remove_device(agent: State<'_, Agent>, device_id: String) -> Result<bool, String> {
    agent.state.remove_device(&device_id).await.map_err(|e| e.to_string())
}

/// M2 2.3：版面與 Widget 設定（手機端不做設定）
#[tauri::command]
async fn get_widgets(agent: State<'_, Agent>) -> Result<withmi_agent_core::widgets::WidgetSettings, String> {
    Ok(agent.state.store.lock().await.settings.widgets.clone())
}

#[tauri::command]
async fn set_widgets(agent: State<'_, Agent>, widgets: withmi_agent_core::widgets::WidgetSettings) -> Result<(), String> {
    agent.state.set_widgets(widgets).await
}

/// M3 3.1：目前投射的視窗名稱（沒有就是 null）
#[tauri::command]
fn cast_status(agent: State<'_, Agent>) -> Option<String> {
    agent.state.cast.source().map(|s| s.window)
}

/// 叫出系統的視窗選取器（要由使用者按按鈕觸發，Picker 才會出現）；已在投射時是重新選取
#[tauri::command]
fn cast_pick(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let h = app.clone();
        app.run_on_main_thread(move || {
            if let Err(e) = h.state::<Agent>().state.cast.pick_window() {
                tracing::warn!(%e, "叫出視窗選取器失敗");
            }
        })
        .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Err("這個平台的視窗投射還沒完成".into())
    }
}

#[tauri::command]
fn cast_stop(agent: State<'_, Agent>) {
    #[cfg(target_os = "macos")]
    agent.state.cast.stop_window();
    #[cfg(not(target_os = "macos"))]
    let _ = agent;
}

fn show_main(app: &AppHandle, pair: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.set_focus();
        if pair {
            let _ = app.emit("withmi://pair", ());
        }
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| show_main(app, false)))
        .plugin(tauri_plugin_autostart::init(MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // 測試用（M3 模擬器投射，scripts/p3/cast-mac.sh）：WITHMI_DATA_DIR 換資料夾（沿用 withmi-agentd 的配對）、
            // WITHMI_HOSTS 對外位址、WITHMI_EVENT_LOG 事件紀錄
            let data_dir = match std::env::var_os("WITHMI_DATA_DIR") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            let hosts_override = std::env::var("WITHMI_HOSTS")
                .ok()
                .map(|v| v.split(',').map(str::parse).collect::<Result<Vec<_>, _>>())
                .transpose()?;
            let log_dir = app.path().app_log_dir()?;
            std::fs::create_dir_all(&log_dir)?;
            let cfg = AgentConfig {
                data_dir,
                port: DEFAULT_PORT,
                default_name: app.package_info().name.clone(),
                hosts_override,
                event_log: Some(std::env::var_os("WITHMI_EVENT_LOG").map_or_else(|| log_dir.join("events.jsonl"), Into::into)),
                version: app.package_info().version.to_string(),
            };
            let agent = tauri::async_runtime::block_on(Agent::start(cfg))?;
            app.manage(agent);

            let pair = MenuItem::with_id(app, "pair", "配對新裝置…", true, None::<&str>)?;
            let settings = MenuItem::with_id(app, "settings", "設定…", true, None::<&str>)?;
            // M3：選單列直接叫視窗選取器（使用者點選單＝使用者操作，Picker 才會出現）
            let cast = MenuItem::with_id(app, "cast", "選擇投射視窗…", cfg!(target_os = "macos"), None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "結束 With Mi", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&pair, &cast, &settings, &sep, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(app.default_window_icon().cloned().expect("tauri.conf.json 有設定圖示"))
                .tooltip("With Mi")
                .menu(&menu)
                .on_menu_event(|app, e| match e.id().as_ref() {
                    "pair" => show_main(app, true),
                    "settings" => show_main(app, false),
                    "cast" => {
                        let _ = cast_pick(app.clone());
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            // 自啟動時不跳視窗；手動開啟時顯示設定
            if !std::env::args().any(|a| a == "--autostart") {
                show_main(app.handle(), false);
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            status,
            start_pairing,
            remove_device,
            get_widgets,
            set_widgets,
            cast_status,
            cast_pick,
            cast_stop
        ])
        .run(tauri::generate_context!())
        .expect("With Mi 啟動失敗");
}
