#!/bin/sh
set -eu
cd "$(dirname "$0")"
mkdir -p poses
while IFS='|' read -r state color label; do
  convert -size 256x256 xc:none -fill "$color" -stroke '#243343' -strokewidth 4 \
    -draw 'roundrectangle 28,20 228,236 55,55' -fill '#243343' -stroke none \
    -draw 'circle 92,95 99,95 circle 164,95 171,95' \
    -font DejaVu-Sans -pointsize 16 -gravity center -annotate +0+61 "$label" "poses/$state.png"
done <<'STATES'
idle|#a8d4cb|Nghỉ ngơi
processing|#e8cf91|Đang nghĩ
working|#a9c7e5|Làm việc
coding|#b8dfaa|Viết mã
completed|#e8b9b0|Hoàn tất
STATES
