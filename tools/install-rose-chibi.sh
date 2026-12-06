#!/bin/sh
set -eu
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
src=${1:-"$root/character-pack"}
if pgrep -u "$(id -u)" -x u2ac-companion >/dev/null; then
  echo "Thoát ứng dụng U2AC Companion trước khi cài gói nhân vật." >&2
  exit 1
elif [ "$?" -ne 1 ]; then
  echo "Không kiểm tra được ứng dụng U2AC Companion có đang chạy hay không." >&2
  exit 1
fi
case $(uname -s) in
  Darwin) data="$HOME/Library/Application Support/io.u2ac.companion"; config=$data ;;
  *) data="${XDG_DATA_HOME:-$HOME/.local/share}/io.u2ac.companion"; config="${XDG_CONFIG_HOME:-$HOME/.config}/io.u2ac.companion" ;;
esac
umask 077  # keep the data dir private (u2ac-setup refuses group-writable ones it does not own)
mkdir -p "$data/characters" "$config"
tmp=
cleanup() { [ -z "$tmp" ] || rm -rf -- "$tmp"; }
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
tmp=$(mktemp -d "$data/.rose-chibi.XXXXXX")
cp "$root/schemas/examples/rose-chibi.manifest.v1.json" "$tmp/manifest.json"
python3 - "$src" "$tmp" <<'PY'
import json, shutil, sys
from pathlib import Path

src, dest = map(Path, sys.argv[1:])
try:
    if src.is_symlink() or not src.is_dir():
        sys.exit('Gói nguồn phải là thư mục thật, không phải liên kết tượng trưng.')
    src = src.resolve(strict=True)
    with (dest / 'manifest.json').open(encoding='utf-8') as f:
        data = json.load(f)
        assets = {s['asset'] for s in [*data['states'].values(), *data.get('poses', {}).values()]}
except OSError:
    sys.exit('Không chuẩn bị được bản chép gói Rose.')
for asset in sorted(assets):
    try:
        source = src
        # Paths come only from the bundled Rose manifest.
        for part in Path(asset).parts:
            source /= part
            if source.is_symlink():
                sys.exit(f'Ảnh nguồn dùng liên kết tượng trưng: {asset}')
        if not source.is_file():
            sys.exit(f'Không tìm thấy tệp ảnh nguồn: {asset}')
        target = dest / asset
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
    except OSError:
        sys.exit(f'Không đọc được ảnh nguồn của Rose: {asset}')
PY
if command -v u2ac-pack >/dev/null 2>&1; then
  u2ac-pack install "$tmp" "$data/characters"
else
  cargo run -q --locked --offline --manifest-path "$root/Cargo.toml" -p u2ac-character-pack --bin u2ac-pack -- install "$tmp" "$data/characters"
fi
python3 - "$tmp/manifest.json" "$data/characters/rose-chibi" <<'PY'
import json, os, sys
# An older u2ac-pack (v0.2.0) copies state images only; stop before selecting a broken pack.
manifest, target = sys.argv[1:]
with open(manifest, encoding='utf-8') as f:
    data = json.load(f)
missing = [e['asset'] for e in [*data['states'].values(), *data.get('poses', {}).values()]
           if not os.path.isfile(os.path.join(target, e['asset']))]
if missing:
    sys.exit(f'u2ac-pack đang dùng quá cũ: gói cài thiếu {len(missing)} ảnh. Build u2ac-pack từ mã nguồn này rồi chạy lại.')
PY
python3 - "$config/prefs.json" <<'PY'
import fcntl, json, os, sys, tempfile
path = sys.argv[1]
# Match Rust File::lock on Unix; never rename or unlink the lock file.
with open(path + '.lock', 'a+b') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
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
printf 'Đã cài gói nhân vật.\n'
