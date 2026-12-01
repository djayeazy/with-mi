#!/bin/bash
# With Mi P0 / 0.4 — iPhone 單輪量測：Mac 發送合成畫面 → iPhone WKWebView 接收
#
# 用法：scripts/41-ios-session.sh <stack:str0m|pion> <素材名稱> <fps> <秒數> [port]
#   例：scripts/41-ios-session.sh pion pattern-720p30 30 600
#
# 模擬器：SIM_UDID=<UDID> 改用 simctl 啟動（先跑 scripts/43-ios-sim-build-install.sh），只作功能參考
#
# T-14 完整鏈：CAPTURE=<模式> 改由 mac-capture 即時擷取編碼，經 stdin 交給 str0m-sender（只支援 str0m）
#   CAPTURE=pattern    開條碼視窗，Wei 按「選擇要擷取的視窗」後在 Picker 選「With Mi 條碼測試畫面」；可量延遲
#   CAPTURE=picker     同上但不開條碼視窗，選任何視窗（例如 Safari 的 YouTube）；只有 fps／掉幀，沒有延遲
#   CAPTURE=synthetic  不經 Picker，直接編碼條碼畫面（沒人在場時自測「編碼 → str0m → 手機」）
#   此時 <素材名稱> 只當標籤；送出 CSV 是條碼畫出時刻，str0m 的逐幀送出紀錄在 send-<runid>.rtp.csv
#   先建置：spikes/mac-capture/build.sh
#
# 前置：scripts/40-ios-build-install.sh 已成功（App 已安裝、DEVICE_ID 記在其 log），
#       且 iPhone 上已允許「本機網路」（HUMAN_TODO H-07）。
#
# 產出：logs/ios-<runid>.*（信令、接收遙測 JSONL、送出 CSV、發送端 log、分析報告）

set -uo pipefail
STACK="${1:?stack}"; PATTERN="${2:?pattern}"; FPS="${3:?fps}"; DURATION="${4:?seconds}"; PORT="${5:-8090}"
R="$(cd "$(dirname "$0")/.." && pwd)"
LOGS="$R/logs"; ART="$R/artifacts"
RUNID="ios${SIM_UDID:+-sim}-$STACK${TCP_LISTEN:+-usb}${CAPTURE:+-cap-$CAPTURE}-$PATTERN-$(date +%Y%m%d-%H%M%S)"
exec > >(tee "$LOGS/$RUNID.runner.log") 2>&1
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"

echo "WITHMI_P0_IOS_SESSION_START runid=$RUNID $(date '+%Y-%m-%d %H:%M:%S %z')"
fail() { echo "ERROR: $*"; exit 1; }

if [ -n "${CAPTURE:-}" ]; then
  [ "$STACK" = str0m ] || fail "CAPTURE 只支援 str0m"
  CAP_BIN="$R/spikes/mac-capture/build/mac-capture.app/Contents/MacOS/mac-capture"
  [ -x "$CAP_BIN" ] || fail "找不到 $CAP_BIN（spikes/mac-capture/build.sh）"
  H264="-"
else
  H264="$ART/$PATTERN.h264"
  [ -f "$H264" ] || fail "找不到素材 $H264（spikes/testsrc/make-pattern.sh）"
fi
if [ -z "${SIM_UDID:-}" ]; then
  DEVICE_ID=$(sed -n 's/^DEVICE_ID //p' "$LOGS/40-ios-build-install.log" 2>/dev/null | tail -1)
  [ -n "$DEVICE_ID" ] || fail "找不到 DEVICE_ID，請先跑 scripts/40-ios-build-install.sh"
fi
IFACE=$(route -n get default 2>/dev/null | awk '/interface:/{print $2}')
MAC_IP=$(ipconfig getifaddr "$IFACE")
# H-14：WS_URL=ws://127.0.0.1:47920/ws 讓信令走 App 內 USB 中繼（scripts/44-ios-usb-session.sh 會設好）
WS="${WS_URL:-ws://$MAC_IP:$PORT/ws}"

# CAPTURE 時：str0m 的逐幀送出另存，分析器讀的 send-<runid>.csv 由 mac-capture 寫條碼畫出時刻；
# 等人點 Picker 的時間另計，收工看 stdin 結束
SEND_LOG="$LOGS/send-$RUNID${CAPTURE:+.rtp}.csv"
SENDER_DUR="$DURATION"; [ -n "${CAPTURE:-}" ] && SENDER_DUR=$(( DURATION + 330 ))
case "$STACK" in
  str0m) SENDER=("$R/spikes/webrtc-str0m/target/release/str0m-sender" --h264 "$H264"
                 --ws "ws://127.0.0.1:$PORT/ws" --send-log "$SEND_LOG"
                 --loop --duration-secs "$SENDER_DUR" --fps "$FPS" --bind-ip "$MAC_IP"
                 # T-20：TCP_LISTEN=127.0.0.1:47910 改走 ICE-TCP（USB 隧道），需另跑 iproxy 與 usb-ice-bridge.py
                 ${TCP_LISTEN:+--tcp-listen "$TCP_LISTEN"} ${TCP_ADVERTISE:+--tcp-advertise "$TCP_ADVERTISE"}) ;;
  pion)  SENDER=("$R/spikes/webrtc-pion/pion-sender" -h264 "$H264"
                 -ws "ws://127.0.0.1:$PORT/ws" -send-log "$LOGS/send-$RUNID.csv"
                 -loop -duration-secs "$DURATION" -fps "$FPS") ;;
  *) fail "未知 stack $STACK" ;;
esac

if [ -n "${CAPTURE:-}" ]; then
  case "$CAPTURE" in
    synthetic) CAP_ARGS=(--source synthetic) ;;
    pattern)   CAP_ARGS=(--pattern) ;;
    picker)    CAP_ARGS=() ;;
    *) fail "未知 CAPTURE=$CAPTURE" ;;
  esac
  CAP=("$CAP_BIN" ${CAP_ARGS[@]+"${CAP_ARGS[@]}"} --out - --framed --duration "$DURATION" --fps "$FPS"
       --size 1280x720 --profile baseline --draw-log "$LOGS/send-$RUNID.csv" --log "$LOGS/capture-$RUNID.log")
fi

NODE_PID=""; SENDER_PID=""
cleanup() {
  for p in "$SENDER_PID" "$NODE_PID"; do [ -n "$p" ] && kill "$p" 2>/dev/null; done
}
trap cleanup EXIT INT TERM

node "$R/spikes/signaling/server.js" --port "$PORT" --runid "$RUNID" --logdir "$LOGS" \
  > "$LOGS/signal-$RUNID.stdout.log" 2>&1 &
NODE_PID=$!
sleep 1

# 每輪都重啟 App：頁面狀態歸零，uptimeMs 從 0 起算，10 分鐘平均才對得上
if [ -n "${SIM_UDID:-}" ]; then
  xcrun simctl launch --terminate-running-process "$SIM_UDID" tw.withmi.p0.iosshell -ws "$WS" \
    || fail "模擬器 App 啟動失敗（先跑 scripts/43-ios-sim-build-install.sh）"
else
  xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing \
    tw.withmi.p0.iosshell -ws "$WS" >/dev/null 2>&1 || fail "App 啟動失敗（iPhone 是否解鎖？）"
fi

echo ">>> 等待 iPhone 接收端連上 $WS"
for i in $(seq 1 60); do
  curl -s "http://127.0.0.1:$PORT/healthz" | grep -q '"receiver":true' && break
  sleep 1
done
curl -s "http://127.0.0.1:$PORT/healthz" | grep -q '"receiver":true' \
  || fail "60 秒內 iPhone 沒有連上（本機網路權限未允許？見 HUMAN_TODO H-07）"

if [ -n "${CAPTURE:-}" ]; then
  [ "$CAPTURE" = synthetic ] || echo ">>> 請在 Mac 上按「選擇要擷取的視窗」，再到 Picker 選視窗（${CAPTURE}）"
  ( "${CAP[@]}" 2>/dev/null | "${SENDER[@]}" ) > "$LOGS/sender-$RUNID.log" 2>&1 &
else
  "${SENDER[@]}" > "$LOGS/sender-$RUNID.log" 2>&1 &
fi
SENDER_PID=$!
echo ">>> 發送中 stack=$STACK pattern=$PATTERN fps=$FPS ${DURATION}s"
wait "$SENDER_PID"
SENDER_PID=""
sleep 3

node "$R/scripts/lib/analyze.js" --runid "$RUNID" | tee "$LOGS/analysis-$RUNID.txt"
echo "WITHMI_P0_IOS_SESSION_DONE runid=$RUNID $(date '+%Y-%m-%d %H:%M:%S %z')"
