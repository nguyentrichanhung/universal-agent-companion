import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { LruCache, MAX_PARTICLES, particleBurst, PoseDirector, SnapshotGate, SpeechDirector, speechBlocked, tiltFor, zoneAt } from '@u2ac/character-engine';
import type { PackView, Reaction, Shape, SpeechEvent, SpeechOffer, SpeechPrefs, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs, watchValue } from './ipc';
import type { DockSide } from './ipc';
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
let avatarVisible = false;
let clickThrough = false;
const director = new PoseDirector();
const speech = createSpeechWiring();
const swapper = createSwapper({ squashMs: 90, popMs: 180, safetyMs: 1600, reduced: () => reducedMotion });
const HOP_FALLBACK_MS = 750;
let dragTimer: ReturnType<typeof setTimeout> | undefined;
let dragging = false;
let dragId = 0;
interface NativeDrag { start: Promise<unknown>; id: number; revision: number; drop?: 'ready-to-hop' | 'hopping' | 'ready-to-dock' }
let nativeDrag: NativeDrag | undefined;
let lastMove: { x: number; time: number } | undefined;
let tilt = 0;
let tiltIdle: ReturnType<typeof setTimeout> | undefined;
// The window manager can swallow pointerup. Check the native button after a quiet interval.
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
    syncBodyEffect(visible);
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
      syncBodyEffect(next);
    };
    if (pose.badge || pose.reason === 'drag' || pose.reason === 'reaction' || nativeDrag) { swapper.cancel(); land(); return; }
    swapper.request(land, () => { visible.className = 'anim-squash'; }, () => {
      if (generation !== request) return;
      next.className = 'anim-pop';
      syncBodyEffect(next);
      popTimer = setTimeout(() => { next.className = animation; syncBodyEffect(next); }, 180);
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
  if (next.source === 'live' && liveState !== next.state) {
    liveState = next.state;
    live.textContent = stateLabels[next.state];
  }
  snapshot = next;
  director.setSnapshot(next, Date.now());
  speech.update();
  if (previous?.state !== next.state || previous.source !== next.source
    || (previous.active_sessions >= 2) !== (next.active_sessions >= 2)) render();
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
    clickThrough = prefs.click_through;
    director.setDock(prefs.docked);
    speech.setPrefs({ mode: prefs.speech_mode, address: prefs.speech_address });
    updateMotion();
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
  await listen<{ x: number }>('tauri://move', ({ payload }) => onWindowMove(payload.x));
  await listen<string>('u2ac://pose-menu', ({ payload }) => {
    const [x, y] = menuOrigin;
    menuOrigin = [0.5, 0.5];
    showReaction(director.menu(payload, Date.now()), x, y);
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
  if (!visible) clearEffects();
  render();
}

document.addEventListener('visibilitychange', syncVisibility);
document.documentElement.classList.toggle('hidden-window', !visibleWindow());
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
    const drag = { start: invoke('start_drag'), id: ++dragId, revision: speech.revision() };
    nativeDrag = drag;
    setDragging(true);
    void drag.start.then(() => {
      if (nativeDrag === drag && drag.revision === speech.revision()) speech.update({ type: 'drag.start' });
    }, () => {
      if (nativeDrag !== drag) return;
      clearNativeDrag();
      setDragging(false);
    });
  }
});
document.addEventListener('pointerup', (event) => {
  if (event.button !== 0) return;
  releasePress();
  setDragging(false);
});
document.addEventListener('pointercancel', cancelPress);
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
  if (!keyboardMode || !document.body.matches(':focus')) return;
  const action = keyAction(event);
  if (!action) return;
  if (action.type === 'pat' && (clickThrough || !visibleWindow() || event.repeat)) {
    event.preventDefault();
    return;
  }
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

function pat(x: number, y: number) {
  void invoke('report_click').catch(() => {});
  const reaction = director.click(x, y, Date.now());
  showReaction(reaction, x, y);
  const zone = pack && zoneAt(pack.interactions.zones, x, y);
  speech.update({ type: 'click', zone: zone?.id, reaction });
  render();
}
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
    if (nativeDrag) queueDrop(nativeDrag);
  }
  render();
}

function checkReleaseAfterQuiet() {
  const drag = nativeDrag;
  if (!drag) return;
  clearTimeout(dragTimer);
  const timer = setTimeout(() => {
    const current = () => dragging && nativeDrag === drag && dragTimer === timer;
    void drag.start.then(async () => {
      if (!current()) return;
      const held = await invoke<boolean>('drag_button_held').catch(() => false);
      if (!current()) return;
      if (held) checkReleaseAfterQuiet();
      else setDragging(false);
    }).catch(() => {});
  }, DRAG_QUIET_MS);
  dragTimer = timer;
}

function queueDrop(drag: NativeDrag) {
  void drag.start.then(() => {
    if (nativeDrag !== drag) return;
    if (drag.revision === speech.revision()) speech.update({ type: 'drag.drop' });
    drag.drop = 'ready-to-hop';
    advanceDrop();
  }).catch(() => {});
}

function advanceDrop() {
  const drag = nativeDrag;
  if (!drag || press) return; // The current press might still become a new native drag.
  if (drag.drop === 'ready-to-hop' && !reducedMotion && visibleWindow() && !layers[active].hidden) {
    playBodyEffect('hop-soft');
    drag.drop = 'hopping';
    dragTimer = setTimeout(() => finishHop(drag), HOP_FALLBACK_MS);
    return;
  }
  if (drag.drop === 'ready-to-hop' || drag.drop === 'ready-to-dock') {
    clearNativeDrag(); // Consume before invoking: a snap can itself emit move events.
    void invoke<DockSide | null>('dock_on_drop').then((side) => {
      if (side && drag.id === dragId && drag.revision === speech.revision()) speech.update({ type: 'dock.enter' });
    }).catch(() => {});
  }
}

function finishHop(drag = nativeDrag) {
  if (!drag || nativeDrag !== drag || drag.drop !== 'hopping') return;
  clearTimeout(dragTimer);
  if (bodyEffect?.name === 'hop-soft') clearBodyEffect();
  drag.drop = 'ready-to-dock';
  advanceDrop();
}

function onWindowMove(x: number) {
  if (!dragging) return;
  checkReleaseAfterQuiet();
  if (reducedMotion || !visibleWindow()) return;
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
  if (!reaction || reducedMotion || !visibleWindow()) return;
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
  if (reducedMotion || !visibleWindow()) return;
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
    const media = systemMotion;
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
