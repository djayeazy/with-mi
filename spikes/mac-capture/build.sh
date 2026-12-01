#!/bin/bash
# With Mi P0 / 0.1 — 建置 mac-capture.app
#
# 用 swiftc + CommandLineTools 的 macOS SDK，**不需要 Xcode**
# （盤點結果：這台機器只有 CommandLineTools，沒有 Xcode。見 docs/env-inventory.md）
#
# 為什麼要打包成 .app 而不是裸的執行檔：
#   1. SCContentSharingPicker 要顯示系統 UI，需要一個有 bundle identifier 的 App
#   2. TCC（螢幕錄製權限）是以 App 的 designated requirement 為單位記錄的；
#      裸執行檔每次重建都會被當成新的主體，權限提示就無法驗證「穩定性」
#
# 簽章：優先用 Apple Development 憑證（有穩定的 designated requirement，
# TCC 授權可跨重建保留）；沒有憑證才退回 ad-hoc。詳見 ci/sign-and-notarize.sh。

set -uo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
R="$(cd "$HERE/../.." && pwd)"
LOG="$R/logs/01-mac-capture-build.log"
mkdir -p "$R/logs" "$R/artifacts"
exec > >(tee "$LOG") 2>&1

export PATH="/usr/bin:/bin:/usr/sbin:/opt/homebrew/bin:$PATH"

echo "WITHMI_P0_MAC_CAPTURE_BUILD_START $(date '+%Y-%m-%d %H:%M:%S %z')"

APP="$HERE/build/mac-capture.app"
MACOS_DIR="$APP/Contents/MacOS"
BIN="$MACOS_DIR/mac-capture"
BUNDLE_ID="tw.withmi.p0.maccapture"

rm -rf "$HERE/build"
mkdir -p "$MACOS_DIR"

SDK="$(xcrun --show-sdk-path 2>/dev/null)"
echo "SDK = $SDK"
echo "swiftc = $(swiftc --version 2>&1 | head -2 | tr '\n' ' ')"

# ScreenCaptureKit 需要 macOS 12.3+；SCContentSharingPicker 需要 macOS 14+。
# 盤點結果是 macOS 27.0.1，所以把 target 設在 14.0 以保留相容性下限資訊。
echo ""
echo ">>> 編譯"
swiftc \
  -sdk "$SDK" \
  -target arm64-apple-macos14.0 \
  -O \
  -framework AppKit \
  -framework AVFoundation \
  -framework CoreMedia \
  -framework CoreVideo \
  -framework ScreenCaptureKit \
  -framework VideoToolbox \
  -o "$BIN" \
  "$HERE/Sources/main.swift"
RC=$?
if [ $RC -ne 0 ]; then
  echo "RESULT 編譯失敗 exit=$RC"
  echo "WITHMI_P0_MAC_CAPTURE_BUILD_DONE"
  exit $RC
fi
echo "RESULT 編譯成功"

# ---------- Info.plist ----------
# NSLocalNetworkUsageDescription 現在就放進去：0.5 要驗證「本機網路權限提示是否穩定」，
# 缺這個鍵的話 macOS 會直接拒絕而不是彈出請求，就測不到提示行為。
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>With Mi P0 Capture</string>
  <key>CFBundleDisplayName</key><string>With Mi P0 Capture</string>
  <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
  <key>CFBundleExecutable</key><string>mac-capture</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>0.1</string>
  <key>CFBundleVersion</key><string>1</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <!-- 一般 App（會出現在 Dock）：要由使用者在前景按按鈕叫出 Picker，見 main.swift -->
  <key>NSLocalNetworkUsageDescription</key>
  <string>With Mi 需要連線到區網內的手機，將電腦畫面傳送到手機看板。</string>
  <key>NSScreenCaptureUsageDescription</key>
  <string>With Mi 需要擷取你選擇的視窗，才能把它顯示在手機看板上。</string>
</dict>
</plist>
PLIST
echo "RESULT Info.plist 已寫入"
plutil -lint "$APP/Contents/Info.plist"

# ---------- entitlements ----------
cat > "$HERE/build/entitlements.plist" <<ENT
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.app-sandbox</key><false/>
  <key>com.apple.security.network.client</key><true/>
  <key>com.apple.security.network.server</key><true/>
</dict>
</plist>
ENT

# ---------- 簽章 ----------
echo ""
echo ">>> 簽章"
bash "$R/ci/sign.sh" "$APP" "$HERE/build/entitlements.plist"
SIGN_RC=$?
echo "RESULT 簽章 exit=$SIGN_RC"

echo ""
echo ">>> 結果"
ls -lR "$HERE/build" | head -30
codesign -dv --verbose=4 "$APP" 2>&1 | head -20

echo ""
echo "執行方式："
echo "  $BIN --duration 30 --profile baseline --size 1280x720 \\"
echo "      --out $R/artifacts/mac-capture.h264 --log $R/logs/01-mac-capture.log"
echo "  （執行後需要人工在 Picker 選一個視窗，見 docs/HUMAN_TODO.md H-07）"
echo "WITHMI_P0_MAC_CAPTURE_BUILD_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
