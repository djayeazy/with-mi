/**
 * bridge.js — 信令傳輸抽象層
 *
 * 【這一層為什麼存在 —— 重要的 P0 發現】
 * 依 D-06，手機端網頁必須從 App 內打包資源載入才能取得 secure context
 * （Android 用 WebViewAssetLoader 的 https://appassets.androidplatform.net，
 *   iOS 用 loadFileURL 或自訂 scheme），否則 RTCPeerConnection 不可用。
 *
 * 但頁面一旦是 https:// 來源，從頁面直接開 ws://192.168.x.x 的連線會被
 * Chromium 當成 mixed content 擋掉，而 WebSocket 的 mixed content 無法用
 * setMixedContentMode(MIXED_CONTENT_ALWAYS_ALLOW) 放行。
 * 也就是「secure context」與「連得到區網的明文 WebSocket」直接衝突。
 *
 * 解法（本專案採用）：**信令不走網頁，改走原生橋接**。
 * 網頁把信令訊息交給原生層，由原生層（Kotlin / Swift）去開 WebSocket。
 * 這樣完全避開 mixed content，而且 iOS 與 Android 用同一套網頁。
 *
 * 三種傳輸自動偵測：
 *   1. Android：window.WithMiNative（addJavascriptInterface 注入）
 *   2. iOS    ：window.webkit.messageHandlers.withmi（WKScriptMessageHandler）
 *   3. 桌機開發：直接用 WebSocket（頁面由 signaling/server.js 以 http:// 提供，
 *                http://localhost 本身就是 secure context，所以桌機沒有這個問題）
 *
 * 原生層收到的訊息要原封不動轉給伺服器；伺服器回來的訊息則呼叫
 * window.WithMiBridge._deliver(jsonText)。
 *
 * 語言層級：ES2020 上限。
 */
'use strict';

function Bridge() {
  this.kind = null;
  this.onmessage = null;
  this.onopen = null;
  this.ws = null;
  this._queue = [];
  this._open = false;
}

/** 偵測並建立傳輸。wsUrl 僅在桌機 WebSocket 模式下使用。 */
Bridge.prototype.connect = function (wsUrl) {
  var self = this;
  // 讓原生層有地方把訊息送回來
  window.WithMiBridge = {
    _deliver: function (jsonText) {
      try {
        var msg = JSON.parse(jsonText);
        if (self.onmessage) self.onmessage(msg);
      } catch (e) {
        console.error('[bridge] 原生層傳來的訊息無法解析', e);
      }
    },
    _opened: function () {
      self._open = true;
      self._flush();
      if (self.onopen) self.onopen();
    }
  };

  if (window.WithMiNative && typeof window.WithMiNative.send === 'function') {
    this.kind = 'android-native';
    console.log('[bridge] 使用 Android 原生橋接');
    // 原生層已經連上時會主動呼叫 _opened()；為保險起見也主動問一次
    if (typeof window.WithMiNative.isConnected === 'function' && window.WithMiNative.isConnected()) {
      window.WithMiBridge._opened();
    }
    return;
  }

  if (window.webkit && window.webkit.messageHandlers && window.webkit.messageHandlers.withmi) {
    this.kind = 'ios-native';
    console.log('[bridge] 使用 iOS 原生橋接');
    // iOS 端在 WebSocket 連上後會 evaluateJavaScript("WithMiBridge._opened()")
    return;
  }

  this.kind = 'websocket';
  console.log('[bridge] 使用桌機 WebSocket:', wsUrl);
  this.ws = new WebSocket(wsUrl);
  this.ws.onopen = function () { window.WithMiBridge._opened(); };
  this.ws.onmessage = function (ev) { window.WithMiBridge._deliver(ev.data); };
  this.ws.onclose = function () { self._open = false; console.warn('[bridge] WebSocket 關閉'); };
  this.ws.onerror = function (e) { console.error('[bridge] WebSocket 錯誤', e); };
};

Bridge.prototype.send = function (obj) {
  var text = JSON.stringify(obj);
  if (!this._open) { this._queue.push(text); return; }
  this._write(text);
};

Bridge.prototype._write = function (text) {
  try {
    if (this.kind === 'android-native') window.WithMiNative.send(text);
    else if (this.kind === 'ios-native') window.webkit.messageHandlers.withmi.postMessage(text);
    else if (this.ws && this.ws.readyState === 1) this.ws.send(text);
    else this._queue.push(text);
  } catch (e) {
    console.error('[bridge] 送出失敗', e);
  }
};

Bridge.prototype._flush = function () {
  while (this._queue.length) this._write(this._queue.shift());
};

/**
 * 時鐘校正：WS ping/pong 取 20 次中位數（規格要求）。
 * offset = ((t2 - t1) + (t2 - t3)) / 2，其中
 *   t1 = 本機送出、t2 = 伺服器回覆時刻、t3 = 本機收到
 * 回傳 offset（毫秒）：本機時鐘 + offset ≈ 伺服器時鐘。
 */
function ClockSync(bridge, samples) {
  this.bridge = bridge;
  this.target = samples || 20;
  this.offsets = [];
  this.rtts = [];
  this.pending = {};
  this.seq = 0;
  this.offset = 0;
  this.done = false;
  this.onresult = null;
}

ClockSync.prototype.handle = function (msg) {
  if (msg.type !== 'pong') return false;
  var t3 = Date.now();
  var t1 = msg.t1, t2 = msg.t2;
  this.offsets.push(((t2 - t1) + (t2 - t3)) / 2);
  this.rtts.push(t3 - t1);
  if (this.offsets.length >= this.target && !this.done) {
    this.done = true;
    var sorted = this.offsets.slice().sort(function (a, b) { return a - b; });
    var rsorted = this.rtts.slice().sort(function (a, b) { return a - b; });
    this.offset = sorted[Math.floor(sorted.length / 2)];
    this.medianRtt = rsorted[Math.floor(rsorted.length / 2)];
    console.log('[clocksync] offset=' + this.offset.toFixed(1) + 'ms rtt_median=' +
                this.medianRtt + 'ms n=' + this.offsets.length);
    if (this.onresult) this.onresult(this);
  }
  return true;
};

/** 開始校正：每 100 ms 送一次 ping，直到收滿樣本。 */
ClockSync.prototype.start = function () {
  var self = this;
  var timer = setInterval(function () {
    if (self.done) { clearInterval(timer); return; }
    self.seq++;
    self.bridge.send({ type: 'ping', t1: Date.now(), seq: self.seq });
    // 保險：送出數明顯超過目標還沒收滿，就不要無限送下去
    if (self.seq > self.target * 5) {
      clearInterval(timer);
      console.warn('[clocksync] 樣本不足就收尾，n=' + self.offsets.length);
      if (self.offsets.length) {
        var s = self.offsets.slice().sort(function (a, b) { return a - b; });
        self.offset = s[Math.floor(s.length / 2)];
      }
      self.done = true;
      if (self.onresult) self.onresult(self);
    }
  }, 100);
};

/** 本機時間 → 伺服器（＝發送端）時間軸 */
ClockSync.prototype.toServer = function (localMs) {
  return localMs + this.offset;
};
