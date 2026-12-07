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
python3 - "$src" "$tmp" "$root/characters/rose-chibi" <<'PY'
import json, re, shutil, sys
from pathlib import Path

src, dest, dialogue_src = map(Path, sys.argv[1:])
try:
    if src.is_symlink() or not src.is_dir():
        sys.exit('Gói nguồn phải là thư mục thật, không phải liên kết tượng trưng.')
    src = src.resolve(strict=True)
    with (dest / 'manifest.json').open(encoding='utf-8') as f:
        data = json.load(f)
        assets = {s['asset'] for s in [*data['states'].values(), *data.get('poses', {}).values()]}
except OSError:
    sys.exit('Không chuẩn bị được bản chép gói Rose.')
if 'dialogue' in data:
    try:
        if dialogue_src.is_symlink():
            sys.exit('Thư mục thoại Rose không được dùng liên kết tượng trưng.')
        name = data['dialogue']['file']
        parts = name.split('/')
        if any(not p or p.startswith('.') or '..' in p or ':' in p or '\\' in p for p in parts):
            sys.exit('Đường dẫn thoại của Rose không hợp lệ.')
        source = dialogue_src
        for part in parts:
            source /= part
            if source.is_symlink():
                sys.exit('Tệp thoại Rose không được dùng liên kết tượng trưng.')
        target = dest.joinpath(*parts)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(source, target)
        with source.open(encoding='utf-8') as f:
            dialogue = json.load(f)
        for line in (line for pool in dialogue['lines'].values() for line in pool):
            if 'audio' not in line:
                continue
            for address, folder in [('anh', 'anh'), ('chị', 'chi')]:
                clip = line['audio'][address]
                if not isinstance(clip, str) or not re.fullmatch(r'voice/' + folder + r'/[a-z0-9][a-z0-9_-]{0,63}\.mp3', clip):
                    sys.exit('Đường dẫn âm thanh Rose không hợp lệ.')
                source_clip = dialogue_src
                for part in clip.split('/'):
                    source_clip /= part
                    if source_clip.is_symlink():
                        sys.exit('Âm thanh Rose không được dùng liên kết tượng trưng.')
                target_clip = dest / clip
                target_clip.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(source_clip, target_clip)
    except (OSError, KeyError, TypeError, ValueError):
        sys.exit('Không đọc được tệp thoại của Rose.')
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
pack() {
  if command -v u2ac-pack >/dev/null 2>&1; then
    u2ac-pack "$@"
  else
    cargo run -q --locked --offline --manifest-path "$root/Cargo.toml" -p u2ac-character-pack --bin u2ac-pack -- "$@"
  fi
}
# A v0.2.0 u2ac-pack ignores `poses` and would install the 18 state images only.
# Probe it with a one-pose pack before touching the user's data.
probe="$tmp/.probe"
python3 - "$tmp" "$probe" <<'PY'
import json, os, shutil, sys
src, probe = sys.argv[1:]
with open(os.path.join(src, 'manifest.json'), encoding='utf-8') as f:
    m = json.load(f)
idle = m['states']['idle']
m['states'] = {'idle': idle}
m['poses'] = {'probe': {'asset': idle['asset'], 'animation': 'none'}}
m.pop('interactions', None)
m['dialogue'] = {'file': 'probe-dialogue.json', 'lang': 'vi'}
os.makedirs(probe, exist_ok=True)
with open(os.path.join(probe, 'probe-dialogue.json'), 'w', encoding='utf-8') as f:
    json.dump({'schema_version': '1.0', 'address': {'default': 'anh', 'choices': ['anh']},
               'lines': {'idle.chat': [{'text': 'probe dialogue', 'pose': 'probe', 'audio': {'anh': 'voice/anh/probe.mp3', 'chị': 'voice/chi/probe.mp3'}}]}}, f)
for address in ('anh', 'chi'):
    os.makedirs(os.path.join(probe, 'voice', address), exist_ok=True)
    with open(os.path.join(probe, 'voice', address, 'probe.mp3'), 'wb') as f:
        f.write(b'ID3probe')

os.makedirs(os.path.dirname(os.path.join(probe, idle['asset'])))
shutil.copyfile(os.path.join(src, idle['asset']), os.path.join(probe, idle['asset']))
with open(os.path.join(probe, 'manifest.json'), 'w', encoding='utf-8') as f:
    json.dump(m, f)
PY
if ! pack view "$probe" 2>/dev/null | python3 -c '
import json, sys
try:
    view = json.load(sys.stdin)
    line = view["dialogue"]["lines"]["idle.chat"][0]
    assert "probe" in view["poses"] and line["text"] == "probe dialogue" and line["pose"] == "probe"
    assert line["audio"] == {"anh": "voice/anh/probe.mp3", "chị": "voice/chi/probe.mp3"}
except (ValueError, KeyError, IndexError, TypeError, AssertionError):
    sys.exit(1)
'; then
  echo 'u2ac-pack đang dùng quá cũ, không chép ảnh tư thế phụ. Build u2ac-pack từ mã nguồn này rồi chạy lại.' >&2
  exit 1
fi
rm -rf -- "$probe"
pack install "$tmp" "$data/characters"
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
