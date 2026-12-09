import { followTheme } from './theme';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { ExtendedCues, weatherEffect, LruCache, MAX_PARTICLES, particleBurst, inSpeechQuietHours, PoseDirector, SnapshotGate, SpeechDirector, speechBlocked, tiltFor, zoneAt } from '@u2ac/character-engine';
import type { ExtendedSpeechKey, GrowthSpeechKey, PackView, Reaction, Shape, SpeechEvent, SpeechOffer, SpeechPrefs, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs, watchValue, watchWeather, type BubbleAck, type Feature, type Prefs, type WeatherView } from './ipc';
import { growthEvent, watchGrowth } from './growth-ipc';
import type { GrowthCue, GrowthKind, GrowthSummary } from './growth-ipc';
import { modeLabel, showBusyGlow, stateLabels } from './label';
import { keyAction } from './keys';
import { createSwapper } from './swap';
import { canPlayVoice, createVoicePlayer } from './voice';
import { renderWeather } from './weather-effects';
import '@u2ac/character-engine/animations.css';
import './style.css';

void followTheme();

const layers = [...document.querySelectorAll('img')];
const badge = document.querySelector<HTMLElement>('#badge')!;
const weatherLayer = document.querySelector<HTMLElement>('#weather-effects')!;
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
const extendedCues = new ExtendedCues(id => director.hasKeywordPose(id));
let appPrefs: Prefs | undefined;
let weather: WeatherView | undefined;
// Speech can drain immediately; visual cues wait for their own acknowledged swap.
const growthPoses: string[] = [];
let awaitingGrowthPose = false;
let pendingGrowthSwap: string | undefined;
const speech = createSpeechWiring();

function enabled(feature: Feature) {
  return !!(appPrefs?.features?.[feature] && appPrefs.feature_consents?.[feature]);
}

function speechSnapshot(snap: UiSnapshot): UiSnapshot {
  const context = snap.context;
  if (!context) return snap;
  const topic = enabled('prompt_topics') ? context.topic : undefined;
  const tool_kind = enabled('shell_kinds') ? context.tool_kind : undefined;
  const tool_run_id = tool_kind ? context.tool_run_id : undefined;
  const { tool_category } = context;
  return { ...snap, context: topic || tool_kind || tool_category ? { topic, tool_kind, tool_run_id, tool_category } : undefined };
}

function cueEnabled(key: string) {
  if (key.startsWith('keyword.')) return enabled('prompt_topics');
  if (key.startsWith('weather.')) return enabled('weather');
  if (key.startsWith('work.kind.')) return enabled('shell_kinds');
  return true;
}
const swapper = createSwapper({ squashMs: 90, popMs: 180, safetyMs: 1600, reduced: () => reducedMotion || !!globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches });
const HOP_FALLBACK_MS = 350;
let dragTimer: ReturnType<typeof setTimeout> | undefined;
let dragging = false;
let dragId = 0;
type Position = [number, number];
interface NativeDrag {
  start: Promise<unknown>;
  id: number;
  revision: number;
  growthRevision?: number;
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
  const kind = enabled('weather') && weather?.visible && snapshot?.source === 'live' ? weather.kind : null;
  director.setWeather(kind !== null, kind);
  renderWeather(weatherLayer, kind, weatherEffect(kind, snapshot?.state ?? 'idle', reducedMotion, visibleWindow()));
  const now = new Date();
  if (dragging || !growthIsSafe()) {
    director.clearGrowthReaction();
    awaitingGrowthPose = false;
  } else if (growthPoses.length && !director.hasGrowthReaction(now.getTime())) {
    director.growthReaction(growthPoses[0], now.getTime(), true);
    awaitingGrowthPose = true;
  }
  const pose = pack && visibleWindow() && snapshot ? director.pick(now, reducedMotion) : undefined;
  const growthSwap = awaitingGrowthPose && pose?.growthPose
    ? JSON.stringify([pose.growthPose, pose.asset, pose.animation, pose.settle, pose.badge]) : undefined;
  // A tick must not restart an in-flight decode of the same celebration.
  if (growthSwap && pendingGrowthSwap === growthSwap) return;
  pendingGrowthSwap = growthSwap;
  const request = ++generation;
  swapper.cancel();
  clearTimeout(popTimer);
  const current = layers[active];
  if (/^anim-(squash|pop)\b/.test(current.className)) {
    current.className = currentAnimation;
    syncBodyEffect(current);
  }
  if (!visibleWindow() || !snapshot) return;
  const modeText = modeLabel(snapshot.source, snapshot.state, scale);
  glow.hidden = !showBusyGlow(snapshot.source, snapshot.state);
  mode.textContent = modeText;
  mode.hidden = !modeText;
  if (!pose) return;
  const finishGrowthSwap = (seen: boolean) => {
    if (!growthSwap) return;
    pendingGrowthSwap = undefined;
    awaitingGrowthPose = false;
    growthPoses.shift();
    if (seen) director.growthReactionLanded(Date.now());
    else director.clearGrowthReaction(); // A broken asset cannot hold the queue forever.
  };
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
    finishGrowthSwap(true);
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
      finishGrowthSwap(true);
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
    finishGrowthSwap(false);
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
  director.setSnapshot(speechSnapshot(next), Date.now());
  const keyword = extendedCues.keyword(next.context?.keyword_cue,
    enabled('prompt_topics') && !!pack && weather?.visible !== false && growthIsSafe(), performance.now());
  const keywordPose = keyword && director.showKeyword(keyword, Date.now());
  if (previous?.source === 'live' && next.source !== 'live') discardGrowth();
  speech.update(undefined, undefined, false, keyword ? `keyword.${keyword}` : undefined);
  if (keywordPose || previous?.state !== next.state || previous.source !== next.source
    || (enabled('shell_kinds') && previous.context?.tool_kind !== next.context?.tool_kind)
    || (previous.active_sessions >= 2) !== (next.active_sessions >= 2)) render();
}

async function init() {
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await listen('u2ac://keyboard-focus', focusAvatar);
  await listen<number>('u2ac://bubble-hidden', ({ payload }) => speech.stopVoice(payload));
  await watchPrefs((prefs) => {
    appPrefs = prefs;
    if (!enabled('prompt_topics')) director.clearKeyword();
    if (snapshot) director.setSnapshot(speechSnapshot(snapshot), Date.now());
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
    discardGrowth();
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
    pack = 'states' in result ? result : undefined;
    director.setView(pack);
    speech.setView();
    if (!pack) showStatus('Không có ảnh nhân vật');
    render();
  });
  await watchWeather((next) => {
    if (typeof next?.visible !== 'boolean') return;
    weather = next;
    const kind = extendedCues.weather(next.kind, next.visible && enabled('weather') && growthIsSafe() &&
      appPrefs?.speech_mode !== 'silent', performance.now());
    speech.update(undefined, undefined, false, kind ? `weather.${kind}` : undefined);
    render();
  }).catch(() => {});
  await watchValue<boolean>('u2ac://avatar-visible', 'get_avatar_visible', (visible) => {
    if (avatarVisible === visible) return;
    avatarVisible = visible;
    syncVisibility();
  });
  await listen<{ x: number; y: number }>('tauri://move', ({ payload }) => onWindowMove(payload.x, payload.y));
  await listen<string>('u2ac://pose-menu', ({ payload }) => {
    const [x, y] = menuOrigin;
    menuOrigin = [0.5, 0.5];
    showReaction(director.menu(payload, Date.now()), x, y);
    const action = pack?.interactions.menu.find(({ id }) => id === payload)?.growth;
    if (action && acceptsGrowthInput()) reportGrowth(`menu.${action}`);
    speech.update({ type: 'menu', id: payload });
    render();
  });
  update(await invoke<UiSnapshot>('get_snapshot'));
  void watchGrowth(updateGrowth).catch(() => {});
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
  if (!visible) { director.clearKeyword(); clearEffects(); }
  render();
}

document.addEventListener('visibilitychange', syncVisibility);
globalThis.addEventListener?.('pagehide', () => speech.stopVoice());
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
  if (event.button === 0 && event.isTrusted !== false) {
    // A fresh press proves the previous drag released, but blocks its drop while held.
    if (nativeDrag?.pause && !nativeDrag.drop) clearNativeDrag();
    press = [event.clientX, event.clientY];
    setDragging(false);
    dragged = false;
  }
});
document.addEventListener('pointermove', (event) => {
  if (event.isTrusted === false) return;
  if (!(event.buttons & 1)) {
    releasePress();
    setDragging(false);
    return;
  }
  if (press && Math.hypot(event.clientX - press[0], event.clientY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    clearNativeDrag();
    const drag: NativeDrag = {
      start: invoke('start_drag'), id: ++dragId, revision: speech.revision(),
      growthRevision: acceptsGrowthInput() ? growthRevision : undefined,
    };
    nativeDrag = drag;
    setDragging(true);
    void drag.start.then(() => {
      reportDragGrowth(drag, 'drag');
      if (nativeDrag === drag && drag.revision === speech.revision()) speech.update({ type: 'drag.start' });
    }, () => {
      if (nativeDrag !== drag) return;
      clearNativeDrag();
      setDragging(false);
    });
  }
});
document.addEventListener('pointerup', (event) => {
  if (event.button !== 0 || event.isTrusted === false) return;
  releasePress();
  if (nativeDrag?.pause && !nativeDrag.drop) finishPausedDrag(nativeDrag);
  setDragging(false);
});
document.addEventListener('pointercancel', cancelPress);
document.addEventListener('click', (event) => {
  if (dragged || event.button > 0 || event.isTrusted === false) return;
  // The square canvas fills the square window (object-fit: contain).
  pat(event.clientX / innerWidth, event.clientY / innerHeight);
});

function focusAvatar() {
  if (keyboardMode) document.body.focus({ preventScroll: true });
}

globalThis.addEventListener?.('focus', focusAvatar);
document.addEventListener('keydown', (event) => {
  if (event.isTrusted === false || !keyboardMode) return;
  const action = keyAction(event);
  // A GTK popup may leave focus on the webview, but no longer on its body.
  if (!action || (action.type !== 'release' && !document.body.matches(':focus'))) return;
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
  const burst = director.takeBurst();
  const event = { type: 'click', zone: zone?.id, reaction } as const;
  if (acceptsGrowthInput()) {
    reportGrowth(`click.${zone?.id ?? 'head'}`);
    if (burst) {
      reportBurst();
    } else {
      const nativeBurst = pack?.interactions.burst.length || ((summary?.level ?? 1) >= 7 && pack?.interactions.bond?.['7']?.egg);
      speech.update(nativeBurst ? { ...event, burst: false } : event);
    }
  } else speech.update(event);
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
  if (drag.drop === 'ready-to-hop' && !reducedMotion && visibleWindow() && !layers[active].hidden) {
    playBodyEffect('hop-soft');
    drag.drop = 'hopping';
    dragTimer = setTimeout(() => finishHop(drag), HOP_FALLBACK_MS);
    return;
  }
  if (drag.drop === 'ready-to-hop' || drag.drop === 'ready-to-dock') {
    const onDock = (target: Position | null) => {
      if (target) reportDragGrowth(drag, 'dock');
      if (drag.id === dragId && drag.revision === speech.revision()) {
        speech.update({ type: target ? 'dock.enter' : 'drag.drop' });
      }
    };
    const pause = drag.pause;
    if (!pause) {
      clearNativeDrag(); // Consume before invoking: a snap can itself emit move events.
      void invoke<Position | null>('dock_on_drop').catch(() => null).then(onDock);
      return;
    }
    pause.snapping = true;
    void invoke<Position | null>('dock_on_drop').catch(() => null).then((target) => {
      if (nativeDrag !== drag || drag.pause !== pause) return;
      onDock(target);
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

export function canPresentGrowth(snap: UiSnapshot | undefined, visible: boolean, through: boolean): boolean {
  return snap?.source === 'live' && visible && !through && !speechBlocked(snap);
}

export function queuedGrowthCue(cue: GrowthCue | 'hungry'): {
  key: GrowthSpeechKey;
  pose?: 'levelup' | 'achievement' | 'hungry' | 'game_win' | 'game_lose' | 'egg';
} {
  switch (cue) {
    case 'signin': case 'quest': return { key: `growth.${cue}` };
    case 'levelup': case 'achievement': case 'hungry': case 'egg': return { key: `growth.${cue}`, pose: cue };
    case 'game_start': return { key: 'game.start' };
    case 'game_draw': return { key: 'game.draw' };
    case 'game_win': return { key: 'game.win', pose: cue };
    case 'game_lose': return { key: 'game.lose', pose: cue };
  }
}

type GrowthIntent = ReturnType<typeof queuedGrowthCue> & { poseQueued?: boolean };
const growthQueue: GrowthIntent[] = [];
const HUNGRY_INTERVAL = 3_600_000;
let lastHungry = -Infinity;
let growthRevision = 0;
let summary: GrowthSummary | undefined;

function growthIsSafe() {
  return canPresentGrowth(snapshot, visibleWindow(), clickThrough);
}

function acceptsGrowthInput() {
  return snapshot?.source === 'live' && visibleWindow() && !clickThrough;
}

function reportGrowth(kind: GrowthKind) {
  void growthEvent(kind).catch(() => {});
}

function reportDragGrowth(drag: NativeDrag, kind: 'drag' | 'dock') {
  if (drag.growthRevision === growthRevision && snapshot?.source === 'live') reportGrowth(kind);
}

function reportBurst() {
  const revision = growthRevision;
  const epoch = summary?.epoch;
  void growthEvent('burst').then((ack) => {
    if (ack?.egg === false && revision === growthRevision && epoch === summary?.epoch && growthIsSafe()) {
      speech.requestBurst();
    }
  }).catch(() => {});
}

function discardGrowth() {
  ++growthRevision;
  growthQueue.length = 0;
  growthPoses.length = 0;
  awaitingGrowthPose = false;
  pendingGrowthSwap = undefined;
  director.clearGrowthReaction();
  speech.discardGrowth();
}

function updateGrowth(next: GrowthSummary, initial: boolean) {
  const changedEpoch = summary !== undefined && next.epoch !== summary.epoch;
  if (changedEpoch) discardGrowth();
  summary = next;
  director.setBondLevel(next.level);
  speech.setGrowth({ mood: next.mood_tier, level: next.level, satiety: next.satiety, nickname: next.nickname });
  if (!initial && pack && snapshot?.source === 'live') {
    for (const cue of next.cues) {
      const intent = queuedGrowthCue(cue);
      if (!growthQueue.some(({ key }) => key === intent.key)) growthQueue.push(intent);
    }
  }
  if (growthQueue.length) speech.update();
  if (changedEpoch) render();
}

function queueGrowthPose(intent: GrowthIntent, linePose?: string) {
  if (intent.poseQueued || !growthIsSafe()) return;
  const interactions = pack?.interactions;
  const pose = intent.pose === 'egg' ? interactions?.bond?.['7']?.egg
    : intent.pose && interactions?.growth_poses?.[intent.pose];
  const poseId = pose ?? linePose;
  if (poseId && pack && Object.hasOwn(pack.poses, poseId)) {
    intent.poseQueued = true;
    growthPoses.push(poseId);
    render();
  }
}

function createSpeechWiring() {
  const selector = new SpeechDirector(Math.random);
  let prefs: SpeechPrefs = { mode: 'chatty', address: null };
  let revision = 0;
  let active = false;
  let showInFlight = false;
  let growthDisplay: GrowthSpeechKey | undefined;
  const readyBursts: SpeechEvent[] = [];
  let queued: SpeechEvent | undefined;
  let probing = false;
  let nextProbeAt = 0;
  let motionReady = false;
  let desiredMotion: boolean | undefined;
  let motionInFlight = false;
  let voicePlayer: ReturnType<typeof createVoicePlayer> | undefined;
  let nextVoiceId = 0;
  let pendingVoiceId: number | undefined;
  let playingVoiceId: number | undefined;
  let inFlightKey: string | undefined;

  function stopVoice(id?: number) {
    if (id === undefined || pendingVoiceId === id) pendingVoiceId = undefined;
    if (id === undefined || playingVoiceId === id) {
      playingVoiceId = undefined;
      voicePlayer?.stop();
    }
  }

  function voiceAllowed() {
    return snapshot && canPlayVoice({ voice: enabled('voice'), silent: prefs.mode === 'silent',
      visible: visibleWindow() && weather?.visible === true, clickThrough, state: snapshot.state, source: snapshot.source });
  }

  function invalidate() {
    stopVoice();
    ++revision;
    queued = undefined;
    readyBursts.length = 0;
    selector.clearGrowthRequest();
    selector.pause();
    director.clearSpeechReaction();
    if (active) void invoke('hide_bubble').catch(() => {});
    active = false;
    growthDisplay = undefined;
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
    void invoke<'throttled' | 'unknown' | { millis: number }>('get_user_idle_ms').catch(() => 'unknown' as const).then((sample) => {
      probing = false;
      if (requested === revision && sample !== 'throttled') {
        update(undefined, sample === 'unknown' ? null : sample.millis);
      }
    });
  }

  async function show(offer: SpeechOffer, growth?: GrowthIntent) {
    if (!growthIsSafe() || !cueEnabled(offer.key)) {
      selector.settle(offer.offerId, null);
      return;
    }
    const requested = revision;
    showInFlight = true;
    growthDisplay = growth?.key;
    inFlightKey = offer.key;
    const voiceId = offer.audioUrl && voiceAllowed() ? ++nextVoiceId : undefined;
    pendingVoiceId = voiceId;
    const ack = await invoke<BubbleAck>('show_bubble', {
      text: offer.text, durationMs: offer.durationMs, ...(voiceId === undefined ? {} : { voiceId, audioUrl: offer.audioUrl }),
    }).catch(() => undefined);
    showInFlight = false;
    inFlightKey = undefined;
    const voiceCurrent = voiceId !== undefined && pendingVoiceId === voiceId;
    pendingVoiceId = undefined;
    if (requested === revision && growthIsSafe() && selector.settle(offer.offerId, ack?.displayed === true ? performance.now() : null)) {
      stopVoice(); // A replacement needs to stop the previous line even if the new one has no clip.
      if (ack?.voiceAuthorized === true && voiceCurrent && offer.audioUrl && voiceAllowed()) {
        voicePlayer ??= createVoicePlayer(new Audio(), () => console.error('Không phát được giọng đọc Rose'));
        playingVoiceId = voiceId;
        voicePlayer.start(offer.audioUrl, appPrefs?.voice_volume ?? 60);
      }
      // Only a current, acknowledged display consumes a queued cue. Hunger isn't queued.
      if (growth && growthQueue[0] === growth) growthQueue.shift();
      if (growth) queueGrowthPose(growth, offer.pose);
      else if (offer.pose && !offer.key.startsWith('keyword.')) {
        director.reactToSpeech(offer.pose, Date.now());
        render();
      }
    }
    // An ordinary rejection retries on the next observation, not in an IPC loop.
    if (queued || readyBursts.length || requested !== revision) update();
  }

  type SpeechInput = Parameters<SpeechDirector['pick']>[0];

  function advanceGrowth(input: SpeechInput): boolean {
    while (growthQueue.length) {
      const intent = growthQueue[0];
      queueGrowthPose(intent);
      if (!pack?.dialogue?.lines[intent.key]?.length || (prefs.mode === 'silent' && intent.key !== 'growth.egg')) {
        growthQueue.shift();
        continue;
      }
      selector.requestGrowth(intent.key, true);
      const offer = selector.pick({ ...input, event: intent.key === 'growth.egg' ? { type: 'growth.egg' } : undefined });
      const selected = offer?.key === intent.key;
      // An ineligible line can be skipped; a paced or in-flight cue stays at the head.
      const exhausted = !selected && !selector.hasGrowthRequest();
      if (exhausted) growthQueue.shift();
      selector.clearGrowthRequest();
      if (offer) void show(offer, selected ? intent : undefined);
      if (offer || !exhausted) return true;
    }
    return false;
  }

  function checkHunger(input: SpeechInput): boolean {
    const { nowMs, snapshot: { state } } = input;
    if (!summary || summary.satiety >= 30 || prefs.mode === 'silent' || inSpeechQuietHours(input.localTime) ||
      nowMs - lastHungry < HUNGRY_INTERVAL ||
      (state !== 'idle' && state !== 'sleeping' && state !== 'greet')) return false;
    const intent: GrowthIntent = queuedGrowthCue('hungry');
    if (!pack?.dialogue?.lines[intent.key]?.length) {
      queueGrowthPose(intent);
      if (intent.poseQueued) lastHungry = nowMs;
      return false;
    }
    selector.requestGrowth(intent.key);
    const offer = selector.pick(input);
    selector.clearGrowthRequest();
    if (offer?.key === intent.key) {
      lastHungry = nowMs;
      queueGrowthPose(intent);
      void show(offer, intent);
    } else if (offer) void show(offer);
    return true;
  }

  function update(event?: SpeechEvent, idleSampleMs?: number | null, hungryTick = false, cue?: ExtendedSpeechKey) {
    if (!voiceAllowed()) stopVoice();
    if (inFlightKey && !cueEnabled(inFlightKey) && active) invalidate();
    const snap = snapshot && speechSnapshot(snapshot);
    if (!snap || !canPresentGrowth(snap, visibleWindow(), clickThrough)) {
      if (active) invalidate();
      return;
    }
    if (pack?.dialogue) active = true;
    const nowMs = performance.now();
    if (active && idleSampleMs === undefined) probe(nowMs);
    if (event) queued = event;
    const blocked = showInFlight || !motionReady;
    const input: SpeechInput = {
      snapshot: snap, prefs, nowMs, localTime: new Date(), idleSampleMs,
      event: blocked ? undefined : readyBursts.shift() ?? queued,
    };
    if (!blocked || !pack?.dialogue) {
      if (input.event === queued || !pack?.dialogue) queued = undefined;
      if (!input.event) {
        const offer = cue && selector.extended(cue, snap, nowMs);
        if (offer) { void show(offer); return; }
        if (advanceGrowth(input) || (hungryTick && checkHunger(input))) return;
      }
    }
    if (!pack?.dialogue) return;
    const offer = selector.pick(input);
    if (offer && blocked) selector.settle(offer.offerId, null);
    else if (offer) void show(offer);
  }

  return {
    update,
    tick() {
      syncMotion();
      update(undefined, undefined, true);
    },
    setGrowth: selector.setGrowth.bind(selector),
    requestBurst() {
      if (!pack?.dialogue) return;
      readyBursts.push({ type: 'click.burst' });
      update();
    },
    discardGrowth() {
      readyBursts.length = 0;
      selector.clearGrowthRequest();
      if (growthDisplay) invalidate();
    },
    revision: () => revision,
    stopVoice,
    setView() {
      invalidate();
      selector.setView(pack);
      if (pack?.dialogue) watchMotion();
      update();
    },
    setPrefs(next: SpeechPrefs) {
      if (next.mode !== prefs.mode || next.address !== prefs.address) invalidate();
      prefs = next;
      voicePlayer?.setVolume(appPrefs?.voice_volume ?? 60);
      update();
    },
  };
}

void init().catch(() => showStatus('Không tải được nhân vật'));
