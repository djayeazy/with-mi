//! 2.9 相簿：本機資料夾輪播。縮到 1280×720 以內、JPEG 品質 80，以 data URI 送出
//! （iOS URLSessionWebSocketTask 單則訊息預設上限 1 MB，實際約 100–300 KB）。

use super::settings;
use crate::server::AgentState;
use base64::Engine;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const EXT: &[&str] = &["jpg", "jpeg", "png"];

pub async fn run(state: Arc<AgentState>) {
    let mut i = 0usize;
    loop {
        let s = settings(&state).await;
        let dir = s.photos_dir.trim().to_string();
        if dir.is_empty() {
            state.ui.publish("photos", json!({"error": "尚未設定相簿資料夾（電腦端設定）"}));
            tokio::time::sleep(Duration::from_secs(30)).await;
            continue;
        }
        let r = tokio::task::spawn_blocking(move || {
            let files = list(Path::new(&dir));
            if files.is_empty() {
                return Err("資料夾裡沒有 JPEG／PNG 照片".to_string());
            }
            let f = &files[i % files.len()];
            encode(f).map(|src| (src, f.file_name().map(|n| n.to_string_lossy().into_owned())))
        })
        .await
        .unwrap_or_else(|e| Err(e.to_string()));
        match r {
            Ok((src, name)) => state.ui.publish("photos", json!({"src": src, "name": name})),
            Err(e) => {
                tracing::warn!(%e, "相簿");
                state.ui.publish("photos", json!({"error": e}));
            }
        }
        i = i.wrapping_add(1);
        tokio::time::sleep(Duration::from_secs(s.photos_interval_s.max(5))).await;
    }
}

fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXT.contains(&e.to_lowercase().as_str())))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub(crate) fn encode(path: &Path) -> Result<String, String> {
    let img = image::open(path).map_err(|e| format!("{}：{e}", path.display()))?;
    let img = if img.width() > 1280 || img.height() > 720 { img.resize(1280, 720, image::imageops::FilterType::Triangle) } else { img };
    let mut buf = std::io::Cursor::new(Vec::new());
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 80)
        .encode_image(&img.to_rgb8())
        .map_err(|e| e.to_string())?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(buf.into_inner())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 大圖縮小_只列照片副檔名() {
        let dir = tempfile::tempdir().unwrap();
        image::RgbImage::from_pixel(4000, 3000, image::Rgb([200, 100, 50])).save(dir.path().join("a.PNG")).unwrap();
        std::fs::write(dir.path().join("note.txt"), "x").unwrap();
        let files = list(dir.path());
        assert_eq!(files.len(), 1);
        let src = encode(&files[0]).unwrap();
        let bytes = base64::engine::general_purpose::STANDARD.decode(src.trim_start_matches("data:image/jpeg;base64,")).unwrap();
        let img = image::load_from_memory(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (960, 720));
        assert!(bytes.len() < 300_000);
    }
}
