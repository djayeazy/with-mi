//! VideoToolbox H.264 即時編碼（M0 0.1 的設定）：real-time、無 B-frame、baseline、2 秒一個關鍵幀、不延遲出幀。
//! 輸出轉成 Annex-B，關鍵幀前面補 SPS／PPS，丟進投射的 frames 通道。

use crate::cast::Frame;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType};
use objc2_core_media::{
    kCMTimeInvalid, kCMVideoCodecType_H264, CMSampleBuffer, CMTime, CMVideoFormatDescriptionGetH264ParameterSetAtIndex,
};
use objc2_core_video::CVPixelBuffer;
use objc2_video_toolbox::*;
use std::ffi::c_void;
use std::ptr::{null_mut, NonNull};
use tokio::sync::broadcast;

pub struct Encoder {
    session: CFRetained<VTCompressionSession>,
    sink: *mut broadcast::Sender<Frame>,
    start: std::time::Instant,
    pub hardware: bool,
}

// VTCompressionSession 可以從任何執行緒呼叫；sink 只在 callback 裡讀
unsafe impl Send for Encoder {}

fn set(s: &VTCompressionSession, key: &CFString, value: &CFType) {
    // VTSession 就是 CFType
    let st = unsafe { VTSessionSetProperty(s, key, Some(value)) };
    if st != 0 {
        tracing::debug!(%key, st, "VTSessionSetProperty 失敗");
    }
}

impl Encoder {
    pub fn new(width: i32, height: i32, fps: i32, bitrate: i32, tx: broadcast::Sender<Frame>) -> Result<Self, String> {
        let sink = Box::into_raw(Box::new(tx));
        let mut out: *mut VTCompressionSession = null_mut();
        let st = unsafe {
            VTCompressionSession::create(
                None,
                width,
                height,
                kCMVideoCodecType_H264,
                None,
                None,
                None,
                Some(output),
                sink.cast(),
                NonNull::from(&mut out),
            )
        };
        let Some(ptr) = NonNull::new(out).filter(|_| st == 0) else {
            drop(unsafe { Box::from_raw(sink) });
            return Err(format!("VTCompressionSessionCreate 失敗 {st}"));
        };
        let session = unsafe { CFRetained::from_raw(ptr) };
        unsafe {
            let t = CFBoolean::new(true);
            let f = CFBoolean::new(false);
            set(&session, kVTCompressionPropertyKey_RealTime, t);
            set(&session, kVTCompressionPropertyKey_AllowFrameReordering, f);
            set(&session, kVTCompressionPropertyKey_ProfileLevel, kVTProfileLevel_H264_Baseline_AutoLevel);
            set(&session, kVTCompressionPropertyKey_AverageBitRate, &CFNumber::new_i32(bitrate));
            set(&session, kVTCompressionPropertyKey_MaxKeyFrameInterval, &CFNumber::new_i32(fps * 2));
            set(&session, kVTCompressionPropertyKey_ExpectedFrameRate, &CFNumber::new_i32(fps));
            set(&session, kVTCompressionPropertyKey_MaxFrameDelayCount, &CFNumber::new_i32(0));
            session.prepare_to_encode_frames();
        }
        let mut hw: *const CFType = std::ptr::null();
        let hardware = unsafe {
            VTSessionCopyProperty(&session, kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder, None, (&mut hw as *mut *const CFType).cast()) == 0
                && !hw.is_null()
                && {
                    let v = CFRetained::from_raw(NonNull::new_unchecked(hw as *mut CFType));
                    v.downcast_ref::<CFBoolean>().is_some_and(|b| b.as_bool())
                }
        };
        Ok(Encoder { session, sink, start: std::time::Instant::now(), hardware })
    }

    /// 送一幀；`key` 為 true 時強制關鍵幀（新的手機加入、PLI）。
    /// 時間戳用實際經過時間：視窗擷取只有畫面變了才有新幀，間隔不固定
    pub fn encode(&mut self, pb: &CVPixelBuffer, key: bool) {
        let pts = unsafe { CMTime::new(self.start.elapsed().as_micros() as i64, 1_000_000) };
        let dur = unsafe { kCMTimeInvalid };
        let props = key.then(|| {
            CFDictionary::<CFString, CFBoolean>::from_slices(
                &[unsafe { kVTEncodeFrameOptionKey_ForceKeyFrame }],
                &[CFBoolean::new(true)],
            )
        });
        let st = unsafe {
            self.session.encode_frame(pb, pts, dur, props.as_deref().map(|d| d.as_opaque()), null_mut(), null_mut())
        };
        if st != 0 {
            tracing::debug!(st, "VTCompressionSessionEncodeFrame 失敗");
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        unsafe {
            self.session.complete_frames(kCMTimeInvalid);
            self.session.invalidate();
            drop(Box::from_raw(self.sink));
        }
    }
}

unsafe extern "C-unwind" fn output(refcon: *mut c_void, _: *mut c_void, status: i32, _: VTEncodeInfoFlags, sb: *mut CMSampleBuffer) {
    if status != 0 || sb.is_null() {
        return;
    }
    let tx = unsafe { &*(refcon as *const broadcast::Sender<Frame>) };
    if let Some(f) = unsafe { annex_b(&*sb) } {
        let _ = tx.send(f);
    }
}

/// VideoToolbox 給的是 AVCC（4-byte 長度前綴），轉成 Annex-B
unsafe fn annex_b(sb: &CMSampleBuffer) -> Option<Frame> {
    let bb = unsafe { sb.data_buffer() }?;
    let (mut len, mut ptr) = (0usize, null_mut());
    if unsafe { bb.data_pointer(0, null_mut(), &mut len, &mut ptr) } != 0 || ptr.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
    let mut nals = Vec::new();
    let mut off = 0;
    while off + 4 <= len {
        let n = u32::from_be_bytes(bytes[off..off + 4].try_into().ok()?) as usize;
        off += 4;
        if n == 0 || off + n > len {
            break;
        }
        nals.push(&bytes[off..off + n]);
        off += n;
    }
    let key = nals.iter().any(|n| n[0] & 0x1f == 5);
    let mut data = Vec::with_capacity(len + 64);
    if key {
        if let Some(fd) = unsafe { sb.format_description() } {
            let mut count = 0usize;
            unsafe { CMVideoFormatDescriptionGetH264ParameterSetAtIndex(&fd, 0, null_mut(), null_mut(), &mut count, null_mut()) };
            for i in 0..count {
                let (mut p, mut sz) = (std::ptr::null(), 0usize);
                if unsafe { CMVideoFormatDescriptionGetH264ParameterSetAtIndex(&fd, i, &mut p, &mut sz, null_mut(), null_mut()) } == 0 {
                    data.extend_from_slice(&[0, 0, 0, 1]);
                    data.extend_from_slice(unsafe { std::slice::from_raw_parts(p, sz) });
                }
            }
        }
    }
    for n in nals {
        data.extend_from_slice(&[0, 0, 0, 1]);
        data.extend_from_slice(n);
    }
    (!data.is_empty()).then(|| Frame { data: data.into(), key })
}
