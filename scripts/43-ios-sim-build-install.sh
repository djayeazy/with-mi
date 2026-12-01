#!/bin/bash
# With Mi P0 / 0.4 — iOS 殼裝到模擬器（T-11 舊版 iOS 功能驗證；數據只作功能參考，不作效能結論）
#
# 用法：scripts/43-ios-sim-build-install.sh <模擬器 UDID> [信令埠，預設 8090]
# 產出：logs/T-11/sim-build-install-<UDID>-<日期>.txt、build/ios-sim-<UDID 前 8 碼>/ 下的 .app

set -uo pipefail
SIM="${1:?模擬器 UDID（xcrun simctl list devices available）}"; PORT="${2:-8090}"
R="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$R/logs/T-11"
LOG="$R/logs/T-11/sim-build-install-${SIM:0:8}-$(date +%Y%m%d-%H%M%S).txt"
exec > >(tee "$LOG") 2>&1
export PATH="/opt/homebrew/bin:$PATH"
fail() { echo "ERROR: $*"; exit 1; }

echo "WITHMI_P0_SIM_BUILD_START $(date '+%Y-%m-%d %H:%M:%S %z')"
xcrun simctl list devices | grep "$SIM" || fail "找不到模擬器 $SIM"
xcrun simctl list runtimes | grep -i ios
xcrun simctl boot "$SIM" 2>/dev/null; xcrun simctl bootstatus "$SIM" -b || fail "模擬器開機失敗"

IFACE=$(route -n get default 2>/dev/null | awk '/interface:/{print $2}')
MAC_IP=$(ipconfig getifaddr "$IFACE")
cd "$R/spikes/ios-shell"
xcodegen generate || fail "xcodegen generate 失敗"
/usr/libexec/PlistBuddy -c "Set :WithMiDefaultWS ws://$MAC_IP:$PORT/ws" Sources/Info.plist

BUILD="$R/build/ios-sim-${SIM:0:8}"
xcodebuild -project WithMiP0.xcodeproj -scheme WithMiP0 -configuration Release \
  -sdk iphonesimulator -destination "id=$SIM" -derivedDataPath "$BUILD" build 2>&1 | tail -5
APP="$BUILD/Build/Products/Release-iphonesimulator/WithMiP0.app"
[ -d "$APP" ] || fail "建置失敗，找不到 $APP"
/usr/libexec/PlistBuddy -c "Print :MinimumOSVersion" "$APP/Info.plist" | sed 's/^/MinimumOSVersion /'
xcrun simctl install "$SIM" "$APP" || fail "安裝失敗"
echo "WITHMI_P0_SIM_BUILD_DONE rc=0 $(date '+%Y-%m-%d %H:%M:%S %z')"
