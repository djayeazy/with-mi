#!/usr/bin/env node
/**
 * signaling-test.js — 信令伺服器的端到端測試
 *
 * 為什麼需要這支：spikes/signaling/server.js 的 WebSocket 伺服器端是手寫的
 * （RFC 6455，沒有用 ws 套件）。手寫的握手與框架解析一定要測，
 * 不然 2 小時測試跑到一半才發現訊息掉了就太晚了。
 *
 * 測試項目：
 *   1. HTTP 握手（Sec-WebSocket-Accept 計算）
 *   2. 文字框的遮罩/解遮罩，含 3 種長度編碼（<126、126–65535、>65535）
 *   3. ping/pong 時鐘校正回應
 *   4. 兩端就緒後發出 peer-ready
 *   5. offer / answer / candidate 雙向轉送
 *   6. telemetry 與 barcode 寫進 JSONL
 *   7. /healthz 計數
 *   8. 靜態檔案服務與路徑穿越防護
 *
 * 用法: node signaling-test.js
 */
'use strict';
const { spawn } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const http = require('http');
const net = require('net');
const os = require('os');
const path = require('path');

const PORT = 18099 + (process.pid % 500);
const ROOT = path.join(__dirname, '..', '..');
const LOGDIR = fs.mkdtempSync(path.join(os.tmpdir(), 'withmi-sig-'));
const RUNID = 'selftest';

let failures = 0;
const check = (c, m) => { console.log((c ? '  PASS  ' : '  FAIL  ') + m); if (!c) failures++; };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ---------- 最小 WebSocket client（client 端必須遮罩）----------
class Client {
  constructor() { this.messages = []; this.buf = Buffer.alloc(0); this.open = false; }

  connect(port) {
    return new Promise((resolve, reject) => {
      const key = crypto.randomBytes(16).toString('base64');
      this.expectAccept = crypto.createHash('sha1')
        .update(key + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
      this.sock = net.connect(port, '127.0.0.1', () => {
        this.sock.write(
          `GET /ws HTTP/1.1\r\nHost: 127.0.0.1:${port}\r\n` +
          `Upgrade: websocket\r\nConnection: Upgrade\r\n` +
          `Sec-WebSocket-Key: ${key}\r\nSec-WebSocket-Version: 13\r\n\r\n`
        );
      });
      this.sock.on('error', reject);
      this.sock.on('data', (d) => {
        if (!this.open) {
          this.buf = Buffer.concat([this.buf, d]);
          const i = this.buf.indexOf('\r\n\r\n');
          if (i < 0) return;
          const head = this.buf.slice(0, i).toString();
          this.handshake = head;
          this.buf = this.buf.slice(i + 4);
          this.open = true;
          resolve(this);
          if (!this.buf.length) return;
          d = Buffer.alloc(0);
        }
        this.buf = Buffer.concat([this.buf, d]);
        this._drain();
      });
    });
  }

  _drain() {
    for (;;) {
      const b = this.buf;
      if (b.length < 2) return;
      const opcode = b[0] & 0x0f;
      let len = b[1] & 0x7f, off = 2;
      if (len === 126) { if (b.length < 4) return; len = b.readUInt16BE(2); off = 4; }
      else if (len === 127) { if (b.length < 10) return; len = b.readUInt32BE(6); off = 10; }
      if (b.length < off + len) return;
      const payload = b.slice(off, off + len);
      this.buf = b.slice(off + len);
      if (opcode === 0x1) {
        try { this.messages.push(JSON.parse(payload.toString('utf8'))); }
        catch (e) { this.messages.push({ _raw: payload.toString('utf8') }); }
      }
    }
  }

  send(obj) {
    const payload = Buffer.from(typeof obj === 'string' ? obj : JSON.stringify(obj), 'utf8');
    const mask = crypto.randomBytes(4);
    const len = payload.length;
    let header;
    if (len < 126) { header = Buffer.alloc(2); header[1] = 0x80 | len; }
    else if (len < 65536) { header = Buffer.alloc(4); header[1] = 0x80 | 126; header.writeUInt16BE(len, 2); }
    else { header = Buffer.alloc(10); header[1] = 0x80 | 127; header.writeUInt32BE(0, 2); header.writeUInt32BE(len, 6); }
    header[0] = 0x81;
    const masked = Buffer.from(payload);
    for (let i = 0; i < masked.length; i++) masked[i] ^= mask[i % 4];
    this.sock.write(Buffer.concat([header, mask, masked]));
  }

  waitFor(type, timeoutMs) {
    const deadline = Date.now() + (timeoutMs || 3000);
    return new Promise((resolve, reject) => {
      const poll = () => {
        const i = this.messages.findIndex((m) => m.type === type);
        if (i >= 0) return resolve(this.messages[i]);
        if (Date.now() > deadline) return reject(new Error('等不到訊息: ' + type));
        setTimeout(poll, 20);
      };
      poll();
    });
  }

  // 把一則訊息切成多個分片送出（第一片 opcode=text、其後 continuation），
  // 模擬 Go gorilla/websocket 對超過 4 KB 訊息的行為
  sendFragmented(obj, chunk) {
    const payload = Buffer.from(JSON.stringify(obj), 'utf8');
    for (let off = 0; off < payload.length; off += chunk) {
      const part = payload.slice(off, off + chunk);
      const fin = off + chunk >= payload.length;
      const opcode = off === 0 ? 0x1 : 0x0;
      const mask = crypto.randomBytes(4);
      let header;
      if (part.length < 126) { header = Buffer.alloc(2); header[1] = 0x80 | part.length; }
      else { header = Buffer.alloc(4); header[1] = 0x80 | 126; header.writeUInt16BE(part.length, 2); }
      header[0] = (fin ? 0x80 : 0) | opcode;
      const masked = Buffer.from(part);
      for (let i = 0; i < masked.length; i++) masked[i] ^= mask[i % 4];
      this.sock.write(Buffer.concat([header, mask, masked]));
    }
  }

  close() { try { this.sock.destroy(); } catch (e) { /* 已關閉 */ } }
}

function httpGet(port, p) {
  return new Promise((resolve) => {
    http.get({ host: '127.0.0.1', port, path: p }, (res) => {
      let body = '';
      res.on('data', (c) => { body += c; });
      res.on('end', () => resolve({ status: res.statusCode, body }));
    }).on('error', () => resolve({ status: 0, body: '' }));
  });
}

(async () => {
  console.log('WITHMI_P0_SIGNALING_TEST_START');
  console.log(`port=${PORT} logdir=${LOGDIR}`);
  console.log('');

  const srv = spawn('node', [path.join(ROOT, 'spikes', 'signaling', 'server.js'),
    '--port', String(PORT), '--runid', RUNID, '--logdir', LOGDIR], { stdio: 'pipe' });
  let srvOut = '';
  srv.stdout.on('data', (d) => { srvOut += d; });
  srv.stderr.on('data', (d) => { srvOut += d; });

  try {
    await sleep(900);

    // --- 1) 握手 ---
    const recv = await new Client().connect(PORT);
    check(/101 Switching Protocols/.test(recv.handshake), 'HTTP 101 握手成功');
    check(recv.handshake.includes('Sec-WebSocket-Accept: ' + recv.expectAccept),
      'Sec-WebSocket-Accept 計算正確');

    // --- 2) hello / hello-ack ---
    recv.send({ type: 'hello', role: 'receiver', ua: { userAgent: 'selftest' } });
    const ack = await recv.waitFor('hello-ack');
    check(ack.runid === RUNID, `hello-ack 帶回 runid（${ack.runid}）`);
    check(ack.role === 'receiver', 'hello-ack 帶回 role');

    // --- 3) ping/pong ---
    const t1 = Date.now();
    recv.send({ type: 'ping', t1, seq: 1 });
    const pong = await recv.waitFor('pong');
    check(pong.t1 === t1, 'pong 回傳原始 t1');
    check(typeof pong.t2 === 'number' && pong.t2 >= t1, 'pong 帶伺服器時刻 t2');
    check(pong.seq === 1, 'pong 回傳 seq');

    // --- 4) peer-ready ---
    const send = await new Client().connect(PORT);
    send.send({ type: 'hello', role: 'sender', ua: { stack: 'selftest' } });
    await send.waitFor('hello-ack');
    const ready = await send.waitFor('peer-ready');
    check(!!ready, '兩端就緒後 sender 收到 peer-ready');

    // --- 5) SDP / ICE 轉送 ---
    send.send({ type: 'offer', sdp: 'v=0\r\no=- 1 1 IN IP4 127.0.0.1\r\n' });
    const gotOffer = await recv.waitFor('offer');
    check(gotOffer.sdp.startsWith('v=0'), 'offer 由 sender 轉送到 receiver');

    recv.send({ type: 'answer', sdp: 'v=0\r\nANSWER\r\n' });
    const gotAnswer = await send.waitFor('answer');
    check(gotAnswer.sdp.includes('ANSWER'), 'answer 由 receiver 轉送到 sender');

    recv.send({ type: 'candidate', candidate: 'candidate:1 1 udp 2130706431 192.168.1.2 50000 typ host',
                sdpMid: '0', sdpMLineIndex: 0 });
    const gotCand = await send.waitFor('candidate');
    check(gotCand.candidate.includes('typ host'), 'candidate 轉送成功');

    // --- 5b) 分片訊息（Pion 的 SDP offer 會被切成多片）---
    const bigSdp = 'v=0\r\n' + 'a=x\r\n'.repeat(2000);
    send.sendFragmented({ type: 'offer', sdp: bigSdp }, 4096);
    recv.messages = recv.messages.filter((m) => m.type !== 'offer');
    const gotFrag = await recv.waitFor('offer');
    check(gotFrag.sdp === bigSdp, `分片訊息重組後完整轉送（${bigSdp.length} 字元，4096 一片）`);

    // --- 6) 長度編碼：126–65535 與 >65535 ---
    const mid = 'x'.repeat(3000);
    recv.send({ type: 'note', text: mid });
    const big = 'y'.repeat(70000);
    recv.send({ type: 'note', text: big });

    // --- 7) telemetry / barcode 寫檔 ---
    for (let i = 0; i < 5; i++) {
      recv.send({ type: 'telemetry', seq: i, haveInbound: true, fpsDerived: 29.9 });
      recv.send({ type: 'barcode', frameIdx: i, displayMsServerAxis: Date.now() });
    }
    await sleep(500);

    const jsonl = fs.readFileSync(path.join(LOGDIR, `recv-${RUNID}.jsonl`), 'utf8')
      .split('\n').filter(Boolean).map((l) => JSON.parse(l));
    check(jsonl.filter((o) => o.kind === 'telemetry').length === 5, 'telemetry 寫入 5 筆');
    check(jsonl.filter((o) => o.kind === 'barcode').length === 5, 'barcode 寫入 5 筆');
    const notes = jsonl.filter((o) => o.kind === 'note');
    check(notes.some((n) => n.text && n.text.length === 3000),
      '3000 byte 訊息（16-bit 長度編碼）完整送達');
    check(notes.some((n) => n.text && n.text.length === 70000),
      '70000 byte 訊息（64-bit 長度編碼）完整送達');

    // --- 8) /healthz ---
    const hz = await httpGet(PORT, '/healthz');
    const h = JSON.parse(hz.body);
    check(h.telemetryCount === 5 && h.barcodeCount === 5,
      `/healthz 計數正確（telemetry=${h.telemetryCount} barcode=${h.barcodeCount}）`);
    check(h.sender === true && h.receiver === true, '/healthz 反映兩端都在線');

    // --- 9) 靜態檔案與路徑穿越 ---
    const idx = await httpGet(PORT, '/');
    check(idx.status === 200 && idx.body.includes('<video'), '靜態服務回傳接收端頁面');
    const bc = await httpGet(PORT, '/barcode.js');
    check(bc.status === 200 && bc.body.includes('BarcodeSampler'), '靜態服務回傳 barcode.js');
    const trav = await httpGet(PORT, '/../../PROJECT_STATE.md');
    check(trav.status === 403 || trav.status === 404,
      `路徑穿越被擋（狀態 ${trav.status}）`);

    // --- 10) 取代同角色連線 ---
    const recv2 = await new Client().connect(PORT);
    recv2.send({ type: 'hello', role: 'receiver' });
    await recv2.waitFor('hello-ack');
    await sleep(200);
    check(/取代既有 receiver/.test(srvOut), '同角色重複連線時取代舊連線');

    recv.close(); recv2.close(); send.close();
  } catch (e) {
    console.log('  FAIL  測試過程拋出例外: ' + (e.stack || e.message));
    failures++;
  } finally {
    srv.kill('SIGTERM');
    await sleep(300);
    srv.kill('SIGKILL');
    if (failures) {
      console.log('');
      console.log('--- 伺服器輸出 ---');
      console.log(srvOut.split('\n').slice(-30).join('\n'));
    }
    fs.rmSync(LOGDIR, { recursive: true, force: true });
  }

  console.log('');
  console.log(failures === 0 ? 'WITHMI_P0_SIGNALING_TEST_PASS'
                             : `WITHMI_P0_SIGNALING_TEST_FAIL failures=${failures}`);
  process.exit(failures === 0 ? 0 : 1);
})();
