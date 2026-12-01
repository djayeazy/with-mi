#!/bin/bash
# With Mi P0 / 0.5 — 公證（notarization）腳本
#
# 用法: notarize.sh <.app 路徑>
#
# 【為什麼這支腳本現在一定會停下來】
# 公證需要兩樣東西，兩樣代理都不能／沒有：
#   1. **Developer ID Application 憑證** —— 盤點結果只有 Apple Development，沒有 Developer ID。
#      Apple Development 簽的 App **無法通過公證**，這是 Apple 的硬性規則，無法繞過。
#   2. **Apple ID 認證**（App Store Connect API key 或 app-specific password）——
#      依 docs/agent-rules.md §6.2，代理不得處理 Apple ID、憑證、密碼或登入。
#
# 所以本腳本的行為是：
#   - 檢查前置條件
#   - 條件不足 → 印出「Wei 需要做什麼」並以 exit 10 結束，**不嘗試任何登入**
#   - 條件齊備 → 執行 ditto → notarytool submit --wait → stapler → 驗證
#
# 這不是「還沒寫完」，而是刻意停在需要人的那一步（規格「停下來通知我的情況」第 2 項）。

set -uo pipefail
APP="${1:-}"
R="$(cd "$(dirname "$0")/.." && pwd)"
LOG="$R/logs/05-notarize.log"
mkdir -p "$R/logs"
exec > >(tee "$LOG") 2>&1

echo "WITHMI_P0_NOTARIZE_START $(date '+%Y-%m-%d %H:%M:%S %z')"

[ -n "$APP" ] || { echo "用法: notarize.sh <.app 路徑>"; exit 2; }
[ -d "$APP" ] || { echo "ERROR: 找不到 $APP"; exit 1; }

BLOCKED=0

# ---------- 前置檢查 1：Developer ID 憑證 ----------
echo ""
echo "===== 前置檢查 1：Developer ID Application 憑證 ====="
security find-identity -v -p codesigning 2>&1
if security find-identity -v -p codesigning 2>/dev/null | grep -q '"Developer ID Application'; then
  echo "✅ 有 Developer ID Application 憑證"
else
  echo "❌ 沒有 Developer ID Application 憑證"
  echo "   目前只有 Apple Development（見 docs/env-inventory.md）。"
  echo "   Apple Development 簽的 App 無法通過公證 —— 這是 Apple 的硬性規則。"
  BLOCKED=1
fi

# ---------- 前置檢查 2：實際簽章用的憑證 ----------
echo ""
echo "===== 前置檢查 2：這個 .app 目前用什麼簽的 ====="
codesign -dv --verbose=4 "$APP" 2>&1 | grep -E 'Authority|TeamIdentifier|Runtime|Signature' | head -8
if codesign -dv --verbose=4 "$APP" 2>&1 | grep -q 'Signature=adhoc'; then
  echo "❌ 目前是 ad-hoc 簽章，絕對無法公證"
  BLOCKED=1
fi
if ! codesign -dv --verbose=4 "$APP" 2>&1 | grep -q 'flags=.*runtime'; then
  echo "❌ 缺少 hardened runtime（--options runtime），公證會被拒"
  BLOCKED=1
else
  echo "✅ 已啟用 hardened runtime"
fi

# ---------- 前置檢查 3：notarytool 認證 ----------
echo ""
echo "===== 前置檢查 3：notarytool 認證 ====="
echo "notarytool 版本：$(xcrun notarytool --version 2>&1 | head -1)"
if [ -n "${WITHMI_NOTARY_PROFILE:-}" ]; then
  echo "✅ 將使用 keychain profile: $WITHMI_NOTARY_PROFILE"
  NOTARY_ARGS=(--keychain-profile "$WITHMI_NOTARY_PROFILE")
else
  echo "❌ 未設定 WITHMI_NOTARY_PROFILE"
  echo "   代理不得處理 Apple ID／密碼／憑證（docs/agent-rules.md §6.2），"
  echo "   所以 keychain profile 必須由 Wei 本人建立。"
  BLOCKED=1
  NOTARY_ARGS=()
fi

# ---------- 條件不足就停 ----------
if [ "$BLOCKED" -ne 0 ]; then
  cat <<'MSG'

=========================================================
公證無法進行。以下是 Wei 需要做的事（代理不能代做）
=========================================================

要做的動作：
  1. 在 Apple Developer 網站確認帳號已開通付費的 Apple Developer Program
     （Developer ID 憑證只有付費會員才能申請）。
  2. 建立並下載 "Developer ID Application" 憑證，匯入鑰匙串。
     驗證：security find-identity -v -p codesigning
     應該要看到一行 "Developer ID Application: ...".
  3. 在 App Store Connect 建立一組 API Key（Issuer ID + Key ID + .p8 檔），
     然後把它存成 notarytool 的 keychain profile：

       xcrun notarytool store-credentials "withmi-notary" \
         --key /path/to/AuthKey_XXXX.p8 \
         --key-id XXXXXXXXXX \
         --issuer xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx

     （也可以用 --apple-id / --team-id / --password 的 app-specific password 方式）

原因：
  公證需要 Developer ID 憑證與 Apple ID 認證。代理依工作規則不得處理
  Apple ID、憑證、密碼或任何形式的登入，且這台機器目前只有 Apple Development 憑證。

做完後代理會接著做：
  1. 重新執行 ci/sign.sh（會自動改用 Developer ID 憑證）
  2. 執行 WITHMI_NOTARY_PROFILE=withmi-notary ci/notarize.sh，完成
     ditto → notarytool submit --wait → stapler → spctl 驗證，並記錄公證紀錄
  3. 重新驗證螢幕錄製與本機網路權限提示在**正式簽章下**是否仍然穩定
  4. 驗證 mediaremote-adapter 能否與主程式一起通過公證（目前完全無法驗證）

相關指令／路徑：
  憑證檢查   : security find-identity -v -p codesigning
  本腳本     : ci/notarize.sh
  log        : logs/05-notarize.log

=========================================================
結論（會寫進 docs/m0-report.md）：
  0.5 的「簽章」部分可用 Apple Development 憑證完成並驗證 TCC 提示穩定性。
  0.5 的「公證」部分 → **標註「待正式簽章重測」**。
  「mediaremote-adapter 能否一起通過公證」→ **未結案，無法驗證**。
=========================================================
MSG
  echo "WITHMI_P0_NOTARIZE_BLOCKED $(date '+%Y-%m-%d %H:%M:%S %z')"
  exit 10
fi

# ---------- 條件齊備：實際公證 ----------
ZIP="${APP%.app}-notarize.zip"
echo ""
echo ">>> 打包（必須用 ditto，zip 指令會破壞 .app 的符號連結與擴充屬性）"
rm -f "$ZIP"
ditto -c -k --keepParent "$APP" "$ZIP"
ls -l "$ZIP"

echo ""
echo ">>> 送交公證（--wait，通常幾分鐘）"
xcrun notarytool submit "$ZIP" "${NOTARY_ARGS[@]}" --wait 2>&1 | tee "$R/logs/05-notarytool-submit.log"
SUBMIT_RC=${PIPESTATUS[0]}
echo "notarytool submit exit=$SUBMIT_RC"

if [ "$SUBMIT_RC" -ne 0 ]; then
  echo ">>> 公證失敗，取出詳細 log"
  SUBID=$(grep -m1 '  id:' "$R/logs/05-notarytool-submit.log" | awk '{print $2}')
  if [ -n "$SUBID" ]; then
    xcrun notarytool log "$SUBID" "${NOTARY_ARGS[@]}" 2>&1 | tee "$R/logs/05-notarytool-detail.log"
  fi
  echo "WITHMI_P0_NOTARIZE_FAIL"
  exit "$SUBMIT_RC"
fi

echo ""
echo ">>> stapler（把公證票據釘到 .app 上，離線也能通過 Gatekeeper）"
xcrun stapler staple "$APP" 2>&1
echo "stapler exit=$?"

echo ""
echo ">>> Gatekeeper 驗證"
spctl -a -vvv -t install "$APP" 2>&1
echo "spctl exit=$?"
xcrun stapler validate "$APP" 2>&1

echo ""
echo "WITHMI_P0_NOTARIZE_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
