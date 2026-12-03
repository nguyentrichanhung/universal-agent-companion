#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
umask 077
export XDOTOOL=${XDOTOOL:-/tmp/u2ac-p0/xdotool/usr/bin/xdotool}
export U2AC_PACK_DIR=${U2AC_PACK_DIR:-/home/workspace/universal-agent-companion/character-pack}
export U2AC_BIN_DIR=${U2AC_BIN_DIR:-spikes/target/debug}
# mktemp -d directly under sticky /tmp: created 0700 by us, no shared parent to swap.
# Separate from export so set -e stops here if mktemp fails.
U2AC_CHECK_DIR=$(mktemp -d /tmp/u2ac-linux-check.XXXXXXXX)
export U2AC_CHECK_DIR
export U2AC_SOCKET=$U2AC_CHECK_DIR/overlay.sock
printf 'Artifacts: %s\n' "$U2AC_CHECK_DIR"
python3 -u - <<'PY' | tee "$U2AC_CHECK_DIR/check.log"
import json, os, pathlib, socket, subprocess as sp, time, tkinter as tk

out = pathlib.Path(os.environ['U2AC_CHECK_DIR'])
bin_dir = pathlib.Path(os.environ['U2AC_BIN_DIR'])
x = os.environ['XDOTOOL']
app = replay = None
results = {}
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
def control(value):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.environ['U2AC_SOCKET'])
        s.sendall((json.dumps({'control': 'click_through', 'value': value})+'\n').encode())
def start(name, scale=1):
    global app, log
    sock = pathlib.Path(os.environ['U2AC_SOCKET'])
    sock.unlink(missing_ok=True)
    log = out / f'{name}.log'
    with log.open('w') as output:
        app = sp.Popen([bin_dir/'u2ac-overlay'], stdout=output, stderr=sp.STDOUT,
                       env=dict(os.environ, GDK_SCALE=str(scale)))
    for _ in range(100):
        if app.poll() is not None:
            raise RuntimeError('overlay exited')
        try:
            w = xd('search', '--onlyvisible', '--pid', app.pid, '--name', '^U2AC Spike$',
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
def play(fixture, rect=None):
    global replay
    replay = sp.Popen([bin_dir/'u2ac-replay', fixture, '--delay-ms', '1100'])
    if rect:
        for i in range(len(pathlib.Path(fixture).read_text().splitlines())):
            time.sleep(.6 if i == 0 else 1.1)
            shot(f'replay-{i+1:02d}', rect)
    replay.wait(timeout=25)
    time.sleep(2.5)
    states = [s.removeprefix('STATE ') for s in log.read_text().splitlines() if s.startswith('STATE ')]
    return replay.returncode == 0, states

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
    record('1 Transparency', metric <= 4, f'corner AE={metric}, geometry={gw}x{gh}')
    stop()

    w = start('synthetic'); rect = gx, gy, gw, gh = geo(w)
    backdrop(rect)
    before = run('xprop', '-root', '_NET_ACTIVE_WINDOW')
    ok, states = play('fixtures/synthetic/lifecycle.jsonl', rect)
    after = run('xprop', '-root', '_NET_ACTIVE_WINDOW')
    expected = 'idle processing reading processing coding terminal processing waiting processing working completed idle'.split()
    record('2 Synthetic replay', ok and states == expected, 'states=' + ','.join(states))
    record('8 Focus', before == after and not before.endswith('0x0'), f'active window unchanged={before == after}, named window present={not before.endswith("0x0")}')
    cx, cy = gx+gw//2, gy+gh//2
    n, u = clicks(); click(cx, cy); n1, u1 = clicks()
    record('3 Click', n1 == n+1 and u1 == u, f'overlay={n}->{n1}; under={u}->{u1}')
    control(True); time.sleep(.4); click(cx, cy); n2, u2 = clicks()
    record('4 Click-through', n2 == n1 and u2 == u1+1, f'overlay={n1}->{n2}; under={u1}->{u2}')
    # shortcut: GNOME 1920x1080 tray coordinates, replace for other layouts in P1.
    click(1714, 13); click(1660, 58); click(cx, cy); n3, u3 = clicks()
    record('5 Tray recovery', n3 == n2+1 and u3 == u2, f'overlay={n2}->{n3}; under={u2}->{u3}')
    xd('mousemove', cx, cy, 'mousedown', 1); time.sleep(.2)
    try:
        for dx in (8, 30, 55, 85, 120, 140):
            xd('mousemove', cx+dx, cy); time.sleep(.15)
    finally:
        xd('mouseup', 1)
    time.sleep(.5)
    nx, _, _, _ = geo(w)
    record('6 Drag', abs(nx-gx) >= 100, f'x displacement={nx-gx}px')
    stop()

    w = start('hidpi', 2); rect = geo(w)
    backdrop(rect)
    shot('hidpi', rect)
    hw, hh = rect[2:]
    record('7 HiDPI', hw == gw*2 and hh == gh*2, f'physical geometry={hw}x{hh}, expected={gw*2}x{gh*2}; visual inspection separate')
    stop()

    w = start('codex')
    ok, states = play('fixtures/codex/headless-linux.jsonl')
    expected = 'idle processing terminal processing coding processing terminal processing completed idle'.split()
    record('9 Codex replay', ok and states == expected, 'states=' + ','.join(states))
finally:
    if replay and replay.poll() is None:
        replay.kill(); replay.wait()
    stop()
    under.destroy()
if not all(results.values()) or len(results) != 9:
    raise SystemExit(1)
PY
