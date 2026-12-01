#!/bin/bash
# M1 驗收「重連」：手機斷線 30 秒後恢復，10 秒內自動重連（N 次）
#
# 用法：scripts/p1/wifi-reconnect-test.sh <次數> <data 資料夾> <port> <模式> [斷線秒數，預設 30]
#   前提：手機已用同一個 data 資料夾的 Agent 配對過（scripts/p1/pair-device.sh），App 在前景。
#
# 模式（D-19 待 Wei 選定）：
#   manual  手動切 iPhone Wi-Fi：腳本提示「關」→ 偵測到斷線後倒數 → 提示「開」。
#           重連時間由手機回報（App 遙測 kind=wifi_reconnect：Wi-Fi 恢復 → 連上），兩個時刻都是手機時鐘。
#   adb     Android：adb shell svc wifi disable／enable 全自動。Android App 要回報同樣的 wifi_reconnect 遙測（1.4 實作）。
#
# 試過但不採用：暫停 Agent 行程（SIGSTOP）模擬電腦端斷網。Agent 暫停時核心仍替它完成 TCP 連線、放進 backlog，
#   手機在暫停期間就已重連，恢復後幾十毫秒即「連上」，量不到真正的重連時間（logs/p1-reconnect-freeze-20261028-101104.jsonl）。
#   真正從電腦端斷網要用 pf（需 sudo）或關 Mac 網卡（Mac mini 是有線網路，需管理員權限且會切斷遠端連線），不適合無人值守。
#
# 產出：logs/p1-reconnect-<模式>-<時間>.jsonl（Agent 事件）、.csv、.summary
set -uo pipefail
N="${1:?次數}"; DATA="${2:?data 資料夾}"; PORT="${3:?port}"; MODE="${4:?模式 manual|adb}"; OFF="${5:-30}"
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
RUN="p1-reconnect-$MODE-$(date +%Y%m%d-%H%M%S)"
EV="$R/logs/$RUN.jsonl"; CSV="$R/logs/$RUN.csv"; SUM="$R/logs/$RUN.summary"
BIN="$R/target/debug/withmi-agentd"
LIMIT_MS=10000
case "$MODE" in manual|adb) ;; *) echo "ERROR 不認得的模式：$MODE"; exit 2;; esac
[ "$MODE" = adb ] && { adb get-state >/dev/null 2>&1 || { echo "ERROR adb 找不到裝置"; exit 1; }; }

now_ms() { python3 -c 'import time;print(int(time.time()*1000))'; }
count() { local n; n=$(grep -c "\"event\":\"$1\"" "$EV" 2>/dev/null); echo "${n:-0}"; }
count_wifi() { local n; n=$(grep -c '"kind":"wifi_reconnect"' "$EV" 2>/dev/null); echo "${n:-0}"; }
# 等到 $1 的回傳值大於 $2，最多 $3 秒；成功回傳 0
wait_more() { local f=$1 base=$2 secs=$3; for _ in $(seq 1 $((secs * 20))); do [ "$($f)" -gt "$base" ] && return 0; sleep 0.05; done; return 1; }
c_connected() { count connected; }
c_disconnected() { count disconnected; }

"$BIN" --data "$DATA" --port "$PORT" --log "$EV" >> "$R/logs/$RUN.agent.log" 2>&1 & AGENT=$!
trap 'kill -TERM $AGENT 2>/dev/null' EXIT
echo "等第一次連線（最多 60 秒）…"
wait_more c_connected 0 60 || { echo "ERROR 60 秒內沒有連線，手機 App 有在前景嗎？"; exit 1; }

echo "i,off_ms,reconnect_ms,source,pass" > "$CSV"
pass=0
for i in $(seq 1 "$N"); do
  conn0=$(c_connected); disc0=$(c_disconnected); wifi0=$(count_wifi)
  off_ms=""; d=""; src=""
  case "$MODE" in
    manual)
      printf '\a'; echo "第 $i 次：請關閉 iPhone 的 Wi-Fi（控制中心或設定都可以）"
      wait_more c_disconnected "$disc0" 120 || { echo "  120 秒內沒偵測到斷線，略過這次"; echo "$i,,,none,0" >> "$CSV"; continue; }
      echo "  偵測到斷線，倒數 $OFF 秒（Agent 要 15 秒收不到訊息才判定斷線，所以關 Wi-Fi 後約 15 秒才會出現這行）"
      for ((left = OFF; left > 0; left -= 5)); do echo "    剩 $left 秒"; sleep $((left < 5 ? left : 5)); done
      printf '\a'; echo "  請打開 Wi-Fi"
      if wait_more count_wifi "$wifi0" 120; then
        line=$(grep -h '"kind":"wifi_reconnect"' "$EV" | tail -1)
        d=$(python3 -c 'import json,sys;print(int(json.loads(sys.argv[1])["data"]["restore_to_connected_ms"]))' "$line")
        off_ms=$(python3 -c 'import json,sys;print(int(json.loads(sys.argv[1])["data"].get("wifi_off_ms",0)))' "$line")
        src=phone
      fi
      ;;
    adb)
      adb shell svc wifi disable; t_off=$(now_ms)
      sleep "$OFF"
      adb shell svc wifi enable; t_on=$(now_ms); off_ms=$((t_on - t_off))
      if wait_more count_wifi "$wifi0" 60; then
        line=$(grep -h '"kind":"wifi_reconnect"' "$EV" | tail -1)
        d=$(python3 -c 'import json,sys;print(int(json.loads(sys.argv[1])["data"]["restore_to_connected_ms"]))' "$line")
        src=phone
      fi
      ;;
  esac
  ok=0; [ -n "$d" ] && [ "$d" -le $LIMIT_MS ] && ok=1
  pass=$((pass + ok))
  echo "$i,$off_ms,$d,$src,$ok" >> "$CSV"
  echo "第 $i 次：斷線 ${off_ms:-?} ms，重連 ${d:-逾時} ms"
  sleep 3 # 讓連線穩定再進下一輪
done

python3 - "$CSV" "$N" "$pass" "$MODE" > "$SUM" <<'PY'
import csv, sys, statistics
rows = list(csv.DictReader(open(sys.argv[1])))
d = sorted(int(r["reconnect_ms"]) for r in rows if r["reconnect_ms"])
n, ok, mode = int(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
print(f"mode={mode} runs={n} pass={ok} rate={ok/n*100:.0f}%")
if d:
    print(f"reconnect_ms median={statistics.median(d):.0f} p95={d[min(len(d)-1, int(len(d)*0.95))]} max={d[-1]}")
print("M1_GATE_reconnect=" + ("PASS" if ok == n else "FAIL"))
PY
cat "$SUM"
