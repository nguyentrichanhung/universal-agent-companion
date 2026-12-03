#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
umask 077
export XDOTOOL=${XDOTOOL:-/tmp/u2ac-p0/xdotool/usr/bin/xdotool}
export U2AC_BIN_DIR=${U2AC_BIN_DIR:-target/debug}
# mktemp -d directly under sticky /tmp: created 0700 by us, no shared parent to swap.
# Separate from export so set -e stops here if mktemp fails.
U2AC_CHECK_DIR=$(mktemp -d /tmp/u2ac-g1.XXXXXXXX)
export U2AC_CHECK_DIR
export U2AC_SOCKET=$U2AC_CHECK_DIR/ingress.sock
export XDG_CONFIG_HOME=$U2AC_CHECK_DIR/config
export XDG_DATA_HOME=$U2AC_CHECK_DIR/data
export U2AC_TEST_CONTROL=1
printf 'Artifacts: %s\n' "$U2AC_CHECK_DIR"
python3 -u - <<'PY' | tee "$U2AC_CHECK_DIR/check.log"
import json, os, pathlib, signal, socket, subprocess as sp, time, tkinter as tk

out = pathlib.Path(os.environ['U2AC_CHECK_DIR'])
bin_dir = pathlib.Path(os.environ['U2AC_BIN_DIR'])
x = os.environ['XDOTOOL']
app = None
results = {}

def interrupted(signum, _):
    raise SystemExit(128 + signum)

signal.signal(signal.SIGTERM, interrupted)
signal.signal(signal.SIGHUP, interrupted)
under = tk.Tk()
under.withdraw()
under.title("U2AC Click Counter")
under.configure(bg='#16354d')
under_clicks = 0

def count_under(_):
    global under_clicks
    under_clicks += 1

under.bind('<ButtonPress-1>', count_under)

def run(*args, **kwargs):
    return sp.check_output(args, text=True, **kwargs).strip()
def xd(*args, **kwargs):
    return run(x, *map(str, args), **kwargs)
def shot(name, rect):
    gx, gy, gw, gh = rect
    # ImageMagick saves only the cropped region, with the test window as backdrop.
    sp.run(['import', '-window', 'root', '-crop', f'{gw}x{gh}+{gx}+{gy}',
            '+repage', str(out / (name + '.png'))], check=True)
def control(command, **params):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.environ['U2AC_SOCKET'])
        s.sendall((json.dumps({'control': command, **params})+'\n').encode())
def start(name, scale=1):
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
            w = xd('search', '--onlyvisible', '--pid', app.pid, '--name', '^U2AC$',
                   stderr=sp.DEVNULL).splitlines()[-1]
            if sock.exists():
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
def backdrop(rect):
    gx, gy, gw, gh = rect
    under.attributes('-zoomed', True)
    under.deiconify()
    under.update()
    counter = xd('search', '--onlyvisible', '--name', '^U2AC Click Counter$').splitlines()[-1]
    xd('windowactivate', '--sync', counter)
    time.sleep(.5)
    ux, uy, uw, uh = geo(counter)
    if not (ux <= gx and uy <= gy and ux + uw >= gx + gw and uy + uh >= gy + gh):
        raise RuntimeError(f'test backdrop {(ux, uy, uw, uh)} does not cover overlay {rect}')
def clicks():
    return sum(line.startswith('CLICK ') for line in log.read_text().splitlines()), under_clicks

def click(px, py):
    xd('mousemove', px, py, 'mousedown', 1); time.sleep(.08)
    xd('mouseup', 1); time.sleep(.5)
    under.update()
def record(name, ok, detail):
    results[name] = ok
    print(f'{name}: {"PASS" if ok else "FAIL"} — {detail}', flush=True)
def states(source):
    return [line.split()[1] for line in log.read_text().splitlines()
            if line.startswith('STATE ') and line.endswith('source=' + source)]

def wait_states(source, state, timeout, rect, captured):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        observed = states(source)
        if len(observed) > captured:
            captured = len(observed)
            # Sample the cropped overlay as the demo swaps poses, as in G0.
            shot(f'demo-{captured:02d}', rect)
        if state in observed:
            break
        time.sleep(.05)
    return captured

items = ('1 Trong suốt', '2 Kịch bản mẫu', '3 Nhấp', '4 Xuyên nhấp',
         '5 Khôi phục qua khay', '6 Kéo', '7 HiDPI', '8 Tiêu điểm',
         '9 Phát lại Codex', '10 Huy hiệu', '11 Giữ vị trí')

def skip_badge():
    directory = os.environ.get('U2AC_PACK_DIR')
    if not directory:
        return False
    try:
        manifest = json.loads((pathlib.Path(directory) / 'manifest.json').read_text())
    except (OSError, ValueError):
        return False
    return manifest.get('id') == 'u2ac-rose-chibi' and 'waiting' in manifest.get('states', {})

rose_chibi = skip_badge()
try:
    w = start('transparency'); rect = gx, gy, gw, gh = geo(w)
    backdrop(rect)
    corner = gx, gy, 8, 8
    shot('corner-visible', corner)
    xd('windowunmap', w); time.sleep(.5)
    shot('corner-unmapped', corner)
    ae = sp.run(['compare', '-metric', 'AE', str(out/'corner-visible.png'), str(out/'corner-unmapped.png'),
                 str(out/'corner-diff.png')], capture_output=True, text=True)
    metric = int(float(ae.stderr.strip()))
    record(items[0], metric <= 4, f'corner AE={metric}, geometry={gw}x{gh}')
    stop()

    w = start('demo'); rect = gx, gy, gw, gh = geo(w)
    backdrop(rect)
    before = run('xprop', '-root', '_NET_ACTIVE_WINDOW')
    control('play_demo')
    captured = wait_states('demo', 'waiting', 17, rect, 0)
    shot('waiting', rect)
    if rose_chibi:
        print('10 Huy hiệu: SKIP — Rose Chibi có pose chờ riêng', flush=True)
    else:
        time.sleep(.35)
        badge = (gx+gw-48, gy+gh-48, 48, 48)
        shot('badge', badge)
        pixels = run('convert', str(out/'badge.png'), '-alpha', 'off', '-depth', '8', 'txt:-')
        record(items[9], '#FACC15' in pixels, 'điểm ảnh vàng trong vùng huy hiệu')
    wait_states('demo', 'completed', 10, rect, captured)
    time.sleep(2.6)
    after = run('xprop', '-root', '_NET_ACTIVE_WINDOW')
    expected = 'idle processing reading processing coding terminal processing waiting processing working completed idle'.split()
    observed = states('demo')
    record(items[1], observed == expected, 'states=' + ','.join(observed))
    record(items[7], before == after and not before.endswith('0x0'),
           f'không đổi={before == after}, có cửa sổ nền={not before.endswith("0x0")}')
    cx, cy = gx+gw//2, gy+gh//2
    n, u = clicks(); click(cx, cy); n1, u1 = clicks()
    record(items[2], n1 == n+1 and u1 == u, f'overlay={n}->{n1}; under={u}->{u1}')
    control('click_through', value=True); time.sleep(.4); click(cx, cy); n2, u2 = clicks()
    record(items[3], n2 == n1 and u2 == u1+1, f'overlay={n1}->{n2}; under={u1}->{u2}')
    # shortcut: GNOME 1920x1080 tray coordinates, update for other layouts.
    click(1714, 13); click(1660, 58); click(cx, cy); n3, u3 = clicks()
    record(items[4], n3 == n2+1 and u3 == u2, f'overlay={n2}->{n3}; under={u2}->{u3}')
    xd('mousemove', cx, cy, 'mousedown', 1); time.sleep(.2)
    try:
        for dx in (8, 30, 55, 85, 120, 140):
            xd('mousemove', cx+dx, cy); time.sleep(.15)
    finally:
        xd('mouseup', 1)
    time.sleep(1)
    nx, ny, _, _ = geo(w)
    record(items[5], abs(nx-gx) >= 100, f'x displacement={nx-gx}px')
    stop()

    w = start('restart'); rx, ry, _, _ = geo(w)
    record(items[10], (rx, ry) == (nx, ny), f'vị trí={(nx, ny)} -> {(rx, ry)}')
    stop()

    w = start('hidpi', 2); rect = geo(w)
    backdrop(rect)
    shot('hidpi', rect)
    hw, hh = rect[2:]
    record(items[6], hw == gw*2 and hh == gh*2, f'physical geometry={hw}x{hh}, expected={gw*2}x{gh*2}; visual inspection separate')
    stop()

    w = start('codex')
    # G1 ingress enforces a 5 s connection lifetime. Pace the same fixture,
    # but use one connection per event like the hook rather than one long replay stream.
    for event in pathlib.Path('fixtures/codex/headless-linux.jsonl').read_bytes().splitlines():
        with socket.socket(socket.AF_UNIX) as peer:
            peer.settimeout(2)
            peer.connect(os.environ['U2AC_SOCKET'])
            peer.sendall(event + b'\n')
        time.sleep(1.1)
    time.sleep(2.5)
    observed = states('live')
    expected = 'idle processing terminal processing coding processing terminal processing completed idle'.split()
    record(items[8], observed == expected, 'states=' + ','.join(observed))
except (OSError, RuntimeError, sp.SubprocessError, ValueError) as error:
    print(f'Lỗi kiểm tra: {error}', flush=True)
finally:
    stop()
    under.destroy()
for item in items:
    if item not in results and not (item == items[9] and rose_chibi):
        record(item, False, 'không chạy được')
if not all(results.values()):
    raise SystemExit(1)
PY
