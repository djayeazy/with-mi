#!/bin/bash
# M1 CI 門檻「推 tag 產出已簽章安裝檔」的檢查（B-3：把 10-29 手動做的檢查寫成腳本）。
#
# 用法：scripts/p1/verify-release.sh <release.yml 的 run id>
#   下載該次 run 的產物，逐項檢查：
#   macOS dmg：掛載 → codesign --verify --deep --strict、簽章者、universal（x86_64＋arm64）、spctl（Apple Development 預期被拒）
#   Windows NSIS：PE 檔頭的 Authenticode 憑證表是否存在（沒有 Windows 憑證前預期「未簽」，D-24）
#   updater：.app.tar.gz 與 .sig 成對存在且非空
# 產出：logs/p1-verify-release-<run id>.txt；任何「應該通過卻沒過」的項目讓腳本 exit 1
set -uo pipefail
R="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
RUN_ID="${1:?需要 run id（gh run list --workflow release.yml）}"
OUT="$R/logs/p1-verify-release-$RUN_ID.txt"
DIR="$(mktemp -d)"; MNT=""
cleanup() { [ -n "$MNT" ] && hdiutil detach -quiet "$MNT"; rm -rf "$DIR"; }
trap cleanup EXIT
FAIL=0
exec > >(tee "$OUT") 2>&1
ok()   { echo "✅ $*"; }
bad()  { echo "❌ $*"; FAIL=1; }
note() { echo "ℹ️  $*"; }

echo "== release run $RUN_ID（$(date '+%Y-%m-%d %H:%M')）"
gh run download "$RUN_ID" --repo djayeazy/with-mi --dir "$DIR" || { bad "下載產物失敗"; exit 1; }

# ── macOS ──
DMG=$(find "$DIR" -name '*.dmg' | head -1)
if [ -z "$DMG" ]; then bad "找不到 dmg"; else
  echo "-- $(basename "$DMG")"
  MNT=$(hdiutil attach -nobrowse -readonly "$DMG" | awk -F'\t' '/\/Volumes\//{print $NF}' | tail -1)
  APP=$(find "$MNT" -maxdepth 1 -name '*.app' | head -1)
  if codesign --verify --deep --strict "$APP" 2>/dev/null; then ok "codesign --verify --deep --strict"; else bad "codesign 驗證失敗"; fi
  AUTH=$(codesign -dv --verbose=4 "$APP" 2>&1 | sed -n 's/^Authority=//p' | head -1)
  TEAM=$(codesign -dv --verbose=4 "$APP" 2>&1 | sed -n 's/^TeamIdentifier=//p')
  case "$AUTH" in
    "Developer ID Application"*) ok "簽章者：$AUTH（Team $TEAM）" ;;
    "Apple Development"*) note "簽章者：$AUTH（Team $TEAM）— 開發用憑證，不能公證，正式發佈需要 Developer ID" ;;
    "") bad "沒有簽章者（ad-hoc 或未簽）" ;;
    *) note "簽章者：$AUTH（Team $TEAM）" ;;
  esac
  BIN="$APP/Contents/MacOS/$(defaults read "$APP/Contents/Info" CFBundleExecutable)"
  ARCHS=$(lipo -archs "$BIN" 2>/dev/null)
  if [[ "$ARCHS" == *x86_64* && "$ARCHS" == *arm64* ]]; then ok "universal：$ARCHS"; else bad "不是 universal：$ARCHS"; fi
  if spctl -a -vv -t exec "$APP" 2>&1 | sed 's/^/   /'; then ok "Gatekeeper（spctl）接受"
  elif [[ "$AUTH" == "Apple Development"* ]]; then note "Gatekeeper 拒絕（Apple Development 預期如此）"
  else bad "Gatekeeper 拒絕"; fi
fi

# ── Windows ──
EXE=$(find "$DIR" -name '*.exe' | head -1)
if [ -z "$EXE" ]; then bad "找不到 NSIS 安裝檔"; else
  echo "-- $(basename "$EXE")"
  # PE 檔頭第 5 個 data directory（IMAGE_DIRECTORY_ENTRY_SECURITY）大小 > 0 表示有 Authenticode 簽章
  SIGSIZE=$(python3 -I - "$EXE" <<'PY'
import struct, sys
b = open(sys.argv[1], 'rb').read(4096)
pe = struct.unpack_from('<I', b, 0x3c)[0]
magic = struct.unpack_from('<H', b, pe + 24)[0]
dd = pe + 24 + (96 if magic == 0x10b else 112)
print(struct.unpack_from('<II', b, dd + 4 * 8)[1])
PY
)
  if [ "${SIGSIZE:-0}" -gt 0 ]; then ok "Authenticode 簽章存在（$SIGSIZE bytes；有效性需在 Windows 用 signtool verify /pa 確認）"
  else note "沒有 Authenticode 簽章（D-24：Windows 憑證延後採購，預期如此）"; fi
fi

# ── updater ──
# 檔名有空白（With Mi_0.1.0…），用 -print0 逐一讀
N=0
while IFS= read -r -d '' f; do
  N=$((N + 1))
  if [ -s "$f.sig" ]; then ok "updater 簽章：$(basename "$f").sig"; else bad "缺 updater 簽章：$(basename "$f").sig"; fi
done < <(find "$DIR" \( -name '*.app.tar.gz' -o -name '*-setup.exe' \) -print0)
[ $N -gt 0 ] || bad "找不到 updater 產物（.app.tar.gz／-setup.exe）"

echo "== 結果：$([ $FAIL = 0 ] && echo 通過 || echo 有失敗項目)（$OUT）"
exit $FAIL
