#!/usr/bin/env bash
# M3 3.1 macOS 視窗擷取實測（要有人在 Mac 前面選視窗）：
#   1. 用測試資料夾啟動 With Mi.app（沿用模擬器已配對的 build/p2-agent-data），設定視窗會跳出來
#   2. 模擬器開 App 進「視窗投射」
#   3. 人：在設定視窗按「選擇視窗…」，在系統的選取畫面點一個視窗
#   4. 偵測到開始擷取後錄 N 秒遙測，整理成 summary
# 先決條件：模擬器已開（-no-window）、target/debug/bundle/macos/With Mi.app 已建置、沒有別的 Agent 佔 47800。
#
# 用法：scripts/p3/cast-mac.sh [秒數，預設 120]
# 輸出：logs/T-M3/cast-mac-<時間>.{log,jsonl,summary,png}
set -euo pipefail
cd "$(dirname "$0")/../.."
secs=${1:-120}
ADB=${ADB:-$HOME/Library/Android/sdk/platform-tools/adb}
APP="target/debug/bundle/macos/With Mi.app/Contents/MacOS/withmi-agent"
ts=$(date +%Y%m%d-%H%M%S)
out=logs/T-M3/cast-mac-$ts
mkdir -p logs/T-M3
source "$(dirname "$0")/lib/emu-daytime.sh"
pause() { perl -e "select(undef,undef,undef,$1)"; }

[ -x "$APP" ] || { echo "找不到 $APP，先在 apps/agent/app 執行 cargo tauri build --debug --bundles app"; exit 1; }
pgrep -x withmi-agentd >/dev/null && { echo "withmi-agentd 還在跑，先關掉"; exit 1; }
[ "$($ADB shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] || { echo "模擬器沒開"; exit 1; }

WITHMI_DATA_DIR=$PWD/build/p2-agent-data WITHMI_HOSTS=10.0.2.2 WITHMI_EVENT_LOG=$PWD/$out.jsonl \
  RUST_LOG=info,withmi_agent_core=debug "$APP" >"$out.log" 2>&1 &
app=$!
trap 'kill $app 2>/dev/null; emu_restore_tz' EXIT
emu_daytime

$ADB shell am force-stop tw.withmi.app
$ADB shell am start -n tw.withmi.app/.MainActivity >/dev/null
pause 10
# 進「視窗投射」，確認手機送出 start；晚上 22 點後 App 是夜間時鐘，第一下點擊只會喚醒，所以失敗就先喚醒再試
for ((try = 0; try < 4; try++)); do
  $ADB shell input tap 248 488; pause 1.5
  $ADB shell input tap 2127 815; pause 4
  grep -q 'String("start")' "$out.log" && break
  $ADB shell input tap 130 110; pause 2   # 夜間時鐘：任一點擊喚醒；停在詳情頁：返回
done
grep -q 'String("start")' "$out.log" || { echo "模擬器進不了投射頁，看 $out.png"; $ADB exec-out screencap -p >"$out.png"; exit 1; }

echo "請在 With Mi 設定視窗按「選擇視窗…」，再點一個要投射的視窗（等 5 分鐘）"
for ((i = 0; i < 300; i++)); do
  grep -q "投射來源：視窗擷取" "$out.log" && break
  grep -q "投射擷取啟動失敗" "$out.log" && { grep "投射擷取啟動失敗" "$out.log"; exit 1; }
  pause 1
done
grep -q "投射來源：視窗擷取" "$out.log" || { echo "5 分鐘內沒有選視窗"; exit 1; }
echo "開始擷取，錄 $secs 秒。這段期間可以在被投射的視窗裡捲動、打字，讓畫面有變化"

cpu=()
for ((i = 0; i < secs / 10; i++)); do
  pause 10
  cpu+=("$(ps -o %cpu= -p $app | tr -d ' ')")
done
$ADB exec-out screencap -p >"$out.png"

python3 - "$out.jsonl" "${cpu[*]}" <<'PY' | tee "$out.summary"
import json, sys
c = [e['data']['cast'] for e in map(json.loads, open(sys.argv[1]))
     if e.get('event') == 'telemetry' and isinstance(e['data'].get('cast'), dict)]
live = [x for x in c if 'fps' in x]
if not live:
    sys.exit(print("沒有投射遙測（沒連上？）看 .log"))
fps = [x['fps'] for x in live]
last = live[-1]
cpu = [float(x) for x in sys.argv[2].split()]
print(f"投射遙測 {len(c)} 筆（每 5 秒）；解析度 {last['w']}x{last['h']}")
print(f"fps：最低 {min(fps)}、最高 {max(fps)}、中位 {sorted(fps)[len(fps)//2]}（視窗靜止時 fps 會低，正常）")
print(f"解碼 {last['decoded']} 幀、掉幀 {last['dropped']}、掉包 {last['lost']}、jitter {last['jitterMs']} ms")
print(f"With Mi CPU%（每 10 秒，含擷取與編碼）：{' '.join(map(str, cpu))}；中位 {sorted(cpu)[len(cpu)//2]}")
PY
grep -E "投射|WARN" "$out.log" | grep -v 行事曆 | sed 's/\x1b\[[0-9;]*m//g' | cut -c1-160 | tail -8
