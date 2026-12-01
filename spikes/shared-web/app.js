/**
 * app.js — 接收端主程式（0.4 手機端最小殼的網頁部分）
 *
 * 流程：
 *   1. 經 bridge 連上信令（Android/iOS 走原生橋接，桌機走 WebSocket）
 *   2. 時鐘校正（ping/pong × 20，取中位數）
 *   3. 收 sender 的 offer → 建 RTCPeerConnection（recvonly）→ 回 answer
 *   4. 播放 → 每秒回報遙測、每 500 ms 讀一次條碼回報延遲樣本
 *
 * 本頁刻意不做任何 UX：P0 只要數據。
 * 語言層級：ES2020 上限（Android 7 凍結版 WebView，Chromium 119）。
 */
'use strict';

var bridge = new Bridge();
var sampler = new BarcodeSampler();
var clock = new ClockSync(bridge, 20);
var pc = null;
var telemetry = null;
var video = null;
var barcodeTimer = null;
var telemetryTimer = null;
var runid = null;

function setStatus(text) {
  var el = document.getElementById('status');
  if (el) el.textContent = text;
  console.log('[app] ' + text);
}

function appendLog(text) {
  var el = document.getElementById('log');
  if (!el) return;
  // 只留最後 40 行，長時間測試時不要讓 DOM 無限成長（會污染 JS heap 數據）
  var lines = (el.textContent + '\n' + text).split('\n');
  if (lines.length > 40) lines = lines.slice(lines.length - 40);
  el.textContent = lines.join('\n');
}

/** 建立 RTCPeerConnection 並處理 offer。 */
function handleOffer(msg) {
  if (pc) {
    console.warn('[app] 已有連線，先關閉舊的');
    try { pc.close(); } catch (e) { /* 已關閉 */ }
  }

  // P0 全程在同一個區網，不需要 STUN/TURN；留空 iceServers 可省掉一次外網往返
  pc = new RTCPeerConnection({ iceServers: [], bundlePolicy: 'max-bundle' });

  pc.ontrack = function (ev) {
    setStatus('收到影像軌');
    video.srcObject = ev.streams[0];
    var p = video.play();
    // Android WebView 在沒有使用者手勢時會拒絕播放；muted + playsinline 已設定，
    // 但仍要把失敗如實回報，否則會被誤判為「連線成功但沒畫面」
    if (p && p.catch) {
      p.catch(function (e) {
        setStatus('video.play() 被拒絕: ' + e.name);
        bridge.send({ type: 'note', text: 'video.play() rejected: ' + e.name + ' ' + e.message });
      });
    }
  };

  pc.onicecandidate = function (ev) {
    if (ev.candidate) {
      bridge.send({ type: 'candidate', candidate: ev.candidate.candidate,
                    sdpMid: ev.candidate.sdpMid, sdpMLineIndex: ev.candidate.sdpMLineIndex });
    }
  };

  pc.oniceconnectionstatechange = function () {
    appendLog('ice: ' + pc.iceConnectionState);
    bridge.send({ type: 'note', text: 'iceConnectionState=' + pc.iceConnectionState });
  };
  pc.onconnectionstatechange = function () {
    appendLog('conn: ' + pc.connectionState);
    bridge.send({ type: 'note', text: 'connectionState=' + pc.connectionState });
    if (pc.connectionState === 'connected') startMeasuring();
  };

  pc.setRemoteDescription({ type: 'offer', sdp: msg.sdp })
    .then(function () { return pc.createAnswer(); })
    .then(function (answer) { return pc.setLocalDescription(answer).then(function () { return answer; }); })
    .then(function (answer) {
      bridge.send({ type: 'answer', sdp: pc.localDescription.sdp });
      setStatus('已回覆 answer，等待媒體');
    })
    .catch(function (e) {
      setStatus('協商失敗: ' + e.name + ' ' + e.message);
      bridge.send({ type: 'note', text: 'negotiation failed: ' + e.name + ' ' + e.message });
    });
}

/** 開始量測：每秒遙測、每 500 ms（2 Hz）條碼取樣。 */
function startMeasuring() {
  if (telemetryTimer) return;  // 連線狀態可能重複進到 connected

  telemetry = new Telemetry(pc, video, bridge, sampler, clock);
  telemetryTimer = setInterval(function () { telemetry.tick(); }, 1000);

  // 2 Hz —— 刻意不每幀取樣：Android 7 的 WebView 每幀讀 canvas 像素會
  // 自己把 fps 壓下去，污染「最舊 Android 播放 720p ≥ 15 fps」這一項門檻。
  // 2 Hz × 10 分鐘 = 1200 樣本，算中位數與 p95 綽綽有餘（見 D-08）。
  barcodeTimer = setInterval(function () {
    var r = sampler.sample(video);
    if (!r) return;
    var localMs = Date.now();
    bridge.send({
      type: 'barcode',
      frameIdx: r.frameIdx,
      contrast: r.contrast,
      // 顯示時刻換算到伺服器（＝發送端）時間軸，分析腳本才能直接相減
      displayMsServerAxis: clock.toServer(localMs),
      displayMsLocal: localMs,
      clockOffsetMs: clock.offset,
      clockRttMedianMs: clock.medianRtt != null ? clock.medianRtt : null
    });
  }, 500);

  setStatus('量測中（遙測 1 Hz、條碼 2 Hz）');
}

function onMessage(msg) {
  if (clock.handle(msg)) return;   // pong 先吃掉

  switch (msg.type) {
    case 'hello-ack':
      runid = msg.runid;
      setStatus('信令已連上 runid=' + runid + '，開始時鐘校正');
      clock.start();
      return;
    case 'offer':
      setStatus('收到 offer');
      handleOffer(msg);
      return;
    case 'candidate':
      if (pc) {
        pc.addIceCandidate({ candidate: msg.candidate, sdpMid: msg.sdpMid,
                             sdpMLineIndex: msg.sdpMLineIndex })
          .catch(function (e) { console.warn('[app] addIceCandidate 失敗', e); });
      }
      return;
    case 'peer-ready':
      return;
    default:
      console.log('[app] 未處理訊息', msg.type);
  }
}

function main() {
  video = document.getElementById('v');
  bridge.onmessage = onMessage;

  bridge.onopen = function () {
    bridge.send({
      type: 'hello',
      role: 'receiver',
      ua: {
        userAgent: navigator.userAgent,
        platform: navigator.platform,
        // 這兩個決定了「頁面是不是 secure context」，是 D-06 能否成立的直接證據
        origin: location.origin,
        isSecureContext: window.isSecureContext === true,
        hasRTCPeerConnection: typeof RTCPeerConnection === 'function',
        deviceMemoryGB: navigator.deviceMemory != null ? navigator.deviceMemory : null,
        hardwareConcurrency: navigator.hardwareConcurrency || null,
        screen: screen.width + 'x' + screen.height + '@' + (window.devicePixelRatio || 1)
      }
    });
  };

  // 先把最關鍵的環境判定寫到畫面上，萬一連不上信令也看得到
  var env = 'secureContext=' + (window.isSecureContext === true) +
            ' RTCPeerConnection=' + (typeof RTCPeerConnection === 'function') +
            ' origin=' + location.origin;
  appendLog(env);
  console.log('[app] ' + env);

  if (typeof RTCPeerConnection !== 'function') {
    setStatus('致命：此 WebView 沒有 RTCPeerConnection（secureContext=' +
              (window.isSecureContext === true) + '）');
    // 仍然連上信令，把這個結果回報給伺服器 —— 這本身就是 M0 門檻的數據
  }

  // 桌機模式才需要 wsUrl；手機走原生橋接時這個參數會被忽略
  var wsUrl = (location.protocol === 'https:' ? 'wss://' : 'ws://') +
              (location.host || 'localhost:8080') + '/ws';
  bridge.connect(wsUrl);
  setStatus('連線中（transport=' + bridge.kind + '）');
}

if (document.readyState === 'loading') {
  document.addEventListener('DOMContentLoaded', main);
} else {
  main();
}
