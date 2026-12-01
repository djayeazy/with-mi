/**
 * telemetry.js — 手機端內建遙測
 *
 * 規格要求每秒經 WebSocket 回傳：
 *   fps（getStats 的 framesDecoded / framesPerSecond）、jitter、掉幀、
 *   JS heap、電量、電池溫度
 *
 * 取得方式與已知限制（全部如實記錄，不假裝有數據）：
 *   fps          : RTCInboundRtpStreamStats.framesPerSecond（Chromium 有、WebKit 常缺）
 *                  → 另外自己用 framesDecoded 的差分算 fps，兩者都回報互相校驗
 *   jitter       : RTCInboundRtpStreamStats.jitter（秒）→ 轉成毫秒回報
 *   掉幀         : framesDropped（Chromium）+ packetsLost + framesReceived−framesDecoded
 *   JS heap      : performance.memory.usedJSHeapSize（**僅 Chromium 有**，iOS 一律 null）
 *   電量         : navigator.getBattery()（**Android WebView 有、iOS Safari/WKWebView 沒有**）
 *   電池溫度     : Web 沒有任何 API 可取得 → iOS 回 null；
 *                  Android 由原生層經 WithMiNative.deviceStatus() 提供（BatteryManager），
 *                  另外腳本端也會用 adb dumpsys battery 交叉驗證
 *
 * 語言層級：ES2020 上限。
 */
'use strict';

function Telemetry(pc, video, bridge, sampler, clock) {
  this.pc = pc;
  this.video = video;
  this.bridge = bridge;
  this.sampler = sampler;
  this.clock = clock;
  this.prev = null;
  this.battery = null;
  this.seq = 0;
  this.startedAt = Date.now();
  this._initBattery();
}

Telemetry.prototype._initBattery = function () {
  var self = this;
  if (navigator.getBattery) {
    navigator.getBattery().then(function (b) { self.battery = b; })
      .catch(function () { self.battery = null; });
  }
};

/**
 * 原生層提供的裝置狀態，補 Web 拿不到的電池溫度／thermal 狀態。
 *   Android：同步呼叫 WithMiNative.deviceStatus()
 *   iOS    ：WKWebView 無同步管道，原生每秒寫入 window.WithMiNativeStatus
 */
Telemetry.prototype._nativeStatus = function () {
  try {
    if (window.WithMiNative && typeof window.WithMiNative.deviceStatus === 'function') {
      return JSON.parse(window.WithMiNative.deviceStatus());
    }
    if (window.WithMiNativeStatus) return window.WithMiNativeStatus;
  } catch (e) { /* 原生層沒實作就算了 */ }
  return null;
};

/** 取一次 getStats 並回報一筆遙測。回傳 Promise。 */
Telemetry.prototype.tick = function () {
  var self = this;
  return this.pc.getStats().then(function (report) {
    var inbound = null, track = null, candPair = null;
    report.forEach(function (s) {
      if (s.type === 'inbound-rtp' && s.kind === 'video') inbound = s;
      else if (s.type === 'track' && s.kind === 'video') track = s;
      else if (s.type === 'candidate-pair' && s.state === 'succeeded' && s.nominated) candPair = s;
    });
    if (!inbound) {
      // 連線還沒帶影像時也要回報，才能在 log 中看出「什麼時候開始有畫面」
      self.bridge.send({
        type: 'telemetry', seq: ++self.seq, clientMs: Date.now(),
        clientMsServerAxis: self.clock ? self.clock.toServer(Date.now()) : null,
        haveInbound: false
      });
      return;
    }

    var now = inbound.timestamp;                  // DOMHighResTimeStamp（毫秒）
    var framesDecoded = inbound.framesDecoded || 0;
    var p = self.prev;
    var derivedFps = null;
    if (p && now > p.now) {
      derivedFps = (framesDecoded - p.framesDecoded) * 1000 / (now - p.now);
    }

    var msg = {
      type: 'telemetry',
      seq: ++self.seq,
      clientMs: Date.now(),
      clientMsServerAxis: self.clock ? self.clock.toServer(Date.now()) : null,
      uptimeMs: Date.now() - self.startedAt,
      haveInbound: true,

      // --- 影像 ---
      // framesPerSecond 由瀏覽器直接給（WebKit 常缺）；derivedFps 是我們自己差分算的
      fpsReported: typeof inbound.framesPerSecond === 'number' ? inbound.framesPerSecond : null,
      fpsDerived: derivedFps === null ? null : Math.round(derivedFps * 100) / 100,
      framesDecoded: framesDecoded,
      framesReceived: inbound.framesReceived != null ? inbound.framesReceived : null,
      framesDropped: inbound.framesDropped != null ? inbound.framesDropped : null,
      frameWidth: inbound.frameWidth || self.video.videoWidth || null,
      frameHeight: inbound.frameHeight || self.video.videoHeight || null,
      keyFramesDecoded: inbound.keyFramesDecoded != null ? inbound.keyFramesDecoded : null,
      decoderImplementation: inbound.decoderImplementation || null,
      // powerEfficientDecoder 可判斷是否走到硬體解碼，對舊手機的 fps 門檻很關鍵
      powerEfficientDecoder: inbound.powerEfficientDecoder != null ? inbound.powerEfficientDecoder : null,
      // T-17：WebKit 不給 decoderImplementation 時，至少用 codec 確認是 H.264
      codecMimeType: (function () {
        var c = inbound.codecId ? report.get(inbound.codecId) : null;
        return c && c.mimeType ? c.mimeType : null;
      })(),
      codecSdpFmtpLine: (function () {
        var c = inbound.codecId ? report.get(inbound.codecId) : null;
        return c && c.sdpFmtpLine ? c.sdpFmtpLine : null;
      })(),

      // --- 網路 ---
      jitterMs: inbound.jitter != null ? Math.round(inbound.jitter * 100000) / 100 : null,
      packetsReceived: inbound.packetsReceived != null ? inbound.packetsReceived : null,
      packetsLost: inbound.packetsLost != null ? inbound.packetsLost : null,
      nackCount: inbound.nackCount != null ? inbound.nackCount : null,
      pliCount: inbound.pliCount != null ? inbound.pliCount : null,
      freezeCount: inbound.freezeCount != null ? inbound.freezeCount : null,
      totalFreezesDuration: inbound.totalFreezesDuration != null ? inbound.totalFreezesDuration : null,
      jitterBufferDelay: inbound.jitterBufferDelay != null ? inbound.jitterBufferDelay : null,
      jitterBufferEmittedCount: inbound.jitterBufferEmittedCount != null ? inbound.jitterBufferEmittedCount : null,
      currentRoundTripTime: candPair && candPair.currentRoundTripTime != null ? candPair.currentRoundTripTime : null,
      availableIncomingBitrate: candPair && candPair.availableIncomingBitrate != null ? candPair.availableIncomingBitrate : null,

      // --- 裝置 ---
      // performance.memory 僅 Chromium 有；iOS 一律 null（如實回報，不猜）
      jsHeapUsed: (window.performance && performance.memory) ? performance.memory.usedJSHeapSize : null,
      jsHeapTotal: (window.performance && performance.memory) ? performance.memory.totalJSHeapSize : null,
      batteryLevel: self.battery ? self.battery.level : null,
      batteryCharging: self.battery ? self.battery.charging : null,

      // --- 條碼取樣統計（累計值，用來判斷延遲樣本的可信度）---
      barcodeStats: self.sampler ? self.sampler.getStats() : null
    };

    // 電池溫度只有原生層拿得到
    var ns = self._nativeStatus();
    if (ns) {
      msg.nativeBatteryTempC = ns.batteryTempC != null ? ns.batteryTempC : null;
      msg.nativeBatteryLevel = ns.batteryLevel != null ? ns.batteryLevel : null;
      msg.nativeThermalStatus = ns.thermalStatus != null ? ns.thermalStatus : null;
      // WKWebView 沒有 navigator.getBattery()，電量改用原生值
      if (msg.batteryLevel == null && ns.batteryLevel != null) {
        msg.batteryLevel = ns.batteryLevel;
        msg.batteryCharging = ns.batteryCharging != null ? ns.batteryCharging : null;
      }
    } else {
      msg.nativeBatteryTempC = null;
    }

    self.prev = { now: now, framesDecoded: framesDecoded };
    self.bridge.send(msg);
  }).catch(function (e) {
    console.error('[telemetry] getStats 失敗', e);
  });
};
