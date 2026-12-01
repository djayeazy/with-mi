#!/bin/bash
# With Mi P0 — 共用簽章腳本
#
# 用法: sign.sh <.app 路徑> [entitlements.plist]
#
# 【憑證選擇策略，以及為什麼不直接用 ad-hoc】
# 規格說「沒有憑證就先用 ad-hoc 簽章」。盤點發現這台機器**有** Apple Development 憑證
# （"Apple Development: <Apple ID> (<憑證 ID>)"），應該優先用它，理由是 TCC：
#
#   ad-hoc 簽章（codesign -s -）沒有穩定的 designated requirement，
#   每次重新建置的 code signature 都不同 → macOS 把它當成不同的 App，
#   **每次重建都會重新彈出螢幕錄製／本機網路權限請求**。
#   這樣就完全無法驗證規格要求的「權限提示是否穩定」。
#
#   Apple Development 簽章有穩定的 Team ID + bundle ID designated requirement，
#   TCC 授權會跨重建保留 → 可以真正驗證提示穩定性。
#
# 優先序：
#   1. $WITHMI_SIGN_IDENTITY（環境變數明確指定）
#   2. Developer ID Application（可公證，正式散佈用）
#   3. Apple Development（本機開發，TCC 穩定）
#   4. ad-hoc（最後手段，會在 log 明確警告）

set -uo pipefail
APP="${1:-}"
ENTITLEMENTS="${2:-}"

[ -n "$APP" ] || { echo "用法: sign.sh <.app 路徑> [entitlements.plist]"; exit 2; }
[ -d "$APP" ] || { echo "ERROR: 找不到 $APP"; exit 1; }

pick_identity() {
  if [ -n "${WITHMI_SIGN_IDENTITY:-}" ]; then
    echo "$WITHMI_SIGN_IDENTITY"; return
  fi
  local devid appdev
  devid=$(security find-identity -v -p codesigning 2>/dev/null \
          | grep -m1 '"Developer ID Application' | sed 's/.*"\(.*\)".*/\1/')
  if [ -n "$devid" ]; then echo "$devid"; return; fi
  appdev=$(security find-identity -v -p codesigning 2>/dev/null \
           | grep -m1 '"Apple Development' | sed 's/.*"\(.*\)".*/\1/')
  if [ -n "$appdev" ]; then echo "$appdev"; return; fi
  echo "-"
}

IDENTITY="$(pick_identity)"

echo "--- 可用的 codesigning 身分 ---"
security find-identity -v -p codesigning 2>&1

echo ""
if [ "$IDENTITY" = "-" ]; then
  SIGN_KIND="ad-hoc"
  echo "⚠️⚠️ 找不到任何 codesigning 憑證，退回 **ad-hoc 簽章**"
  echo "⚠️⚠️ 後果：每次重建的簽章都不同，TCC 會重複彈出權限請求，"
  echo "⚠️⚠️       因此「權限提示穩定性」這一項**無法驗證**。"
  echo "⚠️⚠️ 標註：待正式簽章重測"
elif echo "$IDENTITY" | grep -q '^Developer ID Application'; then
  SIGN_KIND="developer-id"
  echo "✅ 使用 Developer ID Application 憑證：$IDENTITY"
  echo "   這是可公證（notarize）的憑證。"
else
  SIGN_KIND="apple-development"
  echo "⚠️ 使用 Apple Development 憑證：$IDENTITY"
  echo "   TCC 權限提示穩定性 → **可以驗證**（designated requirement 穩定）"
  echo "   公證（notarytool）→ **無法進行**（需要 Developer ID Application）"
  echo "   標註：公證相關結論待正式簽章重測"
fi

ARGS=(--force --sign "$IDENTITY" --options runtime --timestamp)
if [ "$IDENTITY" = "-" ]; then
  # ad-hoc 不支援 --timestamp（需要憑證鏈），也不需要 hardened runtime
  ARGS=(--force --sign "-")
fi
if [ -n "$ENTITLEMENTS" ] && [ -f "$ENTITLEMENTS" ]; then
  ARGS+=(--entitlements "$ENTITLEMENTS")
  echo "entitlements = $ENTITLEMENTS"
fi

echo ""
echo ">>> codesign ${ARGS[*]} $APP"
codesign "${ARGS[@]}" "$APP" 2>&1
RC=$?
if [ $RC -ne 0 ]; then
  echo "RESULT 簽章失敗 exit=$RC"
  exit $RC
fi

echo ""
echo ">>> 驗證"
codesign --verify --deep --strict --verbose=2 "$APP" 2>&1
echo "--- designated requirement（TCC 用這個認身分）---"
codesign -d --requirements - "$APP" 2>&1 | head -5
echo "--- 簽章資訊 ---"
codesign -dv --verbose=4 "$APP" 2>&1 | grep -E 'Identifier|TeamIdentifier|Authority|Signature|Runtime' | head -10

echo ""
echo "SIGN_KIND=$SIGN_KIND"
echo "SIGN_IDENTITY=$IDENTITY"
echo "RESULT 簽章完成"
