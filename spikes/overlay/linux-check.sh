#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
export XDOTOOL=/tmp/u2ac-p0/xdotool/usr/bin/xdotool
export U2AC_PACK_DIR=/home/workspace/universal-agent-companion/character-pack
export U2AC_SOCKET=/tmp/u2ac-p0/linux/sock/overlay.sock
mkdir -p /tmp/u2ac-p0/linux/sock
chmod 700 /tmp/u2ac-p0/linux/sock
python3 - <<'PY'
import json, os, pathlib, socket, subprocess as sp, time

out = pathlib.Path('/tmp/u2ac-p0/linux')
x = os.environ['XDOTOOL']
app = None
results = {}
def run(*args, **kwargs):
    return sp.check_output(args, text=True, **kwargs).strip()
def xd(*args):
    return run(x, *map(str, args))
def shot(name, *args):
    sp.run(['import', '-window', 'root', *args, str(out / (name + '.png'))], check=True)
def control(value):
    with socket.socket(socket.AF_UNIX) as s:
        s.connect(os.environ['U2AC_SOCKET'])
        s.sendall((json.dumps({'control':'click_through','value':value})+'\n').encode())
def start(scale=1):
    global app, log
    log = open(out / f'overlay-{scale}.log', 'w')
    app = sp.Popen(['spikes/target/debug/u2ac-overlay'], stderr=log, env=dict(os.environ, GDK_SCALE=str(scale)))
    for _ in range(100):
        if app.poll() is not None: raise RuntimeError('overlay exited')
        try:
            w = xd('search', '--name', '^U2AC Spike$').splitlines()[-1]
            if os.path.exists(os.environ['U2AC_SOCKET']):
                time.sleep(2)
                return w
        except sp.CalledProcessError: pass
        time.sleep(.1)
    raise RuntimeError('overlay did not start')
def stop():
    global app
    if app and app.poll() is None:
        try: control(False)
        except OSError: pass
        app.terminate()
        try: app.wait(timeout=5)
        except sp.TimeoutExpired: app.kill(); app.wait()
    if app: log.close()
    app = None
def geo(w):
    d = dict(line.split('=', 1) for line in xd('getwindowgeometry', '--shell', w).splitlines() if '=' in line)
    return tuple(int(d[k]) for k in ('X','Y','WIDTH','HEIGHT'))
def clicks():
    return sum(line.startswith('CLICK ') for line in (out/'overlay-1.log').read_text().splitlines())
def click(px, py):
    xd('mousemove', px, py, 'mousedown', 1); time.sleep(.08); xd('mouseup', 1); time.sleep(.5)
def record(name, ok, detail):
    results[name] = ok
    print(f'{name}: {"PASS" if ok else "FAIL"} — {detail}', flush=True)
try:
    w = start(); gx, gy, gw, gh = geo(w)
    shot('corner-visible', '-crop', f'8x8+{gx}+{gy}')
    xd('windowunmap', w); time.sleep(1)
    shot('corner-unmapped', '-crop', f'8x8+{gx}+{gy}')
    ae = sp.run(['compare','-metric','AE',str(out/'corner-visible.png'),str(out/'corner-unmapped.png'),str(out/'corner-diff.png')], capture_output=True, text=True)
    metric = int(float(ae.stderr.strip()))
    xd('windowmap', w); time.sleep(1)
    record('1 Transparency', metric <= 4, f'corner AE={metric}, geometry={gw}x{gh}')
    # Remapping can change GNOME's stacking; restart before input checks.
    stop(); w = start(); gx, gy, gw, gh = geo(w)
    before = xd('getactivewindow')
    replay = sp.Popen(['spikes/target/debug/u2ac-replay','fixtures/synthetic/lifecycle.jsonl','--delay-ms','1500'])
    for i in range(11):
        time.sleep(.7 if i == 0 else 1.5)
        shot(f'replay-{i+1:02d}')
    replay.wait(); time.sleep(3)
    after = xd('getactivewindow')
    states = [s.removeprefix('STATE ') for s in (out/'overlay-1.log').read_text().splitlines() if s.startswith('STATE ')][1:]
    expected = 'processing reading processing coding terminal processing waiting processing completed idle'.split()
    record('2 Replay', replay.returncode == 0 and states == expected, 'states=' + ','.join(states))
    cx, cy = gx+gw//2, gy+gh//2
    n = clicks(); click(cx,cy); n1 = clicks()
    record('3 Click', n1 == n+1, f'counts={n}->{n1}')
    control(True); time.sleep(.4); click(cx,cy); n2 = clicks()
    record('4 Click-through', n1 == n+1 and n2 == n1, f'counts={n1}->{n2}')
    control(False); time.sleep(.4); click(cx,cy); n3 = clicks()
    socket_ok = n3 == n2+1
    shot('top-bar', '-crop', '1920x80+0+0')
    control(True); time.sleep(.3)
    click(1714,13); shot('tray-menu')
    click(1660,58); click(cx,cy); n4 = clicks()
    tray_ok = n4 == n3+1
    control(False)
    record('5 Recovery', socket_ok and tray_ok, f'socket counts={n2}->{n3}; tray counts={n3}->{n4}; tray toggle {"worked" if tray_ok else "not verified"}')
    if not tray_ok:
        raise RuntimeError('tray toggle not verified; stopping')
    xd('mousemove',cx,cy,'mousedown',1); time.sleep(.2)
    for dx in (8,30,55,85,120,140):
        xd('mousemove',cx+dx,cy); time.sleep(.15)
    xd('mouseup',1); time.sleep(.5)
    nx, ny, nw, nh = geo(w)
    record('6 Drag', abs(nx-gx)>=100, f'x displacement={nx-gx}px')
    record('8 Focus', before == after, f'active window unchanged={before == after}')
    stop(); w = start(2); hx,hy,hw,hh = geo(w)
    shot('hidpi', '-crop', f'{hw}x{hh}+{hx}+{hy}')
    record('7 HiDPI', hw == gw*2 and hh == gh*2, f'physical geometry={hw}x{hh}, expected={gw*2}x{gh*2}; visual inspection required separately')
finally:
    stop()
if not all(results.values()) or len(results) != 8:
    raise SystemExit(1)
PY
