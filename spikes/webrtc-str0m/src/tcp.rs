//! ICE-TCP 被動端（T-20：WebRTC 走 USB）
//!
//! usbmuxd 隧道只支援 TCP，所以要讓 WebRTC 走 USB，ICE 必須用 TCP candidate。
//! str0m 只處理封包內容，TCP 連線與 RFC 4571 分幀（每個封包前加 2 位元組長度）由這裡負責。
//! 全部非阻塞，由主迴圈每圈呼叫 poll()，不另開執行緒。

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

struct Conn {
    stream: TcpStream,
    peer: SocketAddr,
    rbuf: Vec<u8>,
    wbuf: Vec<u8>,
    dead: bool,
}

pub struct TcpIce {
    listener: TcpListener,
    pub local_addr: SocketAddr,
    /// candidate 上宣告的位址，也是交給 str0m 的 Receive.destination（預設同 local_addr）
    pub cand_addr: SocketAddr,
    conns: Vec<Conn>,
}

impl TcpIce {
    pub fn bind(addr: SocketAddr) -> Result<Self, String> {
        let listener = TcpListener::bind(addr).map_err(|e| format!("TCP bind {addr} 失敗: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| format!("set_nonblocking 失敗: {e}"))?;
        let local_addr = listener.local_addr().map_err(|e| format!("local_addr: {e}"))?;
        Ok(TcpIce { listener, local_addr, cand_addr: local_addr, conns: Vec::new() })
    }

    /// 接新連線、讀資料、送出待寫資料；回傳這一圈收到的完整封包 (來源, 內容)。
    pub fn poll(&mut self) -> Vec<(SocketAddr, Vec<u8>)> {
        while let Ok((stream, peer)) = self.listener.accept() {
            stream.set_nonblocking(true).ok();
            stream.set_nodelay(true).ok();
            eprintln!("[tcp] 新連線 {peer}");
            self.conns.push(Conn { stream, peer, rbuf: Vec::new(), wbuf: Vec::new(), dead: false });
        }

        let mut out = Vec::new();
        let mut buf = [0u8; 65536];
        for c in &mut self.conns {
            loop {
                match c.stream.read(&mut buf) {
                    Ok(0) => { c.dead = true; break; }
                    Ok(n) => c.rbuf.extend_from_slice(&buf[..n]),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(_) => { c.dead = true; break; }
                }
            }
            while c.rbuf.len() >= 2 {
                let len = u16::from_be_bytes([c.rbuf[0], c.rbuf[1]]) as usize;
                if c.rbuf.len() < 2 + len { break; }
                out.push((c.peer, c.rbuf[2..2 + len].to_vec()));
                c.rbuf.drain(..2 + len);
            }
            Self::flush(c);
        }
        self.conns.retain(|c| {
            if c.dead { eprintln!("[tcp] 連線結束 {}", c.peer); }
            !c.dead
        });
        out
    }

    /// 排入一個封包；目的地沒有對應連線就丟掉（ICE 會自己重試）。
    pub fn send(&mut self, dest: SocketAddr, data: &[u8]) {
        let Some(c) = self.conns.iter_mut().find(|c| c.peer == dest) else {
            eprintln!("[tcp] 沒有到 {dest} 的連線，丟棄 {} bytes", data.len());
            return;
        };
        c.wbuf.extend_from_slice(&(data.len() as u16).to_be_bytes());
        c.wbuf.extend_from_slice(data);
        Self::flush(c);
    }

    fn flush(c: &mut Conn) {
        while !c.wbuf.is_empty() {
            match c.stream.write(&c.wbuf) {
                Ok(0) => { c.dead = true; return; }
                Ok(n) => { c.wbuf.drain(..n); }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(_) => { c.dead = true; return; }
            }
        }
    }
}
