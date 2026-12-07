import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LruCache, PoseDirector, SnapshotGate, SpeechDirector, speechBlocked, zoneAt } from '@u2ac/character-engine';
import type { PackView, SpeechEvent, SpeechOffer, SpeechPrefs, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs, watchValue } from './ipc';
import type { DockSide } from './ipc';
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
let avatarVisible = false;
let clickThrough = false;
let keyboardMode = false;
const director = new PoseDirector();
const speech = createSpeechWiring();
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
  if (!visibleWindow() || !snapshot) return;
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
  const previous = snapshot;
  snapshot = next;
  director.setSnapshot(next, Date.now());
  speech.update();
  if (previous?.state !== next.state || previous.source !== next.source
    || (previous.active_sessions >= 2) !== (next.active_sessions >= 2)) render();
}

async function init() {
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await watchPrefs((prefs) => {
    reducedMotion = prefs.reduced_motion;
    scale = prefs.scale;
    clickThrough = prefs.click_through;
    keyboardMode = prefs.keyboard_mode;
    director.setDock(prefs.docked);
    speech.setPrefs({ mode: prefs.speech_mode, address: prefs.speech_address });
    render();
  });
  await watchPack((result) => {
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
    pack = 'states' in result ? result : undefined;
    director.setView(pack);
    speech.setView();
    if (!pack) showStatus('Không có ảnh nhân vật');
    render();
  });
  await watchValue<boolean>('u2ac://avatar-visible', 'get_avatar_visible', (visible) => {
    if (avatarVisible === visible) return;
    avatarVisible = visible;
    syncVisibility();
  });
  await listen('tauri://move', () => { if (dragging) setDragging(true, DRAG_QUIET_MS); });
  await listen<string>('u2ac://pose-menu', ({ payload }) => {
    director.menu(payload, Date.now());
    speech.update({ type: 'menu', id: payload });
    render();
  });
  update(await invoke<UiSnapshot>('get_snapshot'));
}

// The existing visible pose tick also advances speech and polls for user presence.
let ticker: ReturnType<typeof setInterval> | undefined;
function visibleWindow() { return avatarVisible && !document.hidden; }
function syncVisibility() {
  const visible = visibleWindow();
  document.documentElement.classList.toggle('hidden-window', !visible);
  clearInterval(ticker);
  ticker = visible ? setInterval(() => { speech.tick(); render(); }, 1000) : undefined;
  speech.update();
  render();
}

document.addEventListener('visibilitychange', syncVisibility);
document.documentElement.classList.toggle('hidden-window', !visibleWindow());
// WebKitGTK keeps stale pixels in transparent areas (docs/upstream/webkitgtk-transparent-ghost.md);
// an opaque backdrop is repainted on every swap, so no ghost can show through it.
document.documentElement.classList.toggle('opaque-backdrop', /Linux/.test(navigator.userAgent));

// Wait for motion before dragging so a stationary press still emits a click.
let press: [number, number] | undefined;
let dragged = false;
let dragId = 0;
let armedDrag: { started: boolean; revision: number } | undefined;
document.addEventListener('pointerdown', (event) => {
  if (event.button === 0 && !armedDrag) {
    press = [event.clientX, event.clientY];
    dragged = false;
  }
});
document.addEventListener('pointermove', (event) => {
  if (dragging && !(event.buttons & 1)) setDragging(false);
  if (press && (event.buttons & 1) && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    startDrag();
  }
});
document.addEventListener('pointerup', () => { press = undefined; setDragging(false); });
document.addEventListener('pointercancel', () => { press = undefined; setDragging(false); });
document.addEventListener('click', (event) => {
  if (dragged) return;
  // The square canvas fills the square window (object-fit: contain).
  pat(event.clientX / innerWidth, event.clientY / innerHeight);
});
document.addEventListener('keydown', (event) => {
  if (!keyboardMode || clickThrough || !visibleWindow() || event.repeat || (event.key !== 'Enter' && event.key !== ' ')) return;
  event.preventDefault();
  pat(0.5, 0.5);
});

function pat(x: number, y: number) {
  void invoke('report_click').catch(() => {});
  const reaction = director.click(x, y, Date.now());
  const zone = pack && zoneAt(pack.interactions.zones, x, y);
  speech.update({ type: 'click', zone: zone?.id, reaction });
  render();
}
document.addEventListener('contextmenu', (event) => {
  event.preventDefault();
  void invoke('show_pose_menu').catch(() => {});
});
globalThis.addEventListener?.('blur', () => setDragging(false));

function startDrag() {
  const drag = { started: false, revision: speech.revision() };
  armedDrag = drag;
  ++dragId;
  setDragging(true);
  void invoke('start_drag').then(() => {
    drag.started = true;
    if (drag.revision === speech.revision()) speech.update({ type: 'drag.start' });
    // Native start can acknowledge after the pointer has already been released.
    if (!dragging) finishDrag();
  }, () => {
    armedDrag = undefined;
    setDragging(false);
  });
}

function finishDrag() {
  if (!armedDrag?.started) return;
  const { revision } = armedDrag;
  armedDrag = undefined;
  const dropped = dragId;
  if (revision === speech.revision()) speech.update({ type: 'drag.drop' });
  void invoke<DockSide | null>('dock_on_drop').then((side) => {
    if (side && dropped === dragId && revision === speech.revision()) speech.update({ type: 'dock.enter' });
  }).catch(() => {});
}

function setDragging(on: boolean, endAfterMs = DRAG_MAX_MS) {
  clearTimeout(dragTimer);
  if (on) dragTimer = setTimeout(() => setDragging(false), endAfterMs);
  if (dragging === on) return;
  dragging = on;
  director.setDragging(on);
  if (!on) finishDrag();
  render();
}

function createSpeechWiring() {
  const selector = new SpeechDirector(Math.random);
  let prefs: SpeechPrefs = { mode: 'chatty', address: null };
  let revision = 0;
  let active = false;
  let showInFlight = false;
  let queued: SpeechEvent | undefined;
  let probing = false;
  let nextProbeAt = 0;
  let motionReady = false;
  let desiredMotion: boolean | undefined;
  let motionInFlight = false;

  function invalidate() {
    ++revision;
    queued = undefined;
    selector.pause();
    director.clearSpeechReaction();
    if (active) void invoke('hide_bubble').catch(() => {});
    active = false;
  }

  function watchMotion() {
    if (desiredMotion !== undefined) return;
    const media = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
    const apply = (on: boolean) => {
      desiredMotion = on;
      motionReady = false;
      syncMotion();
    };
    apply(media?.matches ?? false);
    media?.addEventListener('change', ({ matches }) => apply(matches));
  }

  function syncMotion() {
    if (desiredMotion === undefined || motionReady || motionInFlight || !pack?.dialogue) return;
    const on = desiredMotion;
    motionInFlight = true;
    void invoke<void>('set_bubble_system_motion', { on }).then(() => true, () => false).then((synced) => {
      motionInFlight = false;
      if (desiredMotion !== on) {
        syncMotion();
      } else if (synced) {
        motionReady = true;
        update();
      }
      // Retry a failed sync on the existing visible tick, not in an IPC loop.
    });
  }

  function probe(nowMs: number) {
    if (probing || nowMs < nextProbeAt) return;
    probing = true;
    nextProbeAt = nowMs + 10_000;
    const requested = revision;
    void invoke<number | null>('get_user_idle_ms').catch(() => null).then((sample) => {
      probing = false;
      if (requested === revision) update(undefined, sample);
    });
  }

  async function show(offer: SpeechOffer) {
    const requested = revision;
    showInFlight = true;
    const displayed = await invoke<boolean>('show_bubble', { text: offer.text, duration_ms: offer.durationMs }).catch(() => false);
    showInFlight = false;
    if (requested === revision && selector.settle(offer.offerId, displayed === true ? performance.now() : null) && offer.pose) {
      director.reactToSpeech(offer.pose, Date.now());
      render();
    }
    // An ordinary rejection retries on the next observation, not in an IPC loop.
    if (queued || requested !== revision) update();
  }

  function update(event?: SpeechEvent, idleSampleMs?: number | null) {
    if (!snapshot || !pack?.dialogue || !visibleWindow() || clickThrough || snapshot.source !== 'live' || speechBlocked(snapshot)) {
      if (active) invalidate();
      return;
    }
    active = true;
    const nowMs = performance.now();
    if (idleSampleMs === undefined) probe(nowMs);
    if (event) queued = event;
    const blocked = showInFlight || !motionReady;
    const offer = selector.pick({ snapshot, prefs, nowMs, localTime: new Date(), idleSampleMs, event: blocked ? undefined : queued });
    if (blocked) {
      // Observe the new context but don't reserve an offer while an old IPC owns the slot.
      if (offer) selector.settle(offer.offerId, null);
      return;
    }
    queued = undefined;
    if (offer) void show(offer);
  }

  return {
    update,
    tick() {
      syncMotion();
      update();
    },
    revision: () => revision,
    setView() {
      invalidate();
      selector.setView(pack);
      if (pack?.dialogue) watchMotion();
      update();
    },
    setPrefs(next: SpeechPrefs) {
      if (next.mode !== prefs.mode || next.address !== prefs.address) invalidate();
      prefs = next;
      update();
    },
  };
}

void init().catch(() => showStatus('Không tải được nhân vật'));
