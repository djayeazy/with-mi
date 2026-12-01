#!/bin/bash
# With Mi P0 / 0.3 — 產生合成測試畫面的 H.264 elementary stream
#
# 產出（寫到 repo 的 artifacts/ 目錄）：
#   pattern-720p30.h264 + pattern-720p30.frames.csv
#   pattern-480p30.h264 + pattern-480p30.frames.csv   （M0 門檻未達標時的 480p 備援）
#
# 編碼參數依規格：real-time、無 B-frame、baseline profile。
# 優先用 h264_videotoolbox（Apple Silicon 硬體編碼，與 0.1 正式路徑一致）；
# 失敗則退回 libx264（軟體），並在 log 中明確標註用了哪一個。

set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"
R="$(cd "$HERE/../.." && pwd)"
ART="$R/artifacts"
LOGDIR="$R/logs"
mkdir -p "$ART" "$LOGDIR"
export PATH="/opt/homebrew/bin:/usr/local/bin:$HOME/.cargo/bin:$PATH"

LOG="$LOGDIR/testsrc-make-pattern.log"
exec > >(tee "$LOG") 2>&1

echo "WITHMI_P0_TESTSRC_START $(date '+%Y-%m-%d %H:%M:%S %z')"

command -v cargo  >/dev/null || { echo "ERROR: 缺 cargo，請先跑 scripts/00-env-inventory.command"; exit 1; }
command -v ffmpeg >/dev/null || { echo "ERROR: 缺 ffmpeg，請先跑 scripts/00-env-inventory.command"; exit 1; }

echo ">>> 建置 testsrc-gen"
cd "$HERE"
cargo build --release 2>&1 | tail -5
GEN="$HERE/target/release/testsrc-gen"
[ -x "$GEN" ] || { echo "ERROR: 建置失敗，找不到 $GEN"; exit 1; }

# 預設 30 分鐘素材：30 fps × 60 s × 30 min = 54000 幀。
# 2 小時記憶體測試由發送端循環播放這份素材（見 run-sender 的 --loop）。
FRAMES="${FRAMES:-54000}"

pick_encoder() {
  if ffmpeg -hide_banner -encoders 2>/dev/null | grep -q h264_videotoolbox; then
    echo "h264_videotoolbox"
  elif ffmpeg -hide_banner -encoders 2>/dev/null | grep -q libx264; then
    echo "libx264"
  else
    echo ""
  fi
}

encode() {
  local w=$1 h=$2 name=$3 bitrate=$4 fps=${5:-30}
  # ONLY=名稱1,名稱2 時只產生指定素材（避免覆蓋長時間測試正在使用的檔案）
  if [ -n "${ONLY:-}" ] && [[ ",$ONLY," != *",$name,"* ]]; then return; fi
  local frames=$(( FRAMES * fps / 30 ))   # 維持相同的素材長度（秒）
  local enc; enc=$(pick_encoder)
  [ -n "$enc" ] || { echo "ERROR: ffmpeg 沒有 h264_videotoolbox 也沒有 libx264"; exit 1; }
  echo ">>> 產生 $name  ${w}x${h}@${fps}  encoder=$enc  bitrate=$bitrate  frames=$frames"
  echo "ENCODER_USED $name $enc"

  local common=(-f rawvideo -pix_fmt yuv420p -s "${w}x${h}" -r "$fps" -i -)
  local gop=$(( fps * 2 ))   # 固定 2 秒 GOP
  local encopts
  if [ "$enc" = "h264_videotoolbox" ]; then
    # realtime=1 低延遲；bf=0 無 B-frame；profile baseline；g=60（2 秒 GOP）
    encopts=(-c:v h264_videotoolbox -profile:v baseline -realtime 1
             -b:v "$bitrate" -maxrate "$bitrate" -g "$gop" -bf 0 -allow_sw 1)
  else
    encopts=(-c:v libx264 -profile:v baseline -preset veryfast -tune zerolatency
             -b:v "$bitrate" -maxrate "$bitrate" -bufsize "$bitrate" -g "$gop" -bf 0
             -x264-params "scenecut=0:rc-lookahead=0:sliced-threads=0")
  fi

  "$GEN" --frames "$frames" --width "$w" --height "$h" --fps "$fps" \
         --csv "$ART/$name.frames.csv" \
    | ffmpeg -hide_banner -y "${common[@]}" "${encopts[@]}" \
             -f h264 "$ART/$name.h264" 2>&1 | tail -12
  # 註：-f h264 muxer 輸出已是 Annex-B（含 start code），不需要 h264_mp4toannexb bsf。

  ls -l "$ART/$name.h264"
  echo ">>> 驗證 $name 可被解析"
  ffprobe -v error -show_entries stream=codec_name,profile,width,height,r_frame_rate,has_b_frames \
          -of default=nw=1 "$ART/$name.h264" 2>&1
  echo "--- 前 300 幀的 frame type（應只有 I 與 P，無 B）---"
  ffprobe -v error -select_streams v:0 -show_entries frame=pict_type \
          -of csv=p=0 -read_intervals '%+#300' "$ART/$name.h264" 2>/dev/null \
    | sort | uniq -c
}

encode 1280 720 pattern-720p30 2500k
encode  854 480 pattern-480p30 1000k
encode 1280 720 pattern-720p15 1500k 15

echo ""
echo ">>> 產出清單"
ls -l "$ART"
echo "WITHMI_P0_TESTSRC_DONE $(date '+%Y-%m-%d %H:%M:%S %z')"
