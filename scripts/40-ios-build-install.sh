#!/bin/bash
# With Mi P0 / 0.4 — 建置 iOS 殼、安裝到 USB 連接的 iPhone、啟動
#
# 用法：scripts/40-ios-build-install.sh [信令埠，預設 8090；8080 被本機 Docker（OpenProject）占用]
#
# 前置（缺一就停下並說明，不嘗試繞過）：
#   - 完整 Xcode 且已同意授權（HUMAN_TODO H-01）
#   - xcodegen（Xcode 授權後 `brew install xcodegen`）
#   - iPhone 已連線、已信任此電腦、已開啟開發者模式（H-06）
#
# 產出：logs/40-ios-build-install.log、build/ios/ 下的 .app

set -uo pipefail
R="$(cd "$(dirname "$0")/.." && pwd)"
PORT="${1:-8090}"
LOG="$R/logs/40-ios-build-install.log"
mkdir -p "$R/logs"
exec > >(tee "$LOG") 2>&1

echo "WITHMI_P0_IOS_BUILD_START $(date '+%Y-%m-%d %H:%M:%S %z')"

fail() { echo "ERROR: $*"; echo "WITHMI_P0_IOS_BUILD_DONE rc=1"; exit 1; }

xcodebuild -version >/dev/null 2>&1 || fail "xcodebuild 不可用（Xcode 授權未同意？見 HUMAN_TODO H-01）"
command -v xcodegen >/dev/null || fail "缺 xcodegen：brew install xcodegen"

# ---------- 1) 找 iPhone ----------
DEV_JSON="$R/logs/40-devicectl-devices.json"
xcrun devicectl list devices --json-output "$DEV_JSON" >/dev/null 2>&1 || fail "devicectl list devices 失敗"
DEVICE_ID=$(python3 - "$DEV_JSON" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
# 同一個 Apple ID 下可能有多支已配對（含無線）的 iPhone：優先選 USB 接上的那支
cands = []
for dev in d.get("result", {}).get("devices", []):
    hw = dev.get("hardwareProperties", {})
    conn = dev.get("connectionProperties", {})
    if hw.get("platform") == "iOS" and hw.get("reality") == "physical" and conn.get("pairingState") == "paired":
        cands.append((conn.get("transportType") != "wired", dev["identifier"]))
if cands:
    print(sorted(cands)[0][1])
PY
)
[ -n "$DEVICE_ID" ] || fail "找不到已配對的 iPhone（未接上／未信任此電腦，見 HUMAN_TODO H-06）"
python3 - "$DEV_JSON" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
for dev in d["result"]["devices"]:
    hw, dp = dev.get("hardwareProperties", {}), dev.get("deviceProperties", {})
    if hw.get("platform") == "iOS":
        print(f"DEVICE name={dp.get('name')} model={hw.get('productType')} "
              f"marketing={hw.get('marketingName')} ios={dp.get('osVersionNumber')} "
              f"devMode={dp.get('developerModeStatus')}")
PY

# ---------- 2) Mac 的區網 IP 寫進 App ----------
# 用預設路由的介面，避免挑到 utun / bridge
IFACE=$(route -n get default 2>/dev/null | awk '/interface:/{print $2}')
MAC_IP=$(ipconfig getifaddr "$IFACE" 2>/dev/null)
[ -n "$MAC_IP" ] || fail "取不到 Mac 的區網 IP（interface=$IFACE）"
WS="ws://$MAC_IP:$PORT/ws"
echo "WS_URL $WS"

cd "$R/spikes/ios-shell"
xcodegen generate || fail "xcodegen generate 失敗"
/usr/libexec/PlistBuddy -c "Set :WithMiDefaultWS $WS" Sources/Info.plist || fail "寫入 WithMiDefaultWS 失敗"

# ---------- 3) 建置（自動簽章，D-10）----------
# CONFIG=Debug 會帶入 T-19 USB 測速端點（SpeedTestServer），預設 Release
CONFIG="${CONFIG:-Release}"
BUILD="$R/build/ios"; [ "$CONFIG" = Release ] || BUILD="$R/build/ios-$(echo "$CONFIG" | tr A-Z a-z)"
xcodebuild -project WithMiP0.xcodeproj -scheme WithMiP0 -configuration "$CONFIG" \
  -destination "id=$DEVICE_ID" -derivedDataPath "$BUILD" \
  -allowProvisioningUpdates build 2>&1 | tail -40
APP="$BUILD/Build/Products/$CONFIG-iphoneos/WithMiP0.app"
[ -d "$APP" ] || fail "建置失敗，找不到 $APP"
codesign -dv --verbose=4 "$APP" 2>&1 | grep -E "Authority|TeamIdentifier|Identifier="

# ---------- 4) 安裝並啟動 ----------
xcrun devicectl device install app --device "$DEVICE_ID" "$APP" || fail "安裝失敗"
xcrun devicectl device process launch --device "$DEVICE_ID" --terminate-existing \
  tw.withmi.p0.iosshell -ws "$WS" || fail "啟動失敗（iPhone 未解鎖，或開發者憑證未信任：設定 → 一般 → VPN與裝置管理）"

echo "DEVICE_ID $DEVICE_ID"
echo "WITHMI_P0_IOS_BUILD_DONE rc=0 $(date '+%Y-%m-%d %H:%M:%S %z')"
