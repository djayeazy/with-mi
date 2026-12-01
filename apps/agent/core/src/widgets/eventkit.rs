//! 2.7 macOS 行事曆（EventKit）。設定開啟才會用，第一次由系統跳權限詢問。
//!
//! Info.plist 沒有 `NSCalendarsFullAccessUsageDescription` 時，向系統要權限會讓行程直接被終止，
//! 所以先檢查（`withmi-agentd` 與測試執行檔都沒有 Info.plist，只有 Tauri App 有）。

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::runtime::{Bool, NSObjectProtocol};
use objc2::sel;
use objc2_event_kit::{EKAuthorizationStatus, EKEntityType, EKEventStore};
use objc2_foundation::{ns_string, NSBundle, NSDate, NSError};
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;

const DAY: f64 = 86_400.0;

/// 前 1 天到後 7 天的行程，格式與 `parse_ics` 相同。同步呼叫，放在 spawn_blocking 裡跑
pub fn fetch() -> Result<Vec<Value>, String> {
    autoreleasepool(|_| unsafe {
        if NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("NSCalendarsFullAccessUsageDescription")).is_none() {
            return Err("這個執行檔不能要行事曆權限（要用 With Mi App）".to_string());
        }
        let store = EKEventStore::new();
        let mut status = EKEventStore::authorizationStatusForEntityType(EKEntityType::Event);
        if status == EKAuthorizationStatus::NotDetermined {
            status = request(&store);
        }
        if status != EKAuthorizationStatus::FullAccess {
            return Err("沒有行事曆權限（系統設定 → 隱私權與安全性 → 行事曆）".to_string());
        }
        let (from, to) = (NSDate::dateWithTimeIntervalSinceNow(-DAY), NSDate::dateWithTimeIntervalSinceNow(7.0 * DAY));
        let predicate = store.predicateForEventsWithStartDate_endDate_calendars(&from, &to, None);
        let events = store.eventsMatchingPredicate(&predicate);
        let ms = |d: &NSDate| (d.timeIntervalSince1970() * 1000.0) as i64;
        Ok(events
            .iter()
            .map(|e| {
                let mut v = json!({
                    "title": e.title().to_string(),
                    "start": ms(&e.startDate()),
                    "end": ms(&e.endDate()),
                });
                if e.isAllDay() {
                    v["allDay"] = json!(true);
                }
                if let Some(l) = e.location().filter(|l| l.length() > 0) {
                    v["location"] = json!(l.to_string());
                }
                v
            })
            .collect())
    })
}

/// 要權限並等使用者回答（最多等 2 分鐘，沒回答下一輪再查）
unsafe fn request(store: &EKEventStore) -> EKAuthorizationStatus {
    let (tx, rx) = mpsc::channel();
    let done = RcBlock::new(move |_granted: Bool, _err: *mut NSError| {
        let _ = tx.send(());
    });
    if store.respondsToSelector(sel!(requestFullAccessToEventsWithCompletion:)) {
        store.requestFullAccessToEventsWithCompletion(RcBlock::as_ptr(&done));
    } else {
        // macOS 13 只有舊 API
        #[allow(deprecated)]
        store.requestAccessToEntityType_completion(EKEntityType::Event, RcBlock::as_ptr(&done));
    }
    let _ = rx.recv_timeout(Duration::from_secs(120));
    EKEventStore::authorizationStatusForEntityType(EKEntityType::Event)
}

#[cfg(test)]
mod tests {
    #[test]
    fn 沒有_info_plist_時回錯誤而不是被系統終止() {
        assert!(super::fetch().unwrap_err().contains("With Mi App"));
    }
}
