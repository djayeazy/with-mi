#!/usr/bin/env bash
# M3 投射模擬器測試：啟動 Agent（指定來源）→ 模擬器開 App 進「視窗投射」→ 等 N 秒 → 整理遙測。
# 模擬器要先開好（建議 -no-window；有視窗時 SwiftShader 畫面輸出會吃掉 CPU，解碼掉幀）。
#
# 用法：scripts/p3/cast-emu.sh <名稱> <秒數> [環境變數...]
#   scripts/p3/cast-emu.sh synth 90 WITHMI_CAST_SYNTH=1
#   scripts/p3/cast-emu.sh file 90 WITHMI_CAST_FILE=$PWD/artifacts/pattern-720p30.h264
# 輸出：logs/T-M3/cast-<名稱>-<時間>.{log,jsonl,summary}
set -euo pipefail
cd "$(dirname "$0")/../.."
name=$1 secs=$2; shift 2
ADB=${ADB:-$HOME/Library/Android/sdk/platform-tools/adb}
ts=$(date +%Y%m%d-%H%M%S)
out=logs/T-M3/cast-$name-$ts
mkdir -p logs/T-M3
pause() { perl -e "select(undef,undef,undef,$1)"; }

env "$@" RUST_LOG=info,withmi_agent_core=debug target/release/withmi-agentd \
  --data build/p2-agent-data --hosts 10.0.2.2 --log "$out.jsonl" >"$out.log" 2>&1 &
agent=$!
trap 'kill $agent 2>/dev/null' EXIT

# 重開 App，進格狀選單 →「視窗投射」（2400×1080 橫向座標）
$ADB shell am force-stop tw.withmi.app
$ADB shell am start -n tw.withmi.app/.MainActivity >/dev/null
pause 10
$ADB shell input tap 248 488; pause 1.5
$ADB shell input tap 2127 815

# 投射期間每 10 秒取一次 Agent CPU（含擷取／編碼）與 qemu CPU
cpu=()
for ((i = 0; i < secs / 10; i++)); do
  pause 10
  cpu+=("$(ps -o %cpu= -p "$(pgrep -x withmi-agentd | head -1)" | tr -d ' ')/$(ps -Ao %cpu,comm | awk '/qemu-system/{print $1; exit}')")
done
$ADB exec-out screencap -p >"$out.png"

python3 - "$out.jsonl" "${cpu[*]}" <<'EOF' | tee "$out.summary"
import json, sys
c = [e['data']['cast'] for e in map(json.loads, open(sys.argv[1]))
     if e.get('event') == 'telemetry' and isinstance(e['data'].get('cast'), dict)]
live = [x for x in c if 'fps' in x]
if not live:
    sys.exit(print("沒有投射遙測（沒連上？）看 .log"))
fps = [x['fps'] for x in live]
last = live[-1]
agent = [float(p.split('/')[0]) for p in sys.argv[2].split()]
print(f"投射遙測 {len(c)} 筆（每 5 秒）；解析度 {last['w']}x{last['h']}")
print(f"fps：最低 {min(fps)}、最高 {max(fps)}、中位 {sorted(fps)[len(fps)//2]}；解碼 {last['decoded']} 幀、掉幀 {last['dropped']}、掉包 {last['lost']}、jitter {last['jitterMs']} ms")
print(f"Agent CPU%（每 10 秒）：{' '.join(map(str, agent))}；中位 {sorted(agent)[len(agent)//2]}")
print(f"Agent／qemu CPU%：{sys.argv[2]}")
EOF
