#!/bin/sh
set -eu

if [ "$#" -ne 2 ]; then
  echo 'Cách dùng: check-layout.sh <mac|deb> <thư mục gắn DMG hoặc giải nén DEB>' >&2
  exit 2
fi
root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
case "$1" in
  mac) prefix=U2AC.app/Contents; bin=$prefix/MacOS; resources=$prefix/Resources/resources ;;
  deb) prefix=usr; bin=$prefix/bin; resources=$prefix/lib/U2AC/resources ;;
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
if [ ! -f "$2/$resources/rose-chibi/manifest.json" ]; then
  echo "Thiếu bản mô tả gói Rose đi kèm: $resources/rose-chibi/manifest.json" >&2
  exit 1
fi
if [ -e "$2/$resources/test-pack" ] || [ -L "$2/$resources/test-pack" ]; then
  echo "Gói thử nghiệm không được đi kèm: $resources/test-pack" >&2
  exit 1
fi
