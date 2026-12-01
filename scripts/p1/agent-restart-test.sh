#!/bin/bash
# M1 驗收：Agent 重啟後手機 10 秒內自動重連（自動跑 N 次）
#
# 用法：scripts/p1/agent-restart-test.sh <次數> <data 資料夾> <port> [停機秒數]
#   前提：手機（或模擬器）已用同一個 data 資料夾的 Agent 配對過，App 正在前景執行。
# 產出：logs/p1-agent-restart-<時間>.jsonl（Agent 事件）、.csv（每次重連耗時）、.summary
set -uo pipefail
N="${1:?次數}"; DATA="${2:?data 資料夾}"; PORT="${3:?port}"; DOWN="${4:-2}"
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
RUN="p1-agent-restart-$(date +%Y%m%d-%H%M%S)"
EV="$R/logs/$RUN.jsonl"; CSV="$R/logs/$RUN.csv"; SUM="$R/logs/$RUN.summary"
BIN="$R/target/debug/withmi-agentd"
echo "i,restart_ms,connected_ms,reconnect_ms,pass" > "$CSV"

now_ms() { python3 -c 'import time;print(int(time.time()*1000))'; }
count_connected() { grep -c '"event":"connected"' "$EV" 2>/dev/null || echo 0; }

start_agent() { "$BIN" --data "$DATA" --port "$PORT" --log "$EV" >> "$R/logs/$RUN.agent.log" 2>&1 & AGENT=$!; }

start_agent
echo "等第一次連線（最多 60 秒）…"
for _ in $(seq 1 600); do [ "$(count_connected)" -ge 1 ] && break; sleep 0.1; done
[ "$(count_connected)" -ge 1 ] || { echo "ERROR 60 秒內沒有連線，手機有在前景嗎？"; kill $AGENT; exit 1; }

pass=0
for i in $(seq 1 "$N"); do
  before=$(count_connected)
  kill -TERM $AGENT; wait $AGENT 2>/dev/null
  sleep "$DOWN"
  t0=$(now_ms); start_agent
  t1=""
  for _ in $(seq 1 300); do
    if [ "$(count_connected)" -gt "$before" ]; then t1=$(now_ms); break; fi
    sleep 0.05
  done
  if [ -n "$t1" ]; then d=$((t1 - t0)); ok=$([ $d -le 10000 ] && echo 1 || echo 0); else d=""; ok=0; fi
  [ "$ok" = 1 ] && pass=$((pass + 1))
  echo "$i,$t0,${t1},${d},$ok" >> "$CSV"
  echo "第 $i 次：重連 ${d:-逾時} ms"
done
kill -TERM $AGENT 2>/dev/null

python3 - "$CSV" "$N" "$pass" > "$SUM" <<'PY'
import csv, sys, statistics
rows = list(csv.DictReader(open(sys.argv[1])))
d = [int(r["reconnect_ms"]) for r in rows if r["reconnect_ms"]]
n, ok = int(sys.argv[2]), int(sys.argv[3])
print(f"runs={n} pass={ok} rate={ok/n*100:.0f}%")
if d:
    d.sort()
    print(f"reconnect_ms median={statistics.median(d):.0f} p95={d[min(len(d)-1, int(len(d)*0.95))]} max={d[-1]}")
print("M1_GATE_agent_restart=" + ("PASS" if ok == n else "FAIL"))
PY
cat "$SUM"
