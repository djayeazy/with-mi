//! macOS 視窗擷取（3.1）：SCContentSharingPicker 讓使用者選一個視窗 → SCStream → VideoToolbox。
//!
//! 照 M0 `spikes/mac-capture` 的做法（D-03：一定走 Picker，不列舉視窗，避免 bypass 警示與每月重新確認）。
//! - Picker 要在主執行緒、由使用者在設定視窗按按鈕後叫（`.accessory` App 自己叫不會出現）。
//! - 再按一次是「重新選取」：同一條串流換視窗，不重開連線。
//! - 輸出固定 1280×720、30 fps，`scalesToFit` 保持比例（HiDPI 由 ScreenCaptureKit 縮放）。
//! - 視窗靜止時 ScreenCaptureKit 不送新幀；手機要關鍵幀時用最後一幀重編（M0 T-18）。

use super::encoder::Encoder;
use crate::cast::{Frame, SourceInfo};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass, MainThreadMarker};
use objc2_core_foundation::{CFDictionary, CFRetained};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::{kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange, CVPixelBuffer};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSObject, NSObjectProtocol, NSString};
use objc2_screen_capture_kit::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, watch};

const W: usize = 1280;
const H: usize = 720;
const FPS: i32 = 30;
const BITRATE: i32 = 2_500_000;

/// ObjC 物件本身沒標 Send；這裡只在拿著 Mutex 時碰
struct Unsafe<T>(T);
unsafe impl<T> Send for Unsafe<T> {}

struct Shared {
    frames: broadcast::Sender<Frame>,
    keyframe: Arc<AtomicBool>,
    info: watch::Sender<Option<SourceInfo>>,
    enc: Mutex<Option<Encoder>>,
    stream: Mutex<Option<Unsafe<Retained<SCStream>>>>,
    /// 最後一幀與時間（靜止視窗補關鍵幀用）
    last: Mutex<Option<(Unsafe<CFRetained<CVPixelBuffer>>, Instant)>>,
}

impl Shared {
    fn encode(&self, pb: &CVPixelBuffer) {
        if self.frames.receiver_count() == 0 {
            return;
        }
        if let Some(enc) = self.enc.lock().unwrap().as_mut() {
            enc.encode(pb, self.keyframe.swap(false, Ordering::Relaxed));
        }
    }

    fn start(self: &Arc<Self>, filter: &SCContentFilter, observer: &Observer) {
        let title = unsafe { filter.includedWindows() }
            .firstObject()
            .and_then(|w| unsafe { w.title() }.filter(|t| t.length() > 0).map(|t| t.to_string()))
            .unwrap_or_else(|| "選取的視窗".into());
        let enc = match Encoder::new(W as i32, H as i32, FPS, BITRATE, self.frames.clone()) {
            Ok(e) => e,
            Err(e) => return tracing::warn!(%e, "投射編碼器建立失敗"),
        };
        let cfg = unsafe { SCStreamConfiguration::new() };
        unsafe {
            cfg.setWidth(W);
            cfg.setHeight(H);
            cfg.setMinimumFrameInterval(CMTime::new(1, FPS));
            cfg.setPixelFormat(kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange);
            cfg.setQueueDepth(5);
            cfg.setShowsCursor(false);
            cfg.setScalesToFit(true);
        }
        let stream = unsafe {
            SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                filter,
                &cfg,
                Some(ProtocolObject::from_ref(observer)),
            )
        };
        let queue = DispatchQueue::new("tw.withmi.cast.capture", None);
        if let Err(e) = unsafe {
            stream.addStreamOutput_type_sampleHandlerQueue_error(
                ProtocolObject::from_ref(observer),
                SCStreamOutputType::Screen,
                Some(&queue),
            )
        } {
            return tracing::warn!(error = %e.localizedDescription(), "addStreamOutput 失敗");
        }
        *self.enc.lock().unwrap() = Some(enc);
        *self.stream.lock().unwrap() = Some(Unsafe(stream.clone()));
        let me = self.clone();
        let done = block2::RcBlock::new(move |err: *mut NSError| {
            if let Some(e) = unsafe { err.as_ref() } {
                tracing::warn!(error = %e.localizedDescription(), "投射擷取啟動失敗（螢幕錄製權限？）");
                me.clear();
            } else {
                tracing::info!(window = %title, "投射來源：視窗擷取");
                me.info.send_replace(Some(SourceInfo { window: title.clone(), fmt: format!("{FPS} fps") }));
            }
        });
        unsafe { stream.startCaptureWithCompletionHandler(Some(&done)) };
    }

    fn clear(&self) {
        self.stream.lock().unwrap().take();
        self.enc.lock().unwrap().take();
        self.last.lock().unwrap().take();
        self.info.send_replace(None);
    }
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "WithMiCastObserver"]
    #[ivars = Arc<Shared>]
    struct Observer;

    unsafe impl NSObjectProtocol for Observer {}

    unsafe impl SCContentSharingPickerObserver for Observer {
        #[unsafe(method(contentSharingPicker:didCancelForStream:))]
        fn did_cancel(&self, _picker: &SCContentSharingPicker, _stream: Option<&SCStream>) {
            tracing::info!("投射：Picker 取消");
        }

        #[unsafe(method(contentSharingPicker:didUpdateWithFilter:forStream:))]
        fn did_update(&self, _picker: &SCContentSharingPicker, filter: &SCContentFilter, _stream: Option<&SCStream>) {
            let shared = self.ivars();
            let existing = shared.stream.lock().unwrap().as_ref().map(|s| s.0.clone());
            match existing {
                // 重新選取：同一條串流換視窗
                Some(s) => {
                    let title = unsafe { filter.includedWindows() }
                        .firstObject()
                        .and_then(|w| unsafe { w.title() }.map(|t| t.to_string()));
                    let me = shared.clone();
                    let done = block2::RcBlock::new(move |err: *mut NSError| match unsafe { err.as_ref() } {
                        Some(e) => tracing::warn!(error = %e.localizedDescription(), "投射換視窗失敗"),
                        None => {
                            tracing::info!(window = ?title, "投射換視窗");
                            me.keyframe.store(true, Ordering::Relaxed);
                            if let Some(t) = title.clone() {
                                me.info.send_replace(Some(SourceInfo { window: t, fmt: format!("{FPS} fps") }));
                            }
                        }
                    });
                    unsafe { s.updateContentFilter_completionHandler(filter, Some(&done)) };
                }
                None => shared.start(filter, self),
            }
        }

        #[unsafe(method(contentSharingPickerStartDidFailWithError:))]
        fn did_fail(&self, error: &NSError) {
            tracing::warn!(error = %error.localizedDescription(), "投射：Picker 啟動失敗");
        }
    }

    unsafe impl SCStreamOutput for Observer {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn output(&self, _stream: &SCStream, sb: &CMSampleBuffer, kind: SCStreamOutputType) {
            if kind != SCStreamOutputType::Screen || !complete(sb) {
                return;
            }
            let Some(pb) = (unsafe { sb.image_buffer() }) else { return };
            let shared = self.ivars();
            shared.encode(&pb);
            *shared.last.lock().unwrap() = Some((Unsafe(pb), Instant::now()));
        }
    }

    unsafe impl SCStreamDelegate for Observer {
        // 視窗關掉、權限被收回等
        #[unsafe(method(stream:didStopWithError:))]
        fn did_stop(&self, _stream: &SCStream, error: &NSError) {
            tracing::warn!(error = %error.localizedDescription(), "投射擷取中止");
            self.ivars().clear();
        }
    }
);

/// SCStream 也會送「畫面沒變」的 idle 幀，只編 complete 的
fn complete(sb: &CMSampleBuffer) -> bool {
    let Some(arr) = (unsafe { sb.sample_attachments_array(false) }) else { return false };
    if arr.count() == 0 {
        return false;
    }
    let dict = unsafe { &*(arr.value_at_index(0) as *const CFDictionary as *const NSDictionary<NSString, NSNumber>) };
    let status = unsafe { dict.objectForKey(SCStreamFrameInfoStatus) };
    status.is_some_and(|n| n.integerValue() == SCFrameStatus::Complete.0)
}

pub struct Capture {
    shared: Arc<Shared>,
    observer: OnceLock<Retained<Observer>>,
}

impl Capture {
    pub fn new(frames: broadcast::Sender<Frame>, keyframe: Arc<AtomicBool>, info: watch::Sender<Option<SourceInfo>>) -> Self {
        let shared = Arc::new(Shared {
            frames,
            keyframe,
            info,
            enc: Mutex::default(),
            stream: Mutex::default(),
            last: Mutex::default(),
        });
        // 靜止視窗：手機要關鍵幀、但 150 ms 內沒有新幀，就把最後一幀重編成關鍵幀
        let s = Arc::downgrade(&shared);
        std::thread::Builder::new()
            .name("cast-keyframe".into())
            .spawn(move || loop {
                std::thread::sleep(Duration::from_millis(100));
                let Some(s) = s.upgrade() else { return };
                if !s.keyframe.load(Ordering::Relaxed) {
                    continue;
                }
                let last = s.last.lock().unwrap().as_ref().filter(|(_, t)| t.elapsed() > Duration::from_millis(150)).map(|(p, _)| p.0.clone());
                if let Some(pb) = last {
                    s.encode(&pb);
                }
            })
            .expect("spawn cast-keyframe");
        Capture { shared, observer: OnceLock::new() }
    }

    /// 叫出系統的視窗選取器；已在投射時是「重新選取」
    pub fn pick(&self, _mtm: MainThreadMarker) {
        self.observer.get_or_init(|| {
            let this = Observer::alloc().set_ivars(self.shared.clone());
            let o: Retained<Observer> = unsafe { msg_send![super(this), init] };
            unsafe { SCContentSharingPicker::sharedPicker().addObserver(ProtocolObject::from_ref(&*o)) };
            o
        });
        unsafe {
            let picker = SCContentSharingPicker::sharedPicker();
            let cfg = SCContentSharingPickerConfiguration::new();
            cfg.setAllowedPickerModes(SCContentSharingPickerMode::SingleWindow);
            cfg.setAllowsChangingSelectedContent(true);
            picker.setDefaultConfiguration(&cfg);
            picker.setActive(true);
            match self.shared.stream.lock().unwrap().as_ref() {
                Some(s) => picker.presentPickerForStream(&s.0),
                None => picker.present(),
            }
        }
    }

    /// 停止投射（設定視窗「停止」）
    pub fn stop(&self) {
        let stream = self.shared.stream.lock().unwrap().take();
        if let Some(s) = stream {
            unsafe { s.0.stopCaptureWithCompletionHandler(None) };
        }
        self.shared.clear();
        tracing::info!("投射：停止擷取");
    }
}
