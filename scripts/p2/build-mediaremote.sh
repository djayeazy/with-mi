#!/bin/bash
# 2.6 媒體：建置 mediaremote-adapter（https://github.com/ungive/mediaremote-adapter，BSD-3），macOS 專用。
# 固定 v0.7.7（e3ff502）。不用 cmake，直接照它的 CMakeLists.txt 用 clang 編。
#
# 產出：build/mediaremote/MediaRemoteAdapter.framework
#   Perl 腳本與測試程式放在 framework 的 Resources 裡，App 打包只要帶這一個 framework（tauri.macos.conf.json）。
# 開發時讓 withmi-agentd 找到它：WITHMI_MEDIAREMOTE=<上面的路徑>
# macOS 上 clone 完要先跑一次：tauri-build 在 `cargo build` 時就會檢查 framework 存在（CI 也是）。
set -euo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TAG=v0.7.7; SHA=e3ff5021eb0875858bd05f48d2e9ba2e962d1cf6
SRC="$R/build/third_party/mediaremote-adapter"; OUT="$R/build/mediaremote"
FW="$OUT/MediaRemoteAdapter.framework"; V="$FW/Versions/A"

if [ ! -d "$SRC/.git" ]; then
  git clone -q --depth 1 --branch "$TAG" https://github.com/ungive/mediaremote-adapter.git "$SRC"
fi
[ "$(git -C "$SRC" rev-parse HEAD)" = "$SHA" ] || { echo "ERROR $SRC 不是 $TAG（$SHA）"; exit 1; }

rm -rf "$OUT"; mkdir -p "$V/Resources" "$V/Headers"
ARCH=(-arch arm64 -arch x86_64 -mmacosx-version-min=13.0)
clang "${ARCH[@]}" -dynamiclib -fobjc-arc -fvisibility=default -O2 \
  -I"$SRC/include" -I"$SRC/src" \
  -install_name @rpath/MediaRemoteAdapter.framework/Versions/A/MediaRemoteAdapter \
  -framework Foundation -framework AppKit -framework UniformTypeIdentifiers \
  "$SRC"/src/adapter/*.m "$SRC/src/private/MediaRemote.m" "$SRC"/src/utility/*.m \
  -o "$V/MediaRemoteAdapter"
clang "${ARCH[@]}" -fobjc-arc -O2 -I"$SRC/src/test" -framework Foundation -framework MediaPlayer \
  "$SRC/src/test/main.m" "$SRC/src/test/NowPlayingTest.m" -o "$V/Resources/MediaRemoteAdapterTestClient"
cp "$SRC/bin/mediaremote-adapter.pl" "$SRC/LICENSE" "$V/Resources/"
cp "$SRC/include/MediaRemoteAdapter.h" "$V/Headers/"
cat > "$V/Resources/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleExecutable</key><string>MediaRemoteAdapter</string>
  <key>CFBundleIdentifier</key><string>com.vandenbe.MediaRemoteAdapter</string>
  <key>CFBundleName</key><string>MediaRemoteAdapter</string>
  <key>CFBundlePackageType</key><string>FMWK</string>
  <key>CFBundleShortVersionString</key><string>${TAG#v}</string>
  <key>CFBundleVersion</key><string>${TAG#v}</string>
</dict></plist>
EOF
ln -s A "$FW/Versions/Current"
for f in MediaRemoteAdapter Resources Headers; do ln -s "Versions/Current/$f" "$FW/$f"; done
codesign --force --sign - "$V/Resources/MediaRemoteAdapterTestClient"
codesign --force --sign - "$FW"
echo "WITHMI_MEDIAREMOTE=$FW"
