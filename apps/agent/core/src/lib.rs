//! With Mi 電腦端 Agent 核心
//!
//! 刻意與 Tauri 分開：伺服器、配對、設定儲存都能在無頭環境（CI、模擬客戶端測試）跑。

pub mod cast;
pub mod discovery;
pub mod pairing;
pub mod runtime;
pub mod server;
pub mod store;
pub mod tls;
pub mod ui;
pub mod widgets;

pub use server::{router, AgentState, Event};
