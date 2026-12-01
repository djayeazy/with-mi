//! 畫面資料中樞（M2）：各 Widget 資料來源把最新值丟進來，連線中的手機（caps 含 `ui`）收到 `ui` 訊息。
//!
//! 保留每種資料的最新一份：手機連上時先送完整快照（layout → scene → 各 widget），之後只送有變化的。
//! 內容相同的 widget_data 不重送，省掉每秒輪詢的資料來源在數值沒變時的流量。

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;
use tokio::sync::broadcast;

pub struct UiHub {
    tx: broadcast::Sender<Value>,
    cache: Mutex<Cache>,
}

#[derive(Default)]
struct Cache {
    layout: Option<Value>,
    scene: Option<Value>,
    widgets: BTreeMap<String, Value>,
}

impl Default for UiHub {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(64);
        UiHub { tx, cache: Mutex::new(Cache::default()) }
    }
}

impl UiHub {
    pub fn subscribe(&self) -> broadcast::Receiver<Value> {
        self.tx.subscribe()
    }

    /// 連線建立時送的完整快照（順序：layout、scene、各 widget）
    pub fn snapshot(&self) -> Vec<Value> {
        let c = self.cache.lock().unwrap();
        c.layout.iter().chain(c.scene.iter()).chain(c.widgets.values()).cloned().collect()
    }

    pub fn set_layout(&self, layout: Value) {
        let v = json!({"type": "layout", "layout": layout});
        self.update(|c| replace(&mut c.layout, v));
    }

    pub fn set_scene(&self, active: &str, reason: &str) {
        let v = json!({"type": "scene", "active": active, "reason": reason});
        self.update(|c| replace(&mut c.scene, v));
    }

    pub fn publish(&self, widget: &str, data: Value) {
        let v = json!({"type": "widget_data", "widget": widget, "data": data});
        self.update(|c| {
            if c.widgets.get(widget) == Some(&v) {
                return None;
            }
            c.widgets.insert(widget.to_string(), v.clone());
            Some(v)
        });
    }

    /// 目前某個 widget 的最新資料（場景規則用）
    pub fn latest(&self, widget: &str) -> Option<Value> {
        self.cache.lock().unwrap().widgets.get(widget).map(|v| v["data"].clone())
    }

    fn update(&self, f: impl FnOnce(&mut Cache) -> Option<Value>) {
        let changed = f(&mut self.cache.lock().unwrap());
        if let Some(v) = changed {
            // 沒有手機連線時 send 會失敗，這是正常情況
            let _ = self.tx.send(v);
        }
    }
}

fn replace(slot: &mut Option<Value>, v: Value) -> Option<Value> {
    if slot.as_ref() == Some(&v) {
        return None;
    }
    *slot = Some(v.clone());
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 相同資料不重送_快照順序固定() {
        let hub = UiHub::default();
        let mut rx = hub.subscribe();
        hub.publish("sysmon", json!({"cpu": 1}));
        hub.publish("sysmon", json!({"cpu": 1}));
        hub.publish("sysmon", json!({"cpu": 2}));
        hub.set_scene("work", "");
        hub.set_layout(json!({"scenes": []}));
        let mut got = vec![];
        while let Ok(v) = rx.try_recv() {
            got.push(v["type"].as_str().unwrap().to_string());
        }
        assert_eq!(got, ["widget_data", "widget_data", "scene", "layout"]);
        let snap: Vec<_> = hub.snapshot().iter().map(|v| v["type"].as_str().unwrap().to_string()).collect();
        assert_eq!(snap, ["layout", "scene", "widget_data"]);
        assert_eq!(hub.latest("sysmon"), Some(json!({"cpu": 2})));
    }
}
