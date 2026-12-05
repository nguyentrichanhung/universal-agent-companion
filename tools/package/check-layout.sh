#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
  echo 'Cách dùng: check-layout.sh <mac|deb> <thư mục gắn DMG hoặc giải nén DEB>' >&2
  exit 2
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
case "$1" in
  mac) prefix=U2AC.app/Contents; bin=$prefix/MacOS ;;
  deb) prefix=usr; bin=$prefix/bin ;;
  *) echo 'Loại gói không hợp lệ; hãy chọn mac hoặc deb.' >&2; exit 2 ;;
esac

for name in u2ac-companion u2ac-setup u2ac-hook u2ac-pack; do
  if [ ! -f "$2/$bin/$name" ] || [ ! -x "$2/$bin/$name" ]; then
    echo "Thiếu tệp hoặc tệp không có quyền chạy: $bin/$name" >&2
    exit 1
  fi
done
if ! diff -r -- "$root/integrations/plugin" "$2/$prefix/share/u2ac/plugin" >/dev/null 2>&1; then
  echo 'Plugin trong gói không khớp với bản gốc.' >&2
  exit 1
fi
