//! WebSocket 信令 client（同步，跑在自己的執行緒上）
//!
//! 與 spikes/signaling/server.js 對接的訊息格式：
//!   送出：{"type":"hello","role":"sender"} / {"type":"offer","sdp":...}
//!         {"type":"candidate",...} / {"type":"sent-frames",...} / {"type":"note",...}
//!   收到：{"type":"hello-ack",...} / {"type":"peer-ready"} / {"type":"answer","sdp":...}
//!         {"type":"candidate",...}
//!
//! 設計：主執行緒不碰 WebSocket。讀到的訊息丟進 mpsc channel，
//! 要送的訊息也走另一個 channel，由本模組的執行緒負責寫出。
//! 這樣 str0m 的事件迴圈永遠不會被網路 I/O 卡住（會直接影響延遲量測）。

use std::sync::mpsc::{Receiver, Sender};
use std::thread;
use std::time::Duration;

use serde_json::Value;
use tungstenite::{connect, Message};

pub fn spawn(
    ws_url: &str,
    to_main: Sender<Value>,
    from_main: Receiver<Value>,
) -> Result<thread::JoinHandle<()>, String> {
    let url = ws_url.to_string();
    // 先同步連上，連不上就直接讓 main 失敗（不要讓後面的量測跑在沒有信令的狀態）
    let (mut socket, resp) = connect(url.as_str()).map_err(|e| format!("WebSocket 連線失敗 {url}: {e}"))?;
    eprintln!("[signal] 已連上 {url} status={}", resp.status());

    // tungstenite 的 socket 不能同時被兩個執行緒持有，
    // 所以用「非阻塞讀 + 輪詢寫」的單執行緒迴圈處理雙向。
    match socket.get_mut() {
        tungstenite::stream::MaybeTlsStream::Plain(s) => {
            s.set_nodelay(true).ok();
            s.set_read_timeout(Some(Duration::from_millis(20))).ok();
        }
        _ => {
            eprintln!("[signal] 警告：非明文連線，無法設定 read timeout");
        }
    }

    let handle = thread::Builder::new()
        .name("signal".into())
        .spawn(move || {
            loop {
                // 1) 把 main 要送的訊息寫出去
                while let Ok(v) = from_main.try_recv() {
                    if let Err(e) = socket.send(Message::Text(v.to_string())) {
                        eprintln!("[signal] 送出失敗: {e}");
                        return;
                    }
                }

                // 2) 讀一則（read timeout 到了就會回 WouldBlock/TimedOut）
                match socket.read() {
                    Ok(Message::Text(t)) => match serde_json::from_str::<Value>(&t) {
                        Ok(v) => {
                            if to_main.send(v).is_err() {
                                eprintln!("[signal] main 已結束，收尾");
                                return;
                            }
                        }
                        Err(e) => eprintln!("[signal] 收到無法解析的 JSON: {e}"),
                    },
                    Ok(Message::Close(_)) => {
                        eprintln!("[signal] 對端關閉連線");
                        return;
                    }
                    Ok(_) => { /* ping/pong/binary 一律忽略 */ }
                    Err(tungstenite::Error::Io(ref e))
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        // 正常：這一輪沒有新訊息
                    }
                    Err(e) => {
                        eprintln!("[signal] 讀取錯誤: {e}");
                        return;
                    }
                }
            }
        })
        .map_err(|e| format!("無法建立 signal 執行緒: {e}"))?;

    Ok(handle)
}
