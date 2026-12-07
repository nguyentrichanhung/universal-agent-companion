import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LruCache, MAX_PARTICLES, particleBurst, PoseDirector, SnapshotGate, tiltFor } from '@u2ac/character-engine';
import type { PackView, Reaction, Shape, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs } from './ipc';
import { modeLabel, showBusyGlow, stateLabels } from './label';
import { keyAction } from './keys';
import { createSwapper } from './swap';
import '@u2ac/character-engine/animations.css';
import './style.css';

const layers = [...document.querySelectorAll('img')];
const badge = document.querySelector<HTMLElement>('#badge')!;
const fx = document.querySelector<HTMLElement>('#fx')!;
const mode = document.querySelector<HTMLElement>('#mode')!;
const glow = document.querySelector<HTMLElement>('#glow')!;
const status = document.querySelector<HTMLElement>('#overlay-status')!;
const live = document.querySelector<HTMLElement>('#live')!;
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
let liveState: UiSnapshot['state'] | undefined;
let keyboardMode = false;
let pack: PackView | undefined;
const systemMotion = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
let prefersReducedMotion = false;
let reducedMotion = systemMotion?.matches ?? false;
let scale = 1;
const director = new PoseDirector();
const swapper = createSwapper({ squashMs: 90, popMs: 180, safetyMs: 1600, reduced: () => reducedMotion || !!globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches });
const HOP_FALLBACK_MS = 350;
let dragTimer: ReturnType<typeof setTimeout> | undefined;
let dragging = false;
type Position = [number, number];
interface NativeDrag {
  start: Promise<unknown>;
  drop?: 'ready-to-hop' | 'hopping' | 'ready-to-dock';
  position?: Position;
  pause?: { origin?: Position; snapping?: boolean; target?: Position | null; moved?: Position };
}
let nativeDrag: NativeDrag | undefined;
let lastMove: { x: number; time: number } | undefined;
let tilt = 0;
let tiltIdle: ReturnType<typeof setTimeout> | undefined;
// The window manager can swallow pointerup. Check the native button after a quiet interval.
const DRAG_QUIET_MS = 600;
const PAUSE_RELEASE_POLL_MS = 100;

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
  if (/^anim-(squash|pop)\b/.test(current.className)) {
    current.className = currentAnimation;
    syncBodyEffect(current);
  }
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
  const attention = pose.state === 'waiting' || pose.state === 'error' || pose.state === 'disconnected' ? pose.state : null;
  const settle = pose.settle && pose.animation !== 'none' ? ' anim-settle' : '';
  const animation = `anim-${pose.animation}${settle}`;
  const visible = layers[active];
  if (visible.getAttribute('src') === pose.asset && !visible.hidden) {
    swapper.cancel();
    place();
    showBadge(pose.badge);
    visible.className = animation;
    currentAnimation = animation;
    syncBodyEffect(visible);
    return;
  }
  if (attention) place();
  // The attention cue follows the new state even while the old art is visible.
  showBadge(attention);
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
      syncBodyEffect(next);
    };
    if (attention) { land(); return; }
    swapper.request(land, () => {
      visible.className = 'anim-squash';
      syncBodyEffect(visible);
    }, () => {
      if (generation !== request) return;
      next.className = 'anim-pop';
      syncBodyEffect(next);
      popTimer = setTimeout(() => { next.className = animation; syncBodyEffect(next); }, 180);
    });
  }).catch(() => {
    if (generation !== request) return;
    swapper.cancel();
    visible.hidden = true;
    showBadge(attention ?? 'error');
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
  if (next.source === 'live' && liveState !== next.state) {
    liveState = next.state;
    live.textContent = stateLabels[next.state];
  }
  snapshot = next;
  director.setSnapshot(next, Date.now());
  render();
}

async function init() {
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await listen('u2ac://keyboard-focus', focusAvatar);
  await watchPrefs((prefs) => {
    const on = prefs.keyboard_mode === true;
    if (keyboardMode !== on) {
      keyboardMode = on;
      if (on) {
        document.body.tabIndex = 0;
        if (document.hasFocus()) focusAvatar();
      } else {
        document.body.blur();
        document.body.removeAttribute('tabindex');
      }
    }
    prefersReducedMotion = prefs.reduced_motion;
    scale = prefs.scale;
    director.setDock(prefs.docked);
    updateMotion();
  });
  await watchPack((result) => {
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
    pack = 'states' in result ? result : undefined;
    director.setView(pack);
    if (!pack) showStatus('Không có ảnh nhân vật');
    render();
  });
  await listen<{ x: number; y: number }>('tauri://move', ({ payload }) => onWindowMove(payload.x, payload.y));
  await listen<string>('u2ac://pose-menu', ({ payload }) => {
    const [x, y] = menuOrigin;
    menuOrigin = [0.5, 0.5];
    showReaction(director.menu(payload, Date.now()), x, y);
    render();
  });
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
  if (document.hidden) clearEffects();
  tick(!document.hidden);
  render();
});
document.documentElement.classList.toggle('hidden-window', document.hidden);
systemMotion?.addEventListener('change', updateMotion);
// WebKitGTK keeps stale pixels in transparent areas (docs/upstream/webkitgtk-transparent-ghost.md);
// an opaque backdrop is repainted on every swap, so no ghost can show through it.
document.documentElement.classList.toggle('opaque-backdrop', /Linux/.test(navigator.userAgent));

// Wait for motion before dragging so a stationary press still emits a click.
let press: [number, number] | undefined;
let dragged = false;
let menuOrigin: [number, number] = [0.5, 0.5];
document.addEventListener('pointerdown', (event) => {
  if (event.button === 0) {
    // A fresh press proves the previous drag released, but blocks its drop while held.
    if (nativeDrag?.pause && !nativeDrag.drop) clearNativeDrag();
    press = [event.clientX, event.clientY];
    setDragging(false);
    dragged = false;
  }
});
document.addEventListener('pointermove', (event) => {
  if (!(event.buttons & 1)) {
    releasePress();
    setDragging(false);
    return;
  }
  if (press && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    clearNativeDrag();
    const drag = { start: invoke('start_drag') };
    nativeDrag = drag;
    setDragging(true);
    void drag.start.catch(() => {
      if (nativeDrag !== drag) return;
      clearNativeDrag();
      setDragging(false);
    });
  }
});
document.addEventListener('pointerup', (event) => {
  if (event.button !== 0) return;
  releasePress();
  if (nativeDrag?.pause && !nativeDrag.drop) finishPausedDrag(nativeDrag);
  setDragging(false);
});
document.addEventListener('pointercancel', cancelPress);
function pat(x: number, y: number) {
  void invoke('report_click').catch(() => {});
  showReaction(director.click(x, y, Date.now()), x, y);
  render();
}

document.addEventListener('click', (event) => {
  if (dragged) return;
  // The square canvas fills the square window (object-fit: contain), so window coords are canvas coords.
  pat(event.clientX / innerWidth, event.clientY / innerHeight);
});

function focusAvatar() {
  if (keyboardMode) document.body.focus({ preventScroll: true });
}

globalThis.addEventListener?.('focus', focusAvatar);
document.addEventListener('keydown', (event) => {
  if (!keyboardMode) return;
  const action = keyAction(event);
  // A GTK popup may leave focus on the webview, but no longer on its body.
  if (!action || (action.type !== 'release' && !document.body.matches(':focus'))) return;
  event.preventDefault();
  switch (action.type) {
    case 'pat': pat(0.5, 0.5); break;
    case 'nudge':
      // A keyboard move is not a native drag/drop.
      clearNativeDrag();
      setDragging(false);
      void invoke('nudge_window', { dx: action.dx, dy: action.dy }).catch(() => {});
      break;
    case 'menu':
      menuOrigin = [0.5, 0.5];
      void invoke('show_pose_menu').catch(() => {});
      break;
    case 'release':
      document.body.blur();
      void invoke('release_focus').catch(() => {});
      break;
  }
});
document.addEventListener('contextmenu', (event) => {
  event.preventDefault();
  if (Number.isFinite(event.clientX) && Number.isFinite(event.clientY)) {
    menuOrigin = [event.clientX / innerWidth, event.clientY / innerHeight];
  }
  void invoke('show_pose_menu').catch(() => {});
});
globalThis.addEventListener?.('blur', cancelPress);

function releasePress() {
  press = undefined;
  advanceDrop();
}

function cancelPress() {
  if (!press) return; // An active native drag still tracks its own release.
  // Losing the stream doesn't prove release; discard the blocked drop instead of snapping.
  press = undefined;
  clearNativeDrag();
}

function clearNativeDrag() {
  clearTimeout(dragTimer);
  if (nativeDrag?.drop === 'hopping' && bodyEffect?.name === 'hop-soft') clearBodyEffect();
  nativeDrag = undefined;
}

function setDragging(on: boolean) {
  if (dragging === on) return;
  clearTimeout(dragTimer);
  dragTimer = undefined;
  dragging = on;
  director.setDragging(on);
  if (on) {
    checkReleaseAfterQuiet();
  } else {
    lastMove = undefined;
    clearTimeout(tiltIdle);
    setTilt(0);
    if (nativeDrag && !nativeDrag.drop) queueDrop(nativeDrag);
  }
  render();
}

function checkReleaseAfterQuiet() {
  const drag = nativeDrag;
  if (!drag) return;
  clearTimeout(dragTimer);
  const timer = setTimeout(() => {
    const current = () => nativeDrag === drag && dragTimer === timer;
    void drag.start.then(async () => {
      if (!current()) return;
      const held = await invoke<boolean>('drag_button_held').catch(() => false);
      if (!current()) return;
      if (drag.pause) {
        if (held) checkReleaseAfterQuiet();
        else finishPausedDrag(drag);
        return;
      }
      // A pause counts as a drop even before the WM releases its native grab.
      if (held) drag.pause = { origin: drag.position };
      setDragging(false);
    }).catch(() => {});
  }, drag.pause ? PAUSE_RELEASE_POLL_MS : DRAG_QUIET_MS);
  dragTimer = timer;
}

function finishPausedDrag(drag: NativeDrag) {
  const target = drag.pause?.target;
  clearNativeDrag();
  // Some WMs ignore programmatic moves during their interactive move grab.
  // The peek was already chosen at the pause; retry geometry now if necessary.
  if (target && !(drag.position?.[0] === target[0] && drag.position[1] === target[1])) {
    void invoke('dock_on_drop').catch(() => {});
  }
}

function queueDrop(drag: NativeDrag) {
  void drag.start.then(() => {
    if (nativeDrag !== drag) return;
    drag.drop = 'ready-to-hop';
    advanceDrop();
  }).catch(() => {});
}

function advanceDrop() {
  const drag = nativeDrag;
  if (!drag || press || drag.pause?.snapping) return; // A new press can still become a native drag.
  if (drag.drop === 'ready-to-hop' && !reducedMotion && !document.hidden && !layers[active].hidden) {
    playBodyEffect('hop-soft');
    drag.drop = 'hopping';
    dragTimer = setTimeout(() => finishHop(drag), HOP_FALLBACK_MS);
    return;
  }
  if (drag.drop === 'ready-to-hop' || drag.drop === 'ready-to-dock') {
    const pause = drag.pause;
    if (!pause) {
      clearNativeDrag(); // Consume before invoking: a snap can itself emit move events.
      void invoke('dock_on_drop').catch(() => {});
      return;
    }
    pause.snapping = true;
    void invoke<Position | null>('dock_on_drop').catch(() => null).then((target) => {
      if (nativeDrag !== drag || drag.pause !== pause) return;
      drag.drop = undefined;
      pause.snapping = false;
      pause.target = target;
      if (pause.moved) onWindowMove(...pause.moved);
      if (drag.pause) checkReleaseAfterQuiet();
    });
  }
}

function finishHop(drag = nativeDrag) {
  if (!drag || nativeDrag !== drag || drag.drop !== 'hopping') return;
  clearTimeout(dragTimer);
  if (bodyEffect?.name === 'hop-soft') clearBodyEffect();
  drag.drop = 'ready-to-dock';
  advanceDrop();
}

function onWindowMove(x: number, y: number) {
  const drag = nativeDrag;
  if (drag?.pause) {
    if (drag.pause.snapping) { drag.pause.moved = [x, y]; return; }
    const { target, origin } = drag.pause;
    if (target?.[0] === x && target[1] === y) { drag.position = target; return; }
    if (origin?.[0] === x && origin[1] === y) return;
    if (drag.drop === 'hopping') clearBodyEffect();
    drag.pause = undefined;
    drag.drop = undefined;
    drag.start = invoke('resume_drag');
    void drag.start.catch(() => { if (nativeDrag === drag) { clearNativeDrag(); setDragging(false); } });
    setDragging(true);
  }
  if (!dragging || !drag) return;
  drag.position = [x, y];
  checkReleaseAfterQuiet();
  if (reducedMotion || document.hidden) return;
  const time = performance.now();
  if (lastMove && time > lastMove.time) setTilt(tiltFor((x - lastMove.x) * 1000 / (time - lastMove.time)));
  lastMove = { x, time };
  clearTimeout(tiltIdle);
  tiltIdle = setTimeout(() => { lastMove = undefined; setTilt(0); }, 120);
}

function setTilt(degrees: number) {
  if (tilt === degrees) return;
  tilt = degrees;
  for (const layer of layers) layer.style.setProperty('--tilt', `${tilt}deg`);
}

const svgNs = 'http://www.w3.org/2000/svg';
const particleArt: Record<Shape, [color: string, path: string]> = {
  heart: ['#e6798f', 'M12 21 3 12C-3 5 6-2 12 5c6-7 15 0 9 7Z'],
  star: ['#e8b64c', 'm12 1 3.4 7 7.6 1.1-5.5 5.4 1.3 7.6-6.8-3.6-6.8 3.6 1.3-7.6L1 9.1l7.6-1.1Z'],
  note: ['#c78aa0', 'M10 4 21 1v7l-8 2v8c0 5-10 6-10 1 0-3 4-5 7-4Z'],
  sparkle: ['#e8b64c', 'M12 0q1 11 12 12-11 1-12 12Q11 13 0 12 11 11 12 0Z'],
  anger: ['#d9534f', 'M3 4h7l-2 5-5 2V8l3-1H3Zm18 0v3h-3l3 1v3l-5-2-2-5Zm-18 9 5 2 2 5H3v-3h3l-3-1Zm18 0v3l-3 1h3v3h-7l2-5Z'],
};

function showReaction(reaction: Reaction | undefined, x: number, y: number) {
  if (!reaction || reducedMotion || document.hidden) return;
  if (reaction.kind === 'burst') playBodyEffect('spin-soft');
  for (const particle of particleBurst(reaction, Math.random)) {
    const node = document.createElementNS(svgNs, 'svg');
    node.setAttribute('viewBox', '0 0 24 24');
    const path = document.createElementNS(svgNs, 'path');
    const [color, data] = particleArt[particle.shape];
    path.setAttribute('fill', color);
    path.setAttribute('d', data);
    node.append(path);
    node.classList.add(reaction.kind === 'burst' ? 'particle-burst' : 'particle-rise');
    node.style.setProperty('--x', `${x * 100}%`);
    node.style.setProperty('--y', `${y * 100}%`);
    node.style.setProperty('--dx', `${particle.dx * 100}vw`);
    node.style.setProperty('--dy', `${particle.dy * 100}vh`);
    node.style.setProperty('--particle-size', `${particle.scale * 7}vw`);
    node.style.setProperty('--particle-delay', `${particle.delayMs}ms`);
    node.addEventListener('animationend', () => node.remove(), { once: true });
    if (fx.childElementCount >= MAX_PARTICLES) fx.firstElementChild?.remove();
    fx.append(node);
  }
}

type BodyAnimation = 'spin-soft' | 'hop-soft';
let bodyEffect: { name: BodyAnimation; time: number; layer?: HTMLImageElement } | undefined;

function clearBodyEffect() {
  bodyEffect?.layer?.classList.remove('body-effect', `anim-${bodyEffect.name}`);
  bodyEffect = undefined;
}

function playBodyEffect(name: BodyAnimation) {
  if (reducedMotion || document.hidden) return;
  const layer = layers[active];
  const restart = layer.classList.contains(`anim-${name}`);
  clearBodyEffect();
  if (restart) {
    layer.classList.remove(`anim-${name}`);
    void layer.offsetWidth;
  }
  bodyEffect = { name, time: performance.now() };
  syncBodyEffect(layer);
}

function syncBodyEffect(layer: HTMLImageElement) {
  if (!bodyEffect || layer.hidden) return;
  if (bodyEffect.layer !== layer) {
    bodyEffect.layer?.classList.remove('body-effect', `anim-${bodyEffect.name}`);
    bodyEffect.layer = layer;
    // Continue the same one-shot when a new pose replaces the visible layer.
    layer.style.setProperty('--body-effect-delay', `${bodyEffect.time - performance.now()}ms`);
  }
  layer.classList.add('body-effect', `anim-${bodyEffect.name}`);
}

document.addEventListener('animationend', (event) => {
  if (event.target !== bodyEffect?.layer || event.animationName !== bodyEffect?.name) return;
  clearBodyEffect();
  if (event.animationName === 'hop-soft') finishHop();
});

function clearEffects() {
  fx.replaceChildren();
  clearBodyEffect();
  finishHop();
  clearTimeout(tiltIdle);
  lastMove = undefined;
  setTilt(0);
}

function updateMotion() {
  reducedMotion = prefersReducedMotion || (systemMotion?.matches ?? false);
  document.documentElement.classList.toggle('reduced-motion', reducedMotion);
  if (reducedMotion) clearEffects();
  render();
}

void init().catch(() => showStatus('Không tải được nhân vật'));
