#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
src=${1:-"$root/character-pack"}
case $(uname -s) in
  Darwin) data="$HOME/Library/Application Support/io.u2ac.companion"; config=$data ;;
  *) data="${XDG_DATA_HOME:-$HOME/.local/share}/io.u2ac.companion"; config="${XDG_CONFIG_HOME:-$HOME/.config}/io.u2ac.companion" ;;
esac
mkdir -p "$data/characters" "$config"
lock="$data/.rose-chibi.lock"
if ! mkdir "$lock" 2>/dev/null; then
  echo "Một lần cài đặt đang chạy hoặc khóa chưa được xóa: $lock" >&2
  exit 1
fi
tmp=
cleanup() { [ -z "$tmp" ] || rm -rf -- "$tmp"; rmdir "$lock"; }
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
tmp=$(mktemp -d "$data/.rose-chibi.XXXXXX")
cp "$root/schemas/examples/rose-chibi.manifest.v1.json" "$tmp/manifest.json"
python3 - "$tmp/manifest.json" <<'PY' | while IFS= read -r asset; do
import json, sys
for path in sorted({s['asset'] for s in json.load(open(sys.argv[1], encoding='utf-8'))['states'].values()}):
    print(path)
PY
  mkdir -p "$tmp/$(dirname "$asset")"
  cp -- "$src/$asset" "$tmp/$asset"
done
if command -v u2ac-pack >/dev/null 2>&1; then
  u2ac-pack validate "$tmp"
else
  cargo run -q --locked --offline --manifest-path "$root/Cargo.toml" -p u2ac-character-pack --bin u2ac-pack -- validate "$tmp"
fi
dest="$data/characters/rose-chibi"
old="$data/characters/rose-chibi.old"
if [ -e "$old" ] || [ -L "$old" ]; then echo "Bản sao lưu đã tồn tại: $old" >&2; exit 1; fi
if [ -e "$dest" ] || [ -L "$dest" ]; then mv "$dest" "$old"; fi
if ! mv "$tmp" "$dest"; then
  if [ -e "$old" ] || [ -L "$old" ]; then mv "$old" "$dest"; fi
  exit 1
fi
tmp=
rm -rf -- "$old"
python3 - "$config/prefs.json" <<'PY'
import json, os, sys, tempfile
path = sys.argv[1]
try:
    with open(path, encoding='utf-8') as f: prefs = json.load(f)
except FileNotFoundError:
    prefs = {}
if not isinstance(prefs, dict):
    raise ValueError('Tệp cấu hình không phải đối tượng JSON')
prefs['active_pack'] = 'rose-chibi'
fd, tmp = tempfile.mkstemp(prefix='.prefs-', dir=os.path.dirname(path))
try:
    with os.fdopen(fd, 'w', encoding='utf-8') as f:
        json.dump(prefs, f, ensure_ascii=False, indent=2)
        f.write('\n')
    os.replace(tmp, path)
finally:
    if os.path.exists(tmp): os.unlink(tmp)
PY
printf 'Đã cài vào %s\n' "$dest"
