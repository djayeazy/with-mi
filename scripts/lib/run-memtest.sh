#!/bin/bash
# With Mi P0 / 0.3 — 2 小時連續串流 + 每分鐘 RSS 取樣
#
# 這支是「長時間執行的實際工作者」，由 20-/21- 的 .command 以 nohup 背景啟動。
# 設計成背景執行是刻意的：代理不坐等 2 小時，只定時讀 CSV 判斷結果
# （見 docs/agent-rules.md §3）。
#
# 用法（通常不直接呼叫）：
#   run-memtest.sh <stack:str0m|pion> <duration_secs> <port>
#
# 產出：
#   logs/memtest-<runid>.csv        每分鐘一列 RSS（本檔是 M0 門檻「str0m 穩定性」的唯一依據）
#   logs/memtest-<runid>.summary    收尾摘要（起始/最大/結束 RSS 與成長率）
#   logs/memtest-<runid>.runner.log 本腳本自己的 log
#   logs/signal-<runid>.log         信令伺服器
#   logs/recv-<runid>.jsonl         接收端遙測
#   logs/send-<runid>.csv           每幀送出時刻
#   logs/sender-<runid>.log         發送端 stderr
#   logs/chrome-<runid>.log         headless Chrome stderr

set -uo pipefail

STACK="${1:-str0m}"
DURATION="${2:-7200}"
PORT="${3:-8080}"

R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
LOGS="$R/logs"
ART="$R/artifacts"
mkdir -p "$LOGS"

RUNID="${STACK}-$(date +%Y%m%d-%H%M%S)"
RUNNER_LOG="$LOGS/memtest-$RUNID.runner.log"
CSV="$LOGS/memtest-$RUNID.csv"
SUMMARY="$LOGS/memtest-$RUNID.summary"

exec > >(tee "$RUNNER_LOG") 2>&1

export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$HOME/go/bin:$PATH"

echo "WITHMI_P0_MEMTEST_START $(date '+%Y-%m-%d %H:%M:%S %z')"
echo "runid=$RUNID stack=$STACK duration=${DURATION}s port=$PORT"

# ---------- 前置檢查（缺東西就立刻失敗，不要跑兩小時才發現）----------
H264="$ART/pattern-720p30.h264"
[ -f "$H264" ] || { echo "ERROR: 找不到素材 $H264 — 請先跑 spikes/testsrc/make-pattern.sh"; exit 1; }
command -v node >/dev/null || { echo "ERROR: 缺 node"; exit 1; }

CHROME="/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"
[ -x "$CHROME" ] || { echo "ERROR: 找不到 Google Chrome（headless 接收端）：$CHROME"; exit 1; }

case "$STACK" in
  str0m)
    SENDER_BIN="$R/spikes/webrtc-str0m/target/release/str0m-sender"
    [ -x "$SENDER_BIN" ] || { echo "ERROR: 找不到 $SENDER_BIN — 請先跑 scripts/10-build-all.command"; exit 1; }
    SENDER_CMD=("$SENDER_BIN" --h264 "$H264" --ws "ws://127.0.0.1:$PORT/ws"
                --send-log "$LOGS/send-$RUNID.csv" --loop --duration-secs "$DURATION")
    ;;
  pion)
    SENDER_BIN="$R/spikes/webrtc-pion/pion-sender"
    [ -x "$SENDER_BIN" ] || { echo "ERROR: 找不到 $SENDER_BIN — 請先跑 scripts/10-build-all.command"; exit 1; }
    SENDER_CMD=("$SENDER_BIN" -h264 "$H264" -ws "ws://127.0.0.1:$PORT/ws"
                -send-log "$LOGS/send-$RUNID.csv" -loop -duration-secs "$DURATION")
    ;;
  *) echo "ERROR: 未知 stack '$STACK'（只接受 str0m 或 pion）"; exit 2 ;;
esac

# ---------- 收尾處理（任何離場路徑都要清乾淨，不留殘留行程）----------
NODE_PID=""; CHROME_PID=""; SENDER_PID=""
cleanup() {
  echo ">>> cleanup"
  for p in "$SENDER_PID" "$CHROME_PID" "$NODE_PID"; do
    [ -n "$p" ] && kill "$p" 2>/dev/null
  done
  sleep 2
  for p in "$SENDER_PID" "$CHROME_PID" "$NODE_PID"; do
    [ -n "$p" ] && kill -9 "$p" 2>/dev/null
  done
  rm -rf "/tmp/withmi-chrome-$RUNID" 2>/dev/null
}
trap cleanup EXIT INT TERM

# ---------- 1) 信令 + 遙測伺服器 ----------
echo ">>> 啟動信令伺服器 :$PORT"
node "$R/spikes/signaling/server.js" --port "$PORT" --runid "$RUNID" --logdir "$LOGS" \
  > "$LOGS/signal-$RUNID.stdout.log" 2>&1 &
NODE_PID=$!
sleep 2
kill -0 "$NODE_PID" 2>/dev/null || { echo "ERROR: 信令伺服器啟動失敗，見 logs/signal-$RUNID.stdout.log"; exit 1; }

# ---------- 2) headless Chrome 接收端 ----------
# 為什麼用 headless Chrome 當接收端，而不是自己寫一個 headless 的 WebRTC 接收程式：
#   1. 它跑的就是 spikes/shared-web 那份真實的接收端頁面，與手機端同一套程式碼
#   2. 不必為 str0m 與 Pion 各寫一個接收端（會引入第二個變因）
#   3. http://127.0.0.1 本身就是 secure context，不會撞到 D-09 的 mixed content 問題
echo ">>> 啟動 headless Chrome 接收端"
"$CHROME" \
  --headless=new \
  --disable-gpu \
  --no-first-run --no-default-browser-check \
  --autoplay-policy=no-user-gesture-required \
  --user-data-dir="/tmp/withmi-chrome-$RUNID" \
  --disable-background-timer-throttling \
  --disable-renderer-backgrounding \
  --disable-backgrounding-occluded-windows \
  "http://127.0.0.1:$PORT/" \
  > "$LOGS/chrome-$RUNID.log" 2>&1 &
CHROME_PID=$!
sleep 5
kill -0 "$CHROME_PID" 2>/dev/null || { echo "ERROR: Chrome 啟動失敗，見 logs/chrome-$RUNID.log"; exit 1; }

# ---------- 3) 發送端 ----------
echo ">>> 啟動發送端: ${SENDER_CMD[*]}"
"${SENDER_CMD[@]}" > "$LOGS/sender-$RUNID.log" 2>&1 &
SENDER_PID=$!
sleep 3
kill -0 "$SENDER_PID" 2>/dev/null || { echo "ERROR: 發送端啟動失敗，見 logs/sender-$RUNID.log"; exit 1; }

echo ">>> PIDs node=$NODE_PID chrome=$CHROME_PID sender=$SENDER_PID"

# ---------- 4) 每分鐘取樣 ----------
# rss_kb 用 ps 取（macOS 的 ps -o rss 單位是 KB）。
# Chrome 是多行程架構，所以把整棵行程樹的 RSS 加總；發送端是單行程。
echo "elapsed_sec,wall_clock,sender_rss_kb,sender_cpu_pct,node_rss_kb,chrome_tree_rss_kb,telemetry_count,barcode_count,sender_alive" > "$CSV"

rss_of() {  # $1 = pid
  local v
  v=$(ps -o rss= -p "$1" 2>/dev/null | tr -d ' ')
  echo "${v:-0}"
}
cpu_of() {
  local v
  v=$(ps -o %cpu= -p "$1" 2>/dev/null | tr -d ' ')
  echo "${v:-0}"
}
chrome_tree_rss() {
  # 所有 user-data-dir 指向本次測試的 Chrome 行程（含 renderer / gpu / utility）
  ps -eo rss=,command= 2>/dev/null \
    | grep "withmi-chrome-$RUNID" | grep -v grep \
    | awk '{s+=$1} END {print (s==""?0:s)}'
}

SAMPLES=$(( DURATION / 60 + 1 ))
echo ">>> 開始取樣，每 60 秒一筆，共約 $SAMPLES 筆"

T0=$(date +%s)
for ((i = 0; i <= SAMPLES; i++)); do
  NOW=$(date +%s)
  ELAPSED=$(( NOW - T0 ))
  [ "$ELAPSED" -gt "$DURATION" ] && break

  ALIVE=0
  kill -0 "$SENDER_PID" 2>/dev/null && ALIVE=1

  HEALTH=$(curl -s --max-time 3 "http://127.0.0.1:$PORT/healthz" 2>/dev/null)
  TEL=$(echo "$HEALTH" | sed -n 's/.*"telemetryCount":\([0-9]*\).*/\1/p')
  BAR=$(echo "$HEALTH" | sed -n 's/.*"barcodeCount":\([0-9]*\).*/\1/p')

  printf '%d,%s,%s,%s,%s,%s,%s,%s,%s\n' \
    "$ELAPSED" "$(date '+%Y-%m-%d %H:%M:%S')" \
    "$(rss_of "$SENDER_PID")" "$(cpu_of "$SENDER_PID")" \
    "$(rss_of "$NODE_PID")" "$(chrome_tree_rss)" \
    "${TEL:-0}" "${BAR:-0}" "$ALIVE" >> "$CSV"

  if [ "$ALIVE" = "0" ]; then
    echo ">>> 發送端已結束（elapsed=${ELAPSED}s），停止取樣"
    break
  fi

  # 對齊到下一個整分鐘，避免取樣間隔隨處理時間漂移
  SLEEP=$(( 60 - ( (NOW - T0) % 60 ) ))
  sleep "$SLEEP"
done

# ---------- 5) 摘要 ----------
# 起始值刻意取第 2 筆（elapsed≈60s）而非第 1 筆：
# 行程剛啟動時還在配置 buffer、JIT、連線，第 1 筆不是穩定基線。
{
  echo "WITHMI_P0_MEMTEST_SUMMARY"
  echo "runid=$RUNID"
  echo "stack=$STACK"
  echo "duration_requested_sec=$DURATION"
  echo "csv=$CSV"
  echo ""
  awk -F, 'NR>2 && $3+0>0 {
      n++;
      if (n==1) { first=$3; }
      if ($3+0 > max) max=$3;
      last=$3; lastT=$1;
      sum+=$3;
    }
    END {
      if (n==0) { print "ERROR: CSV 內沒有有效的 RSS 樣本"; exit }
      printf "samples=%d\n", n;
      printf "elapsed_sec=%d\n", lastT;
      printf "rss_first_kb=%d\n", first;
      printf "rss_last_kb=%d\n", last;
      printf "rss_max_kb=%d\n", max;
      printf "rss_mean_kb=%.0f\n", sum/n;
      printf "growth_last_vs_first_pct=%.2f\n", (last-first)*100.0/first;
      printf "growth_max_vs_first_pct=%.2f\n", (max-first)*100.0/first;
      # M0 門檻：2 小時內 RSS 無持續成長（成長 < 10%）
      printf "M0_GATE_rss_growth_under_10pct=%s\n", ((last-first)*100.0/first < 10 ? "PASS" : "FAIL");
    }' "$CSV"
  echo ""
  echo "--- 發送端 log 末 20 行 ---"
  tail -20 "$LOGS/sender-$RUNID.log" 2>/dev/null
} | tee "$SUMMARY"

echo "WITHMI_P0_MEMTEST_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
echo "摘要: $SUMMARY"
