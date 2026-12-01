/**
 * barcode.js — 從已解碼的影像幀讀回「幀序號條碼」
 *
 * 版面規格必須與 spikes/testsrc/src/main.rs 的 BarcodeLayout 完全一致：
 *   基準 1280 寬 → 26 格 × 44 px，起始 x=8，條碼區 y = 8..72
 *   第 0 格恆白、第 1 格恆黑（同步標記，用來驗證這一幀是我們的測試畫面）
 *   第 2..25 格 = 幀序號 24 bits，MSB first
 *   白 = Y 235、黑 = Y 16
 *
 * 語言層級：ES2020 上限（Android 7 的凍結版 WebView）。
 * 不使用 class fields、?.=、top-level await 等 ES2021+ 語法。
 */
'use strict';

var CELLS = 26;
var CODE_BITS = 24;

/** 依影像寬度算出版面（與 Rust 端同一公式，含 floor 與下限）。 */
function layoutForWidth(width) {
  var scale = width / 1280;
  var cellW = Math.max(Math.floor(44 * scale), 8);
  var x0 = Math.max(Math.floor(8 * scale), 2);
  var y0 = Math.max(Math.floor(8 * scale), 2);
  var y1 = Math.max(Math.floor(72 * scale), y0 + 8);
  return {
    cells: CELLS,
    cellW: cellW,
    x0: x0,
    y0: y0,
    y1: y1,
    stripHeight: y1 + 4,
    sampleY: Math.floor((y0 + y1) / 2),
    sampleX: function (i) { return x0 + i * cellW + Math.floor(cellW / 2); },
    fits: x0 + CELLS * cellW <= width
  };
}

/**
 * 條碼取樣器。
 *
 * 只把畫面最上方一條（1280 × (y1+4)）畫到 canvas 再讀像素，
 * 而不是整幀 1280×720 —— 這是為了讓 Android 7 的凍結版 WebView
 * 也付得起每次取樣的成本（取樣頻率僅 2 Hz，見 D-08）。
 */
function BarcodeSampler() {
  this.canvas = document.createElement('canvas');
  // willReadFrequently 讓瀏覽器把 canvas 留在 CPU 記憶體，避免每次 getImageData 都做 GPU→CPU 回讀
  this.ctx = this.canvas.getContext('2d', { willReadFrequently: true });
  this.layout = null;
  this.stats = { attempts: 0, ok: 0, syncFail: 0, tooSmall: 0, lowContrast: 0 };
}

/**
 * 從 <video> 讀一次條碼。
 * @returns {{frameIdx:number, contrast:number}|null} 讀不到回 null（並累計失敗原因）
 */
BarcodeSampler.prototype.sample = function (video) {
  this.stats.attempts++;
  var w = video.videoWidth, h = video.videoHeight;
  if (!w || !h) { this.stats.tooSmall++; return null; }

  if (!this.layout || this.layout.width !== w) {
    this.layout = layoutForWidth(w);
    this.layout.width = w;
    if (!this.layout.fits) { this.stats.tooSmall++; return null; }
    this.canvas.width = w;
    this.canvas.height = this.layout.stripHeight;
  }
  var L = this.layout;

  // 只搬條碼那一條，來源與目標同尺寸（1:1，不縮放，避免插值破壞邊界）
  this.ctx.drawImage(video, 0, 0, w, L.stripHeight, 0, 0, w, L.stripHeight);
  var data;
  try {
    data = this.ctx.getImageData(0, L.sampleY, w, 1).data;
  } catch (e) {
    // 跨來源污染的 canvas 會丟 SecurityError；我們的影像來自 WebRTC，
    // 正常情況不會發生，但記錄下來以免誤判為「沒有畫面」
    this.stats.lowContrast++;
    return null;
  }

  // 取 26 格的亮度
  var lum = new Array(L.cells);
  var min = 255, max = 0;
  for (var i = 0; i < L.cells; i++) {
    var px = L.sampleX(i) * 4;
    // BT.601 近似亮度就夠了；測試畫面本身是灰階
    var v = (data[px] * 299 + data[px + 1] * 587 + data[px + 2] * 114) / 1000;
    lum[i] = v;
    if (v < min) min = v;
    if (v > max) max = v;
  }

  var contrast = max - min;
  // 白 235 / 黑 16，壓縮後仍應有 >60 的對比；低於此視為畫面尚未穩定
  if (contrast < 60) { this.stats.lowContrast++; return null; }
  var threshold = (max + min) / 2;  // 自適應門檻，容忍整體亮度位移

  // 同步標記檢查：第 0 格必須白、第 1 格必須黑
  if (!(lum[0] > threshold) || !(lum[1] <= threshold)) { this.stats.syncFail++; return null; }

  var code = 0;
  for (var k = 0; k < CODE_BITS; k++) {
    var bit = lum[2 + k] > threshold ? 1 : 0;
    code = code * 2 + bit;   // MSB first；用乘法避免 32-bit 位移的符號問題
  }

  this.stats.ok++;
  return { frameIdx: code, contrast: Math.round(contrast) };
};

BarcodeSampler.prototype.getStats = function () {
  return {
    attempts: this.stats.attempts,
    ok: this.stats.ok,
    syncFail: this.stats.syncFail,
    tooSmall: this.stats.tooSmall,
    lowContrast: this.stats.lowContrast
  };
};
