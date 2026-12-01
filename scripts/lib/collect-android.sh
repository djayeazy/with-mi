#!/bin/bash
# With Mi P0 / 0.4 — Android 實機量測（建置 → 安裝 → 啟動 → 收遙測 → 分析）
#
# 【為什麼一次只測一支手機】
# spikes/signaling/server.js 同時只保留一個 receiver 連線（第二個會取代第一個）。
# 而且三支手機同時跑會互相搶 Wi-Fi 頻寬與 Mac 的 CPU，fps 與延遲數據就失去可比性。
# 所以本腳本**逐台依序**量測，每台一個獨立 runid 與獨立 port。
#
# 用法：
#   collect-android.sh [時長秒數] [stack:str0m|pion] [解析度:720p|480p]
# 預設：600 秒（M0 門檻要求 10 分鐘平均 fps）、str0m、720p

set -uo pipefail

DURATION="${1:-600}"
STACK="${2:-str0m}"
RES="${3:-720p}"

R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LOGS="$R/logs"
ART="$R/artifacts"
mkdir -p "$LOGS"

MASTER_LOG="$LOGS/30-collect-android.log"
exec > >(tee -a "$MASTER_LOG") 2>&1

# shellcheck source=/dev/null
[ -f "$R/scripts/lib/android-env.sh" ] && source "$R/scripts/lib/android-env.sh"
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$PATH"

echo ""
echo "WITHMI_P0_ANDROID_COLLECT_START $(date '+%Y-%m-%d %H:%M:%S %z')"
echo "duration=${DURATION}s stack=$STACK res=$RES"

# ---------- 前置檢查 ----------
H264="$ART/pattern-${RES}30.h264"
[ -f "$H264" ] || { echo "ERROR: 找不到素材 $H264 — 請先跑 scripts/10-build-all.command"; exit 1; }
command -v adb >/dev/null || { echo "ERROR: 缺 adb"; exit 1; }
command -v gradle >/dev/null || { echo "ERROR: 缺 gradle — 請先跑 scripts/03-install-android-sdk.command"; exit 1; }
command -v node >/dev/null || { echo "ERROR: 缺 node"; exit 1; }

case "$STACK" in
  str0m) SENDER="$R/spikes/webrtc-str0m/target/release/str0m-sender" ;;
  pion)  SENDER="$R/spikes/webrtc-pion/pion-sender" ;;
  *) echo "ERROR: 未知 stack '$STACK'"; exit 2 ;;
esac
[ -x "$SENDER" ] || { echo "ERROR: 找不到 $SENDER — 請先跑 scripts/10-build-all.command"; exit 1; }

# ---------- 區網 IP ----------
# 盤點發現 en0 與 en1 都有 192.168.50.x 的位址。固定用一個，
# 否則 ICE 可能在不同次測試選到不同路徑，延遲數據就不可比（見 docs/env-inventory.md）。
LAN_IP="${WITHMI_LAN_IP:-$(ipconfig getifaddr en0 2>/dev/null)}"
[ -n "$LAN_IP" ] || LAN_IP="$(ipconfig getifaddr en1 2>/dev/null)"
[ -n "$LAN_IP" ] || { echo "ERROR: 取不到區網 IP，請用 WITHMI_LAN_IP=x.x.x.x 指定"; exit 1; }
echo "LAN_IP=$LAN_IP（手機將連到這個位址）"

# ---------- 建置 APK ----------
APK="$R/spikes/android-shell/app/build/outputs/apk/debug/app-debug.apk"
echo ""
echo ">>> 建置 Android APK"
( cd "$R/spikes/android-shell" && gradle --no-daemon assembleDebug ) 2>&1 | tail -25
if [ ! -f "$APK" ]; then
  echo "ERROR: 建置失敗，找不到 $APK"
  echo "完整錯誤見上方（也在 $MASTER_LOG）"
  exit 1
fi
echo "APK: $(ls -l "$APK")"

# ---------- 列出裝置 ----------
adb start-server 2>&1 | head -2
sleep 2
mapfile -t DEVICES < <(adb devices | awk 'NR>1 && $2=="device" {print $1}')
UNAUTH=$(adb devices | awk 'NR>1 && NF>1 && $2!="device" {print $0}')
if [ -n "$UNAUTH" ]; then
  echo "⚠️ 以下裝置未授權或離線（請在手機上允許 USB 偵錯）："
  echo "$UNAUTH"
fi
if [ "${#DEVICES[@]}" -eq 0 ]; then
  echo "ERROR: adb 看不到任何已授權裝置 — 見 docs/HUMAN_TODO.md H-04"
  exit 1
fi
echo "偵測到 ${#DEVICES[@]} 台裝置: ${DEVICES[*]}"

# ---------- 逐台量測 ----------
PORT_BASE="${WITHMI_PORT_BASE:-8090}"
IDX=0
RESULTS=()

for SERIAL in "${DEVICES[@]}"; do
  PORT=$(( PORT_BASE + IDX ))
  IDX=$(( IDX + 1 ))

  MODEL=$(adb -s "$SERIAL" shell getprop ro.product.model 2>/dev/null | tr -d '\r' | tr ' /' '__')
  RELEASE=$(adb -s "$SERIAL" shell getprop ro.build.version.release 2>/dev/null | tr -d '\r')
  SDKINT=$(adb -s "$SERIAL" shell getprop ro.build.version.sdk 2>/dev/null | tr -d '\r')
  WVVER=$(adb -s "$SERIAL" shell dumpsys package com.google.android.webview 2>/dev/null | grep -m1 versionName | tr -d '\r' | sed 's/.*versionName=//')

  RUNID="android-${MODEL}-sdk${SDKINT}-${RES}-${STACK}-$(date +%Y%m%d-%H%M%S)"
  echo ""
  echo "========================================================"
  echo ">>> 裝置 $SERIAL : $MODEL / Android $RELEASE (SDK $SDKINT)"
  echo ">>> WebView 版本: ${WVVER:-讀不到}"
  echo ">>> runid=$RUNID port=$PORT"
  echo "========================================================"

  NODE_PID=""; SENDER_PID=""; LOGCAT_PID=""
  cleanup_dev() {
    adb -s "$SERIAL" shell am force-stop tw.withmi.p0 2>/dev/null
    for p in "$LOGCAT_PID" "$SENDER_PID" "$NODE_PID"; do
      [ -n "$p" ] && kill "$p" 2>/dev/null
    done
    sleep 1
    for p in "$LOGCAT_PID" "$SENDER_PID" "$NODE_PID"; do
      [ -n "$p" ] && kill -9 "$p" 2>/dev/null
    done
  }
  trap cleanup_dev EXIT INT TERM

  # 1) 安裝
  echo ">>> adb install"
  adb -s "$SERIAL" install -r -g "$APK" 2>&1 | tail -5

  # 2) 信令伺服器
  node "$R/spikes/signaling/server.js" --port "$PORT" --runid "$RUNID" --logdir "$LOGS" \
    > "$LOGS/signal-$RUNID.stdout.log" 2>&1 &
  NODE_PID=$!
  sleep 2
  kill -0 "$NODE_PID" 2>/dev/null || { echo "ERROR: 信令伺服器啟動失敗"; cleanup_dev; continue; }

  # 3) logcat（規格要求的交叉驗證來源）
  adb -s "$SERIAL" logcat -c 2>/dev/null
  adb -s "$SERIAL" logcat -v time WithMiP0:I chromium:I cr_media:I OMXClient:I \
      MediaCodec:I SurfaceUtils:I ACodec:I ThermalManagerService:I '*:S' \
      > "$LOGS/logcat-$RUNID.log" 2>&1 &
  LOGCAT_PID=$!

  # 4) 啟動 App（把裝置喚醒並解鎖螢幕，否則 WebView 會被節流）
  adb -s "$SERIAL" shell input keyevent KEYCODE_WAKEUP 2>/dev/null
  adb -s "$SERIAL" shell input keyevent KEYCODE_MENU 2>/dev/null
  adb -s "$SERIAL" shell svc power stayon usb 2>/dev/null
  echo ">>> 啟動 App"
  adb -s "$SERIAL" shell am start -n tw.withmi.p0/.MainActivity \
      -e ws "ws://$LAN_IP:$PORT/ws" 2>&1 | tail -3
  sleep 4

  # 5) 發送端
  echo ">>> 啟動發送端（$STACK）"
  if [ "$STACK" = "str0m" ]; then
    "$SENDER" --h264 "$H264" --ws "ws://127.0.0.1:$PORT/ws" \
              --send-log "$LOGS/send-$RUNID.csv" --loop \
              --duration-secs "$DURATION" --bind-ip "$LAN_IP" \
              > "$LOGS/sender-$RUNID.log" 2>&1 &
  else
    "$SENDER" -h264 "$H264" -ws "ws://127.0.0.1:$PORT/ws" \
              -send-log "$LOGS/send-$RUNID.csv" -loop \
              -duration-secs "$DURATION" \
              > "$LOGS/sender-$RUNID.log" 2>&1 &
  fi
  SENDER_PID=$!
  sleep 3
  kill -0 "$SENDER_PID" 2>/dev/null || {
    echo "ERROR: 發送端啟動失敗，見 logs/sender-$RUNID.log"
    tail -20 "$LOGS/sender-$RUNID.log"
    cleanup_dev; continue
  }

  # 6) 等待並每 60 秒回報一次活著的證據（含 adb 側的電池溫度交叉驗證）
  echo ">>> 量測中（${DURATION}s）"
  ADB_TEMP_CSV="$LOGS/adb-battery-$RUNID.csv"
  echo "elapsed_sec,battery_temp_deciC,battery_level,cpu_app_pct" > "$ADB_TEMP_CSV"
  T0=$(date +%s)
  while :; do
    NOW=$(date +%s); EL=$(( NOW - T0 ))
    [ "$EL" -ge "$DURATION" ] && break
    kill -0 "$SENDER_PID" 2>/dev/null || { echo ">>> 發送端已結束（${EL}s）"; break; }

    TEMP=$(adb -s "$SERIAL" shell dumpsys battery 2>/dev/null | awk -F': *' '/temperature/{print $2}' | tr -d '\r')
    LEVELV=$(adb -s "$SERIAL" shell dumpsys battery 2>/dev/null | awk -F': *' '/^  level/{print $2}' | tr -d '\r')
    echo "$EL,${TEMP:-},${LEVELV:-}," >> "$ADB_TEMP_CSV"

    HEALTH=$(curl -s --max-time 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
    echo "    t=${EL}s health=$HEALTH batt_temp=${TEMP:-?}"
    sleep 60
  done

  # 7) 收尾並分析
  echo ">>> 收尾"
  cleanup_dev
  trap - EXIT INT TERM
  sleep 1

  echo ""
  echo ">>> 分析 runid=$RUNID"
  ANALYSIS="$LOGS/analysis-$RUNID.txt"
  if node "$R/scripts/lib/analyze.js" --runid "$RUNID" > "$ANALYSIS" 2>&1; then
    cat "$ANALYSIS"
  else
    echo "ERROR: 分析失敗"
    cat "$ANALYSIS"
  fi
  node "$R/scripts/lib/analyze.js" --runid "$RUNID" --json > "$LOGS/analysis-$RUNID.json" 2>/dev/null

  # 把這一台的關鍵結論留在 logcat 旁邊，方便 m0-report 引用
  {
    echo "runid=$RUNID"
    echo "serial=$SERIAL model=$MODEL android=$RELEASE sdk=$SDKINT"
    echo "webview=${WVVER:-讀不到}"
    echo "res=$RES stack=$STACK duration=${DURATION}s"
    echo "logs:"
    echo "  analysis = $ANALYSIS"
    echo "  recv     = $LOGS/recv-$RUNID.jsonl"
    echo "  send     = $LOGS/send-$RUNID.csv"
    echo "  logcat   = $LOGS/logcat-$RUNID.log"
    echo "  adb_batt = $ADB_TEMP_CSV"
    echo "  signal   = $LOGS/signal-$RUNID.log"
  } > "$LOGS/device-$RUNID.meta"

  RESULTS+=("$RUNID")

  # 讓手機降溫再測下一台，避免前一輪的熱節流污染下一輪
  if [ "$IDX" -lt "${#DEVICES[@]}" ]; then
    echo ">>> 等 60 秒讓裝置降溫再測下一台"
    sleep 60
  fi
done

echo ""
echo "========================================================"
echo ">>> 全部完成，共 ${#RESULTS[@]} 台"
for r in "${RESULTS[@]:-}"; do [ -n "$r" ] && echo "  $r"; done
echo "WITHMI_P0_ANDROID_COLLECT_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
