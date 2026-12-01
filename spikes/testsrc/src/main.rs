//! testsrc-gen — With Mi P0 / 0.3 合成測試畫面產生器
//!
//! 產生 raw I420（yuv420p）幀寫到 stdout，由 ffmpeg 接手編 H.264。
//! 每一幀在畫面頂端燒入「幀序號條碼」，讓手機端解碼後能讀回幀序號，
//! 用來計算端到端延遲（延遲 = 顯示時刻 − 發送端送出時刻）。
//!
//! 為什麼用條碼而不是人眼可讀的時間戳：
//!   - 條碼在 H.264 壓縮後仍可穩定判讀（大色塊 + 廣播色階 16/235）。
//!   - 手機端只需讀取畫面最上方一條（1280×72），不必處理整幀，
//!     在 Android 7 的凍結版 WebView 上成本才可接受。
//!
//! === 條碼規格（接收端 barcode.js 必須完全一致）===
//!   畫面           : 1280×720（或 854×480 備援），yuv420p，30 fps
//!   條碼區         : y = 8..72（64 px 高），取樣中心 y = 40
//!   格數           : 26 格，每格寬 44 px，起始 x = 8
//!                    第 i 格 x = 8 + i*44 .. 8 + i*44 + 43，取樣中心 x = 8 + i*44 + 22
//!   第 0 格        : 恆為白（同步標記）
//!   第 1 格        : 恆為黑（同步標記）
//!   第 2..25 格    : 幀序號的 24 bits，MSB first
//!   白 = Y 235、黑 = Y 16；色度平面固定 128（灰階），壓縮友善
//!   24 bits → 16,777,216 幀 ≈ 155 小時 @30fps，不會繞回
//!
//! 480p 備援時所有常數等比縮放，見 BarcodeLayout::for_width。
//!
//! 用法：
//!   testsrc-gen --frames 54000 --width 1280 --height 720 > raw.yuv
//!   testsrc-gen --frames 54000 --csv frames.csv > raw.yuv   # 同時輸出 frameidx→pts 對照表

use std::env;
use std::fs::File;
use std::io::{self, BufWriter, Write};

const Y_WHITE: u8 = 235;
const Y_BLACK: u8 = 16;
const CHROMA_NEUTRAL: u8 = 128;

/// 條碼版面。以 1280 寬為基準，其他寬度等比縮放。
struct BarcodeLayout {
    cells: usize,
    cell_w: usize,
    x0: usize,
    y0: usize,
    y1: usize,
}

impl BarcodeLayout {
    fn for_width(width: usize) -> Self {
        // 基準：1280 寬 → 26 格 × 44 px，起始 x=8，y=8..72
        let scale = width as f64 / 1280.0;
        let cell_w = ((44.0 * scale).floor() as usize).max(8);
        let x0 = ((8.0 * scale).floor() as usize).max(2);
        let y0 = ((8.0 * scale).floor() as usize).max(2);
        let y1 = ((72.0 * scale).floor() as usize).max(y0 + 8);
        let l = BarcodeLayout { cells: 26, cell_w, x0, y0, y1 };
        assert!(
            l.x0 + l.cells * l.cell_w <= width,
            "條碼寬度超出畫面：width={} 需要 {}",
            width,
            l.x0 + l.cells * l.cell_w
        );
        l
    }

    /// 第 i 格的取樣中心（接收端用同一公式）
    fn sample_x(&self, i: usize) -> usize {
        self.x0 + i * self.cell_w + self.cell_w / 2
    }
    fn sample_y(&self) -> usize {
        (self.y0 + self.y1) / 2
    }
}

struct Args {
    frames: u64,
    width: usize,
    height: usize,
    fps: u32,
    csv: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args { frames: 54_000, width: 1280, height: 720, fps: 30, csv: None };
    let argv: Vec<String> = env::args().collect();
    let mut i = 1;
    while i < argv.len() {
        let need = |i: usize| -> String {
            env::args().nth(i + 1).unwrap_or_else(|| {
                eprintln!("參數 {} 缺少值", argv[i]);
                std::process::exit(2);
            })
        };
        match argv[i].as_str() {
            "--frames" => { a.frames = need(i).parse().expect("--frames 需為整數"); i += 2; }
            "--width"  => { a.width  = need(i).parse().expect("--width 需為整數");  i += 2; }
            "--height" => { a.height = need(i).parse().expect("--height 需為整數"); i += 2; }
            "--fps"    => { a.fps    = need(i).parse().expect("--fps 需為整數");    i += 2; }
            "--csv"    => { a.csv    = Some(need(i)); i += 2; }
            "-h" | "--help" => {
                eprintln!("用法: testsrc-gen [--frames N] [--width W] [--height H] [--fps F] [--csv PATH] > raw.yuv");
                std::process::exit(0);
            }
            other => { eprintln!("未知參數: {other}"); std::process::exit(2); }
        }
    }
    assert!(a.width % 2 == 0 && a.height % 2 == 0, "寬高必須為偶數（yuv420p 限制）");
    a
}

fn main() -> io::Result<()> {
    let args = parse_args();
    let (w, h) = (args.width, args.height);
    let layout = BarcodeLayout::for_width(w);

    // 把條碼規格印到 stderr，方便 log 留存與接收端核對
    eprintln!(
        "testsrc-gen: {}x{}@{} frames={} barcode cells={} cell_w={} x0={} y={}..{} sample_y={}",
        w, h, args.fps, args.frames, layout.cells, layout.cell_w, layout.x0, layout.y0, layout.y1,
        layout.sample_y()
    );

    let y_size = w * h;
    let c_size = (w / 2) * (h / 2);
    let mut y_plane = vec![0u8; y_size];
    let u_plane = vec![CHROMA_NEUTRAL; c_size];
    let v_plane = vec![CHROMA_NEUTRAL; c_size];

    let stdout = io::stdout();
    let mut out = BufWriter::with_capacity(1 << 20, stdout.lock());

    let mut csv = match &args.csv {
        Some(p) => {
            let mut f = BufWriter::new(File::create(p)?);
            writeln!(f, "frame_idx,pts_90khz,pts_ms")?;
            Some(f)
        }
        None => None,
    };

    // 條碼區以下的靜態底圖只畫一次（省 CPU），每幀只重畫條碼與移動條。
    let bg_top = layout.y1 + 4;
    for y in bg_top..h {
        let band = ((y - bg_top) / 40) % 2;
        let base = if band == 0 { 60u8 } else { 90u8 };
        let row = &mut y_plane[y * w..y * w + w];
        for (x, px) in row.iter_mut().enumerate() {
            // 水平漸層，讓畫面有足夠細節不至於被編碼器壓到近乎靜止
            *px = base.saturating_add((x * 40 / w) as u8);
        }
    }

    let mut prev_bar_x: Option<usize> = None;

    for idx in 0..args.frames {
        // --- 1) 條碼區 ---
        // 先把整個條碼區塗黑，再畫白格
        for y in layout.y0..layout.y1 {
            y_plane[y * w + layout.x0..y * w + layout.x0 + layout.cells * layout.cell_w]
                .fill(Y_BLACK);
        }
        let code = (idx & 0x00FF_FFFF) as u32; // 24 bits
        for i in 0..layout.cells {
            let bit_on = match i {
                0 => true,  // 同步：白
                1 => false, // 同步：黑
                _ => {
                    let bit = 23 - (i - 2); // MSB first
                    (code >> bit) & 1 == 1
                }
            };
            if bit_on {
                let xs = layout.x0 + i * layout.cell_w;
                let xe = xs + layout.cell_w;
                for y in layout.y0..layout.y1 {
                    y_plane[y * w + xs..y * w + xe].fill(Y_WHITE);
                }
            }
        }

        // --- 2) 移動條（視覺健全性檢查 + 讓畫面有運動量）---
        let bar_w = 24.min(w / 16);
        let bar_x = ((idx as usize * 7) % (w - bar_w)).max(0);
        // 擦掉上一幀的條
        if let Some(px) = prev_bar_x {
            for y in bg_top..h {
                let band = ((y - bg_top) / 40) % 2;
                let base = if band == 0 { 60u8 } else { 90u8 };
                for x in px..(px + bar_w).min(w) {
                    y_plane[y * w + x] = base.saturating_add((x * 40 / w) as u8);
                }
            }
        }
        for y in bg_top..h {
            y_plane[y * w + bar_x..(y * w + bar_x + bar_w).min(y * w + w)].fill(Y_WHITE);
        }
        prev_bar_x = Some(bar_x);

        // --- 3) 寫出一幀 ---
        out.write_all(&y_plane)?;
        out.write_all(&u_plane)?;
        out.write_all(&v_plane)?;

        if let Some(f) = csv.as_mut() {
            let pts_90k = idx * 90_000 / args.fps as u64;
            let pts_ms = idx * 1000 / args.fps as u64;
            writeln!(f, "{idx},{pts_90k},{pts_ms}")?;
        }
    }

    out.flush()?;
    if let Some(mut f) = csv { f.flush()?; }
    eprintln!("testsrc-gen: 完成 {} 幀", args.frames);
    Ok(())
}
