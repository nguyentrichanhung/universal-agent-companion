import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LruCache, PoseDirector, SnapshotGate } from '@u2ac/character-engine';
import type { PackView, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs } from './ipc';
import { modeLabel, showBusyGlow } from './label';
import { createSwapper } from './swap';
import '@u2ac/character-engine/animations.css';
import './style.css';

const layers = [...document.querySelectorAll('img')];
const badge = document.querySelector<HTMLElement>('#badge')!;
const mode = document.querySelector<HTMLElement>('#mode')!;
const glow = document.querySelector<HTMLElement>('#glow')!;
const status = document.querySelector<HTMLElement>('#overlay-status')!;
const badgeText = {
  waiting: ['?', 'Đang chờ phê duyệt'],
  error: ['!', 'Có lỗi'],
  disconnected: ['•', 'Mất kết nối'],
};
let cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
const gate = new SnapshotGate();
let active = 0;
let generation = 0;
let currentAnimation = '';
let popTimer: ReturnType<typeof setTimeout> | undefined;
let snapshot: UiSnapshot | undefined;
let pack: PackView | undefined;
let reducedMotion = false;
let scale = 1;
const director = new PoseDirector();
const swapper = createSwapper({ squashMs: 90, popMs: 180, safetyMs: 1600, reduced: () => reducedMotion || !!globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches });
const DRAG_MAX_MS = 10_000;
let dragTimer: ReturnType<typeof setTimeout> | undefined;
let dragging = false;
// A native window drag swallows pointerup; treat a pause in window moves as the drop.
const DRAG_QUIET_MS = 600;

function preload(asset: string): Promise<HTMLImageElement> {
  const currentCache = cache;
  const cached = currentCache.get(asset);
  if (cached) return cached;
  const image = new Image();
  image.src = asset;
  const ready = image.decode().then(() => image);
  currentCache.set(asset, ready);
  // A failed preload must not poison later foreground decode attempts.
  void ready.catch(() => { if (currentCache.get(asset) === ready) currentCache.set(asset, undefined); });
  return ready;
}

function render() {
  const request = ++generation;
  swapper.cancel();
  clearTimeout(popTimer);
  const current = layers[active];
  if (current.className === 'anim-squash' || current.className === 'anim-pop') current.className = currentAnimation;
  if (document.hidden || !snapshot) return;
  const pose = pack ? director.pick(new Date(), reducedMotion) : undefined;
  const modeText = modeLabel(snapshot.source, snapshot.state, scale);
  glow.hidden = !showBusyGlow(snapshot.source, snapshot.state);
  mode.textContent = modeText;
  mode.hidden = !modeText;
  if (!pose) return;
  const place = () => {
    const root = document.documentElement;
    if (pose.reason === 'dock' && pose.dock) {
      root.dataset.dock = pose.dock;
      root.style.setProperty('--inset', String(pose.inset));
    } else delete root.dataset.dock;
  };
  const settle = pose.settle && pose.animation !== 'none' ? ' anim-settle' : '';
  const animation = `anim-${pose.animation}${settle}`;
  const visible = layers[active];
  if (visible.getAttribute('src') === pose.asset && !visible.hidden) {
    swapper.cancel();
    place();
    showBadge(pose.badge);
    visible.className = animation;
    currentAnimation = animation;
    return;
  }
  const next = layers[1 - active];
  void preload(pose.asset).catch(() => {}).then(async () => {
    if (generation !== request) return;
    next.src = pose.asset;
    await next.decode();
    if (generation !== request) return;
    const land = () => {
      if (generation !== request) return;
      place();
      visible.hidden = true;
      next.className = animation;
      currentAnimation = animation;
      next.hidden = false;
      showBadge(pose.badge);
      status.hidden = true;
      active = 1 - active;
    };
    if (pose.badge) { swapper.cancel(); land(); return; }
    swapper.request(land, () => { visible.className = 'anim-squash'; }, () => {
      if (generation !== request) return;
      next.className = 'anim-pop';
      popTimer = setTimeout(() => { next.className = animation; }, 180);
    });
  }).catch(() => {
    if (generation !== request) return;
    swapper.cancel();
    visible.hidden = true;
    showBadge('error');
    const message = 'Không hiển thị được ảnh nhân vật';
    showStatus(message);
    console.error(message);
  });
}

function showBadge(kind: keyof typeof badgeText | null) {
  badge.hidden = !kind;
  if (!kind) return;
  const [symbol, name] = badgeText[kind];
  badge.dataset.kind = kind;
  badge.textContent = symbol;
  badge.setAttribute('aria-label', name);
}

function showStatus(message: string) {
  status.textContent = message;
  status.hidden = false;
}

function update(next: UiSnapshot) {
  if (!gate.accept(next)) return;
  snapshot = next;
  director.setSnapshot(next, Date.now());
  render();
}

async function init() {
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await watchPrefs((prefs) => { reducedMotion = prefs.reduced_motion; scale = prefs.scale; render(); });
  await watchPack((result) => {
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
    pack = 'states' in result ? result : undefined;
    director.setView(pack);
    if (!pack) showStatus('Không có ảnh nhân vật');
    render();
  });
  await listen('tauri://move', () => { if (dragging) setDragging(true, DRAG_QUIET_MS); });
  await listen<string>('u2ac://pose-menu', ({ payload }) => { director.menu(payload, Date.now()); render(); });
  update(await invoke<UiSnapshot>('get_snapshot'));
  tick(!document.hidden);
  render();
}

// Idle activities and reaction timeouts advance on this tick; render() no-ops when the pose is unchanged.
let ticker: ReturnType<typeof setInterval> | undefined;
function tick(on: boolean) {
  clearInterval(ticker);
  ticker = on ? setInterval(render, 1000) : undefined;
}

// Invalidate pending swaps and stop all CSS animations while the WebView is hidden.
document.addEventListener('visibilitychange', () => {
  document.documentElement.classList.toggle('hidden-window', document.hidden);
  tick(!document.hidden);
  render();
});
document.documentElement.classList.toggle('hidden-window', document.hidden);
// WebKitGTK keeps stale pixels in transparent areas (docs/upstream/webkitgtk-transparent-ghost.md);
// an opaque backdrop is repainted on every swap, so no ghost can show through it.
document.documentElement.classList.toggle('opaque-backdrop', /Linux/.test(navigator.userAgent));
void init().catch(() => showStatus('Không tải được nhân vật'));

// Wait for motion before dragging so a stationary press still emits a click.
let press: [number, number] | undefined;
let dragged = false;
document.addEventListener('pointerdown', (event) => {
  if (event.button === 0) {
    press = [event.clientX, event.clientY];
    dragged = false;
  }
});
document.addEventListener('pointermove', (event) => {
  if (dragging && !(event.buttons & 1)) setDragging(false);
  if (press && (event.buttons & 1) && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    setDragging(true);
    void invoke('start_drag').catch(() => setDragging(false));
  }
});
document.addEventListener('pointerup', () => { press = undefined; setDragging(false); });
document.addEventListener('pointercancel', () => { press = undefined; setDragging(false); });
document.addEventListener('click', (event) => {
  if (dragged) return;
  void invoke('report_click').catch(() => {});
  // The square canvas fills the square window (object-fit: contain), so window coords are canvas coords.
  director.click(event.clientX / innerWidth, event.clientY / innerHeight, Date.now());
  render();
});
document.addEventListener('contextmenu', (event) => {
  event.preventDefault();
  void invoke('show_pose_menu').catch(() => {});
});
globalThis.addEventListener?.('blur', () => setDragging(false));

function setDragging(on: boolean, endAfterMs = DRAG_MAX_MS) {
  clearTimeout(dragTimer);
  dragging = on;
  if (on) dragTimer = setTimeout(() => setDragging(false), endAfterMs);
  director.setDragging(on);
  render();
}
