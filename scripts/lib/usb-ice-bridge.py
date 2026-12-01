#!/usr/bin/env python3
"""T-20 WebRTC 走 USB：Mac 端橋接。H-14 起也用來讓信令走 USB（--str0m 改指向信令伺服器）。

usbmuxd 只能由 Mac 向手機發起連線，所以這裡經 iproxy 先連到手機 UsbRelay 的上行埠，
隨時備好 --spare 條。手機的 WebKit 連入中繼後，該條上行會開始有資料，
這時才連到 str0m 的 ICE-TCP 埠（--str0m），雙向轉送。

用法：python3 -I scripts/lib/usb-ice-bridge.py --uplink 47912 --str0m 127.0.0.1:47910 [--spare 2]
（iproxy 47912:47911 -u <UDID> 要先跑著）
信令：--uplink 47922 --str0m 127.0.0.1:8090（iproxy 47922:47921）。只搬位元組，任何手機主動的 TCP 都適用。
"""
import argparse
import socket
import threading
import time


def log(msg):
    print(f"{time.strftime('%H:%M:%S')} {msg}", flush=True)


def pump(src, dst, tag, counter):
    try:
        while True:
            d = src.recv(65536)
            if not d:
                break
            dst.sendall(d)
            counter[tag] += len(d)
    except OSError:
        pass
    finally:
        for s in (src, dst):
            try:
                s.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass


def uplink_worker(args, slots):
    while True:
        try:
            up = socket.create_connection(("127.0.0.1", args.uplink), timeout=5)
            up.settimeout(None)
        except OSError as e:
            log(f"上行連線失敗（iproxy 或手機 App 未就緒？）：{e}")
            time.sleep(1)
            continue
        log("上行備妥，等手機 WebKit 連入")
        try:
            first = up.recv(65536)
        except OSError:
            first = b""
        if not first:
            # iproxy 在手機埠沒開時會接受後立刻關閉，稍等再試
            up.close()
            time.sleep(1)
            continue
        slots.release()  # 這條開始使用，補一條新的備用
        host, port = args.str0m.rsplit(":", 1)
        try:
            down = socket.create_connection((host, int(port)), timeout=5)
        except OSError as e:
            # str0m 已結束時 WebKit 仍會重連，屬正常收尾
            log(f"連不上 str0m {args.str0m}：{e}，關閉這條上行")
            up.close()
            continue
        down.settimeout(None)
        down.sendall(first)
        counter = {"up": len(first), "down": 0}
        log(f"配對成功：手機 ⇄ str0m {down.getsockname()} → {args.str0m}")
        t = threading.Thread(target=pump, args=(down, up, "down", counter), daemon=True)
        t.start()
        pump(up, down, "up", counter)
        t.join()
        log(f"連線結束：手機→Mac {counter['up']} bytes，Mac→手機 {counter['down']} bytes")
        return


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--uplink", type=int, required=True)
    ap.add_argument("--str0m", required=True)
    ap.add_argument("--spare", type=int, default=2)
    args = ap.parse_args()

    slots = threading.Semaphore(args.spare)
    while True:
        slots.acquire()
        threading.Thread(target=uplink_worker, args=(args, slots), daemon=True).start()


if __name__ == "__main__":
    main()
