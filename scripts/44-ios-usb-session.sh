#!/bin/bash
# With Mi P0 / 0.6 — iPhone 單輪量測，影像與信令都走 USB（T-20、H-14）
#
# 用法：scripts/44-ios-usb-session.sh <stack:str0m> <素材名稱> <fps> <秒數> [port]
#   例：scripts/44-ios-usb-session.sh str0m pattern-720p30 30 60
#
# 做法：iproxy 把三個手機埠接到 Mac（ICE 上行 47911、信令上行 47921、介面查詢 47900），
#       兩支 usb-ice-bridge.py 分別接 str0m 的 ICE-TCP 埠與信令伺服器，再呼叫 41-ios-session.sh。
# candidate 宣告的 IP：TCP_ADVERTISE 有給就用；否則問手機現有介面，依序挑
#   en0 IPv4（Wi-Fi）→ 其他 IPv4 → 169.254 IPv4 → 非 fe80 的 IPv6。WebKit 會丟掉 127.0.0.1，所以不用。
# 前置：App 是 Debug 建置（CONFIG=Debug scripts/40-ios-build-install.sh），iPhone 接 USB 並解鎖。
# 產出：41 的產出，加上 logs/usb-<時間>-{ifaddrs,bridge-ice,bridge-signal}.txt

set -uo pipefail
PORT="${5:-8090}"
R="$(cd "$(dirname "$0")/.." && pwd)"
LOGS="$R/logs"; TAG="usb-$(date +%Y%m%d-%H%M%S)"
export PATH="/opt/homebrew/bin:$PATH"
fail() { echo "ERROR: $*"; exit 1; }

UDID="${UDID:-$(idevice_id -l 2>/dev/null | head -1)}"
[ -n "$UDID" ] || fail "USB 上找不到 iPhone（idevice_id -l 是空的）"

PIDS=()
cleanup() { for p in "${PIDS[@]}"; do kill "$p" 2>/dev/null; done; }
trap cleanup EXIT INT TERM

for m in 47912:47911 47922:47921 47902:47900; do
  iproxy "$m" -u "$UDID" >/dev/null 2>&1 & PIDS+=($!)
done
sleep 1.5

python3 -I - > "$LOGS/$TAG-ifaddrs.txt" <<'PY' || fail "查不到手機介面（App 是 Debug 建置並在前景嗎？）"
import socket
s = socket.create_connection(("127.0.0.1", 47902), timeout=5)
s.sendall(b"I")
d = b""
while True:
    x = s.recv(65536)
    if not x:
        break
    d += x
print(d.decode(), end="")
PY
echo ">>> 手機介面（$LOGS/$TAG-ifaddrs.txt）："; cat "$LOGS/$TAG-ifaddrs.txt"

ADV="${TCP_ADVERTISE:-$(python3 -I - "$LOGS/$TAG-ifaddrs.txt" <<'PY'
import sys
rows = [l.split() for l in open(sys.argv[1]) if len(l.split()) == 3]
def pick(cond):
    return next((a for n, f, a in rows if cond(n, f, a)), None)
print(pick(lambda n, f, a: n == "en0" and f == "ipv4")
      or pick(lambda n, f, a: f == "ipv4" and n != "lo0" and not a.startswith("169.254."))
      or pick(lambda n, f, a: f == "ipv4" and a.startswith("169.254."))
      or pick(lambda n, f, a: f == "ipv6" and n != "lo0" and not a.startswith("fe80") and "%" not in a)
      or "")
PY
)}"
[ -n "$ADV" ] || fail "手機沒有可宣告的介面位址"
echo ">>> ICE-TCP candidate 宣告 $ADV:47910"

python3 -I "$R/scripts/lib/usb-ice-bridge.py" --uplink 47912 --str0m 127.0.0.1:47910 \
  > "$LOGS/$TAG-bridge-ice.txt" 2>&1 & PIDS+=($!)
python3 -I "$R/scripts/lib/usb-ice-bridge.py" --uplink 47922 --str0m "127.0.0.1:$PORT" \
  > "$LOGS/$TAG-bridge-signal.txt" 2>&1 & PIDS+=($!)

WS_URL="ws://127.0.0.1:47920/ws" TCP_LISTEN="127.0.0.1:47910" TCP_ADVERTISE="$ADV" \
  "$R/scripts/41-ios-session.sh" "$@"
