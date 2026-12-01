#!/bin/bash
# M1（H-11）：啟動 Agent 並在終端機顯示配對 QR，等手機配對成功後結束
#
# 用法：scripts/p1/pair-device.sh [data 資料夾，預設 build/p1-agent-data] [port，預設 47800]
#   配對完的 data 資料夾直接給 agent-restart-test.sh 用。
#   環境變數 HOSTS=127.0.0.1：QR 裡改放這些 IP（模擬器測試用；防火牆未放行前區網 IP 連不進來，見 H-10）
# 產出：logs/p1-pair-<時間>.jsonl（Agent 事件）、.log
set -uo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DATA="${1:-$R/build/p1-agent-data}"; PORT="${2:-47800}"
RUN="p1-pair-$(date +%Y%m%d-%H%M%S)"
EV="$R/logs/$RUN.jsonl"; LOG="$R/logs/$RUN.log"
BIN="$R/target/debug/withmi-agentd"
[ -x "$BIN" ] || { echo "ERROR 找不到 ${BIN}，先執行 cargo build -p withmi-agent-core --bin withmi-agentd"; exit 1; }

EXTRA=()
[ -n "${HOSTS:-}" ] && EXTRA=(--hosts "$HOSTS")
"$BIN" --data "$DATA" --port "$PORT" --pair --log "$EV" ${EXTRA[@]+"${EXTRA[@]}"} 2>"$LOG" & AGENT=$!
trap 'kill -TERM $AGENT 2>/dev/null' EXIT
echo "QR 有效 120 秒；過期就重跑這支腳本。等待配對與第一次連線…"
seen_rej=0
for _ in $(seq 1 1300); do
  if grep -q '"event":"connected"' "$EV" 2>/dev/null; then
    grep -h '"event":"paired"' "$EV" | tail -1
    echo "WITHMI_P1_PAIRED data=$DATA events=$EV"
    exit 0
  fi
  n_rej=$(grep -c '"event":"rejected"' "$EV" 2>/dev/null || true)
  if [ "${n_rej:-0}" -gt "$seen_rej" ]; then grep -h '"event":"rejected"' "$EV" | tail -1; seen_rej=$n_rej; fi
  sleep 0.1
done
echo "ERROR 130 秒內沒有配對成功（log：${LOG}）"
exit 1
