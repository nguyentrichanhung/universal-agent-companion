#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
umask 077
export XDOTOOL=${XDOTOOL:-/tmp/u2ac-p0/xdotool/usr/bin/xdotool}
export U2AC_BIN_DIR=${U2AC_BIN_DIR:-target/debug}
items=('1 Trong suốt' '2 Kịch bản mẫu' '3 Nhấp' '4 Xuyên nhấp'
       '5 Khôi phục qua khay' '6 Kéo' '7 HiDPI' '8 Tiêu điểm'
       '9 Phát lại Codex' '10 Huy hiệu' '11 Giữ vị trí' '12 Gói nhân vật đã chọn')
if [[ ! -x $U2AC_BIN_DIR/u2ac-companion ]]; then
    printf '%s: FAIL — thiếu binary u2ac-companion hoặc không thể chạy\n' "${items[@]}"
    exit 1
fi
for tool in python3 mktemp tee; do
    if ! command -v "$tool" >/dev/null; then
        for item in "${items[@]}"; do
            printf '%s: SKIP — thiếu %s\n' "$item" "$tool"
        done
        exit 77
    fi
done
# mktemp -d directly under sticky /tmp: created 0700 by us, no shared parent to swap.
# Separate from export so a failed mktemp cannot leave an empty socket directory.
if ! U2AC_CHECK_DIR=$(mktemp -d /tmp/u2ac-g1.XXXXXXXX); then
    printf '%s: SKIP — không tạo được thư mục kiểm tra\n' "${items[@]}"
    exit 77
fi
export U2AC_CHECK_DIR
export U2AC_SOCKET=$U2AC_CHECK_DIR/ingress.sock
export XDG_CONFIG_HOME=$U2AC_CHECK_DIR/config
export XDG_DATA_HOME=$U2AC_CHECK_DIR/data
export U2AC_TEST_CONTROL=1
printf 'Bằng chứng: %s\n' "$U2AC_CHECK_DIR"
python3 -u - "${items[@]}" <<'PY' | tee "$U2AC_CHECK_DIR/check.log"
import json, os, pathlib, re, shutil, signal, socket, subprocess as sp, sys, time

out = pathlib.Path(os.environ['U2AC_CHECK_DIR'])
bin_dir = pathlib.Path(os.environ['U2AC_BIN_DIR'])
x = os.environ['XDOTOOL']
items = dict(enumerate(sys.argv[1:], 1))
app = under = None
results = {}
incomplete = False
under_clicks = 0
title = f'U2AC Click Counter {os.getpid()}'
errors = (OSError, RuntimeError, sp.SubprocessError, ValueError, KeyError, IndexError)

def interrupted(signum, _):
    raise SystemExit(128 + signum)

signal.signal(signal.SIGTERM, interrupted)
signal.signal(signal.SIGHUP, interrupted)

def count_under(_):
    global under_clicks
    under_clicks += 1

def run(*args, **kwargs):
    return sp.check_output(args, text=True, timeout=5, **kwargs).strip()
def xd(*args, **kwargs):
    return run(x, *map(str, args), **kwargs)
def shot(name, rect):
    gx, gy, gw, gh = rect
    # ImageMagick saves only the cropped region, with the test window as backdrop.
    sp.run(['import', '-window', 'root', '-crop', f'{gw}x{gh}+{gx}+{gy}',
            '+repage', str(out / (name + '.png'))], check=True, timeout=5)
def control(command, **params):
    with socket.socket(socket.AF_UNIX) as s:
        s.settimeout(2)
        s.connect(os.environ['U2AC_SOCKET'])
        s.sendall((json.dumps({'control': command, **params})+'\n').encode())
def overlay_window():
    return xd('search', '--onlyvisible', '--pid', app.pid, '--name', '^U2AC$',
              stderr=sp.DEVNULL).splitlines()[-1]
def start(name, scale=1, *, need_window=True):
    global app, log
    sock = pathlib.Path(os.environ['U2AC_SOCKET'])
    sock.unlink(missing_ok=True)
    log = out / f'{name}.log'
    with log.open('w') as output:
        app = sp.Popen([bin_dir/'u2ac-companion'], stdout=output, stderr=sp.STDOUT,
                       env=dict(os.environ, GDK_SCALE=str(scale)))
    for _ in range(100):
        if app.poll() is not None:
            raise RuntimeError('overlay exited')
        try:
            if sock.exists():
                w = overlay_window() if need_window else None
                time.sleep(1)
                return w
        except (sp.CalledProcessError, IndexError):
            pass
        time.sleep(.1)
    raise RuntimeError('overlay did not start')
def stop():
    global app
    if app and app.poll() is None:
        app.terminate()
        try: app.wait(timeout=5)
        except sp.TimeoutExpired: app.kill(); app.wait()
    app = None
def geo(w):
    d = dict(line.strip().split(':', 1) for line in run('xwininfo', '-id', w).splitlines() if ':' in line)
    return tuple(int(d[k]) for k in ('Absolute upper-left X', 'Absolute upper-left Y', 'Width', 'Height'))
def setup_backdrop(rect, indices=()):
    gx, gy, gw, gh = rect
    reason = 'không mở được cửa sổ nền kiểm tra'
    try:
        under.attributes('-zoomed', True)
        under.deiconify()
        under.update()
        counter = xd('search', '--onlyvisible', '--name', f'^{title}$').splitlines()[-1]
        reason = 'không kích hoạt được cửa sổ nền kiểm tra'
        xd('windowactivate', '--sync', counter, stderr=sp.DEVNULL)
        reason = 'không đo được hình học cửa sổ nền kiểm tra'
        time.sleep(.5)
        ux, uy, uw, uh = geo(counter)
        if ux <= gx and uy <= gy and ux + uw >= gx + gw and uy + uh >= gy + gh:
            return int(counter)
        reason = 'cửa sổ nền kiểm tra không phủ hết overlay'
    except errors + (tk.TclError,):
        pass
    skip((item for item in indices if item not in results), reason)
    return None
def clicks():
    return sum(line.startswith('CLICK ') for line in log.read_text().splitlines()), under_clicks

def click(px, py):
    xd('mousemove', px, py, 'mousedown', 1); time.sleep(.08)
    xd('mouseup', 1); time.sleep(.5)
    under.update()
def record(name, ok, detail):
    results[name] = ok
    print(f'{items[name]}: {"PASS" if ok else "FAIL"} — {detail}', flush=True)

def skip(indices, reason, *, expected=False):
    global incomplete
    for item in indices:
        incomplete |= not expected
        results[item] = None
        print(f'{items[item]}: SKIP — {reason}', flush=True)

def missing_tools(*tools):
    return [tool for tool in tools if not shutil.which(tool)]

def check(indices, measure):
    try:
        measure()
    except errors as error:
        for item in indices:
            if item not in results:
                record(item, False, f'không chạy được: {error}')

def states(source):
    return [line.split()[1] for line in log.read_text().splitlines()
            if line.startswith('STATE ') and line.endswith('source=' + source)]

def wait_states(source, state, timeout, rect, captured):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        observed = states(source)
        if rect and len(observed) > captured:
            captured = len(observed)
            # Optional evidence collection must not break unrelated checks.
            try:
                shot(f'demo-{captured:02d}', rect)
            except errors as error:
                print(f'Không lấy được ảnh mẫu: {error}', flush=True)
                rect = None
        if state in observed:
            break
        time.sleep(.05)
    return captured

def active_window():
    try:
        value = run('xprop', '-root', '_NET_ACTIVE_WINDOW', stderr=sp.DEVNULL)
    except errors:
        return None
    match = re.fullmatch(r'_NET_ACTIVE_WINDOW\(WINDOW\):\s*window id # (0x[0-9a-fA-F]+)', value)
    return int(match[1], 16) if match else None

def requested_rose(directory):
    if not directory:
        return False
    try:
        manifest = json.loads((pathlib.Path(directory) / 'manifest.json').read_text())
        return manifest.get('id') in ('rose-chibi', 'u2ac-rose-chibi') and 'waiting' in manifest.get('states', {})
    except (OSError, ValueError, AttributeError, TypeError):
        return False

def check_pack():
    directory = os.environ.get('U2AC_PACK_DIR')
    wanted = 'override' if directory is not None else 'bundled'
    for line in log.read_text().splitlines():
        match = re.fullmatch(r'PACK source=(override|bundled|prefs) waiting=(direct|fallback)', line)
        if match:
            active, waiting = match.groups()
            rose = requested_rose(directory)
            record(12, active == wanted and (not rose or waiting == 'direct'),
                   f'yêu cầu={wanted}, đang dùng={active}, pose chờ={waiting}')
            return rose and active == 'override' and waiting == 'direct'
    record(12, False, 'app không xác nhận gói đang dùng')
    return False

def transparency():
    w = start('transparency'); rect = gx, gy, gw, gh = geo(w)
    if setup_backdrop(rect, (1,)) is None:
        return
    corner = gx, gy, 8, 8
    shot('corner-visible', corner)
    xd('windowunmap', w); time.sleep(.5)
    shot('corner-unmapped', corner)
    ae = sp.run(['compare', '-metric', 'AE', str(out/'corner-visible.png'), str(out/'corner-unmapped.png'),
                 str(out/'corner-diff.png')], capture_output=True, text=True, timeout=5)
    if ae.returncode not in (0, 1):
        raise RuntimeError('ImageMagick không so sánh được ảnh')
    metric = int(float(ae.stderr.strip()))
    record(1, metric <= 4, f'corner AE={metric}, geometry={gw}x{gh}')
    stop()

def badge_pixel(rect):
    gx, gy, gw, gh = rect
    time.sleep(.35)
    badge = gx+gw-48, gy+gh-48, 48, 48
    shot('badge', badge)
    pixels = run('convert', str(out/'badge.png'), '-alpha', 'off', '-depth', '8', 'txt:-')
    record(10, '#FACC15' in pixels, 'điểm ảnh vàng trong vùng huy hiệu')

def demo():
    # Snapshot and pack checks only need the app and socket, even without X11 tools.
    start('demo', need_window=False)
    rose = check_pack()
    desk = None
    if under:
        indices = (3, 4, 5, 6, 8, 11) if rose else (3, 4, 5, 6, 8, 10, 11)

        def prepare():
            nonlocal desk
            # Missing overlay or unreadable overlay geometry is an app check failure.
            w = overlay_window()
            rect = geo(w)
            counter = setup_backdrop(rect, indices)
            if counter is not None:
                desk = (w, rect, counter)

        check(indices, prepare)
    if rose:
        skip((10,), 'app đã chọn Rose Chibi, có pose chờ riêng', expected=True)
    elif 10 not in results and badge_missing:
        skip((10,), badge_missing)
    before = active_window() if desk and 8 not in results else None
    crop = desk[1] if desk and shutil.which('import') else None
    control('play_demo')
    captured = wait_states('demo', 'waiting', 17, crop, 0)
    if 10 not in results:
        check((10,), lambda: badge_pixel(desk[1]))
    wait_states('demo', 'completed', 10, crop, captured)
    time.sleep(2.6)
    expected = 'idle processing reading processing coding terminal processing waiting processing working completed idle'.split()
    observed = states('demo')
    record(2, observed == expected, 'states=' + ','.join(observed))
    if desk:
        w, rect, counter = desk
        if 8 not in results:
            after = active_window()
            if before is None or after is None:
                skip((8,), 'không đo được _NET_ACTIVE_WINDOW')
            else:
                def target(window):
                    if window == counter:
                        return 'cửa sổ nền'
                    if window == int(w):
                        return 'overlay'
                    return 'cửa sổ khác' if window else 'không có cửa sổ'
                record(8, before == counter == after,
                       f'tiêu điểm: trước={target(before)}, sau={target(after)}')
        check((3, 4, 5, 6, 11), lambda: pointer_checks(w, rect))

def pointer_checks(w, rect):
    gx, gy, gw, gh = rect
    cx, cy = gx+gw//2, gy+gh//2
    n, u = clicks(); click(cx, cy); n1, u1 = clicks()
    record(3, n1 == n+1 and u1 == u, f'overlay={n}->{n1}; under={u}->{u1}')
    control('click_through', value=True); time.sleep(.4); click(cx, cy); n2, u2 = clicks()
    record(4, n2 == n1 and u2 == u1+1, f'overlay={n1}->{n2}; under={u1}->{u2}')
    # shortcut: GNOME 1920x1080 tray coordinates, update for other layouts.
    if (xd('getdisplaygeometry') == '1920 1080'
            and 'GNOME' in os.environ.get('XDG_CURRENT_DESKTOP', '').split(':')):
        click(1714, 13); click(1660, 58); click(cx, cy); n3, u3 = clicks()
        record(5, n3 == n2+1 and u3 == u2, f'overlay={n2}->{n3}; under={u2}->{u3}')
    else:
        skip((5,), 'tọa độ khay chỉ hỗ trợ GNOME 1920×1080')
        control('click_through', value=False); time.sleep(.4)
    xd('mousemove', cx, cy, 'mousedown', 1); time.sleep(.2)
    try:
        for dx in (8, 30, 55, 85, 120, 140):
            xd('mousemove', cx+dx, cy); time.sleep(.15)
    finally:
        xd('mouseup', 1)
    time.sleep(1)
    nx, ny, _, _ = geo(w)
    dragged = abs(nx-gx) >= 100
    record(6, dragged, f'x displacement={nx-gx}px')
    if not dragged:
        record(11, False, 'không xác nhận được vị trí mới vì kéo không đạt')
        return
    stop()

    w = start('restart'); rx, ry, _, _ = geo(w)
    record(11, (rx, ry) == (nx, ny), f'vị trí={(nx, ny)} -> {(rx, ry)}')
    stop()

def hidpi():
    w = start('hidpi-base'); _, _, gw, gh = geo(w)
    stop()
    w = start('hidpi', 2); rect = geo(w)
    hw, hh = rect[2:]
    record(7, hw == gw*2 and hh == gh*2, f'physical geometry={hw}x{hh}, expected={gw*2}x{gh*2}')
    if under and shutil.which('import') and setup_backdrop(rect) is not None:
        try:
            shot('hidpi', rect)
        except errors as error:
            print(f'Không lấy được ảnh HiDPI: {error}', flush=True)

def replay():
    start('codex', need_window=False)
    # G1 ingress enforces a 5 s connection lifetime. Pace the same fixture,
    # but use one connection per event like the hook rather than one long replay stream.
    for event in fixture.read_bytes().splitlines():
        with socket.socket(socket.AF_UNIX) as peer:
            peer.settimeout(2)
            peer.connect(os.environ['U2AC_SOCKET'])
            peer.sendall(event + b'\n')
        time.sleep(1.1)
    time.sleep(2.5)
    observed = states('live')
    expected = 'idle processing terminal processing coding processing terminal processing completed idle'.split()
    record(9, observed == expected, 'states=' + ','.join(observed))
def display_available():
    if not os.environ.get('DISPLAY'):
        return False
    # Tk provides an independent X11 connection test if no CLI probe works.
    probes = (('xwininfo', '-root'), (x, 'getdisplaygeometry'), ('xprop', '-root'),
              (sys.executable, '-c', 'import tkinter as tk; root = tk.Tk(); root.withdraw(); root.destroy()'))
    for probe in probes:
        if shutil.which(probe[0]):
            try:
                run(*probe, stderr=sp.DEVNULL)
                return True
            except errors:
                pass
    return False

if not display_available():
    skip(items, 'không xác nhận được kết nối màn hình X11')
    raise SystemExit(77)

geometry_missing = missing_tools(x, 'xwininfo')
backdrop_missing = 'thiếu công cụ: ' + ', '.join(geometry_missing) if geometry_missing else None
if geometry_missing:
    skip((7,), backdrop_missing)
else:
    try:
        import tkinter as tk
        under = tk.Tk()
        under.withdraw()
        under.title(title)
        under.configure(bg='#16354d')
        under.bind('<ButtonPress-1>', count_under)
    except ImportError:
        backdrop_missing = 'thiếu Tkinter'
    except tk.TclError:
        backdrop_missing = 'không mở được cửa sổ nền bằng Tkinter'
        if under:
            under.destroy()
            under = None
if backdrop_missing:
    skip((1, 3, 4, 5, 6, 8, 11), backdrop_missing)
else:
    if missing_tools('import', 'compare'):
        skip((1,), 'thiếu import hoặc compare')
    if missing_tools('xprop'):
        skip((8,), 'thiếu xprop')
# A confirmed Rose run may skip the badge without needing ImageMagick or Tk.
badge_missing = backdrop_missing or ('thiếu import hoặc convert' if missing_tools('import', 'convert') else None)
fixture = pathlib.Path('fixtures/codex/headless-linux.jsonl')

try:
    if 1 not in results:
        check((1,), transparency)
        stop()
    check((2, 3, 4, 5, 6, 8, 10, 11, 12), demo)
    stop()
    if 7 not in results:
        check((7,), hidpi)
        stop()
    if fixture.is_file():
        check((9,), replay)
    else:
        skip((9,), 'thiếu fixture Codex')
finally:
    stop()
    if under:
        under.destroy()
for item in items.keys() - results.keys():
    record(item, False, 'không có kết quả')
if False in results.values():
    raise SystemExit(1)
if incomplete:
    raise SystemExit(77)
PY
