//! str0m-sender — With Mi P0 / 0.3 str0m 版最小 WebRTC 發送端
//!
//! 讀一個預先編好的 H.264 Annex-B 檔（spikes/testsrc 產出的合成測試畫面），
//! 以 30 fps 推給接收端，並記錄每一幀的送出時刻，供端到端延遲計算。
//!
//! 刻意極簡：不做擷取、不做編碼、不做重連、不做錯誤復原。
//! P0 只要兩個數字 —— 延遲中位數，以及 2 小時的 RSS 走勢。
//!
//! 用法：
//!   str0m-sender --h264 artifacts/pattern-720p30.h264 \
//!                --ws ws://127.0.0.1:8080/ws \
//!                --send-log logs/send-str0m-001.csv \
//!                [--loop] [--duration-secs 7200]
//!                [--tcp-listen 127.0.0.1:47910]   # T-20：只給 ICE-TCP candidate（走 USB 隧道）
//!
//! T-14 完整鏈：`--h264 -` 改從 stdin 即時讀 mac-capture `--out - --framed` 的輸出
//! （每幀前 4-byte big-endian 長度），收到就送，不依 --fps 排程；stdin 結束就收工。
//!
//! 離場條件（任一成立就乾淨結束，給 2 小時測試腳本用）：
//!   - 素材播完且未指定 --loop
//!   - 超過 --duration-secs
//!   - str0m 回報連線不再存活

mod h264;
mod signal;
mod tcp;

use std::fs;
use std::io::Write;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use str0m::change::SdpAnswer;
use str0m::format::Codec;
use str0m::media::{Direction, Frequency, MediaKind, MediaTime};
use str0m::{Candidate, Event, Input, Output, Rtc};

const CLOCK_HZ: u64 = 90_000;

struct Args {
    h264: String,
    ws: String,
    send_log: String,
    loop_forever: bool,
    duration_secs: u64,
    bind_ip: String,
    fps: u64,
    /// 有值時改用 ICE-TCP（T-20），不送 UDP candidate，強迫連線只能走 USB 隧道
    tcp_listen: String,
    /// candidate 宣告的 IP（預設同 --tcp-listen）。用來測 WebKit 是否只是丟掉 127.0.0.1 的遠端 candidate
    tcp_advertise: String,
}

fn parse_args() -> Args {
    let mut a = Args {
        h264: String::new(),
        ws: "ws://127.0.0.1:8080/ws".into(),
        send_log: "logs/send-str0m.csv".into(),
        loop_forever: false,
        duration_secs: 0,
        bind_ip: String::new(),
        fps: 30,
        tcp_listen: String::new(),
        tcp_advertise: String::new(),
    };
    let v: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < v.len() {
        match v[i].as_str() {
            "--loop" => { a.loop_forever = true; i += 1; }
            "-h" | "--help" => {
                eprintln!("用法: str0m-sender --h264 FILE [--ws URL] [--send-log CSV] [--loop] [--duration-secs N] [--bind-ip IP] [--fps 30|15] [--tcp-listen ADDR] [--tcp-advertise IP]");
                std::process::exit(0);
            }
            flag => {
                let val = v.get(i + 1).cloned().unwrap_or_else(|| {
                    eprintln!("參數 {flag} 缺少值");
                    std::process::exit(2);
                });
                match flag {
                    "--h264" => a.h264 = val,
                    "--ws" => a.ws = val,
                    "--send-log" => a.send_log = val,
                    "--duration-secs" => a.duration_secs = val.parse().expect("--duration-secs 需為整數"),
                    "--bind-ip" => a.bind_ip = val,
                    // 需與素材幀率一致，否則條碼幀序號與送出時刻對不上
                    "--fps" => a.fps = val.parse().expect("--fps 需為整數"),
                    "--tcp-listen" => a.tcp_listen = val,
                    "--tcp-advertise" => a.tcp_advertise = val,
                    other => { eprintln!("未知參數: {other}"); std::process::exit(2); }
                }
                i += 2;
            }
        }
    }
    if a.h264.is_empty() {
        eprintln!("必須指定 --h264");
        std::process::exit(2);
    }
    a
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}

/// 找出一個可以當 ICE host candidate 的本機位址。
/// 用「連到外部位址但不實際送封包」的 UDP trick 取得預設路由介面的 IP，
/// 比列舉所有介面可靠（避免挑到 utun / bridge 之類連不通的介面）。
fn detect_local_ip() -> Result<IpAddr, String> {
    let s = UdpSocket::bind("0.0.0.0:0").map_err(|e| format!("bind 失敗: {e}"))?;
    s.connect("8.8.8.8:80").map_err(|e| format!("connect 失敗: {e}"))?;
    Ok(s.local_addr().map_err(|e| format!("local_addr 失敗: {e}"))?.ip())
}

/// stdin 上的即時幀：[u32 big-endian 長度][Annex-B 存取單元]。EOF 時通道關閉。
fn spawn_stdin_reader() -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        use std::io::Read;
        let mut stdin = std::io::stdin().lock();
        let mut len = [0u8; 4];
        while stdin.read_exact(&mut len).is_ok() {
            let mut au = vec![0u8; u32::from_be_bytes(len) as usize];
            if stdin.read_exact(&mut au).is_err() || tx.send(au).is_err() { break; }
        }
        eprintln!("[stdin] 輸入結束");
    });
    rx
}

fn main() -> Result<(), String> {
    let args = parse_args();
    let fps = args.fps;

    // ---------- 1) 讀素材並切幀（--h264 - 時改由 stdin 即時讀） ----------
    let live = if args.h264 == "-" { Some(spawn_stdin_reader()) } else { None };
    let units = if live.is_some() {
        eprintln!("[main] 即時模式：從 stdin 讀 framed H.264");
        Vec::new()
    } else {
        eprintln!("[main] 讀取 {}", args.h264);
        let bytes = fs::read(&args.h264).map_err(|e| format!("讀不到 {}: {e}", args.h264))?;
        let mut splitter = h264::AnnexBSplitter::new();
        let units = splitter.split_all(&bytes)?;
        eprintln!(
            "[main] 切出 {} 個存取單元（{:.1} 秒 @{} fps），參數集={}",
            units.len(),
            units.len() as f64 / fps as f64,
            fps,
            splitter.have_parameter_sets()
        );
        units // 原始檔在這裡釋放，RSS 基線才乾淨
    };

    // ---------- 2) 送出時刻的 CSV ----------
    if let Some(dir) = std::path::Path::new(&args.send_log).parent() {
        fs::create_dir_all(dir).ok();
    }
    let mut send_log = fs::File::create(&args.send_log)
        .map_err(|e| format!("無法建立 {}: {e}", args.send_log))?;
    writeln!(send_log, "frame_idx,send_epoch_ms,is_keyframe,bytes")
        .map_err(|e| format!("寫 CSV 失敗: {e}"))?;

    // ---------- 3) UDP socket 與 str0m ----------
    let local_ip: IpAddr = if args.bind_ip.is_empty() {
        detect_local_ip()?
    } else {
        args.bind_ip.parse().map_err(|e| format!("--bind-ip 無法解析: {e}"))?
    };
    let socket = UdpSocket::bind(SocketAddr::new(local_ip, 0))
        .map_err(|e| format!("UDP bind {local_ip} 失敗: {e}"))?;
    socket.set_read_timeout(Some(Duration::from_millis(5)))
        .map_err(|e| format!("set_read_timeout 失敗: {e}"))?;
    let local_addr = socket.local_addr().map_err(|e| format!("local_addr: {e}"))?;
    eprintln!("[main] UDP 本機位址 {local_addr}");

    let mut rtc = Rtc::builder()
        // 只留 H.264：素材已經是 H.264，留著 VP8/VP9 只會讓 SDP 協商出錯誤的 payload type
        .clear_codecs()
        .enable_h264(true)
        // ice-lite：我們是區網內固定位址的一方，不需要做 connectivity check 的主動方
        .set_ice_lite(true)
        .build();

    let mut tcp_ice = if args.tcp_listen.is_empty() {
        let cand = Candidate::host(local_addr, "udp")
            .map_err(|e| format!("建立 host candidate 失敗: {e}"))?;
        rtc.add_local_candidate(cand);
        None
    } else {
        let addr: SocketAddr = args.tcp_listen.parse().map_err(|e| format!("--tcp-listen 無法解析: {e}"))?;
        let mut t = tcp::TcpIce::bind(addr)?;
        if !args.tcp_advertise.is_empty() {
            let ip: IpAddr = args.tcp_advertise.parse().map_err(|e| format!("--tcp-advertise 無法解析: {e}"))?;
            t.cand_addr = SocketAddr::new(ip, t.local_addr.port());
        }
        // Candidate::host 不收 IPv4 link-local（169.254，手機 USB 介面 en2 的位址），
        // 改從 SDP 字串建，這條路徑不檢查 IP（H-14）
        let cand = Candidate::host(t.cand_addr, "tcp")
            .or_else(|_| Candidate::from_sdp_string(&format!(
                "candidate:1 1 tcp 1526726655 {} {} typ host", t.cand_addr.ip(), t.cand_addr.port())))
            .map_err(|e| format!("建立 TCP host candidate 失敗: {e}"))?;
        eprintln!("[main] 只用 ICE-TCP：{}", cand.to_sdp_string());
        rtc.add_local_candidate(cand);
        Some(t)
    };

    // ---------- 4) 信令 ----------
    let (sig_tx, sig_rx) = mpsc::channel::<Value>();     // signal 執行緒 → main
    let (main_tx, main_rx) = mpsc::channel::<Value>();   // main → signal 執行緒
    let _sig_thread = signal::spawn(&args.ws, sig_tx, main_rx)?;

    main_tx.send(json!({
        "type": "hello",
        "role": "sender",
        "ua": { "stack": "str0m", "localAddr": local_addr.to_string(), "fps": fps,
                "frames": units.len(), "h264": args.h264 }
    })).map_err(|e| format!("送 hello 失敗: {e}"))?;

    // 等接收端就緒才送 offer（server 會在兩端都到位時發 peer-ready）
    eprintln!("[main] 等待接收端就緒…");
    let wait_start = Instant::now();
    loop {
        if let Ok(msg) = sig_rx.recv_timeout(Duration::from_millis(200)) {
            match msg["type"].as_str() {
                Some("peer-ready") => { eprintln!("[main] 接收端就緒"); break; }
                Some("hello-ack") => eprintln!("[main] hello-ack runid={}", msg["runid"]),
                Some(other) => eprintln!("[main] 協商前收到 {other}，先忽略"),
                None => {}
            }
        }
        if wait_start.elapsed() > Duration::from_secs(300) {
            return Err("等待接收端超過 5 分鐘，放棄".into());
        }
    }

    // ---------- 5) 建立媒體並送 offer ----------
    let mut change = rtc.sdp_api();
    let mid = change.add_media(MediaKind::Video, Direction::SendOnly, None, None);
    let (offer, pending) = change.apply().ok_or("sdp_api().apply() 沒有產生 offer")?;
    main_tx.send(json!({ "type": "offer", "sdp": offer.to_sdp_string() }))
        .map_err(|e| format!("送 offer 失敗: {e}"))?;
    eprintln!("[main] 已送出 offer，mid={mid}");

    let mut pending = Some(pending);

    // ---------- 6) 事件迴圈 ----------
    let frame_dur = Duration::from_nanos(1_000_000_000 / fps);
    let start = Instant::now();
    let mut buf = vec![0u8; 2048];

    let mut unit_cursor = 0usize;   // 素材中的位置
    let mut frame_counter = 0u64;   // 單調遞增的全域幀號（條碼是素材自帶的，這個用於 RTP 時間戳）
    let mut next_frame_at = Instant::now();
    let mut media_ready = false;
    let mut pt = None;

    // 批次上報送出時刻：每 60 幀送一次，避免每幀一個 WS 訊息干擾延遲
    let mut sent_batch: Vec<(u64, u64)> = Vec::with_capacity(64);
    let mut frames_sent = 0u64;
    let mut last_stat = Instant::now();
    // 即時模式：媒體就緒前與就緒後第一個關鍵幀前的幀都丟掉（接收端沒有參數集解不出來）
    let mut live_need_key = true;
    let mut live_dropped = 0u64;
    let mut live_t0: Option<Instant> = None;

    loop {
        // 6a) 離場條件
        if args.duration_secs > 0 && start.elapsed().as_secs() >= args.duration_secs {
            eprintln!("[main] 達到 --duration-secs {}，結束", args.duration_secs);
            break;
        }
        if !rtc.is_alive() {
            eprintln!("[main] str0m 回報連線不存活，結束");
            break;
        }

        // 6b) 處理信令
        while let Ok(msg) = sig_rx.try_recv() {
            match msg["type"].as_str() {
                Some("answer") => {
                    let sdp = msg["sdp"].as_str().ok_or("answer 缺少 sdp")?;
                    let answer = SdpAnswer::from_sdp_string(sdp)
                        .map_err(|e| format!("answer SDP 解析失敗: {e}"))?;
                    if let Some(p) = pending.take() {
                        rtc.sdp_api().accept_answer(p, answer)
                            .map_err(|e| format!("accept_answer 失敗: {e}"))?;
                        eprintln!("[main] 已接受 answer");
                    }
                }
                Some("candidate") => {
                    if let Some(c) = msg["candidate"].as_str() {
                        // 瀏覽器送來的是 "candidate:..." 前綴的字串，str0m 兩種都接受
                        match Candidate::from_sdp_string(c) {
                            Ok(cand) => { rtc.add_remote_candidate(cand); }
                            Err(e) => eprintln!("[main] 遠端 candidate 解析失敗: {e} ({c})"),
                        }
                    }
                }
                Some(other) => eprintln!("[main] 忽略 {other}"),
                None => {}
            }
        }

        // 6c) str0m 輸出
        let timeout = match rtc.poll_output().map_err(|e| format!("poll_output: {e}"))? {
            Output::Timeout(t) => t,
            Output::Transmit(t) if t.proto == str0m::net::Protocol::Tcp => {
                if let Some(ti) = tcp_ice.as_mut() { ti.send(t.destination, &t.contents); }
                continue;
            }
            Output::Transmit(t) => {
                if let Err(e) = socket.send_to(&t.contents, t.destination) {
                    eprintln!("[main] UDP 送出失敗 → {}: {e}", t.destination);
                }
                continue;
            }
            Output::Event(e) => {
                match e {
                    Event::IceConnectionStateChange(s) => {
                        eprintln!("[main] ICE 狀態 {s:?}");
                        main_tx.send(json!({"type":"note","text":format!("str0m ice={s:?}")})).ok();
                    }
                    Event::MediaAdded(_) | Event::Connected => {
                        if !media_ready {
                            // 協商完成後才拿得到實際談成的 payload type
                            if let Some(w) = rtc.writer(mid) {
                                pt = w.payload_params()
                                    .find(|p| p.spec().codec == Codec::H264)
                                    .map(|p| p.pt());
                            }
                            match pt {
                                Some(p) => {
                                    media_ready = true;
                                    next_frame_at = Instant::now();
                                    eprintln!("[main] 媒體就緒，H.264 pt={p}，開始推流");
                                    main_tx.send(json!({"type":"note","text":format!("str0m media ready pt={p}")})).ok();
                                }
                                None => eprintln!("[main] 協商結果裡找不到 H.264 payload type"),
                            }
                        }
                    }
                    other => eprintln!("[main] 事件 {other:?}"),
                }
                continue;
            }
        };

        // 6d') 即時模式：有幀就送
        if let Some(rx) = live.as_ref() {
            let mut eof = false;
            loop {
                let au = match rx.try_recv() {
                    Ok(au) => au,
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => { eof = true; break; }
                };
                let is_key = h264::contains_idr(&au);
                if !media_ready || (live_need_key && !is_key) { live_dropped += 1; continue; }
                live_need_key = false;
                let t0 = *live_t0.get_or_insert_with(Instant::now);
                let wallclock = Instant::now();
                let rtp_time = MediaTime::new(
                    (wallclock - t0).as_micros() as u64 * CLOCK_HZ / 1_000_000, Frequency::NINETY_KHZ);
                let send_ms = now_ms();
                if let (Some(p), Some(w)) = (pt, rtc.writer(mid)) {
                    let n = au.len();
                    match w.write(p, wallclock, rtp_time, au) {
                        Ok(_) => {
                            writeln!(send_log, "{},{},{},{}", frame_counter, send_ms, is_key as u8, n).ok();
                            frames_sent += 1;
                        }
                        Err(e) => eprintln!("[main] writer.write 失敗: {e}"),
                    }
                }
                frame_counter += 1;
            }
            if eof {
                eprintln!("[main] stdin 結束，收工（就緒前／等關鍵幀丟掉 {live_dropped} 幀）");
                break;
            }
        }

        // 6d) 該送下一幀了嗎
        if media_ready && live.is_none() {
            let now = Instant::now();
            if now >= next_frame_at {
                if unit_cursor >= units.len() {
                    if args.loop_forever {
                        unit_cursor = 0;
                        eprintln!("[main] 素材播完，循環（已送 {frames_sent} 幀）");
                    } else {
                        eprintln!("[main] 素材播完，結束（共 {frames_sent} 幀）");
                        break;
                    }
                }
                let au = &units[unit_cursor];
                let rtp_time = MediaTime::new(frame_counter * CLOCK_HZ / fps, Frequency::NINETY_KHZ);
                let wallclock = Instant::now();
                let send_ms = now_ms();

                if let (Some(p), Some(w)) = (pt, rtc.writer(mid)) {
                    match w.write(p, wallclock, rtp_time, au.data.clone()) {
                        Ok(_) => {
                            // 條碼裡燒的是「素材內的幀序號」，所以 CSV 要記 unit_cursor 而非 frame_counter
                            writeln!(send_log, "{},{},{},{}",
                                     unit_cursor, send_ms,
                                     if au.is_keyframe { 1 } else { 0 }, au.data.len()).ok();
                            sent_batch.push((unit_cursor as u64, send_ms));
                            frames_sent += 1;
                        }
                        Err(e) => eprintln!("[main] writer.write 失敗: {e}"),
                    }
                }

                unit_cursor += 1;
                frame_counter += 1;
                // 累加而非「now + frame_dur」，避免每幀的處理時間累積成時鐘漂移
                next_frame_at += frame_dur;
                // 落後太多（例如 2 小時測試中途被排程器餓到）就重新對齊，不要瘋狂追幀
                if next_frame_at < now {
                    next_frame_at = now + frame_dur;
                }

                if sent_batch.len() >= 60 {
                    main_tx.send(json!({ "type":"sent-frames", "stack":"str0m",
                                         "frames": sent_batch })).ok();
                    sent_batch.clear();
                }
            }
        }

        // 6e) 每 30 秒把進度寫進 stderr（2 小時測試時用來判斷還活著）
        if last_stat.elapsed() >= Duration::from_secs(30) {
            last_stat = Instant::now();
            send_log.flush().ok();
            eprintln!("[main] STATS t={}s frames_sent={} cursor={}/{}",
                      start.elapsed().as_secs(), frames_sent, unit_cursor, units.len());
        }

        // 6f) 收 UDP，並把 timeout 餵回 str0m
        //     睡眠上限 5 ms：下一幀最多只會晚 5 ms 送出，不會污染延遲量測
        //     timeout 已到期就不要阻塞：NullPacer 每送一個 RTP 封包都要求立即 timeout，
        //     若仍讀取等待 1 ms，關鍵幀幾十個封包會累積成數十 ms 延遲（煙霧測試 str0m 多 ~30 ms 的原因）
        if let Some(ti) = tcp_ice.as_mut() {
            let local = ti.cand_addr;
            let got = ti.poll();
            let had = !got.is_empty();
            for (source, data) in got {
                let input = Input::Receive(
                    Instant::now(),
                    str0m::net::Receive {
                        proto: str0m::net::Protocol::Tcp,
                        source,
                        destination: local,
                        contents: data.as_slice().try_into().map_err(|e| format!("TCP 封包解析失敗: {e}"))?,
                    },
                );
                rtc.handle_input(input).map_err(|e| format!("handle_input(TCP Receive): {e}"))?;
            }
            if had { continue; }
        }

        let now = Instant::now();
        if timeout <= now {
            rtc.handle_input(Input::Timeout(now))
                .map_err(|e| format!("handle_input(Timeout): {e}"))?;
            continue;
        }
        let wait = timeout.saturating_duration_since(now).min(Duration::from_millis(5));
        socket.set_read_timeout(Some(wait.max(Duration::from_millis(1)))).ok();
        match socket.recv_from(&mut buf) {
            Ok((n, source)) => {
                let input = Input::Receive(
                    Instant::now(),
                    str0m::net::Receive {
                        proto: str0m::net::Protocol::Udp,
                        source,
                        destination: local_addr,
                        contents: (&buf[..n]).try_into().map_err(|e| format!("封包解析失敗: {e}"))?,
                    },
                );
                rtc.handle_input(input).map_err(|e| format!("handle_input(Receive): {e}"))?;
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock
                       || e.kind() == std::io::ErrorKind::TimedOut => {
                rtc.handle_input(Input::Timeout(Instant::now()))
                    .map_err(|e| format!("handle_input(Timeout): {e}"))?;
            }
            Err(e) => return Err(format!("UDP recv 失敗: {e}")),
        }
    }

    if !sent_batch.is_empty() {
        main_tx.send(json!({ "type":"sent-frames", "stack":"str0m", "frames": sent_batch })).ok();
    }
    main_tx.send(json!({"type":"note","text":format!("str0m sender 結束 frames_sent={frames_sent}")})).ok();
    send_log.flush().ok();
    // 給 signal 執行緒一點時間把最後的訊息寫出去
    std::thread::sleep(Duration::from_millis(500));
    eprintln!("[main] 結束，共送 {frames_sent} 幀，送出時刻記在 {}", args.send_log);
    Ok(())
}
