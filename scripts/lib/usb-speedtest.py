#!/usr/bin/env python3
"""T-19 USB 隧道吞吐量：連到 iproxy 轉出來的本機埠，對手機的 SpeedTestServer 測速。

用法：python3 -I scripts/lib/usb-speedtest.py --port 47901 --mode D|U [--secs 30]
  D：下行（Mac → iPhone），以手機每秒回報的收到位元組數計算
  U：上行（iPhone → Mac），以 Mac 每秒收到的位元組數計算
輸出：每秒 Mbps，最後一行 SUMMARY mode=… mean_mbps=… min_mbps=… total_bytes=…
平均與最低值排除第 1 秒（TCP 慢啟動）；完整數列仍照列。
"""
import argparse
import socket
import threading
import time


def mbps(n):
    return n * 8 / 1e6


def download(sock, secs):
    per_sec, end = [], {}

    def reader():
        buf = b""
        while True:
            d = sock.recv(4096)
            if not d:
                return
            buf += d
            while b"\n" in buf:
                line, buf = buf.split(b"\n", 1)
                parts = line.decode().split()
                if parts[0] == "END":
                    end["bytes"], end["ms"] = int(parts[1]), int(parts[2])
                else:
                    per_sec.append(int(parts[1]))
                    print(f"sec={parts[0]} mbps={mbps(int(parts[1])):.1f}", flush=True)

    t = threading.Thread(target=reader, daemon=True)
    t.start()
    chunk = bytes(256 * 1024)
    deadline = time.monotonic() + secs
    while time.monotonic() < deadline:
        sock.sendall(chunk)
    sock.shutdown(socket.SHUT_WR)
    t.join(timeout=10)
    # 手機的 END 行沒收到時，用每秒回報加總（不含最後不滿 1 秒的零頭）
    return per_sec, end.get("bytes", sum(per_sec)), end.get("ms", len(per_sec) * 1000)


def upload(sock, secs):
    per_sec, total, bucket = [], 0, 0
    start = time.monotonic()
    next_tick = start + 1
    sock.settimeout(1)
    while True:
        now = time.monotonic()
        if now >= next_tick:
            per_sec.append(bucket)
            print(f"sec={len(per_sec)} mbps={mbps(bucket):.1f}", flush=True)
            bucket, next_tick = 0, next_tick + 1
            if len(per_sec) >= secs:
                break
        try:
            d = sock.recv(1 << 20)
        except socket.timeout:
            continue
        if not d:
            break
        total += len(d)
        bucket += len(d)
    return per_sec, total, int((time.monotonic() - start) * 1000)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, required=True)
    ap.add_argument("--mode", choices=["D", "U"], required=True)
    ap.add_argument("--secs", type=int, default=30)
    a = ap.parse_args()

    sock = socket.create_connection(("127.0.0.1", a.port), timeout=10)
    sock.settimeout(None)
    sock.sendall(a.mode.encode())
    per_sec, total, ms = (download if a.mode == "D" else upload)(sock, a.secs)
    sock.close()

    steady = per_sec[1:] or per_sec
    mean = mbps(sum(steady) / len(steady)) if steady else 0
    low = mbps(min(steady)) if steady else 0
    print(f"SUMMARY mode={a.mode} secs={len(per_sec)} mean_mbps={mean:.1f} min_mbps={low:.1f} "
          f"total_bytes={total} elapsed_ms={ms}")


if __name__ == "__main__":
    main()
