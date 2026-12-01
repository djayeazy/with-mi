#!/bin/bash
# M1 1.4：Android App 建置、安裝，並用 adb 把配對碼直接交給 App（不經相機），等第一次連線
#
# 用法：scripts/p1/android-pair.sh [data 資料夾，預設 build/p1-android-agent-data] [port，預設 47800]
#   環境變數 HOSTS：QR 裡放的 IP。模擬器預設 10.0.2.2（模擬器看到的 Mac 本機）；實機不設，用 Agent 偵測的區網 IP
#   環境變數 NO_BUILD=1：跳過 gradle 建置
#   配對完的 data 資料夾直接給 agent-restart-test.sh、wifi-reconnect-test.sh（adb 模式）用。
# 產出：logs/p1-android-pair-<時間>.jsonl（Agent 事件）、.log、-logcat.txt
set -uo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DATA="${1:-$R/build/p1-android-agent-data}"; PORT="${2:-47800}"
RUN="p1-android-pair-$(date +%Y%m%d-%H%M%S)"
EV="$R/logs/$RUN.jsonl"; LOG="$R/logs/$RUN.log"; OUT="$R/logs/$RUN.stdout"
BIN="$R/target/debug/withmi-agentd"
APK="$R/apps/android/app/build/outputs/apk/debug/app-debug.apk"
export JAVA_HOME="${JAVA_HOME:-/opt/homebrew/opt/openjdk@17/libexec/openjdk.jdk/Contents/Home}"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
ADB="$ANDROID_HOME/platform-tools/adb"
[ -x "$BIN" ] || { echo "ERROR 找不到 ${BIN}，先執行 cargo build -p withmi-agent-core --bin withmi-agentd"; exit 1; }
[ "$("$ADB" get-state 2>/dev/null)" = device ] || { echo "ERROR adb 找不到裝置（模擬器開了嗎？實機有允許 USB 偵錯嗎？）"; exit 1; }

if [ -z "${HOSTS+x}" ] && "$ADB" shell getprop ro.kernel.qemu 2>/dev/null | grep -q 1; then HOSTS=10.0.2.2; fi
if [ -z "${NO_BUILD:-}" ]; then
  (cd "$R/apps/android" && ./gradlew -q :app:assembleDebug) || { echo "ERROR gradle 建置失敗"; exit 1; }
fi
"$ADB" install -r "$APK" >/dev/null || { echo "ERROR adb install 失敗"; exit 1; }

EXTRA=()
[ -n "${HOSTS:-}" ] && EXTRA=(--hosts "$HOSTS")
"$BIN" --data "$DATA" --port "$PORT" --pair --log "$EV" ${EXTRA[@]+"${EXTRA[@]}"} >"$OUT" 2>"$LOG" & AGENT=$!
LOGCAT=""
trap 'kill -TERM $AGENT $LOGCAT 2>/dev/null' EXIT
for _ in $(seq 1 100); do grep -q '^WITHMI_PAIR_URI ' "$OUT" 2>/dev/null && break; sleep 0.1; done
URI=$(sed -n 's/^WITHMI_PAIR_URI //p' "$OUT" | head -1)
[ -n "$URI" ] || { echo "ERROR Agent 沒有輸出配對碼（log：${LOG}）"; exit 1; }

"$ADB" logcat -c
"$ADB" logcat -v time '*:I' > "$R/logs/$RUN-logcat.txt" 2>&1 & LOGCAT=$!
"$ADB" shell am force-stop tw.withmi.app
# 單引號包住：URI 裡的 & 不能讓裝置端的 shell 吃掉
"$ADB" shell "am start -n tw.withmi.app/.MainActivity --es pairURI '$URI'" >/dev/null
echo "已把配對碼交給 App，等待配對與第一次連線…"
for _ in $(seq 1 600); do
  if grep -q '"event":"connected"' "$EV" 2>/dev/null; then
    grep -h '"event":"paired"' "$EV" | tail -1
    echo "WITHMI_P1_PAIRED data=$DATA events=$EV"
    exit 0
  fi
  sleep 0.1
done
echo "ERROR 60 秒內沒有配對成功（Agent log：${LOG}；logcat：logs/$RUN-logcat.txt）"
exit 1
