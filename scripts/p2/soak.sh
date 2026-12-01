#!/bin/bash
# M2 驗收「穩定性」「Agent 資源」：Agent 連著手機跑 N 小時，每分鐘取樣 Agent 的 CPU 與 RSS。
# 手機端的 fps、navFps、JS heap 由遙測寫進 Agent 事件 log（每 5 秒一筆），一起分析。
#
# 用法：scripts/p2/soak.sh <data 資料夾（已配對）> [小時，預設 8]
#   環境變數 HOSTS：同 android-pair.sh（模擬器 10.0.2.2）
# 產出：logs/T-M2/soak-<時間>.{jsonl,samples.csv,log}，結束時印出摘要（同時寫 .summary）
set -uo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
DATA="${1:?需要已配對的 data 資料夾}"; HOURS="${2:-8}"
BIN="${BIN:-$R/target/release/withmi-agentd}"
RUN="soak-$(date +%Y%m%d-%H%M%S)"; D="$R/logs/T-M2"; mkdir -p "$D"
EV="$D/$RUN.jsonl"; CSV="$D/$RUN.samples.csv"; LOG="$D/$RUN.log"
[ -x "$BIN" ] || { echo "ERROR 找不到 ${BIN}，先 cargo build --release -p withmi-agent-core --bin withmi-agentd"; exit 1; }

EXTRA=(); [ -n "${HOSTS:-}" ] && EXTRA=(--hosts "$HOSTS")
"$BIN" --data "$DATA" --log "$EV" ${EXTRA[@]+"${EXTRA[@]}"} >"$LOG" 2>&1 & AGENT=$!
trap 'kill -INT $AGENT 2>/dev/null' EXIT
echo "t,cpu_pct,rss_kb" > "$CSV"
END=$(( $(date +%s) + HOURS * 3600 ))
echo "WITHMI_SOAK_START pid=$AGENT hours=$HOURS events=$EV samples=$CSV"
while [ "$(date +%s)" -lt "$END" ]; do
  sleep 60
  kill -0 $AGENT 2>/dev/null || { echo "ERROR Agent 提早結束（log：${LOG}）"; break; }
  # ps 的 %cpu 是行程生命期平均；用 top 取最近一段的瞬時值
  CPU=$(top -l 2 -s 5 -pid $AGENT -stats cpu | tail -1 | tr -d ' ')
  RSS=$(ps -o rss= -p $AGENT | tr -d ' ')
  echo "$(date +%s),$CPU,$RSS" >> "$CSV"
done
python3 "$R/scripts/p2/soak-summary.py" "$CSV" "$EV" | tee "$D/$RUN.summary"
