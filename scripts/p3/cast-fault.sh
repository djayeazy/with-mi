#!/usr/bin/env bash
# M3 投射故障注入：模擬器播合成畫面時製造斷線，量多久自動恢復送畫面。
#   restart：砍掉 Agent 再啟動（模擬 Agent 當掉或更新）
#   wifi   ：模擬器關網路 10 秒再開（adb svc wifi／data）
# 先決條件：模擬器已開（-no-window）、target/release/withmi-agentd 已建置、沒有別的 Agent 佔 47800。
#
# 用法：scripts/p3/cast-fault.sh <restart|wifi> [次數，預設 10]
# 輸出：logs/T-M3/cast-fault-<種類>-<時間>.{log,summary}
set -euo pipefail
cd "$(dirname "$0")/../.."
kind=$1 rounds=${2:-10}
ADB=${ADB:-$HOME/Library/Android/sdk/platform-tools/adb}
ts=$(date +%Y%m%d-%H%M%S)
out=logs/T-M3/cast-fault-$kind-$ts
mkdir -p logs/T-M3
source "$(dirname "$0")/lib/emu-daytime.sh"
pause() { perl -e "select(undef,undef,undef,$1)"; }
now() { perl -MTime::HiRes=time -e 'printf "%.3f\n", time'; }
# log 有顏色控制碼，先去掉
lines() { sed 's/\x1b\[[0-9;]*m//g' "$out.log" | grep -c "$1" || true; }

agent=
start_agent() {
  WITHMI_CAST_SYNTH=1 RUST_LOG=info,withmi_agent_core=debug target/release/withmi-agentd \
    --data build/p2-agent-data --hosts 10.0.2.2 >>"$out.log" 2>&1 &
  agent=$!
}
trap '[ -n "$agent" ] && kill $agent 2>/dev/null; $ADB shell svc wifi enable; $ADB shell svc data enable; emu_restore_tz' EXIT
emu_daytime

# 等「投射開始送畫面」的次數超過 n（注入前先記下次數），回傳等了幾秒（逾時 60 秒回 -1）
wait_live() {
  local n=$1 t0; t0=$(now)
  for ((i = 0; i < 600; i++)); do
    [ "$(lines 投射開始送畫面)" -gt "$n" ] && { perl -e "printf '%.1f', $(now) - $t0"; return; }
    pause 0.1
  done
  echo -1
}

start_agent
$ADB shell am force-stop tw.withmi.app
$ADB shell am start -n tw.withmi.app/.MainActivity >/dev/null
pause 10
for ((try = 0; try < 4; try++)); do
  $ADB shell input tap 248 488; pause 1.5
  $ADB shell input tap 2127 815; pause 4
  [ "$(lines 'String("start")')" -ge 1 ] && break
  $ADB shell input tap 130 110; pause 2 # 夜間時鐘：任一點擊喚醒；停在詳情頁：返回
done
[ "$(wait_live 0)" != -1 ] || { echo "第一次就沒播起來，看 $out.log"; exit 1; }
echo "已開始播放，開始注入 $kind × $rounds"

results=()
for ((r = 1; r <= rounds; r++)); do
  pause 10 # 正常播一段
  before=$(lines 投射開始送畫面)
  case $kind in
    restart)
      kill $agent; wait $agent 2>/dev/null || true
      start_agent
      ;;
    wifi)
      $ADB shell svc wifi disable; $ADB shell svc data disable
      pause 10
      $ADB shell svc wifi enable; $ADB shell svc data enable
      ;;
  esac
  sec=$(wait_live "$before")
  echo "第 $r 次：恢復送畫面 $sec 秒"
  results+=("$sec")
done

python3 - "$kind" "${results[*]}" <<'PY' | tee "$out.summary"
import sys
kind, vals = sys.argv[1], [float(v) for v in sys.argv[2].split()]
ok = [v for v in vals if v >= 0]
print(f"故障注入 {kind} × {len(vals)}：恢復 {len(ok)} 次、失敗 {len(vals) - len(ok)} 次")
if ok:
    ok.sort()
    print(f"恢復送畫面秒數（restart 從重啟算、wifi 從開回網路算）：最短 {ok[0]}、中位 {ok[len(ok)//2]}、最長 {ok[-1]}")
print("每次：" + " ".join(map(str, vals)))
PY
