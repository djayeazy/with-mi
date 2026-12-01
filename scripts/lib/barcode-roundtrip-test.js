#!/usr/bin/env node
/**
 * 條碼編解碼往返測試
 *
 * 這支測試回答一個 M0 必須確定的問題：
 *   「幀序號條碼經過 H.264 壓縮再解碼之後，還讀得回正確的值嗎？」
 * 如果答案是否，整個延遲量測方法（D-08）就不成立。
 *
 * 兩階段：
 *   階段 1（純邏輯）：用 JS 重做一份與 Rust 端相同的產生器，
 *                     再用與 barcode.js 相同的取樣規則解回來，驗證版面與位元打包一致。
 *   階段 2（實際壓縮）：把產生的 raw I420 餵給 ffmpeg 編 H.264（baseline、無 B-frame），
 *                     再解回 rawvideo，逐幀驗證條碼值。ffmpeg 不存在時自動跳過。
 *
 * 這支測試刻意用 Node 寫（而不是 Rust / Go）：它要能在任何環境跑，
 * 包含沒有 Rust/Go 工具鏈的地方。
 */
'use strict';
const { execFileSync, spawnSync } = require('child_process');
const fs = require('fs');
const os = require('os');
const path = require('path');

const Y_WHITE = 235, Y_BLACK = 16, CHROMA = 128;
const CELLS = 26, CODE_BITS = 24;

let failures = 0;
function check(cond, msg) {
  if (cond) { console.log('  PASS  ' + msg); }
  else { console.log('  FAIL  ' + msg); failures++; }
}

/** 與 Rust BarcodeLayout::for_width / barcode.js layoutForWidth 完全相同的公式 */
function layoutForWidth(width) {
  const scale = width / 1280;
  const cellW = Math.max(Math.floor(44 * scale), 8);
  const x0 = Math.max(Math.floor(8 * scale), 2);
  const y0 = Math.max(Math.floor(8 * scale), 2);
  const y1 = Math.max(Math.floor(72 * scale), y0 + 8);
  return {
    cellW, x0, y0, y1,
    sampleY: Math.floor((y0 + y1) / 2),
    sampleX: (i) => x0 + i * cellW + Math.floor(cellW / 2),
    fits: x0 + CELLS * cellW <= width,
  };
}

/** 產生一幀 I420（與 Rust 端同規則）。回傳 Buffer。 */
function makeFrame(w, h, idx) {
  const L = layoutForWidth(w);
  const ySize = w * h, cSize = (w / 2) * (h / 2);
  const buf = Buffer.alloc(ySize + 2 * cSize);
  buf.fill(CHROMA, ySize); // 色度平面中性

  // 底圖（條碼區以下）
  const bgTop = L.y1 + 4;
  for (let y = bgTop; y < h; y++) {
    const band = Math.floor((y - bgTop) / 40) % 2;
    const base = band === 0 ? 60 : 90;
    for (let x = 0; x < w; x++) {
      buf[y * w + x] = Math.min(255, base + Math.floor(x * 40 / w));
    }
  }
  // 移動條
  const barW = Math.min(24, Math.floor(w / 16));
  const barX = (idx * 7) % (w - barW);
  for (let y = bgTop; y < h; y++) {
    for (let x = barX; x < barX + barW; x++) buf[y * w + x] = Y_WHITE;
  }
  // 條碼區：先全黑
  for (let y = L.y0; y < L.y1; y++) {
    buf.fill(Y_BLACK, y * w + L.x0, y * w + L.x0 + CELLS * L.cellW);
  }
  const code = idx & 0x00ffffff;
  for (let i = 0; i < CELLS; i++) {
    let on;
    if (i === 0) on = true;
    else if (i === 1) on = false;
    else on = ((code >>> (23 - (i - 2))) & 1) === 1;
    if (on) {
      const xs = L.x0 + i * L.cellW, xe = xs + L.cellW;
      for (let y = L.y0; y < L.y1; y++) buf.fill(Y_WHITE, y * w + xs, y * w + xe);
    }
  }
  return buf;
}

/**
 * 從 I420 的 Y 平面解回幀序號。
 * 取樣與門檻邏輯與 barcode.js 的 BarcodeSampler.sample 一致
 * （barcode.js 走 RGBA canvas，灰階畫面下 BT.601 亮度 ≈ Y 值，故等價）。
 */
function decodeFrame(yPlane, w, h) {
  const L = layoutForWidth(w);
  if (!L.fits) return { err: 'layout-too-small' };
  const row = L.sampleY * w;
  const lum = [];
  let min = 255, max = 0;
  for (let i = 0; i < CELLS; i++) {
    const v = yPlane[row + L.sampleX(i)];
    lum.push(v);
    if (v < min) min = v;
    if (v > max) max = v;
  }
  const contrast = max - min;
  if (contrast < 60) return { err: 'low-contrast', contrast };
  const th = (max + min) / 2;
  if (!(lum[0] > th)) return { err: 'sync0', contrast };
  if (!(lum[1] <= th)) return { err: 'sync1', contrast };
  let code = 0;
  for (let k = 0; k < CODE_BITS; k++) code = code * 2 + (lum[2 + k] > th ? 1 : 0);
  return { frameIdx: code, contrast };
}

// ---------------- 階段 1：純邏輯 ----------------
console.log('WITHMI_P0_BARCODE_TEST_START');
console.log('');
console.log('階段 1：純邏輯往返（無壓縮）');

for (const [w, h] of [[1280, 720], [854, 480]]) {
  const L = layoutForWidth(w);
  check(L.fits, `${w}x${h} 版面放得下 26 格（x0=${L.x0} cellW=${L.cellW} 需要 ${L.x0 + CELLS * L.cellW} ≤ ${w}）`);

  // 涵蓋邊界值：0、1、各 bit 位、最大值
  const cases = [0, 1, 2, 29, 30, 899, 54000 - 1, 0x55_55_55, 0xaa_aa_aa, 0xff_ff_ff];
  let allOk = true;
  for (const idx of cases) {
    const f = makeFrame(w, h, idx);
    const d = decodeFrame(f, w, h);
    if (d.frameIdx !== idx) {
      console.log(`        idx=${idx} → 解回 ${JSON.stringify(d)}`);
      allOk = false;
    }
  }
  check(allOk, `${w}x${h} 邊界值全部正確往返（${cases.length} 個案例）`);
}

// 24 bits 的繞回行為必須與 Rust 的 `idx & 0x00FF_FFFF` 一致
{
  const w = 1280, h = 720;
  const d = decodeFrame(makeFrame(w, h, 0x0100_0000), w, h);
  check(d.frameIdx === 0, '幀序號 0x1000000 應繞回 0（與 Rust 的 24-bit 遮罩一致）');
}

// ---------------- 階段 2：經過實際 H.264 壓縮 ----------------
console.log('');
console.log('階段 2：經過 H.264 壓縮往返');

const ffmpeg = spawnSync('ffmpeg', ['-version'], { encoding: 'utf8' });
if (ffmpeg.status !== 0) {
  console.log('  SKIP  找不到 ffmpeg，跳過壓縮往返測試');
  console.log('        ⚠️ 這表示「條碼能撐過壓縮」這件事尚未驗證');
} else {
  const W = 1280, H = 720, N = 90; // 3 秒；夠涵蓋 I 幀與 P 幀
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'withmi-bc-'));
  const rawIn = path.join(tmp, 'in.yuv');
  const h264 = path.join(tmp, 'out.h264');
  const rawOut = path.join(tmp, 'out.yuv');

  try {
    const chunks = [];
    for (let i = 0; i < N; i++) chunks.push(makeFrame(W, H, i));
    fs.writeFileSync(rawIn, Buffer.concat(chunks));

    // 與 make-pattern.sh 的 libx264 路徑同參數：baseline、無 B-frame、zerolatency
    execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y',
      '-f', 'rawvideo', '-pix_fmt', 'yuv420p', '-s', `${W}x${H}`, '-r', '30', '-i', rawIn,
      '-c:v', 'libx264', '-profile:v', 'baseline', '-preset', 'veryfast',
      '-tune', 'zerolatency', '-b:v', '2500k', '-maxrate', '2500k', '-bufsize', '2500k',
      '-g', '60', '-bf', '0', '-f', 'h264', h264]);

    execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y',
      '-i', h264, '-f', 'rawvideo', '-pix_fmt', 'yuv420p', rawOut]);

    const ySize = W * H, frameSize = ySize + 2 * (W / 2) * (H / 2);
    const out = fs.readFileSync(rawOut);
    const got = Math.floor(out.length / frameSize);
    check(got === N, `解碼回 ${got} 幀（預期 ${N}）`);

    let ok = 0, wrong = [], errs = {};
    let minContrast = 999;
    for (let i = 0; i < got; i++) {
      const y = out.subarray(i * frameSize, i * frameSize + ySize);
      const d = decodeFrame(y, W, H);
      if (d.contrast != null && d.contrast < minContrast) minContrast = d.contrast;
      if (d.frameIdx === i) ok++;
      else if (d.err) errs[d.err] = (errs[d.err] || 0) + 1;
      else if (wrong.length < 5) wrong.push({ expected: i, got: d.frameIdx });
    }
    check(ok === got,
      `壓縮後 ${ok}/${got} 幀條碼正確` +
      (wrong.length ? ` 前幾個錯誤: ${JSON.stringify(wrong)}` : '') +
      (Object.keys(errs).length ? ` 解碼失敗原因: ${JSON.stringify(errs)}` : ''));
    console.log(`        壓縮後最低對比度 = ${minContrast}（門檻 60）`);
    check(minContrast >= 60, `壓縮後對比度仍高於門檻 60（實測最低 ${minContrast}）`);
  } catch (e) {
    console.log('  FAIL  ffmpeg 往返過程出錯: ' + (e.message || e));
    failures++;
  } finally {
    try { fs.rmSync(tmp, { recursive: true, force: true }); } catch (e) { /* 清不掉就算了 */ }
  }
}

console.log('');
console.log(failures === 0 ? 'WITHMI_P0_BARCODE_TEST_PASS' : `WITHMI_P0_BARCODE_TEST_FAIL failures=${failures}`);
process.exit(failures === 0 ? 0 : 1);
