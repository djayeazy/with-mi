# 模擬器測投射時暫時把時區換到白天（夜間時鐘 22:00–06:00 會蓋住畫面、點擊只會喚醒，座標導覽會點錯）。
# 用法：source 後呼叫 emu_daytime；結束時呼叫 emu_restore_tz（放進 trap）。
emu_daytime() {
  EMU_TZ=$($ADB shell getprop persist.sys.timezone | tr -d '\r')
  local h; h=$(date -u +%H); h=$((10#$h))
  # Etc/GMT-N 是 UTC+N；讓當地時間落在 14 點附近
  local n=$(( (14 - h + 24) % 24 )); ((n > 14)) && n=$((n - 24))
  local tz; if ((n > 0)); then tz="Etc/GMT-$n"; elif ((n < 0)); then tz="Etc/GMT+$((-n))"; else tz="Etc/GMT"; fi
  $ADB shell cmd alarm set-timezone "$tz"
}
emu_restore_tz() { [ -n "${EMU_TZ:-}" ] && $ADB shell cmd alarm set-timezone "$EMU_TZ"; }
