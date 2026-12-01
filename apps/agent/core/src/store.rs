//! 設定儲存：Agent 身分與已配對裝置，存成資料夾裡的 `settings.json`。
//!
//! token 只存 SHA-256，不存明文；檔案遺失時手機要重新配對，這是刻意的取捨。
//! 寫入先寫暫存檔再 rename，避免寫到一半斷電留下壞檔。

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use withmi_protocol::Platform;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedDevice {
    pub device_id: String,
    pub device_name: String,
    pub platform: Platform,
    /// token 的 SHA-256（hex）
    pub token_sha256: String,
    pub paired_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub agent_id: String,
    pub agent_name: String,
    #[serde(default)]
    pub devices: Vec<PairedDevice>,
    /// M2 版面與各 Widget 設定（電腦端設定視窗編輯；手機端不做設定）
    #[serde(default)]
    pub widgets: crate::widgets::WidgetSettings,
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("讀寫 {path} 失敗：{source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path} 格式錯誤：{source}")]
    Parse { path: PathBuf, source: serde_json::Error },
}

pub struct Store {
    path: PathBuf,
    pub settings: Settings,
}

impl Store {
    /// 讀取設定；不存在就建立新的 Agent 身分並寫入。
    pub fn open(dir: &Path, default_name: &str) -> Result<Self, StoreError> {
        let path = dir.join("settings.json");
        let io = |source| StoreError::Io { path: path.clone(), source };
        std::fs::create_dir_all(dir).map_err(io)?;
        if path.exists() {
            let text = std::fs::read_to_string(&path).map_err(io)?;
            let settings = serde_json::from_str(&text)
                .map_err(|source| StoreError::Parse { path: path.clone(), source })?;
            return Ok(Store { path, settings });
        }
        let store = Store {
            path,
            settings: Settings {
                agent_id: uuid::Uuid::new_v4().to_string().to_uppercase(),
                agent_name: default_name.to_string(),
                devices: Vec::new(),
                widgets: Default::default(),
            },
        };
        store.save()?;
        Ok(store)
    }

    pub fn save(&self) -> Result<(), StoreError> {
        let io = |source| StoreError::Io { path: self.path.clone(), source };
        let tmp = self.path.with_extension("json.tmp");
        let text = serde_json::to_string_pretty(&self.settings).expect("Settings 一定可以序列化");
        // 先 fsync 暫存檔再 rename：斷電時不會留下「已改名但內容是空的」設定檔
        let mut f = std::fs::File::create(&tmp).map_err(io)?;
        std::io::Write::write_all(&mut f, text.as_bytes()).map_err(io)?;
        f.sync_all().map_err(io)?;
        std::fs::rename(&tmp, &self.path).map_err(io)
    }

    /// 同一支手機重新配對時覆蓋舊 token（舊 token 立即失效）。
    pub fn upsert_device(&mut self, device: PairedDevice) -> Result<(), StoreError> {
        self.settings.devices.retain(|d| d.device_id != device.device_id);
        self.settings.devices.push(device);
        self.save()
    }

    pub fn device(&self, device_id: &str) -> Option<&PairedDevice> {
        self.settings.devices.iter().find(|d| d.device_id == device_id)
    }

    pub fn remove_device(&mut self, device_id: &str) -> Result<bool, StoreError> {
        let before = self.settings.devices.len();
        self.settings.devices.retain(|d| d.device_id != device_id);
        let removed = self.settings.devices.len() != before;
        if removed {
            self.save()?;
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 第一次開啟建立身分_再開啟沿用() {
        let dir = tempfile::tempdir().unwrap();
        let a = Store::open(dir.path(), "Mac").unwrap();
        let b = Store::open(dir.path(), "別的名字").unwrap();
        assert_eq!(a.settings.agent_id, b.settings.agent_id);
        assert_eq!(b.settings.agent_name, "Mac");
    }

    #[test]
    fn 重新配對覆蓋舊裝置() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = Store::open(dir.path(), "Mac").unwrap();
        let dev = |h: &str| PairedDevice {
            device_id: "D1".into(),
            device_name: "iPhone".into(),
            platform: Platform::Ios,
            token_sha256: h.into(),
            paired_at_ms: 0,
        };
        s.upsert_device(dev("aa")).unwrap();
        s.upsert_device(dev("bb")).unwrap();
        let s = Store::open(dir.path(), "Mac").unwrap();
        assert_eq!(s.settings.devices.len(), 1);
        assert_eq!(s.device("D1").unwrap().token_sha256, "bb");
    }
}
