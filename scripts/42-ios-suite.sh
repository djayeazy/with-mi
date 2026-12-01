#!/bin/bash
# With Mi P0 / 0.4 — iPhone 全套量測（咒語步驟 5），無人執行
#
# 用法：scripts/42-ios-suite.sh <stack:str0m|pion>
#   stack 用 ADR 0001 選定的堆疊。
#
# 順序：720p30 → 720p15 → 480p30 各 10 分鐘，每輪之間等 60 秒降溫；
#       最後 720p30 連續 30 分鐘觀察發熱降頻（thermalState）。
# 約 66 分鐘。iPhone 需保持解鎖、接電源（App 已關閉自動鎖定）。

set -uo pipefail
STACK="${1:?stack}"
R="$(cd "$(dirname "$0")/.." && pwd)"
LOG="$R/logs/42-ios-suite-$(date +%Y%m%d-%H%M%S).log"
exec > >(tee "$LOG") 2>&1

echo "WITHMI_P0_IOS_SUITE_START stack=$STACK $(date '+%Y-%m-%d %H:%M:%S %z')"
run() { bash "$R/scripts/41-ios-session.sh" "$STACK" "$1" "$2" "$3" | grep -E "runid=|判定|中位數|平均|thermal|ERROR"; }

run pattern-720p30 30 600; sleep 60
run pattern-720p15 15 600; sleep 60
run pattern-480p30 30 600; sleep 60
run pattern-720p30 30 1800

echo "WITHMI_P0_IOS_SUITE_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
