import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { CORE_STATES, LruCache, resolvePose, SnapshotGate } from '@u2ac/character-engine';
import type { PackView, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs } from './ipc';
import '@u2ac/character-engine/animations.css';
import './style.css';

const layers = [...document.querySelectorAll('img')];
const badge = document.querySelector<HTMLElement>('#badge')!;
const mode = document.querySelector<HTMLElement>('#mode')!;
const status = document.querySelector<HTMLElement>('#overlay-status')!;
const badgeText = {
  waiting: ['?', 'Đang chờ phê duyệt'],
  error: ['!', 'Có lỗi'],
  disconnected: ['•', 'Mất kết nối'],
};
let cache = new LruCache<Promise<HTMLImageElement> | undefined>(24);
const gate = new SnapshotGate();
let active = 0;
let generation = 0;
let snapshot: UiSnapshot | undefined;
let pack: PackView | undefined;
let reducedMotion = false;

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
  if (document.hidden || !snapshot) return;
  const pose = pack ? resolvePose(snapshot, pack, { reducedMotion }) : undefined;
  const label = pose ? pose.label : snapshot.source;
  const modeText = label === 'preview' ? 'Xem trước' : label === 'demo' ? 'Kịch bản mẫu' : '';
  mode.textContent = modeText;
  mode.hidden = !modeText;
  if (!pose) return;
  const settle = pose.settle && pose.animation !== 'none' ? ' anim-settle' : '';
  const animation = `anim-${pose.animation}${settle}`;
  const visible = layers[active];
  if (visible.getAttribute('src') === pose.asset && !visible.hidden) {
    showBadge(pose.badge);
    visible.className = animation;
    return;
  }
  const next = layers[1 - active];
  void preload(pose.asset).catch(() => {}).then(async () => {
    if (generation !== request) return;
    next.src = pose.asset;
    await next.decode();
    if (generation !== request) return;
    visible.hidden = true;
    next.className = animation;
    next.hidden = false;
    showBadge(pose.badge);
    status.hidden = true;
    active = 1 - active;
  }).catch(() => {
    if (generation !== request) return;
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
  render();
}

async function init() {
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await watchPrefs((prefs) => { reducedMotion = prefs.reduced_motion; render(); });
  await watchPack((result) => {
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(24);
    pack = 'states' in result ? result : undefined;
    if (pack) {
      for (const state of CORE_STATES) void preload(pack.states[state].asset_url).catch(() => {});
    } else {
      showStatus('Không có ảnh nhân vật');
    }
    render();
  });
  update(await invoke<UiSnapshot>('get_snapshot'));
  render();
}

// Invalidate pending swaps and stop all CSS animations while the WebView is hidden.
document.addEventListener('visibilitychange', () => {
  document.documentElement.classList.toggle('hidden-window', document.hidden);
  render();
});
document.documentElement.classList.toggle('hidden-window', document.hidden);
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
  if (press && (event.buttons & 1) && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    void invoke('start_drag').catch(() => {});
  }
});
document.addEventListener('pointerup', () => { press = undefined; });
document.addEventListener('pointercancel', () => { press = undefined; });
document.addEventListener('click', () => { if (!dragged) void invoke('report_click').catch(() => {}); });
