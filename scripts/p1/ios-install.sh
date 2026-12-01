#!/bin/bash
# M1（H-11）：建置 With Mi iOS App、安裝到接上的 iPhone 並啟動
#
# 用法：scripts/p1/ios-install.sh [--pair-uri <withmi://pair?...>]
#   --pair-uri  以啟動參數帶入配對 URI、跳過相機掃描（相機有問題時的備案；M1 驗收仍以掃 QR 為準）
#
# 前置（缺一就停下並說明，不嘗試繞過）：
#   - iPhone 已接上、已信任此電腦、已開開發者模式（H-03、H-04，已完成）
#   - iPhone 解鎖
# 產出：logs/p1-ios-install.log、build/ios-device/ 下的 .app
set -uo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
PAIR_URI=""
[ "${1:-}" = "--pair-uri" ] && PAIR_URI="${2:?--pair-uri 需要 URI}"
LOG="$R/logs/p1-ios-install.log"
mkdir -p "$R/logs"
exec > >(tee "$LOG") 2>&1
echo "WITHMI_P1_IOS_INSTALL_START $(date '+%Y-%m-%d %H:%M:%S %z')"
fail() { echo "ERROR: $*"; echo "WITHMI_P1_IOS_INSTALL_DONE rc=1"; exit 1; }

command -v xcodegen >/dev/null || fail "缺 xcodegen：brew install xcodegen"

# ---------- 1) 找 iPhone（優先 USB）----------
DEV_JSON="$R/logs/p1-devicectl-devices.json"
xcrun devicectl list devices --json-output "$DEV_JSON" >/dev/null 2>&1 || fail "devicectl list devices 失敗"
DEVICE_ID=$(python3 - "$DEV_JSON" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
cands = []
for dev in d.get("result", {}).get("devices", []):
    hw, conn = dev.get("hardwareProperties", {}), dev.get("connectionProperties", {})
    if hw.get("platform") == "iOS" and hw.get("reality") == "physical" and conn.get("pairingState") == "paired" \
            and conn.get("tunnelState") != "unavailable":
        cands.append((conn.get("transportType") != "wired", dev["identifier"]))
if cands:
    print(sorted(cands)[0][1])
PY
)
[ -n "$DEVICE_ID" ] || fail "找不到可用的 iPhone（沒接上、沒解鎖，或不在同一個網路）"
echo "DEVICE_ID $DEVICE_ID"

# ---------- 2) 建置（自動簽章）----------
cd "$R/apps/ios/App" || fail "找不到 apps/ios/App"
xcodegen generate -q || fail "xcodegen generate 失敗"
BUILD="$R/build/ios-device"
xcodebuild -project WithMi.xcodeproj -scheme WithMi -configuration Debug \
  -destination "id=$DEVICE_ID" -derivedDataPath "$BUILD" \
  -allowProvisioningUpdates build 2>&1 | grep -E "error:|BUILD (SUCCEEDED|FAILED)" \
  || fail "建置失敗（見上方 error；No Accounts 要在 Xcode → Settings → Accounts 重新登入 Apple ID）。不安裝上次的舊版，它的簽章可能已過期"
APP="$BUILD/Build/Products/Debug-iphoneos/WithMi.app"
[ -d "$APP" ] || fail "建置失敗，找不到 $APP"
codesign -dv --verbose=4 "$APP" 2>&1 | grep -E "Authority=Apple|TeamIdentifier|^Identifier="

# ---------- 3) 安裝並啟動 ----------
xcrun devicectl device install app --device "$DEVICE_ID" "$APP" >/dev/null || fail "安裝失敗"
ARGS=()
[ -n "$PAIR_URI" ] && ARGS=(-pairURI "$PAIR_URI")
xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing tw.withmi.app ${ARGS[@]+"${ARGS[@]}"} >/dev/null \
  || fail "啟動失敗（iPhone 未解鎖，或開發者憑證未信任：設定 → 一般 → VPN與裝置管理）"
echo "WITHMI_P1_IOS_INSTALL_DONE rc=0 $(date '+%Y-%m-%d %H:%M:%S %z')"
