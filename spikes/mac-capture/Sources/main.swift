// With Mi P0 / 0.1 — macOS 擷取與 H.264 編碼雛形
//
// 做三件事：
//   1. 用 SCContentSharingPicker 讓使用者選取單一視窗（D-03：必須走 Picker，
//      否則會出現每月重新確認與 bypass 警示）
//   2. 用 SCStreamConfiguration.sourceRect 裁切出指定區域
//   3. 用 VideoToolbox 做即時 H.264 編碼（realtime、無 B-frame、baseline 或 main profile）
//
// 輸出寫成 .h264 檔，可直接餵給 0.3 的發送端取代合成素材。
// T-14 完整鏈：`--out - --framed` 改寫到 stdout（每幀前加 4-byte 長度），
// 由 `str0m-sender --h264 -` 即時讀取送出；`--pattern` 另開一個畫條碼的視窗，
// 選它就能用既有的條碼分析量端到端延遲（畫出時刻記在 --draw-log）。
// `--source synthetic` 不走 Picker，直接把條碼畫面編碼送出，給沒人在場時自測用。
//
// 權限提示流程（規格要求的紀錄對象）全部寫進 log：
//   - 執行前後的 CGPreflightScreenCaptureAccess() 結果
//   - Picker 出現、使用者選取、串流啟動的時刻
//   - 是否出現 bypass 警示 → 這一項**必須由人眼觀察**，程式無法偵測，
//     所以 log 會明確印出「請人工確認」的提示（見 HUMAN_TODO H-07）
//
// 建置：spikes/mac-capture/build.sh（用 swiftc，不需要 Xcode）

import AppKit
import AVFoundation
import CoreMedia
import CoreVideo
import ScreenCaptureKit
import VideoToolbox

// MARK: - 參數

struct Options {
    var outPath = "artifacts/mac-capture.h264"
    var logPath = "logs/01-mac-capture.log"
    var durationSecs = 30.0
    var fps = 30
    var bitrate = 2_500_000
    var profile = "baseline"          // baseline | main
    // 裁切區域（視窗座標，points）。寬高為 0 表示不裁切。
    var cropX = 0.0, cropY = 0.0, cropW = 0.0, cropH = 0.0
    var outWidth = 1280, outHeight = 720
    var framed = false                // 每幀前加 4-byte big-endian 長度（給 str0m-sender --h264 -）
    var pattern = false               // 開條碼視窗（T-14 延遲量測）
    var drawLog = ""                  // 條碼視窗每次畫出的時刻（frame_idx,send_epoch_ms,is_keyframe,bytes）
    var source = "picker"             // picker | synthetic
}

func parseOptions() -> Options {
    var o = Options()
    let a = CommandLine.arguments
    var i = 1
    while i < a.count {
        let flag = a[i]
        func val() -> String {
            guard i + 1 < a.count else {
                FileHandle.standardError.write("參數 \(flag) 缺少值\n".data(using: .utf8)!)
                exit(2)
            }
            return a[i + 1]
        }
        switch flag {
        case "--out": o.outPath = val(); i += 2
        case "--log": o.logPath = val(); i += 2
        case "--duration": o.durationSecs = Double(val()) ?? 30; i += 2
        case "--fps": o.fps = Int(val()) ?? 30; i += 2
        case "--bitrate": o.bitrate = Int(val()) ?? 2_500_000; i += 2
        case "--profile": o.profile = val(); i += 2
        case "--crop":
            // 格式 x,y,w,h
            let p = val().split(separator: ",").compactMap { Double($0) }
            if p.count == 4 { o.cropX = p[0]; o.cropY = p[1]; o.cropW = p[2]; o.cropH = p[3] }
            i += 2
        case "--size":
            let p = val().split(separator: "x").compactMap { Int($0) }
            if p.count == 2 { o.outWidth = p[0]; o.outHeight = p[1] }
            i += 2
        case "--framed": o.framed = true; i += 1
        case "--pattern": o.pattern = true; i += 1
        case "--draw-log": o.drawLog = val(); i += 2
        case "--source": o.source = val(); i += 2
        case "-h", "--help":
            print("""
            用法: mac-capture [選項]
              --out PATH        H.264 輸出路徑（預設 artifacts/mac-capture.h264）
              --log PATH        log 路徑（預設 logs/01-mac-capture.log）
              --duration SEC    擷取秒數（預設 30）
              --fps N           目標 fps（預設 30）
              --bitrate BPS     平均位元率（預設 2500000）
              --profile P       baseline 或 main（預設 baseline）
              --crop x,y,w,h    裁切區域（視窗座標 points；省略 = 整個視窗）
              --size WxH        編碼輸出尺寸（預設 1280x720）
              --framed          每幀前加 4-byte 長度（--out - 寫到 stdout，接 str0m-sender --h264 -）
              --pattern         另開 640x360 points 條碼視窗，在 Picker 選它可量端到端延遲
              --draw-log PATH   條碼畫出時刻 CSV（分析器當成送出時刻）
              --source S        picker（預設）或 synthetic（不擷取，直接編碼條碼畫面）
            """)
            exit(0)
        default:
            FileHandle.standardError.write("未知參數: \(flag)\n".data(using: .utf8)!)
            exit(2)
        }
    }
    return o
}

// MARK: - Logger（同時寫檔與 stderr，代理讀檔判讀）

final class Logger {
    private let handle: FileHandle
    private let queue = DispatchQueue(label: "logger")
    private let startedAt = Date()

    init(path: String) {
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: path, contents: nil)
        handle = (try? FileHandle(forWritingTo: url)) ?? FileHandle.standardError
    }

    func log(_ msg: String) {
        let t = String(format: "%.3f", Date().timeIntervalSince(startedAt))
        let line = "[\(t)s] \(msg)\n"
        queue.sync {
            handle.write(line.data(using: .utf8)!)
            FileHandle.standardError.write(line.data(using: .utf8)!)
        }
    }

    func close() { queue.sync { try? handle.close() } }
}

// MARK: - H.264 編碼器（VideoToolbox）

final class H264Encoder {
    private var session: VTCompressionSession?
    private let out: FileHandle
    private let framed: Bool
    private let log: Logger
    private var wroteParameterSets = false
    private(set) var framesIn = 0
    private(set) var framesOut = 0
    private(set) var bytesOut = 0
    private(set) var keyframes = 0
    /// 每幀的編碼耗時（毫秒），用來量「編碼成本」
    private(set) var encodeMs: [Double] = []
    private var pendingStart: [Int64: CFAbsoluteTime] = [:]
    private let lock = NSLock()

    init(width: Int, height: Int, fps: Int, bitrate: Int, profile: String,
         outPath: String, framed: Bool, log: Logger) throws {
        self.log = log
        self.framed = framed

        if outPath == "-" {
            out = FileHandle.standardOutput
        } else {
            let url = URL(fileURLWithPath: outPath)
            try? FileManager.default.createDirectory(
                at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            FileManager.default.createFile(atPath: outPath, contents: nil)
            guard let h = try? FileHandle(forWritingTo: url) else {
                throw NSError(domain: "withmi", code: 1,
                              userInfo: [NSLocalizedDescriptionKey: "無法開啟輸出檔 \(outPath)"])
            }
            out = h
        }

        var s: VTCompressionSession?
        let status = VTCompressionSessionCreate(
            allocator: kCFAllocatorDefault,
            width: Int32(width), height: Int32(height),
            codecType: kCMVideoCodecType_H264,
            encoderSpecification: nil,
            imageBufferAttributes: nil,
            compressedDataAllocator: nil,
            outputCallback: nil, refcon: nil,
            compressionSessionOut: &s)
        guard status == noErr, let sess = s else {
            throw NSError(domain: "withmi", code: Int(status),
                          userInfo: [NSLocalizedDescriptionKey:
                            "VTCompressionSessionCreate 失敗 status=\(status)"])
        }
        self.session = sess

        func set(_ key: CFString, _ value: CFTypeRef, _ name: String) {
            let st = VTSessionSetProperty(sess, key: key, value: value)
            log.log("VTSessionSetProperty \(name) → status=\(st)")
        }

        // --- 規格要求的三個編碼條件 ---
        // 1) real-time
        set(kVTCompressionPropertyKey_RealTime, kCFBooleanTrue, "RealTime=true")
        // 2) 無 B-frame
        set(kVTCompressionPropertyKey_AllowFrameReordering, kCFBooleanFalse,
            "AllowFrameReordering=false (= 無 B-frame)")
        // 3) baseline 或 main profile
        let pl: CFString = (profile.lowercased() == "main")
            ? kVTProfileLevel_H264_Main_AutoLevel
            : kVTProfileLevel_H264_Baseline_AutoLevel
        set(kVTCompressionPropertyKey_ProfileLevel, pl, "ProfileLevel=\(profile)")

        set(kVTCompressionPropertyKey_AverageBitRate, bitrate as CFNumber,
            "AverageBitRate=\(bitrate)")
        set(kVTCompressionPropertyKey_MaxKeyFrameInterval, (fps * 2) as CFNumber,
            "MaxKeyFrameInterval=\(fps * 2)")
        set(kVTCompressionPropertyKey_ExpectedFrameRate, fps as CFNumber,
            "ExpectedFrameRate=\(fps)")
        // 低延遲：不要讓編碼器累積畫面
        set(kVTCompressionPropertyKey_MaxFrameDelayCount, 0 as CFNumber,
            "MaxFrameDelayCount=0")

        VTCompressionSessionPrepareToEncodeFrames(sess)

        // 記錄實際用到的是硬體還是軟體編碼器 —— 這是 0.1 的關鍵數據之一
        var usingHW: CFTypeRef?
        if VTSessionCopyProperty(sess,
                                 key: kVTCompressionPropertyKey_UsingHardwareAcceleratedVideoEncoder,
                                 allocator: kCFAllocatorDefault,
                                 valueOut: &usingHW) == noErr {
            log.log("UsingHardwareAcceleratedVideoEncoder = \(String(describing: usingHW))")
        } else {
            log.log("UsingHardwareAcceleratedVideoEncoder = 查詢失敗")
        }
    }

    func encode(_ pixelBuffer: CVPixelBuffer, pts: CMTime, duration: CMTime) {
        guard let sess = session else { return }
        lock.lock(); framesIn += 1; pendingStart[pts.value] = CFAbsoluteTimeGetCurrent(); lock.unlock()

        var flags = VTEncodeInfoFlags()
        let st = VTCompressionSessionEncodeFrame(
            sess, imageBuffer: pixelBuffer, presentationTimeStamp: pts, duration: duration,
            frameProperties: nil, infoFlagsOut: &flags
        ) { [weak self] status, _, sampleBuffer in
            guard let self = self else { return }
            guard status == noErr, let sb = sampleBuffer else {
                self.log.log("編碼回呼錯誤 status=\(status)")
                return
            }
            self.handleEncoded(sb)
        }
        if st != noErr { log.log("VTCompressionSessionEncodeFrame 失敗 status=\(st)") }
    }

    private func handleEncoded(_ sb: CMSampleBuffer) {
        let pts = CMSampleBufferGetPresentationTimeStamp(sb)
        lock.lock()
        if let s = pendingStart.removeValue(forKey: pts.value) {
            encodeMs.append((CFAbsoluteTimeGetCurrent() - s) * 1000)
        }
        lock.unlock()

        let isKey = !(CMSampleBufferGetSampleAttachmentsArray(sb, createIfNecessary: false)
            .flatMap { arr -> Bool? in
                guard CFArrayGetCount(arr) > 0 else { return nil }
                let d = unsafeBitCast(CFArrayGetValueAtIndex(arr, 0), to: CFDictionary.self)
                let dict = d as NSDictionary
                return dict[kCMSampleAttachmentKey_NotSync] as? Bool
            } ?? false)

        var data = Data()

        // 關鍵幀前面要插 SPS/PPS，否則接收端中途加入就解不出來
        if isKey, let fmt = CMSampleBufferGetFormatDescription(sb) {
            var count = 0
            CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                fmt, parameterSetIndex: 0, parameterSetPointerOut: nil,
                parameterSetSizeOut: nil, parameterSetCountOut: &count, nalUnitHeaderLengthOut: nil)
            for i in 0..<count {
                var ptr: UnsafePointer<UInt8>?
                var size = 0
                if CMVideoFormatDescriptionGetH264ParameterSetAtIndex(
                    fmt, parameterSetIndex: i, parameterSetPointerOut: &ptr,
                    parameterSetSizeOut: &size, parameterSetCountOut: nil,
                    nalUnitHeaderLengthOut: nil) == noErr, let p = ptr {
                    data.append(contentsOf: [0, 0, 0, 1])
                    data.append(p, count: size)
                }
            }
            if !wroteParameterSets {
                wroteParameterSets = true
                log.log("已寫出 \(count) 組參數集（SPS/PPS）")
            }
            keyframes += 1
        }

        // VideoToolbox 給的是 AVCC（4-byte 長度前綴），要轉成 Annex-B
        if let bb = CMSampleBufferGetDataBuffer(sb) {
            var len = 0
            var ptr: UnsafeMutablePointer<Int8>?
            if CMBlockBufferGetDataPointer(bb, atOffset: 0, lengthAtOffsetOut: nil,
                                           totalLengthOut: &len, dataPointerOut: &ptr) == noErr,
               let base = ptr {
                let bytes = UnsafeRawPointer(base).assumingMemoryBound(to: UInt8.self)
                var off = 0
                while off + 4 <= len {
                    let n = Int(bytes[off]) << 24 | Int(bytes[off + 1]) << 16
                          | Int(bytes[off + 2]) << 8 | Int(bytes[off + 3])
                    off += 4
                    guard n > 0, off + n <= len else { break }
                    data.append(contentsOf: [0, 0, 0, 1])
                    data.append(bytes + off, count: n)
                    off += n
                }
            }
        }

        if !data.isEmpty {
            if framed {
                let n = UInt32(data.count).bigEndian
                out.write(withUnsafeBytes(of: n) { Data($0) })
            }
            out.write(data)
            framesOut += 1
            bytesOut += data.count
        }
    }

    func finish() {
        if let sess = session {
            VTCompressionSessionCompleteFrames(sess, untilPresentationTimeStamp: .invalid)
            VTCompressionSessionInvalidate(sess)
            session = nil
        }
        try? out.close()
    }

    var encodeStats: (n: Int, median: Double, p95: Double, max: Double) {
        lock.lock(); let s = encodeMs.sorted(); lock.unlock()
        guard !s.isEmpty else { return (0, 0, 0, 0) }
        func q(_ p: Double) -> Double { s[min(s.count - 1, Int(Double(s.count - 1) * p))] }
        return (s.count, q(0.5), q(0.95), s[s.count - 1])
    }
}

// MARK: - 條碼測試畫面（T-14 延遲量測）
//
// 版面與 spikes/testsrc/src/main.rs、spikes/shared-web/barcode.js 一致（以 1280 寬為基準）：
// 26 格 × 44 px、x 從 8 起、y = 8..72；第 0 格白、第 1 格黑，第 2..25 格是 24-bit 幀序號（MSB first）。
// 視窗是 640×360 points 無邊框（有標題列的話擷取會含標題列、縮放後格子就對不上）。
// 原本 1280×720 points，在 1920×1080 的螢幕上太大，Wei 誤點成別的視窗（10-29）；Retina 下 640×360 points 正好 1280×720 像素，
// 畫面依寬度等比縮放（Pattern.draw），輸出仍是 1280×720，條碼版面不變。

enum Pattern {
    static let cells = 26
    static let cellW: CGFloat = 44, x0: CGFloat = 8, y0: CGFloat = 8, y1: CGFloat = 72

    /// ctx 原點在左上、y 向下
    static func draw(_ ctx: CGContext, idx: Int, size: CGSize) {
        ctx.saveGState()
        let k = size.width / 1280
        ctx.scaleBy(x: k, y: k)
        ctx.setFillColor(gray: 0.25, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: 1280, height: 720))
        // 移動的亮條：畫面每幀都有變化，編碼器與 SCK 才會持續出幀
        ctx.setFillColor(gray: 0.9, alpha: 1)
        ctx.fill(CGRect(x: CGFloat((idx * 8) % 1280), y: 100, width: 40, height: 620))
        ctx.setFillColor(gray: 0, alpha: 1)
        ctx.fill(CGRect(x: 0, y: 0, width: 1280, height: y1 + 4))
        ctx.setFillColor(gray: 1, alpha: 1)
        let code = idx & 0xFF_FFFF
        for i in 0..<cells {
            let on = i == 0 || (i >= 2 && (code >> (23 - (i - 2))) & 1 == 1)
            if on { ctx.fill(CGRect(x: x0 + CGFloat(i) * cellW, y: y0, width: cellW, height: y1 - y0)) }
        }
        ctx.restoreGState()
    }
}

/// 條碼畫出時刻，格式同 str0m-sender 的送出 CSV，分析器（scripts/lib/analyze.js）直接拿來對條碼
final class DrawLog {
    private let h: FileHandle?
    init(path: String) {
        guard !path.isEmpty else { h = nil; return }
        let url = URL(fileURLWithPath: path)
        try? FileManager.default.createDirectory(
            at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: path, contents: Data("frame_idx,send_epoch_ms,is_keyframe,bytes\n".utf8))
        h = try? FileHandle(forWritingTo: url)
        h?.seekToEndOfFile()
    }
    func mark(_ idx: Int) {
        let ms = Int64(Date().timeIntervalSince1970 * 1000)
        h?.write(Data("\(idx),\(ms),0,0\n".utf8))
    }
}

final class PatternView: NSView {
    var idx = 0
    var drawLog: DrawLog?
    override var isFlipped: Bool { true }
    override func draw(_ dirtyRect: NSRect) {
        guard let ctx = NSGraphicsContext.current?.cgContext else { return }
        Pattern.draw(ctx, idx: idx, size: bounds.size)
        drawLog?.mark(idx)
    }
}

/// --source synthetic：不擷取，直接把條碼畫面畫進 CVPixelBuffer 編碼。
/// 驗證「編碼 → stdout → str0m → 手機」這段，不需要有人點 Picker。
final class SyntheticSource {
    private let opts: Options
    private let log: Logger
    private let drawLog: DrawLog
    private var encoder: H264Encoder?
    private var timer: Timer?
    private var idx = 0
    private var started = CFAbsoluteTimeGetCurrent()

    init(opts: Options, log: Logger, drawLog: DrawLog) {
        self.opts = opts; self.log = log; self.drawLog = drawLog
    }

    func start() {
        do {
            encoder = try H264Encoder(
                width: opts.outWidth, height: opts.outHeight, fps: opts.fps,
                bitrate: opts.bitrate, profile: opts.profile,
                outPath: opts.outPath, framed: opts.framed, log: log)
        } catch {
            log.log("編碼器建立失敗: \(error.localizedDescription)")
            Logger.flushAndExit(log, code: 5)
            return
        }
        started = CFAbsoluteTimeGetCurrent()
        log.log("synthetic 來源開始 \(opts.outWidth)x\(opts.outHeight)@\(opts.fps)，\(opts.durationSecs) 秒")
        let t = Timer(timeInterval: 1.0 / Double(opts.fps), repeats: true) { [weak self] _ in self?.tick() }
        RunLoop.main.add(t, forMode: .common)
        timer = t
    }

    private func tick() {
        if CFAbsoluteTimeGetCurrent() - started >= opts.durationSecs { stop(); return }
        var pb: CVPixelBuffer?
        let attrs = [kCVPixelBufferIOSurfacePropertiesKey: [:]] as CFDictionary
        guard CVPixelBufferCreate(kCFAllocatorDefault, opts.outWidth, opts.outHeight,
                                  kCVPixelFormatType_32BGRA, attrs, &pb) == kCVReturnSuccess,
              let px = pb else { log.log("CVPixelBufferCreate 失敗"); return }
        CVPixelBufferLockBaseAddress(px, [])
        if let ctx = CGContext(data: CVPixelBufferGetBaseAddress(px),
                               width: opts.outWidth, height: opts.outHeight, bitsPerComponent: 8,
                               bytesPerRow: CVPixelBufferGetBytesPerRow(px),
                               space: CGColorSpace(name: CGColorSpace.sRGB)!,
                               bitmapInfo: CGImageAlphaInfo.premultipliedFirst.rawValue
                                         | CGBitmapInfo.byteOrder32Little.rawValue) {
            ctx.translateBy(x: 0, y: CGFloat(opts.outHeight))
            ctx.scaleBy(x: 1, y: -1)
            Pattern.draw(ctx, idx: idx, size: CGSize(width: opts.outWidth, height: opts.outHeight))
        }
        CVPixelBufferUnlockBaseAddress(px, [])
        drawLog.mark(idx)
        let ts = Int32(opts.fps)
        encoder?.encode(px, pts: CMTime(value: Int64(idx), timescale: ts), duration: CMTime(value: 1, timescale: ts))
        idx += 1
    }

    private func stop() {
        timer?.invalidate(); timer = nil
        guard let e = encoder else { return }
        e.finish()
        let st = e.encodeStats
        log.log("synthetic 結束：輸入 \(e.framesIn) 幀、輸出 \(e.framesOut) 幀、關鍵幀 \(e.keyframes)、"
              + "\(e.bytesOut) bytes、編碼中位數 \(String(format: "%.2f", st.median)) ms")
        Logger.flushAndExit(log, code: 0)
    }
}

// MARK: - 擷取

final class Capture: NSObject, SCStreamDelegate, SCStreamOutput, SCContentSharingPickerObserver {
    private let opts: Options
    private let log: Logger
    private var stream: SCStream?
    private var encoder: H264Encoder?
    private var frameIndex: Int64 = 0
    private var firstFrameAt: CFAbsoluteTime?
    private var droppedFrames = 0
    private let fpsTimescale: Int32

    init(opts: Options, log: Logger) {
        self.opts = opts
        self.log = log
        self.fpsTimescale = Int32(opts.fps)
        super.init()
    }

    func start() {
        log.log("=== 權限狀態（Picker 出現前）===")
        let pre = CGPreflightScreenCaptureAccess()
        log.log("CGPreflightScreenCaptureAccess() = \(pre)")
        if !pre {
            log.log("⚠️ 尚未取得螢幕錄製權限。系統會在串流啟動時彈出請求。")
            log.log("⚠️ 這需要人工點選 → 見 docs/HUMAN_TODO.md H-07")
        }

        // D-03：必須走 SCContentSharingPicker。
        // 刻意**不呼叫** SCShareableContent.getExcludingDesktopWindows 之類直接列舉視窗的 API ——
        // 那條路才是會觸發每月重新確認與 bypass 警示的路徑。
        let picker = SCContentSharingPicker.shared
        var cfg = SCContentSharingPickerConfiguration()
        // 只允許選單一視窗（規格要求「選取單一視窗」）
        cfg.allowedPickerModes = [.singleWindow]
        cfg.allowsChangingSelectedContent = true
        picker.configuration = cfg
        picker.add(self)
        picker.isActive = true

        log.log("=== 呼叫 SCContentSharingPicker.present() ===")
        log.log("👉 請在螢幕上選擇一個視窗。程式會等到你選完為止。")
        picker.present(using: .window)
    }

    /// 選錯視窗時重新叫出 Picker；選好後同一條串流改擷取新視窗（不重開、不重算時間）
    func reselect() {
        log.log("=== 重新選擇視窗：再次呼叫 SCContentSharingPicker.present() ===")
        let picker = SCContentSharingPicker.shared
        if let s = stream { picker.present(for: s, using: .window) } else { picker.present(using: .window) }
    }

    // MARK: SCContentSharingPickerObserver

    func contentSharingPicker(_ picker: SCContentSharingPicker,
                              didUpdateWith filter: SCContentFilter,
                              for stream: SCStream?) {
        log.log("=== Picker 回報已選取內容 ===")
        log.log("filter.contentRect = \(filter.contentRect)")
        log.log("filter.pointPixelScale = \(filter.pointPixelScale)")
        if let s = self.stream {
            s.updateContentFilter(filter) { [weak self] err in
                self?.log.log(err.map { "改擷取新視窗失敗: \($0.localizedDescription)" } ?? "已改擷取新選的視窗")
            }
            return
        }
        startStream(filter: filter)
    }

    func contentSharingPicker(_ picker: SCContentSharingPicker, didCancelFor stream: SCStream?) {
        // 重新選擇時按取消：維持原本的視窗繼續擷取
        if self.stream != nil { log.log("=== 重新選擇時取消，維持原視窗 ==="); return }
        log.log("=== 使用者取消了 Picker ===")
        log.log("結論：沒有取得擷取來源，無法進行量測。")
        Logger.flushAndExit(log, code: 3)
    }

    func contentSharingPickerStartDidFailWithError(_ error: Error) {
        log.log("=== Picker 啟動失敗 ===")
        log.log("error = \(error.localizedDescription)")
        Logger.flushAndExit(log, code: 4)
    }

    // MARK: 串流

    private func startStream(filter: SCContentFilter) {
        let cfg = SCStreamConfiguration()
        cfg.width = opts.outWidth
        cfg.height = opts.outHeight
        cfg.minimumFrameInterval = CMTime(value: 1, timescale: fpsTimescale)
        // 編碼器吃的 pixel format。420v = 4:2:0 bi-planar video range，與 H.264 最省轉換成本
        cfg.pixelFormat = kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange
        cfg.queueDepth = 5
        cfg.showsCursor = false
        cfg.scalesToFit = true

        // 規格要求的 sourceRect 裁切
        if opts.cropW > 0 && opts.cropH > 0 {
            cfg.sourceRect = CGRect(x: opts.cropX, y: opts.cropY,
                                    width: opts.cropW, height: opts.cropH)
            log.log("sourceRect 裁切 = \(cfg.sourceRect)")
        } else {
            log.log("sourceRect 未設定（擷取整個視窗）")
        }

        do {
            encoder = try H264Encoder(
                width: opts.outWidth, height: opts.outHeight, fps: opts.fps,
                bitrate: opts.bitrate, profile: opts.profile,
                outPath: opts.outPath, framed: opts.framed, log: log)
        } catch {
            log.log("編碼器建立失敗: \(error.localizedDescription)")
            Logger.flushAndExit(log, code: 5)
        }

        let s = SCStream(filter: filter, configuration: cfg, delegate: self)
        do {
            try s.addStreamOutput(self, type: .screen,
                                  sampleHandlerQueue: DispatchQueue(label: "capture"))
        } catch {
            log.log("addStreamOutput 失敗: \(error.localizedDescription)")
            Logger.flushAndExit(log, code: 6)
        }
        stream = s

        log.log("=== 啟動串流（若尚無螢幕錄製權限，系統現在會彈出請求）===")
        s.startCapture { [weak self] err in
            guard let self = self else { return }
            if let e = err {
                self.log.log("startCapture 失敗: \(e.localizedDescription)")
                self.log.log("post-attempt CGPreflightScreenCaptureAccess() = \(CGPreflightScreenCaptureAccess())")
                Logger.flushAndExit(self.log, code: 7)
            }
            self.log.log("串流已啟動。擷取 \(self.opts.durationSecs) 秒…")
            self.log.log("post-start CGPreflightScreenCaptureAccess() = \(CGPreflightScreenCaptureAccess())")

            DispatchQueue.main.asyncAfter(deadline: .now() + self.opts.durationSecs) {
                self.stop()
            }
        }
    }

    func stream(_ stream: SCStream, didOutputSampleBuffer sampleBuffer: CMSampleBuffer,
                of type: SCStreamOutputType) {
        guard type == .screen else { return }

        // SCStream 會送出「沒有變化」的 idle 幀，必須過濾掉，否則會把它們也編進去
        guard let attachments = CMSampleBufferGetSampleAttachmentsArray(
                sampleBuffer, createIfNecessary: false),
              CFArrayGetCount(attachments) > 0 else { return }
        let d = unsafeBitCast(CFArrayGetValueAtIndex(attachments, 0), to: CFDictionary.self)
        let dict = d as NSDictionary
        if let statusRaw = dict[SCStreamFrameInfo.status.rawValue as String] as? Int,
           let status = SCFrameStatus(rawValue: statusRaw) {
            if status != .complete {
                if status == .idle { return }
                droppedFrames += 1
                log.log("幀狀態非 complete: \(status.rawValue)")
                return
            }
        }

        guard let px = CMSampleBufferGetImageBuffer(sampleBuffer) else { return }

        if firstFrameAt == nil {
            firstFrameAt = CFAbsoluteTimeGetCurrent()
            log.log("收到第一幀：\(CVPixelBufferGetWidth(px))x\(CVPixelBufferGetHeight(px))")
        }

        let pts = CMTime(value: frameIndex, timescale: fpsTimescale)
        frameIndex += 1
        encoder?.encode(px, pts: pts, duration: CMTime(value: 1, timescale: fpsTimescale))
    }

    func stream(_ stream: SCStream, didStopWithError error: Error) {
        log.log("串流中止: \(error.localizedDescription)")
        stop()
    }

    func stop() {
        guard let s = stream else { Logger.flushAndExit(log, code: 0); return }
        stream = nil
        s.stopCapture { [weak self] _ in
            guard let self = self else { return }
            self.encoder?.finish()
            self.report()
            Logger.flushAndExit(self.log, code: 0)
        }
    }

    private func report() {
        guard let e = encoder else { return }
        let st = e.encodeStats
        let elapsed = firstFrameAt.map { CFAbsoluteTimeGetCurrent() - $0 } ?? 0
        log.log("")
        log.log("========== 0.1 擷取與編碼結果 ==========")
        log.log("擷取時長(s)           = \(String(format: "%.2f", elapsed))")
        log.log("進入編碼器的幀數       = \(e.framesIn)")
        log.log("編碼輸出的幀數         = \(e.framesOut)")
        log.log("關鍵幀數               = \(e.keyframes)")
        log.log("非 complete 丟棄幀數   = \(droppedFrames)")
        log.log("實際擷取 fps           = \(String(format: "%.2f", elapsed > 0 ? Double(e.framesIn) / elapsed : 0))")
        log.log("輸出位元組             = \(e.bytesOut)")
        log.log("實際位元率(bps)        = \(String(format: "%.0f", elapsed > 0 ? Double(e.bytesOut) * 8 / elapsed : 0))")
        log.log("每幀編碼耗時 中位數(ms) = \(String(format: "%.2f", st.median))")
        log.log("每幀編碼耗時 p95(ms)   = \(String(format: "%.2f", st.p95))")
        log.log("每幀編碼耗時 最大(ms)  = \(String(format: "%.2f", st.max))")
        log.log("輸出檔                 = \(opts.outPath)")
        log.log("")
        log.log("⚠️ 人工確認項目（程式無法偵測）：")
        log.log("   1. 從 Picker 選取之後，是否出現任何 bypass 警示或「正在錄製螢幕」的異常提示？")
        log.log("   2. 選單列的螢幕錄製指示燈行為是否正常？")
        log.log("   → 這兩項是 M0 門檻「macOS 擷取：經 Picker 選取後不出現 bypass 警示」的唯一判定依據")
        log.log("=========================================")
    }
}

extension Logger {
    static func flushAndExit(_ log: Logger, code: Int32) {
        log.log("結束 exit=\(code)")
        log.close()
        DispatchQueue.main.async { exit(code) }
    }
}

// MARK: - 進入點

let opts = parseOptions()
let logger = Logger(path: opts.logPath)
logger.log("WITHMI_P0_MAC_CAPTURE_START")
logger.log("macOS \(ProcessInfo.processInfo.operatingSystemVersionString)")
logger.log("opts out=\(opts.outPath) duration=\(opts.durationSecs) fps=\(opts.fps) "
         + "profile=\(opts.profile) bitrate=\(opts.bitrate) size=\(opts.outWidth)x\(opts.outHeight)")

let drawLog = DrawLog(path: opts.drawLog)
let app = NSApplication.shared

if opts.source == "synthetic" {
    app.setActivationPolicy(.accessory)
    let synthetic = SyntheticSource(opts: opts, log: logger, drawLog: drawLog)
    synthetic.start()
    app.run()
    exit(0)
}

// SCContentSharingPicker 需要一個有 run loop 的 App（它要顯示系統 UI）。
// 2026-10-28 實測：.accessory App 自動呼叫 present() 時 Picker 不會出現（App 不在前景，
// macOS 14 起也不能自己搶前景），所以改成一般 App 開一個小視窗，由使用者按鈕叫出 Picker。
app.setActivationPolicy(.regular)

let capture = Capture(opts: opts, log: logger)

/// 第一次按：叫出 Picker 開始擷取；之後按鈕改成「選錯了，重新選擇」（10-29 Wei 實測一直點錯視窗）
final class StartButtonTarget: NSObject {
    private var started = false
    @objc func clicked(_ sender: NSButton) {
        if started { capture.reselect(); return }
        started = true
        sender.title = "選錯了，重新選擇視窗"
        capture.start()
    }
}
let startTarget = StartButtonTarget()
let startWindow = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 360, height: 120),
                           styleMask: [.titled], backing: .buffered, defer: false)
startWindow.title = "With Mi P0 Capture"
let startButton = NSButton(title: "選擇要擷取的視窗", target: startTarget, action: #selector(StartButtonTarget.clicked(_:)))
startButton.frame = NSRect(x: 60, y: 40, width: 240, height: 40)
startButton.bezelStyle = .rounded
startWindow.contentView?.addSubview(startButton)
startWindow.center()
// 從終端機背景啟動時 App 不在前景，一般層級的視窗會被前景 App 蓋住、使用者看不到（10-29 實測）
startWindow.level = .floating

// --pattern：條碼視窗放在主螢幕左上，開始視窗移到它右邊，避免互相遮住
var patternTimer: Timer?
if opts.pattern, let screen = NSScreen.main {
    let vf = screen.visibleFrame
    let pw = NSWindow(contentRect: NSRect(x: vf.minX, y: vf.maxY - 360, width: 640, height: 360),
                      styleMask: [.borderless], backing: .buffered, defer: false)
    pw.title = "With Mi 條碼測試畫面"
    let pv = PatternView(frame: NSRect(x: 0, y: 0, width: 640, height: 360))
    pv.drawLog = drawLog
    pw.contentView = pv
    pw.level = .floating
    pw.orderFront(nil)
    startWindow.setFrameOrigin(NSPoint(x: vf.minX + 660, y: vf.maxY - 200))
    let t = Timer(timeInterval: 1.0 / Double(opts.fps), repeats: true) { _ in
        pv.idx += 1
        pv.needsDisplay = true
    }
    RunLoop.main.add(t, forMode: .common)
    patternTimer = t
    logger.log("條碼視窗已開（640x360 points）：在 Picker 選「With Mi 條碼測試畫面」")
}

startWindow.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
logger.log("等使用者按「選擇要擷取的視窗」")

// 保險：超過預定時間太多就自己收掉，不要掛在那裡等人
let hardLimit = opts.durationSecs + 300
DispatchQueue.main.asyncAfter(deadline: .now() + hardLimit) {
    logger.log("⏱ 超過硬性上限 \(hardLimit)s（可能是沒有人去點 Picker），結束")
    Logger.flushAndExit(logger, code: 8)
}

app.run()
