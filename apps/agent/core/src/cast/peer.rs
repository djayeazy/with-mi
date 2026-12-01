//! 一支手機的 WebRTC 連線（str0m，sans-IO）：Agent 送 offer，手機回 answer。
//!
//! Agent 是 ice-lite，只放 host candidate，由手機主動做連線檢查。每個對外位址各綁一個 UDP socket：
//! 一般是區網 IP 本身；不是本機介面的位址（Android 模擬器看到的 10.0.2.2）綁 127.0.0.1，
//! 模擬器的 NAT 會把封包轉到這裡。
//!
//! 結束條件：手機送 `stop` 或連線斷掉（訊號通道關閉）、ICE 斷線、20 秒內沒連上。

use super::{Frame, SourceInfo};
use serde_json::{json, Value};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use str0m::change::SdpAnswer;
use str0m::format::Codec;
use str0m::media::{Direction, Frequency, MediaKind, MediaTime};
use str0m::net::{Protocol, Receive};
use str0m::{Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig};
use tokio::net::UdpSocket;
use tokio::sync::{broadcast, mpsc, watch};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

pub struct Peer {
    pub advertise: Vec<IpAddr>,
    pub signals: mpsc::Receiver<Value>,
    pub out: mpsc::Sender<Value>,
    pub frames: broadcast::Receiver<Frame>,
    pub keyframe: Arc<AtomicBool>,
    pub info: watch::Receiver<Option<SourceInfo>>,
}

impl Peer {
    async fn state(&self, state: &str, extra: Value) {
        let mut v = json!({"type": "state", "state": state});
        if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
            o.extend(e);
        }
        let _ = self.out.send(v).await;
    }
}

pub async fn run(mut p: Peer) {
    let info = p.info.borrow().clone();
    let Some(info) = info else {
        p.state("idle", json!({})).await;
        // 等來源出現或手機離開
        loop {
            tokio::select! {
                s = p.signals.recv() => if s.is_none_or(|s| s["type"] == "stop") { return },
                r = p.info.changed() => if r.is_err() || p.info.borrow().is_some() { break },
            }
        }
        return Box::pin(run(p)).await;
    };
    match session(&mut p, &info).await {
        Ok(()) => tracing::info!("投射連線結束"),
        Err(e) => {
            tracing::warn!(%e, "投射連線中斷");
            p.state("error", json!({"error": e})).await;
        }
    }
}

struct Sockets {
    list: Vec<(Arc<UdpSocket>, SocketAddr)>,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Drop for Sockets {
    fn drop(&mut self) {
        self.tasks.iter().for_each(|t| t.abort());
    }
}

/// 綁 socket，並把收到的封包連同「對外位址」送進同一個通道
async fn bind(advertise: &[IpAddr], inbound: mpsc::Sender<(SocketAddr, SocketAddr, Vec<u8>)>) -> Result<Sockets, String> {
    let local: Vec<IpAddr> = if_addrs::get_if_addrs().map(|v| v.into_iter().map(|i| i.ip()).collect()).unwrap_or_default();
    let mut s = Sockets { list: vec![], tasks: vec![] };
    for &ip in advertise {
        let bind_ip = if local.contains(&ip) { ip } else { IpAddr::V4(Ipv4Addr::LOCALHOST) };
        let sock = Arc::new(UdpSocket::bind((bind_ip, 0)).await.map_err(|e| format!("UDP bind {bind_ip}：{e}"))?);
        let adv = SocketAddr::new(ip, sock.local_addr().map_err(|e| e.to_string())?.port());
        let (r, tx) = (sock.clone(), inbound.clone());
        s.tasks.push(tokio::spawn(async move {
            let mut buf = vec![0u8; 2048];
            while let Ok((n, src)) = r.recv_from(&mut buf).await {
                if tx.send((src, adv, buf[..n].to_vec())).await.is_err() {
                    return;
                }
            }
        }));
        s.list.push((sock, adv));
    }
    Ok(s)
}

async fn session(p: &mut Peer, info: &SourceInfo) -> Result<(), String> {
    if p.advertise.is_empty() {
        return Err("找不到區網位址".into());
    }
    let (in_tx, mut inbound) = mpsc::channel(256);
    let sockets = bind(&p.advertise, in_tx).await?;
    let mut rtc: Rtc = RtcConfig::new().clear_codecs().enable_h264(true).set_ice_lite(true).build(Instant::now());
    for (_, adv) in &sockets.list {
        let c = Candidate::host(*adv, "udp").map_err(|e| format!("candidate {adv}：{e}"))?;
        rtc.add_local_candidate(c);
    }
    let mut api = rtc.sdp_api();
    let mid = api.add_media(MediaKind::Video, Direction::SendOnly, None, None, None);
    let (offer, pending) = api.apply().ok_or("產生 offer 失敗")?;
    let mut pending = Some(pending);
    tracing::info!(advertise = ?p.advertise, "投射連線開始");
    p.state("connecting", json!({})).await;
    let _ = p.out.send(json!({"type": "offer", "sdp": offer.to_sdp_string()})).await;

    let started = Instant::now();
    let mut pt = None;
    let mut need_key = true;
    let mut t0: Option<Instant> = None;
    let mut live = false;
    loop {
        // 先把 str0m 要送的都送出去，拿到下一次逾時
        let timeout = loop {
            match rtc.poll_output().map_err(|e| e.to_string())? {
                Output::Timeout(t) => break t,
                Output::Transmit(t) => {
                    if let Some((s, _)) = sockets.list.iter().find(|(_, a)| *a == t.source) {
                        let _ = s.try_send_to(&t.contents, t.destination);
                    }
                }
                Output::Event(e) => match e {
                    Event::IceConnectionStateChange(st) if st != IceConnectionState::Disconnected => {
                        tracing::debug!(?st, "投射 ICE 狀態");
                    }
                    Event::Closed => tracing::info!("投射：手機關閉 WebRTC（DTLS close_notify）"),
                    Event::IceConnectionStateChange(IceConnectionState::Disconnected) => return Err("ICE 斷線".into()),
                    Event::Connected | Event::MediaAdded(_) if pt.is_none() => {
                        pt = rtc.writer(mid).and_then(|w| w.payload_params().find(|p| p.spec().codec == Codec::H264).map(|p| p.pt()));
                        p.keyframe.store(true, Ordering::Relaxed);
                    }
                    Event::KeyframeRequest(_) => p.keyframe.store(true, Ordering::Relaxed),
                    _ => {}
                },
            }
        };
        if !rtc.is_alive() {
            return Ok(());
        }
        if !live && started.elapsed() > CONNECT_TIMEOUT {
            return Err("20 秒內沒有連上".into());
        }
        let wait = timeout.saturating_duration_since(Instant::now()).min(Duration::from_secs(1));
        tokio::select! {
            s = p.signals.recv() => {
                let Some(s) = s else { return Ok(()) };
                match s["type"].as_str() {
                    Some("stop") => return Ok(()),
                    Some("answer") => {
                        let a = SdpAnswer::from_sdp_string(s["sdp"].as_str().unwrap_or_default()).map_err(|e| format!("answer：{e}"))?;
                        if let Some(pd) = pending.take() {
                            rtc.sdp_api().accept_answer(pd, a).map_err(|e| format!("accept_answer：{e}"))?;
                        }
                    }
                    Some("candidate") => {
                        if let Ok(c) = Candidate::from_sdp_string(s["candidate"].as_str().unwrap_or_default()) {
                            rtc.add_remote_candidate(c);
                        }
                    }
                    _ => {}
                }
            }
            Some((source, destination, data)) = inbound.recv() => {
                let contents = data.as_slice().try_into().map_err(|e| format!("封包：{e:?}"))?;
                rtc.handle_input(Input::Receive(Instant::now(), Receive { proto: Protocol::Udp, source, destination, contents }))
                    .map_err(|e| e.to_string())?;
            }
            f = p.frames.recv(), if pt.is_some() => {
                let f = match f {
                    Ok(f) => f,
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        need_key = true;
                        p.keyframe.store(true, Ordering::Relaxed);
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => return Err("畫面來源結束".into()),
                };
                if need_key && !f.key {
                    continue;
                }
                need_key = false;
                let now = Instant::now();
                let t = *t0.get_or_insert(now);
                let rtp = MediaTime::new((now - t).as_micros() as u64 * 9 / 100, Frequency::NINETY_KHZ);
                if let (Some(pt), Some(w)) = (pt, rtc.writer(mid)) {
                    w.write(pt, now, rtp, f.data.clone()).map_err(|e| format!("write：{e}"))?;
                }
                if !live {
                    live = true;
                    tracing::info!(ms = started.elapsed().as_millis() as u64, "投射開始送畫面");
                    p.state("live", json!({"window": info.window, "fmt": info.fmt})).await;
                }
            }
            _ = tokio::time::sleep(wait) => {
                rtc.handle_input(Input::Timeout(Instant::now())).map_err(|e| e.to_string())?;
            }
        }
    }
}
