#!/usr/bin/env node
/**
 * analyze.js — 把原始 log 算成 M0 門檻需要的數據
 *
 * 輸入：
 *   logs/send-<runid>.csv    發送端每幀送出時刻（frame_idx,send_epoch_ms,is_keyframe,bytes）
 *   logs/recv-<runid>.jsonl  接收端遙測與條碼取樣
 *
 * 輸出（stdout 一份人可讀的報告 + 可選的 --json 機器可讀）：
 *   端到端延遲：中位數、p95、樣本數                → M0 門檻「≤ 150 ms」
 *   fps：10 分鐘平均（reported 與 derived 兩種）    → M0 門檻「≥ 15 fps」
 *   掉幀、jitter、freeze、packetsLost
 *   電池溫度與電量走勢
 *   條碼取樣成功率（延遲樣本可信度的直接指標）
 *
 * 延遲算法（見 PROJECT_STATE 的 D-08）：
 *   latency = barcode.displayMsServerAxis − send_epoch_ms[barcode.frameIdx]
 *   其中 displayMsServerAxis 已由接收端用 ping/pong 中位數校正到伺服器時間軸。
 *   但校正只在開頭做一次，之後手機時鐘會漂（實測 iPhone 每分鐘 ~4 ms，且會整段跳 ~80 ms）。
 *   所以判定改用只看 Mac 時鐘的保守上界：latencyMac = barcode.serverRecvMs − send_epoch_ms，
 *   多含一段 WebSocket 上行，但與跨裝置時鐘無關。校正後數字保留作參考。
 *   漂移指標：serverRecvMs − displayMsServerAxis（上行時間）首末分鐘中位數，正常應同為數 ms 的正值。
 *
 * 用法：
 *   node analyze.js --runid str0m-20261026-143000
 *   node analyze.js --send logs/send-x.csv --recv logs/recv-x.jsonl
 *   node analyze.js --selftest
 */
'use strict';
const fs = require('fs');
const path = require('path');

// ---------------- 統計小工具 ----------------
function quantile(sorted, q) {
  if (!sorted.length) return null;
  const pos = (sorted.length - 1) * q;
  const lo = Math.floor(pos), hi = Math.ceil(pos);
  if (lo === hi) return sorted[lo];
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo);
}
function stats(arr) {
  if (!arr.length) return { n: 0 };
  const s = arr.slice().sort((a, b) => a - b);
  const sum = s.reduce((a, b) => a + b, 0);
  return {
    n: s.length,
    min: s[0],
    max: s[s.length - 1],
    mean: sum / s.length,
    median: quantile(s, 0.5),
    p95: quantile(s, 0.95),
  };
}
const r1 = (v) => (v == null ? null : Math.round(v * 10) / 10);

// ---------------- 讀檔 ----------------
function readSendCsv(file) {
  const map = new Map(); // frame_idx → 所有送出時刻（依時間遞增）
  const txt = fs.readFileSync(file, 'utf8');
  const lines = txt.split('\n');
  let n = 0;
  for (let i = 1; i < lines.length; i++) {
    const L = lines[i].trim();
    if (!L) continue;
    const p = L.split(',');
    if (p.length < 2) continue;
    const idx = parseInt(p[0], 10), ms = parseInt(p[1], 10);
    if (!Number.isFinite(idx) || !Number.isFinite(ms)) continue;
    // --loop 時同一個 frame_idx 會出現多次；全部保留，
    // 配對時再取「顯示時刻之前最近的一次送出」（見 sendTimeBefore）。
    if (!map.has(idx)) map.set(idx, []);
    map.get(idx).push(ms);
    n++;
  }
  return { map, rows: n };
}

function readRecvJsonl(file) {
  const out = { telemetry: [], barcode: [], notes: [], hello: null, staleTelemetry: 0 };
  const txt = fs.readFileSync(file, 'utf8');
  for (const L of txt.split('\n')) {
    const s = L.trim();
    if (!s) continue;
    let o;
    try { o = JSON.parse(s); } catch (e) { continue; }
    // 伺服器收到時已晚 5 秒以上 = 上一輪頁面斷線期間排隊的舊樣本，不屬於本輪
    if ((o.kind === 'telemetry' || o.kind === 'barcode') && o.serverRecvMs && o.clientMsServerAxis
        && o.serverRecvMs - o.clientMsServerAxis > 5000) { out.staleTelemetry++; continue; }
    if (o.kind === 'telemetry') out.telemetry.push(o);
    else if (o.kind === 'barcode') out.barcode.push(o);
    else if (o.kind === 'note') out.notes.push(o);
  }
  return out;
}

// iOS 每輪都重啟 App，但舊頁面在被終止前仍可能連上本輪伺服器送出幾筆遙測。
// 以 uptimeMs 歸零切出頁面段落；整段在第一次送出之前就結束的，屬於上一輪，丟掉。
// 送出期間才出現的新段落（WebContent 重載）保留，照樣算成中斷。
function dropPrevPageSegments(recv, send) {
  let firstSend = Infinity;
  for (const times of send.map.values()) for (const t of times) if (t < firstSend) firstSend = t;
  if (!isFinite(firstSend)) return;
  const segs = [];
  for (const t of recv.telemetry) {
    const cur = segs[segs.length - 1];
    if (!cur || t.uptimeMs < cur[cur.length - 1].uptimeMs) segs.push([t]);
    else cur.push(t);
  }
  const keep = segs.filter((s) => !(s[s.length - 1].clientMsServerAxis < firstSend));
  recv.prevPageTelemetry = recv.telemetry.length - keep.flat().length;
  recv.telemetry = keep.flat();
}

// 接收端看到的畫面必然來自「顯示時刻之前最近的一次送出」。
// 不能取全程最後一次：循環播放時，第一輪顯示的幀會被配到最後一輪的送出時刻而變成負值。
function sendTimeBefore(times, displayMs) {
  let best = null;
  for (const t of times) {
    if (t <= displayMs) best = t;
    else break;
  }
  return best;
}

// ---------------- 分析 ----------------
function analyze(sendFile, recvFile) {
  const send = readSendCsv(sendFile);
  const recv = readRecvJsonl(recvFile);
  dropPrevPageSegments(recv, send);

  // --- 延遲 ---
  const lat = [];
  const latMac = [];
  let unmatched = 0;
  const uplink = [];
  // 同一次送出被取樣到第二次以上 = 畫面凍結（發送端停了或卡住），
  // 那不是延遲，只計數不納入統計，否則凍結越久「延遲」越大
  const seen = new Set();
  let repeats = 0;
  for (const b of recv.barcode) {
    const times = send.map.get(b.frameIdx);
    if (times == null) { unmatched++; continue; }
    const t = sendTimeBefore(times, b.displayMsServerAxis);
    if (t == null) { unmatched++; continue; }
    const key = `${b.frameIdx}@${t}`;
    if (seen.has(key)) { repeats++; continue; }
    seen.add(key);
    const d = b.displayMsServerAxis - t;
    // 負值或 > 10 秒一定是時鐘校正失敗或條碼誤讀，排除並單獨計數，
    // 不要讓它污染中位數（但一定要回報有多少筆被排除）
    if (d >= 0 && d < 10000) lat.push(d);
    else unmatched++;
    if (typeof b.serverRecvMs !== 'number') continue;
    const dm = b.serverRecvMs - t;
    if (dm >= 0 && dm < 10000) latMac.push(dm);
    uplink.push([b.serverRecvMs, b.serverRecvMs - b.displayMsServerAxis]);
  }
  const latency = stats(lat);
  const latencyMac = stats(latMac);
  const upT0 = uplink.length ? uplink[0][0] : 0, upT1 = uplink.length ? uplink[uplink.length - 1][0] : 0;
  const uplinkFirstMin = stats(uplink.filter(([ts]) => ts - upT0 < 60_000).map(([, u]) => u)).median ?? null;
  const uplinkLastMin = stats(uplink.filter(([ts]) => upT1 - ts < 60_000).map(([, u]) => u)).median ?? null;

  // --- fps ---
  const tel = recv.telemetry.filter((t) => t.haveInbound);
  const fpsRep = tel.map((t) => t.fpsReported).filter((v) => typeof v === 'number');
  const fpsDer = tel.map((t) => t.fpsDerived).filter((v) => typeof v === 'number');

  // 10 分鐘平均：門檻要求的是「10 分鐘平均 ≥ 15 fps」，
  // 所以取前 600 秒內的樣本（以 uptimeMs 為準），而不是全程平均。
  const in10min = tel.filter((t) => (t.uptimeMs || 0) <= 600_000);
  const fps10Rep = in10min.map((t) => t.fpsReported).filter((v) => typeof v === 'number');
  const fps10Der = in10min.map((t) => t.fpsDerived).filter((v) => typeof v === 'number');

  // --- 掉幀與網路 ---
  const last = tel.length ? tel[tel.length - 1] : null;
  const first = tel.length ? tel[0] : null;
  const framesDecoded = last && first ? (last.framesDecoded - first.framesDecoded) : null;
  const framesDropped = last && first && last.framesDropped != null && first.framesDropped != null
    ? last.framesDropped - first.framesDropped : null;
  const packetsLost = last && first && last.packetsLost != null && first.packetsLost != null
    ? last.packetsLost - first.packetsLost : null;

  const jitter = stats(tel.map((t) => t.jitterMs).filter((v) => typeof v === 'number'));

  // --- 裝置 ---
  const temps = tel.map((t) => t.nativeBatteryTempC).filter((v) => typeof v === 'number');
  const batt = tel.map((t) => t.batteryLevel).filter((v) => typeof v === 'number');
  const heap = tel.map((t) => t.jsHeapUsed).filter((v) => typeof v === 'number');
  // iOS ProcessInfo.thermalState：記錄每個等級的秒數、最高等級、第一次到達 serious 的時刻
  const THERMAL = ['nominal', 'fair', 'serious', 'critical'];
  const thermalCounts = {};
  let thermalMax = null, firstSeriousSec = null;
  for (const t of tel) {
    const st = t.nativeThermalStatus;
    if (typeof st !== 'string' || !THERMAL.includes(st)) continue;
    thermalCounts[st] = (thermalCounts[st] || 0) + 1;
    if (thermalMax == null || THERMAL.indexOf(st) > THERMAL.indexOf(thermalMax)) thermalMax = st;
    if (firstSeriousSec == null && THERMAL.indexOf(st) >= 2) firstSeriousSec = Math.round((t.uptimeMs || 0) / 1000);
  }

  // --- 條碼可信度 ---
  const bcStats = last && last.barcodeStats ? last.barcodeStats : null;

  return {
    files: { send: sendFile, recv: recvFile },
    send: { rows: send.rows, uniqueFrames: send.map.size },
    env: (recv.telemetry[0] || {}).ua || null,
    latencyMs: latency,
    latencyMacMs: latencyMac,
    uplinkFirstMin,
    uplinkLastMin,
    latencyExcluded: unmatched,
    latencyRepeats: repeats,
    fps: {
      reportedAll: stats(fpsRep),
      derivedAll: stats(fpsDer),
      reported10min: stats(fps10Rep),
      derived10min: stats(fps10Der),
    },
    frames: { decoded: framesDecoded, dropped: framesDropped, packetsLost },
    jitterMs: jitter,
    device: {
      batteryTempC: stats(temps),
      thermal: thermalMax == null ? null : { max: thermalMax, counts: thermalCounts, firstSeriousSec },
      batteryLevelFirst: batt.length ? batt[0] : null,
      batteryLevelLast: batt.length ? batt[batt.length - 1] : null,
      jsHeapUsedMB: heap.length
        ? { first: r1(heap[0] / 1048576), last: r1(heap[heap.length - 1] / 1048576),
            max: r1(Math.max(...heap) / 1048576) }
        : null,
    },
    barcodeSampling: bcStats,
    telemetrySamples: tel.length,
    decoderImplementation: last ? last.decoderImplementation : null,
    powerEfficientDecoder: last ? last.powerEfficientDecoder : null,
    notes: recv.notes.slice(-20).map((n) => n.text),
  };
}

function printReport(a) {
  const L = a.latencyMs, F = a.fps;
  const line = (k, v) => console.log('  ' + k.padEnd(34) + (v == null ? '(無數據)' : v));

  console.log('========== With Mi P0 量測分析 ==========');
  console.log('send log: ' + a.files.send);
  console.log('recv log: ' + a.files.recv);
  console.log('');

  console.log('【環境】');
  if (a.env) {
    line('userAgent', a.env.userAgent);
    line('origin', a.env.origin);
    line('isSecureContext', String(a.env.isSecureContext));
    line('hasRTCPeerConnection', String(a.env.hasRTCPeerConnection));
    line('screen', a.env.screen);
  } else {
    line('（接收端未回報環境）', null);
  }
  line('decoderImplementation', a.decoderImplementation);
  line('powerEfficientDecoder', String(a.powerEfficientDecoder));
  console.log('');

  console.log('【M0 門檻：區網端到端延遲 ≤ 150 ms（中位數）】');
  line('樣本數', L.n);
  line('中位數 (ms)', r1(L.median));
  line('p95 (ms)', r1(L.p95));
  line('最小 / 最大 (ms)', L.n ? `${r1(L.min)} / ${r1(L.max)}` : null);
  line('排除樣本數（對不到幀/異常值）', a.latencyExcluded);
  line('重複取樣同一幀（凍結，不計入）', a.latencyRepeats);
  const M = a.latencyMacMs || { n: 0 };
  line('Mac 時鐘延遲(含上行) 中位數/p95', M.n ? `${r1(M.median)} / ${r1(M.p95)}` : null);
  line('時鐘漂移：上行 首分鐘 → 末分鐘 (ms)', a.uplinkFirstMin == null ? null : `${r1(a.uplinkFirstMin)} → ${r1(a.uplinkLastMin)}`);
  // 跨裝置時鐘只在開頭校正一次，判定用 Mac 單一時鐘的保守上界；舊 log 沒有 serverRecvMs 才退回校正值
  const G = M.n ? M : L;
  if (G.n) {
    console.log('  判定: ' + (G.median <= 150 ? 'PASS ✅' : 'FAIL ❌') +
                `（${G === M ? 'Mac 時鐘' : ''}中位數 ${r1(G.median)} ms vs 門檻 150 ms）`);
  } else {
    console.log('  判定: 無數據，無法判定');
  }
  console.log('');

  console.log('【M0 門檻：最舊 Android 播放 720p，10 分鐘平均 ≥ 15 fps】');
  line('fpsReported 10 分鐘平均', r1(F.reported10min.mean));
  line('fpsDerived  10 分鐘平均', r1(F.derived10min.mean));
  line('fpsDerived  10 分鐘樣本數', F.derived10min.n);
  line('fpsDerived  全程平均', r1(F.derivedAll.mean));
  line('fpsDerived  最小值', r1(F.derivedAll.min));
  {
    // fpsReported 在 WebKit 常缺，所以以 derived 為主判定；
    // 兩者都有時應該相近，差太多就要在報告中註明。
    const v = F.derived10min.mean != null ? F.derived10min.mean : F.reported10min.mean;
    if (v == null) console.log('  判定: 無數據，無法判定');
    else console.log('  判定: ' + (v >= 15 ? 'PASS ✅' : 'FAIL ❌') + `（${v.toFixed(2)} fps vs 門檻 15 fps）`);
    if (F.reported10min.mean != null && F.derived10min.mean != null) {
      const diff = Math.abs(F.reported10min.mean - F.derived10min.mean);
      if (diff > 2) console.log(`  ⚠️ reported 與 derived 差距 ${r1(diff)} fps，需在報告中註明`);
    }
  }
  console.log('');

  console.log('【掉幀與網路】');
  line('framesDecoded（區間內）', a.frames.decoded);
  line('framesDropped（區間內）', a.frames.dropped);
  line('packetsLost（區間內）', a.frames.packetsLost);
  line('jitter 中位數 (ms)', r1(a.jitterMs.median));
  line('jitter p95 (ms)', r1(a.jitterMs.p95));
  console.log('');

  console.log('【裝置】');
  line('電池溫度 中位數 (°C)', r1(a.device.batteryTempC.median));
  line('電池溫度 最高 (°C)', r1(a.device.batteryTempC.max));
  if (a.device.thermal) {
    line('thermalState 各等級秒數', JSON.stringify(a.device.thermal.counts));
    line('thermalState 最高', a.device.thermal.max);
    line('首次到 serious 的時刻 (秒)', a.device.thermal.firstSeriousSec);
    console.log('  判定（30 分鐘不到 serious）: ' +
      (a.device.thermal.firstSeriousSec == null ? 'PASS ✅' : 'FAIL ❌'));
  }
  line('電量 起始 → 結束', a.device.batteryLevelFirst != null
    ? `${a.device.batteryLevelFirst} → ${a.device.batteryLevelLast}` : null);
  if (a.device.jsHeapUsedMB) {
    line('JS heap 起始/結束/最高 (MB)',
      `${a.device.jsHeapUsedMB.first} / ${a.device.jsHeapUsedMB.last} / ${a.device.jsHeapUsedMB.max}`);
  } else {
    line('JS heap', '(此平台無 performance.memory，iOS 預期如此)');
  }
  console.log('');

  console.log('【條碼取樣可信度】');
  if (a.barcodeSampling) {
    const b = a.barcodeSampling;
    line('嘗試 / 成功', `${b.attempts} / ${b.ok}`);
    line('成功率', b.attempts ? r1(b.ok * 100 / b.attempts) + '%' : null);
    line('同步標記失敗', b.syncFail);
    line('對比度不足', b.lowContrast);
    line('尺寸不符', b.tooSmall);
  } else {
    line('（無條碼統計）', null);
  }
  console.log('');
  line('遙測樣本數', a.telemetrySamples);
  if (a.notes.length) {
    console.log('');
    console.log('【接收端最後 20 則狀態】');
    for (const n of a.notes) console.log('  - ' + n);
  }
  console.log('========================================');
}

// ---------------- 自我測試 ----------------
// 用合成資料驗證統計與配對邏輯本身是對的 ——
// 不然「延遲中位數 120 ms」這個數字沒人知道該不該信。
function selftest() {
  const os = require('os');
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'withmi-an-'));
  const sf = path.join(tmp, 's.csv'), rf = path.join(tmp, 'r.jsonl');
  let fails = 0;
  const check = (c, m) => { console.log((c ? '  PASS  ' : '  FAIL  ') + m); if (!c) fails++; };

  // 構造：100 幀，每幀間隔 33 ms；延遲固定 100 ms，但其中 10 幀是 200 ms
  let s = 'frame_idx,send_epoch_ms,is_keyframe,bytes\n';
  const t0 = 1_700_000_000_000;
  for (let i = 0; i < 100; i++) s += `${i},${t0 + i * 33},0,5000\n`;
  fs.writeFileSync(sf, s);

  let r = '';
  for (let i = 0; i < 100; i++) {
    const d = i < 90 ? 100 : 200;
    r += JSON.stringify({ kind: 'barcode', frameIdx: i,
                          displayMsServerAxis: t0 + i * 33 + d }) + '\n';
  }
  // 一筆對不到的幀 + 一筆負延遲，都該被排除
  r += JSON.stringify({ kind: 'barcode', frameIdx: 9999, displayMsServerAxis: t0 }) + '\n';
  r += JSON.stringify({ kind: 'barcode', frameIdx: 5, displayMsServerAxis: t0 - 5000 }) + '\n';
  // 遙測：fps 固定 30，uptime 0..9 秒
  for (let i = 0; i < 10; i++) {
    r += JSON.stringify({ kind: 'telemetry', haveInbound: true, uptimeMs: i * 1000,
                          fpsReported: 30, fpsDerived: 30, framesDecoded: i * 30,
                          framesDropped: 0, packetsLost: 0, jitterMs: 5,
                          nativeBatteryTempC: 32 + i * 0.1, batteryLevel: 1 - i * 0.001,
                          barcodeStats: { attempts: 100, ok: 100, syncFail: 0,
                                          tooSmall: 0, lowContrast: 0 } }) + '\n';
  }
  fs.writeFileSync(rf, r);

  const a = analyze(sf, rf);
  console.log('analyze.js 自我測試');
  check(a.latencyMs.n === 100, `延遲樣本數應為 100（實際 ${a.latencyMs.n}）`);
  check(a.latencyExcluded === 2, `應排除 2 筆異常（實際 ${a.latencyExcluded}）`);
  check(a.latencyMs.median === 100, `中位數應為 100（實際 ${a.latencyMs.median}）`);
  check(a.latencyMs.p95 >= 190 && a.latencyMs.p95 <= 200,
        `p95 應落在 190–200（實際 ${a.latencyMs.p95}）`);
  check(a.fps.derived10min.mean === 30, `10 分鐘平均 fps 應為 30（實際 ${a.fps.derived10min.mean}）`);
  check(a.frames.decoded === 270, `framesDecoded 區間差應為 270（實際 ${a.frames.decoded}）`);
  check(a.send.uniqueFrames === 100, `送出幀數應為 100（實際 ${a.send.uniqueFrames}）`);
  check(a.device.thermal == null, '沒有 thermalState 時不輸出 thermal 區塊');
  check(r1(a.device.batteryTempC.max) === 32.9, `最高溫度應為 32.9（實際 ${r1(a.device.batteryTempC.max)}）`);

  // --loop 情境：同一幀序號送兩次，應取顯示時刻之前最近的一次
  let s2 = 'frame_idx,send_epoch_ms,is_keyframe,bytes\n0,1000,0,1\n0,5000,0,1\n';
  const sf2 = path.join(tmp, 's2.csv'), rf2 = path.join(tmp, 'r2.jsonl');
  fs.writeFileSync(sf2, s2);
  fs.writeFileSync(rf2, JSON.stringify({ kind: 'barcode', frameIdx: 0, displayMsServerAxis: 5120 }) + '\n');
  const a2 = analyze(sf2, rf2);
  check(a2.latencyMs.median === 120,
        `--loop 時應以最近一次送出時刻配對（預期 120，實際 ${a2.latencyMs.median}）`);

  // --loop 情境：第一輪顯示的幀不可配到第二輪的送出時刻
  fs.writeFileSync(rf2, JSON.stringify({ kind: 'barcode', frameIdx: 0, displayMsServerAxis: 1080 }) + '\n');
  const a3 = analyze(sf2, rf2);
  check(a3.latencyMs.median === 80 && a3.latencyExcluded === 0,
        `--loop 第一輪顯示應配第一輪送出（預期 80，實際 ${a3.latencyMs.median}，排除 ${a3.latencyExcluded}）`);

  // 凍結情境：同一次送出被取樣三次，只有第一次算延遲
  fs.writeFileSync(rf2, [5050, 5550, 6050].map((ms) =>
    JSON.stringify({ kind: 'barcode', frameIdx: 0, displayMsServerAxis: ms })).join('\n') + '\n');
  const a4 = analyze(sf2, rf2);
  check(a4.latencyMs.n === 1 && a4.latencyMs.median === 50 && a4.latencyRepeats === 2,
        `凍結時只取第一次取樣（預期 n=1 中位數 50 重複 2，實際 n=${a4.latencyMs.n} 中位數 ${a4.latencyMs.median} 重複 ${a4.latencyRepeats}）`);

  // thermalState：nominal 2 秒 → fair 1 秒 → serious 1 秒（第 3 秒到達）
  fs.writeFileSync(rf2, ['nominal', 'nominal', 'fair', 'serious'].map((st, i) =>
    JSON.stringify({ kind: 'telemetry', haveInbound: true, uptimeMs: i * 1000, nativeThermalStatus: st })).join('\n') + '\n');
  const a5 = analyze(sf2, rf2);
  check(a5.device.thermal && a5.device.thermal.max === 'serious' && a5.device.thermal.firstSeriousSec === 3 &&
        a5.device.thermal.counts.nominal === 2,
        `thermalState 統計（預期最高 serious、第 3 秒到達，實際 ${JSON.stringify(a5.device.thermal)}）`);

  fs.rmSync(tmp, { recursive: true, force: true });
  console.log(fails === 0 ? 'WITHMI_P0_ANALYZE_SELFTEST_PASS' : `WITHMI_P0_ANALYZE_SELFTEST_FAIL failures=${fails}`);
  process.exit(fails === 0 ? 0 : 1);
}

// ---------------- 進入點 ----------------
function main() {
  const v = process.argv.slice(2);
  if (v.includes('--selftest')) return selftest();

  let sendFile = null, recvFile = null, runid = null, asJson = false;
  for (let i = 0; i < v.length; i++) {
    if (v[i] === '--send') sendFile = v[++i];
    else if (v[i] === '--recv') recvFile = v[++i];
    else if (v[i] === '--runid') runid = v[++i];
    else if (v[i] === '--json') asJson = true;
  }
  const logs = path.join(__dirname, '..', '..', 'logs');
  if (runid) {
    sendFile = sendFile || path.join(logs, `send-${runid}.csv`);
    recvFile = recvFile || path.join(logs, `recv-${runid}.jsonl`);
  }
  if (!sendFile || !recvFile) {
    console.error('用法: node analyze.js --runid NAME | --send CSV --recv JSONL | --selftest');
    process.exit(2);
  }
  for (const f of [sendFile, recvFile]) {
    if (!fs.existsSync(f)) { console.error('找不到檔案: ' + f); process.exit(1); }
  }
  const a = analyze(sendFile, recvFile);
  if (asJson) console.log(JSON.stringify(a, null, 2));
  else printReport(a);
}
main();
