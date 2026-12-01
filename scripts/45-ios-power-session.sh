#!/bin/bash
# With Mi P0 / 0.6 — T-22 USB 供電：比較「App 開著不投射」與「USB 投射 720p30」的整機耗電
#
# 用法：scripts/45-ios-power-session.sh [投射秒數，預設 1800] [基準秒數，預設 300]
#   階段：idle-before（App 前景、不投射）→ usb-stream（44-ios-usb-session.sh）→ idle-after
#   每 5 秒讀一次 AppleSmartBattery（SystemLoad＝整機耗電 mW，不受充電影響）。
# 前置：iPhone 接 USB、解鎖、亮度固定；App 是 Debug 建置。
# 產出：logs/T-22/power-<時間>.csv、.summary.txt；投射本身的產出同 44／41
set -uo pipefail
STREAM="${1:-1800}"; BASE="${2:-300}"
R="$(cd "$(dirname "$0")/.." && pwd)"
TAG="power-$(date +%Y%m%d-%H%M%S)"; OUT="$R/logs/T-22"; mkdir -p "$OUT"
export PATH="/opt/homebrew/bin:$PATH"
UDID="${UDID:-$(idevice_id -l | head -1)}"
DEVICE_ID=$(sed -n 's/^DEVICE_ID //p' "$R/logs/40-ios-build-install.log" | tail -1)
PH="$OUT/$TAG.phase"
echo "idle-before" > "$PH"
python3 -I "$R/scripts/lib/ios-power-sample.py" --udid "$UDID" --out "$OUT/$TAG.csv" --phase-file "$PH" &
SAMPLER=$!
trap 'echo stop > "$PH"; wait $SAMPLER 2>/dev/null' EXIT

# 基準：App 在前景但沒有信令伺服器（不投射），螢幕由 isIdleTimerDisabled 保持亮著
xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing tw.withmi.p0.iosshell \
  -ws ws://127.0.0.1:1/ws >/dev/null 2>&1
echo ">>> idle-before ${BASE}s"; sleep "$BASE"

echo "usb-stream" > "$PH"
echo ">>> usb-stream ${STREAM}s"
"$R/scripts/44-ios-usb-session.sh" str0m pattern-720p30 30 "$STREAM"

echo "idle-after" > "$PH"
xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing tw.withmi.p0.iosshell \
  -ws ws://127.0.0.1:1/ws >/dev/null 2>&1
echo ">>> idle-after ${BASE}s"; sleep "$BASE"
echo stop > "$PH"; wait $SAMPLER

python3 -I - "$OUT/$TAG.csv" > "$OUT/$TAG.summary.txt" <<'PY'
import csv, sys, statistics as st
rows = list(csv.DictReader(open(sys.argv[1])))
for ph in ("idle-before", "usb-stream", "idle-after"):
    r = [x for x in rows if x["phase"] == ph and x["system_load_mw"]]
    if not r:
        continue
    f = lambda k: [float(x[k]) for x in r if x[k]]
    load = f("system_load_mw")
    print(f"{ph}: n={len(r)} SystemLoad 中位數 {st.median(load):.0f} mW（p10 {sorted(load)[len(load)//10]:.0f}、p90 {sorted(load)[len(load)*9//10]:.0f}）"
          f"、SystemPowerIn 中位數 {st.median(f('system_power_in_mw')):.0f} mW、BatteryPower 中位數 {st.median(f('battery_power_mw')):.0f} mW"
          f"、電量 {r[0]['ui_soc']}→{r[-1]['ui_soc']}%（原始 {r[0]['raw_soc']}→{r[-1]['raw_soc']}%）"
          f"、溫度 {f('temperature_c')[0]:.1f}→{f('temperature_c')[-1]:.1f}°C、充電中 {sum(x['is_charging']=='True' for x in r)}/{len(r)}")
PY
cat "$OUT/$TAG.summary.txt"
