#!/usr/bin/env node
/**
 * With Mi P0 — 信令 + 遙測收集伺服器（零外部依賴）
 *
 * 一支程式同時負責三件事，讓 str0m 版與 Pion 版共用同一套信令與量測管線，
 * 兩者的數據才可直接比較：
 *   1. HTTP 靜態服務 shared-web/（僅供桌機瀏覽器開發測試用；
 *      手機端的頁面是從 App 內打包資源載入的，見 D-06）
 *   2. WebSocket 信令（/ws）：在 sender 與 receiver 之間轉送 SDP offer/answer 與 ICE
 *   3. 遙測收集：把 receiver 每秒回報的 fps/jitter/掉幀/JS heap/電量/溫度
 *      與 2 Hz 的條碼取樣，逐行寫成 JSONL
 *
 * 為什麼不用 ws npm 套件：少一個安裝步驟與一個網路依賴；
 * 伺服器端的 RFC 6455 握手與文字框解析只需約 100 行，且本機環境不需要處理
 * 分片以外的邊角情況（我們自己的 client 不會送超過 64 KiB 的訊息）。
 *
 * 用法：
 *   node server.js --port 8080 --runid str0m-001 --logdir ../../logs
 */

'use strict';
const http = require('http');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

// ---------- 參數 ----------
function parseArgs() {
  const a = { port: 8080, runid: null, logdir: path.join(__dirname, '..', '..', 'logs'),
              webroot: path.join(__dirname, '..', 'shared-web') };
  const v = process.argv.slice(2);
  for (let i = 0; i < v.length; i += 2) {
    const val = v[i + 1];
    switch (v[i]) {
      case '--port': a.port = parseInt(val, 10); break;
      case '--runid': a.runid = val; break;
      case '--logdir': a.logdir = val; break;
      case '--webroot': a.webroot = val; break;
      case '-h': case '--help':
        console.error('用法: node server.js [--port 8080] [--runid NAME] [--logdir DIR] [--webroot DIR]');
        process.exit(0);
      default: console.error('未知參數: ' + v[i]); process.exit(2);
    }
  }
  if (!a.runid) {
    a.runid = 'run-' + new Date().toISOString().replace(/[-:T]/g, '').slice(0, 14);
  }
  return a;
}
const ARGS = parseArgs();
fs.mkdirSync(ARGS.logdir, { recursive: true });

const RECV_LOG = path.join(ARGS.logdir, `recv-${ARGS.runid}.jsonl`);
const SIG_LOG = path.join(ARGS.logdir, `signal-${ARGS.runid}.log`);
const recvStream = fs.createWriteStream(RECV_LOG, { flags: 'a' });
const sigStream = fs.createWriteStream(SIG_LOG, { flags: 'a' });

function slog(...parts) {
  const line = `${new Date().toISOString()} ${parts.join(' ')}`;
  sigStream.write(line + '\n');
  console.log(line);
}

// ---------- 最小 WebSocket 伺服器實作（RFC 6455）----------
const WS_GUID = '258EAFA5-E914-47DA-95CA-C5AB0DC85B11';

class WsConn {
  constructor(socket, server) {
    this.socket = socket;
    this.server = server;
    this.buf = Buffer.alloc(0);
    this.frag = null;   // 分片訊息重組中：{ opcode, parts: [Buffer] }
    this.closed = false;
    this.role = null;
    this.id = crypto.randomBytes(4).toString('hex');
    socket.on('data', (d) => this.onData(d));
    socket.on('error', () => this.destroy());
    socket.on('close', () => this.destroy());
    socket.setNoDelay(true); // 信令延遲會污染時鐘校正，關掉 Nagle
  }

  onData(d) {
    this.buf = Buffer.concat([this.buf, d]);
    for (;;) {
      const frame = this.readFrame();
      if (!frame) break;
      if (frame.opcode === 0x8) { this.destroy(); return; }       // close
      if (frame.opcode === 0x9) { this.sendRaw(0xA, frame.payload); continue; } // ping→pong
      if (frame.opcode === 0xA) continue;                          // pong
      // 分片（RFC 6455 §5.4）：Go 的 gorilla/websocket 對超過寫入緩衝（預設 4 KB）的訊息
      // 會切成「opcode=text, FIN=0」＋若干「opcode=0 continuation」，SDP offer 就常超過
      let opcode = frame.opcode, payload = frame.payload;
      if (opcode === 0x0) {
        if (!this.frag) { slog('WARN', 'continuation without start, closing', this.id); this.destroy(); return; }
        this.frag.parts.push(payload);
        if (!frame.fin) continue;
        opcode = this.frag.opcode; payload = Buffer.concat(this.frag.parts); this.frag = null;
      } else if (!frame.fin) {
        this.frag = { opcode, parts: [payload] };
        continue;
      }
      if (opcode === 0x1) this.server.onMessage(this, payload.toString('utf8'));
    }
  }

  readFrame() {
    const b = this.buf;
    if (b.length < 2) return null;
    const fin = (b[0] & 0x80) !== 0;
    const opcode = b[0] & 0x0f;
    const masked = (b[1] & 0x80) !== 0;
    let len = b[1] & 0x7f;
    let off = 2;
    if (len === 126) { if (b.length < off + 2) return null; len = b.readUInt16BE(off); off += 2; }
    else if (len === 127) {
      if (b.length < off + 8) return null;
      const hi = b.readUInt32BE(off), lo = b.readUInt32BE(off + 4);
      if (hi !== 0) { this.destroy(); return null; }               // > 4 GiB，不可能
      len = lo; off += 8;
    }
    let mask = null;
    if (masked) { if (b.length < off + 4) return null; mask = b.slice(off, off + 4); off += 4; }
    if (b.length < off + len) return null;
    let payload = b.slice(off, off + len);
    if (mask) {
      payload = Buffer.from(payload);
      for (let i = 0; i < payload.length; i++) payload[i] ^= mask[i % 4];
    }
    this.buf = b.slice(off + len);
    return { fin, opcode, payload };
  }

  sendRaw(opcode, payload) {
    if (this.closed) return;
    const len = payload.length;
    let header;
    if (len < 126) { header = Buffer.alloc(2); header[1] = len; }
    else if (len < 65536) { header = Buffer.alloc(4); header[1] = 126; header.writeUInt16BE(len, 2); }
    else { header = Buffer.alloc(10); header[1] = 127; header.writeUInt32BE(0, 2); header.writeUInt32BE(len, 6); }
    header[0] = 0x80 | opcode;
    try { this.socket.write(Buffer.concat([header, payload])); } catch (e) { this.destroy(); }
  }

  sendJSON(obj) { this.sendRaw(0x1, Buffer.from(JSON.stringify(obj), 'utf8')); }

  destroy() {
    if (this.closed) return;
    this.closed = true;
    try { this.socket.destroy(); } catch (e) { /* 已關閉 */ }
    this.server.onClose(this);
  }
}

// ---------- 業務邏輯 ----------
const peers = { sender: null, receiver: null };
let telemetryCount = 0;
let barcodeCount = 0;

const server = {
  onMessage(conn, text) {
    let msg;
    try { msg = JSON.parse(text); } catch (e) { slog('WARN', 'bad JSON from', conn.id); return; }

    switch (msg.type) {
      // --- 時鐘校正：receiver 送 t1，server 回 t2，receiver 自己記 t3 ---
      // offset = ((t2 - t1) + (t2 - t3)) / 2，取 20 次中位數（規格要求）
      case 'ping':
        conn.sendJSON({ type: 'pong', t1: msg.t1, t2: Date.now(), seq: msg.seq });
        return;

      case 'hello': {
        const role = msg.role === 'sender' ? 'sender' : 'receiver';
        if (peers[role] && peers[role] !== conn) {
          slog('INFO', `取代既有 ${role}`, peers[role].id, '→', conn.id);
          peers[role].destroy();
        }
        conn.role = role;
        peers[role] = conn;
        slog('INFO', 'hello', role, conn.id, 'ua=' + JSON.stringify(msg.ua || null));
        conn.sendJSON({ type: 'hello-ack', runid: ARGS.runid, serverTime: Date.now(), role });
        // 兩端都到位才通知 sender 開始（避免 sender 對著空氣送 offer）
        if (peers.sender && peers.receiver) {
          slog('INFO', '兩端就緒，通知 sender 開始協商');
          peers.sender.sendJSON({ type: 'peer-ready' });
        }
        return;
      }

      // --- SDP / ICE 轉送 ---
      case 'offer':
      case 'answer':
      case 'candidate': {
        const other = conn.role === 'sender' ? peers.receiver : peers.sender;
        if (!other) { slog('WARN', `${msg.type} 無對端可轉送（from ${conn.role}）`); return; }
        slog('INFO', 'relay', msg.type, conn.role, '→', other.role);
        // 完整 SDP 寫進信令 log：排查編解碼協商（profile-level-id、packetization-mode）要用
        if (msg.sdp) slog('SDP', msg.type, JSON.stringify(msg.sdp));
        other.sendJSON(msg);
        return;
      }

      // --- 遙測：每秒一筆 getStats 摘要 + 裝置狀態 ---
      case 'telemetry':
        telemetryCount++;
        recvStream.write(JSON.stringify({
          kind: 'telemetry', runid: ARGS.runid, serverRecvMs: Date.now(), ...msg
        }) + '\n');
        return;

      // --- 條碼取樣：2 Hz，用來算端到端延遲 ---
      case 'barcode':
        barcodeCount++;
        recvStream.write(JSON.stringify({
          kind: 'barcode', runid: ARGS.runid, serverRecvMs: Date.now(), ...msg
        }) + '\n');
        return;

      // --- sender 每幀的送出時刻（批次上報，避免每幀一個 WS 訊息）---
      case 'sent-frames':
        recvStream.write(JSON.stringify({
          kind: 'sent-frames', runid: ARGS.runid, serverRecvMs: Date.now(), ...msg
        }) + '\n');
        return;

      case 'note':
        slog('NOTE', conn.role, JSON.stringify(msg.text));
        recvStream.write(JSON.stringify({ kind: 'note', runid: ARGS.runid, serverRecvMs: Date.now(), ...msg }) + '\n');
        return;

      default:
        slog('WARN', '未知訊息類型', msg.type, 'from', conn.role);
    }
  },

  onClose(conn) {
    if (conn.role && peers[conn.role] === conn) {
      peers[conn.role] = null;
      slog('INFO', 'disconnect', conn.role, conn.id);
    }
  },
};

// ---------- HTTP ----------
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8',
               '.css': 'text/css; charset=utf-8', '.json': 'application/json; charset=utf-8' };

const httpServer = http.createServer((req, res) => {
  if (req.url === '/healthz') {
    res.writeHead(200, { 'Content-Type': 'application/json' });
    res.end(JSON.stringify({ runid: ARGS.runid, telemetryCount, barcodeCount,
                             sender: !!peers.sender, receiver: !!peers.receiver }));
    return;
  }
  // 僅服務 webroot 內的檔案；明確擋掉路徑穿越
  const rel = decodeURIComponent((req.url || '/').split('?')[0]);
  const file = path.join(ARGS.webroot, rel === '/' ? 'index.html' : rel);
  const root = path.resolve(ARGS.webroot);
  if (!path.resolve(file).startsWith(root + path.sep) && path.resolve(file) !== root) {
    res.writeHead(403); res.end('forbidden'); return;
  }
  fs.readFile(file, (err, data) => {
    if (err) { res.writeHead(404); res.end('not found'); return; }
    res.writeHead(200, { 'Content-Type': MIME[path.extname(file)] || 'application/octet-stream',
                         'Cache-Control': 'no-store' });
    res.end(data);
  });
});

httpServer.on('upgrade', (req, socket, head) => {
  const key = req.headers['sec-websocket-key'];
  if (req.headers.upgrade?.toLowerCase() !== 'websocket' || !key) {
    socket.destroy(); return;
  }
  const accept = crypto.createHash('sha1').update(key + WS_GUID).digest('base64');
  socket.write(
    'HTTP/1.1 101 Switching Protocols\r\n' +
    'Upgrade: websocket\r\n' +
    'Connection: Upgrade\r\n' +
    `Sec-WebSocket-Accept: ${accept}\r\n\r\n`
  );
  const conn = new WsConn(socket, server);
  if (head && head.length) conn.onData(head);
});

httpServer.listen(ARGS.port, '0.0.0.0', () => {
  slog('INFO', `signaling+telemetry listening on 0.0.0.0:${ARGS.port}`);
  slog('INFO', `runid=${ARGS.runid}`);
  slog('INFO', `遙測 JSONL → ${RECV_LOG}`);
  slog('INFO', `信令 log  → ${SIG_LOG}`);
});

// 每 30 秒把收到的筆數寫進 log，方便長時間測試時從檔案判斷是否還活著
setInterval(() => {
  slog('STATS', `telemetry=${telemetryCount} barcode=${barcodeCount} ` +
                `sender=${!!peers.sender} receiver=${!!peers.receiver}`);
}, 30000);

for (const sig of ['SIGINT', 'SIGTERM']) {
  process.on(sig, () => {
    slog('INFO', `收到 ${sig}，收尾`);
    recvStream.end(); sigStream.end();
    process.exit(0);
  });
}
