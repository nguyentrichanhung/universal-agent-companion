/// <reference types="vite/client" />
import type { createAvatar } from './rose3d/avatar';
import { followTheme } from './theme';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { clipFrameAt, evaluateRig, MotionClock, nextBlinkEdge, FidgetScheduler, fidgetEligible, ExtendedCues, weatherEffect, LruCache, MAX_PARTICLES, particleBurst, inSpeechQuietHours, PoseDirector, ProactiveDirector, resolvePose, SnapshotGate, SpeechDirector, speechBlocked, tiltFor, zoneAt } from '@u2ac/character-engine';
import type { ClipView, ExtendedSpeechKey, GrowthSpeechKey, PackView, Reaction, RigLayerView, Shape, SpeechEvent, SpeechOffer, SpeechPrefs, UiSnapshot } from '@u2ac/character-engine';
import { watchPack, watchPrefs, watchValue, watchWeather, type BubbleAck, type Feature, type Prefs, type WeatherView } from './ipc';
import { growthEvent, watchGrowth } from './growth-ipc';
import type { GrowthCue, GrowthKind, GrowthSummary } from './growth-ipc';
import { modeLabel, showBusyGlow, stateLabels } from './label';
import { keyAction } from './keys';
import { createRigView, nextRigDelay, usesClip, usesRig } from './rig-view';
import { createSwapper } from './swap';
import { canPlayVoice, createVoicePlayer } from './voice';
import { renderWeather } from './weather-effects';
import '@u2ac/character-engine/animations.css';
import './style.css';

void followTheme();

const layers = [...document.querySelectorAll<HTMLImageElement>('body > img')];
const rigRoot = document.querySelector<HTMLElement>('#rig')!;
const rig = createRigView(rigRoot);
let avatar: Awaited<ReturnType<typeof createAvatar>> | undefined;
let canvas: HTMLCanvasElement | undefined;

function switchAvatar(selectable: boolean) {
  avatar?.dispose();
  avatar = undefined;
  canvas?.remove();
  canvas = undefined;
  if (import.meta.env.VITE_ROSE_3D !== '1' || !selectable || pack?.id !== 'rose-chibi') return;
  showStatus('Đang tải Rose 3D…');
  const target = document.createElement('canvas');
  target.id = 'rose-3d';
  target.setAttribute('aria-hidden', 'true');
  canvas = target;
  rigRoot.after(target);
  cancelStaticDecode();
  generation++;
  swapper.cancel();
  releaseHeldClip();
  clearRig();
  for (const layer of layers) layer.hidden = true;
  void import('./rose3d/avatar').then(({ createAvatar }) => createAvatar(target)).then(created => {
    if (canvas !== target) { created.dispose(); return; }
    avatar = created;
    status.hidden = true;
    render();
  }).catch(error => {
    if (canvas !== target) return;
    console.error('Không dựng được Rose 3D', error);
    showStatus('Không dựng được Rose 3D. Hãy kiểm tra WebGL 2.');
  });
}
globalThis.addEventListener?.('resize', () => avatar?.rose.resize());
const rigClock = new MotionClock(() => performance.now());
let rigTimer: ReturnType<typeof setTimeout> | undefined;
let rigRunning = false;
let rigReady: Promise<boolean> | undefined;
let rigDecode: AbortController | undefined;
let rigUnavailable = false;
let retiringRig = false;
let lookX: number | null = null;
let happyUntil = 0;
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
let layerDecodes = new WeakMap<HTMLImageElement, { asset: string; ready: Promise<void> }>();
let staticDecode: { asset: string; controller: AbortController } | undefined;
let heldClipImage: HTMLImageElement | undefined;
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
const proactive = new ProactiveDirector(Math.random);
const fidget = new FidgetScheduler(Math.random);
let fidgetTimer: ReturnType<typeof setTimeout> | undefined;
let fidgetFrame: number | undefined;
let fidgetToken = 0;
let fidgetPlaying = false;
let fidgetLoading = false;
let stateClipToken = 0;
let stateClipId: string | undefined;
let stateClipState: UiSnapshot['state'] | undefined;
let stateClipFailed = false;
let stateClipFrame: number | undefined;
let menuClipToken = 0;
let menuClipActive = false;
let menuClipFrame: number | undefined;
let menuClipImage: HTMLImageElement | undefined;
let pointerInside = false;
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
let lastStartedDragId: number | undefined;
type Position = [number, number];
interface NativeDrag {
  start: Promise<unknown>;
  id: number;
  revision: number;
  growthRevision?: number;
  drop?: 'ready-to-hop' | 'hopping' | 'ready-to-dock';
}
let nativeDrag: NativeDrag | undefined;
let lastMove: { x: number; time: number } | undefined;
let tilt = 0;
let tiltIdle: ReturnType<typeof setTimeout> | undefined;

const decodeCancellations = new Set<() => void>();

function withDecodeTimeout<T>(ready: Promise<T>, signal?: AbortSignal): Promise<T> {
  return new Promise((resolve, reject) => {
    const finish = () => { clearTimeout(timeout); decodeCancellations.delete(cancel); signal?.removeEventListener('abort', cancel); };
    const cancel = () => { finish(); reject(new Error('image decode cancelled')); };
    const timeout = setTimeout(() => { finish(); reject(new Error('image decode timeout')); }, 1600);
    decodeCancellations.add(cancel);
    signal?.addEventListener('abort', cancel, { once: true });
    if (signal?.aborted) cancel();
    ready.then(value => { finish(); resolve(value); }, error => { finish(); reject(error); });
  });
}

function decodeLayer(image: HTMLImageElement, asset: string, signal: AbortSignal): Promise<void> {
  const current = layerDecodes.get(image);
  if (current?.asset === asset) return current.ready;
  const ready = withDecodeTimeout(image.decode(), signal);
  layerDecodes.set(image, { asset, ready });
  void ready.catch(() => { if (layerDecodes.get(image)?.ready === ready) layerDecodes.delete(image); });
  return ready;
}

const preloadUsers = new WeakMap<Promise<HTMLImageElement>, { controller: AbortController; users: Set<symbol> }>();

function preload(asset: string, signal?: AbortSignal): Promise<HTMLImageElement> {
  const currentCache = cache;
  let ready = currentCache.get(asset);
  if (!ready) {
    const image = new Image();
    image.src = asset;
    const controller = new AbortController();
    ready = withDecodeTimeout(image.decode(), controller.signal).then(() => image);
    const task = ready;
    preloadUsers.set(task, { controller, users: new Set() });
    currentCache.set(asset, task);
    // A failed preload must not poison later foreground decode attempts.
    void task.catch(() => { if (currentCache.get(asset) === task) currentCache.set(asset, undefined); });
    void task.then(() => preloadUsers.delete(task), () => preloadUsers.delete(task));
  }
  const task = preloadUsers.get(ready);
  if (!task) return ready;
  return new Promise((resolve, reject) => {
    const user = Symbol();
    task.users.add(user);
    const finish = () => {
      signal?.removeEventListener('abort', cancel);
      task.users.delete(user);
    };
    const cancel = () => {
      finish();
      if (!task.users.size) {
        if (currentCache.get(asset) === ready) currentCache.set(asset, undefined);
        task.controller.abort();
      }
      reject(new Error('image decode cancelled'));
    };
    signal?.addEventListener('abort', cancel, { once: true });
    if (signal?.aborted) cancel();
    ready.then(value => { finish(); resolve(value); }, error => { finish(); reject(error); });
  });
}

type WalkPresentation = 'clip' | 'rig-bob' | 'static-bob';

type RoamStarted = { generation: number; facing: 'left' | 'right'; duration_ms: number };
type RoamEnded = { generation: number; reason: 'arrived' | 'cancelled' };
let roaming: (RoamStarted & { completeOnArrival: boolean; isApproach: boolean; pointerCancelled?: boolean; transition?: ClipView }) | undefined;
type PendingRoam = { ended: Map<number, RoamEnded['reason']>; present: boolean; completeOnArrival: boolean; isApproach: boolean; menuCancels?: boolean; cancel?: () => void; done?: Promise<RoamStarted | undefined> };
let pendingRoam: PendingRoam | undefined;
let pageRoamCancellation: Promise<void> | undefined;
let approachCancellation: Promise<boolean> | undefined;
let arrivalCompletionUntil = -Infinity;
let approachSit: { clip: ClipView; facing: 'left' | 'right'; loading: boolean; controller: AbortController } | undefined;
function clearApproachSit() {
  approachSit?.controller.abort();
  approachSit = undefined;
}
let walkFrame: number | undefined;
let walkDecode: AbortController | undefined;
let stateClipDecode: AbortController | undefined;
let fidgetDecode: AbortController | undefined;
let menuClipDecode: AbortController | undefined;
let transitionResolve: ((completed: boolean) => void) | undefined;
let transitionPlaying = false;
type RoamListener = { unlisten?: () => void };
let roamListener: RoamListener | undefined;

export function walkPresentation(pack: PackView | undefined, reduced: boolean): WalkPresentation {
  const motion = pack?.motion;
  if (reduced) return 'static-bob';
  if (motion?.walk) return 'clip';
  return motion?.rig ? 'rig-bob' : 'static-bob';
}

function walkAllowed() {
  return !!(pack && snapshot && visibleWindow() && !reducedMotion && !appPrefs?.docked && !clickThrough &&
    appPrefs?.proactive_level && appPrefs.proactive_level !== 'off' && !showBusyGlow(snapshot.source, snapshot.state) &&
    (!speechBlocked(snapshot) || snapshot.state === 'waiting'));
}

function suppressWalkPresentation() {
  clearApproachSit();
  if (pendingRoam) { pendingRoam.present = false; pendingRoam.cancel?.(); }
  stopWalkPresentation();
}

function holdClip(kind: 'walk' | 'menu' | 'other', image?: HTMLImageElement) {
  document.documentElement.dataset.heldClip = kind;
  if (heldClipImage && heldClipImage !== image) heldClipImage.src = '';
  heldClipImage = image;
}

function releaseHeldClip() {
  const root = document.documentElement;
  if (!root.dataset.heldClip) return;
  delete root.dataset.heldClip;
  root.style.removeProperty('--walk-facing');
  root.style.removeProperty('--menu-facing');
  rigRoot.style.removeProperty('background-image');
  rigRoot.style.removeProperty('background-size');
  rigRoot.style.removeProperty('background-position');
  if (heldClipImage) heldClipImage.src = '';
  heldClipImage = undefined;
}

function stopWalkPresentation() {
  if (avatar?.rose.walking) avatar.rose.cancelAction();
  if (canvas) canvas.style.transform = '';
  walkDecode?.abort();
  walkDecode = undefined;
  const resolve = transitionResolve;
  transitionResolve = undefined;
  transitionPlaying = false;
  resolve?.(false);
  if (walkFrame !== undefined) cancelAnimationFrame(walkFrame);
  walkFrame = undefined;
  const root = document.documentElement;
  if (!root.dataset.walk) return;
  if (root.dataset.walk === 'clip') holdClip('walk');
  else if (!root.dataset.heldClip) root.style.removeProperty('--walk-facing');
  delete root.dataset.walk;
  root.classList.remove('anim-walk-bob');
}

function playWalkTransition(clip: ClipView, facing: 'left' | 'right', reverse: boolean): Promise<boolean> {
  if (avatar) {
    const { rose, canvas } = avatar;
    canvas.style.transform = '';
    if (!reverse && !rose.seated) return Promise.resolve(true);
    transitionPlaying = true;
    return new Promise(resolve => rose.gesture(reverse ? 'sit' : 'stand', finished => {
      transitionPlaying = false;
      resolve(finished);
    }));
  }
  transitionPlaying = true;
  stopRig();
  const root = document.documentElement;
  releaseHeldClip();
  root.dataset.walk = 'clip';
  root.classList.remove('anim-walk-bob');
  root.style.setProperty('--walk-facing', facing === 'left' ? '-1' : '1');
  rigRoot.style.setProperty('background-image', `url(${JSON.stringify(clip.sheet)})`);
  rigRoot.style.setProperty('background-size', `${clip.columns * 100}% ${clip.columns * 100}%`);
  const timing = reverse ? { ...clip, durations_ms: [...clip.durations_ms].reverse() } : clip;
  const duration = clip.durations_ms.reduce((a, b) => a + b, 0);
  const began = performance.now();
  const step = 100 / Math.max(1, clip.columns - 1);
  return new Promise(resolve => {
    transitionResolve = resolve;
    let lastFrame = -1;
    const draw = (time: number) => {
      const { index } = clipFrameAt(timing, Math.min(time - began, duration - 1));
      const frame = reverse ? clip.frames - 1 - index : index;
      if (frame !== lastFrame) {
        lastFrame = frame;
        rigRoot.style.setProperty('background-position', `${frame % clip.columns * step}% ${Math.floor(frame / clip.columns) * step}%`);
      }
      if (time - began >= duration) {
        walkFrame = undefined;
        transitionResolve = undefined;
        transitionPlaying = false;
        resolve(true);
      } else walkFrame = requestAnimationFrame(draw);
    };
    draw(began);
  });
}

function showWalk(started: RoamStarted) {
  if (canvas) {
    if (avatar && snapshot?.state !== 'waiting') {
      canvas.style.transform = started.facing === 'left' ? 'scaleX(-1)' : '';
      avatar.rose.gesture('walk');
    }
    return;
  }
  stopStateClip();
  const root = document.documentElement;
  // An approach must not replace the waiting art; its badge stays independent of the walk.
  const presentation = snapshot?.state === 'waiting' ? 'static-bob' : walkPresentation(pack, reducedMotion);
  const standVisible = root.dataset.walk === 'clip';
  if (!standVisible) root.dataset.walk = presentation === 'clip' ? 'static-bob' : presentation;
  if (!standVisible) root.classList.add('anim-walk-bob');
  root.style.setProperty('--walk-facing', started.facing === 'left' ? '-1' : '1');
  const motion = pack?.motion;
  const clip = presentation === 'clip' && motion?.walk ? motion.clips[motion.walk] : undefined;
  if (!clip) {
    if (presentation === 'rig-bob') render();
    return;
  }
  const began = performance.now();
  walkDecode = new AbortController();
  void preload(clip.sheet, walkDecode.signal).then(() => {
    if (roaming !== started || !root.dataset.walk) return;
    stopRig();
    releaseHeldClip();
    root.style.setProperty('--walk-facing', started.facing === 'left' ? '-1' : '1');
    root.dataset.walk = 'clip';
    root.classList.remove('anim-walk-bob');
    rigRoot.style.setProperty('background-image', `url(${JSON.stringify(clip.sheet)})`);
    rigRoot.style.setProperty('background-size', `${clip.columns * 100}% ${clip.columns * 100}%`);
    const step = 100 / Math.max(1, clip.columns - 1);
    let lastFrame: number | undefined;
    const draw = (nowMs: number) => {
      const { index, done } = clipFrameAt(clip, nowMs - began);
      if (lastFrame !== index) {
        lastFrame = index;
        rigRoot.style.setProperty('background-position', `${index % clip.columns * step}% ${Math.floor(index / clip.columns) * step}%`);
      }
      walkFrame = done ? undefined : requestAnimationFrame(draw);
    };
    draw(performance.now());
  }).catch(() => {
    if (roaming !== started || !root.dataset.walk) return;
    stopWalkPresentation();
    root.dataset.walk = 'static-bob';
    root.classList.add('anim-walk-bob');
    root.style.setProperty('--walk-facing', started.facing === 'left' ? '-1' : '1');
    render();
  });
}

function stopStateClip() {
  stateClipToken++;
  stateClipDecode?.abort();
  stateClipDecode = undefined;
  stateClipId = undefined;
  stateClipState = undefined;
  stateClipFailed = false;
  if (stateClipFrame !== undefined) cancelAnimationFrame(stateClipFrame);
  stateClipFrame = undefined;
  if (!document.documentElement.dataset.stateClip) return;
  holdClip('other');
  delete document.documentElement.dataset.stateClip;
}

function syncStateClip(id: string | undefined, state: UiSnapshot['state'] | undefined) {
  if (id === stateClipId && state === stateClipState) return;
  stopStateClip();
  const clip = id && pack?.motion?.clips[id];
  if (!clip) return;
  stateClipId = id;
  stateClipState = state;
  const token = stateClipToken;
  stateClipDecode = new AbortController();
  void preload(clip.sheet, stateClipDecode.signal).then(() => {
    if (token !== stateClipToken) return;
    stopRig();
    releaseHeldClip();
    document.documentElement.dataset.stateClip = 'clip';
    rigRoot.style.setProperty('background-image', `url(${JSON.stringify(clip.sheet)})`);
    rigRoot.style.setProperty('background-size', `${clip.columns * 100}% ${clip.columns * 100}%`);
    const began = performance.now();
    const step = 100 / Math.max(1, clip.columns - 1);
    let lastFrame = -1;
    const draw = (time: number) => {
      const { index } = clipFrameAt({ ...clip, loop_mode: 'loop' }, time - began);
      if (index !== lastFrame) {
        lastFrame = index;
        rigRoot.style.setProperty('background-position', `${index % clip.columns * step}% ${Math.floor(index / clip.columns) * step}%`);
      }
      stateClipFrame = requestAnimationFrame(draw);
    };
    draw(began);
  }).catch(() => {
    if (token === stateClipToken) { stateClipFailed = true; render(); }
  });
}

function stopFidget(redraw = true) {
  fidgetToken++;
  fidgetDecode?.abort();
  fidgetDecode = undefined;
  fidgetLoading = false;
  fidget.cancel();
  clearTimeout(fidgetTimer);
  fidgetTimer = undefined;
  if (fidgetFrame !== undefined) cancelAnimationFrame(fidgetFrame);
  fidgetFrame = undefined;
  if (!fidgetPlaying) return;
  fidgetPlaying = false;
  holdClip('other');
  delete document.documentElement.dataset.fidget;
  if (redraw) render();
}

function stopMenuClip(redraw = true) {
  menuClipToken++;
  menuClipDecode?.abort();
  menuClipDecode = undefined;
  if (menuClipFrame !== undefined) cancelAnimationFrame(menuClipFrame);
  menuClipFrame = undefined;
  if (!menuClipActive) return;
  menuClipActive = false;
  if (document.documentElement.dataset.menuClip) holdClip('menu', menuClipImage);
  else if (menuClipImage) menuClipImage.src = '';
  delete document.documentElement.dataset.menuClip;
  menuClipImage = undefined;
  if (redraw) render();
}

function playMenuClip(id: string) {
  stopStateClip();
  stopMenuClip();
  stopFidget();
  const pending = pendingRoam;
  const facing = roaming?.facing;
  if (pending) { pending.present = false; pending.completeOnArrival = false; pending.menuCancels = true; }
  const cancelActive = roaming ? invoke('cancel_roam').then(() => true, () => false) : Promise.resolve(true);
  const pendingCancellation = (async () => {
    const started = await pending?.done;
    await cancelActive;
    if (started) await invoke('cancel_roam', { generation: started.generation });
    return started;
  })();
  const cancelled = Promise.all([cancelActive.then(ok => {
    if (!ok) throw new Error('roam cancellation failed');
  }), pendingCancellation]).then(([, started]) => facing ?? started?.facing);
  suppressWalkPresentation();
  const clip = pack?.motion?.clips[id];
  if (!clip || reducedMotion || !visibleWindow()) { void cancelled.catch(() => {}); return; }
  menuClipActive = true;
  stopStateClip();
  const token = ++menuClipToken;
  // Keep one-shot images separate from the shared walk and fidget cache.
  const image = new Image();
  menuClipImage = image;
  image.src = clip.sheet;
  menuClipDecode = new AbortController();
  void Promise.all([withDecodeTimeout(image.decode(), menuClipDecode.signal), cancelled]).then(([, clipFacing]) => {
    if (token !== menuClipToken) return;
    stopRig();
    releaseHeldClip();
    if (clipFacing) document.documentElement.style.setProperty('--menu-facing', clipFacing === 'left' ? '-1' : '1');
    document.documentElement.dataset.menuClip = 'clip';
    rigRoot.style.setProperty('background-image', `url(${JSON.stringify(clip.sheet)})`);
    rigRoot.style.setProperty('background-size', `${clip.columns * 100}% ${clip.columns * 100}%`);
    const duration = clip.durations_ms.reduce((a, b) => a + b, 0);
    const began = performance.now();
    const step = 100 / Math.max(1, clip.columns - 1);
    let lastFrame = -1;
    const draw = (time: number) => {
      if (time - began >= duration) { stopMenuClip(); return; }
      const { index } = clipFrameAt({ ...clip, loop_mode: 'once' }, time - began);
      if (index !== lastFrame) {
        lastFrame = index;
        rigRoot.style.setProperty('background-position', `${index % clip.columns * step}% ${Math.floor(index / clip.columns) * step}%`);
      }
      menuClipFrame = requestAnimationFrame(draw);
    };
    draw(began);
  }).catch(() => { if (token === menuClipToken) stopMenuClip(); });
}

function syncFidget() {
  const motion = pack?.motion;
  const clip = motion?.fidget ? motion.clips[motion.fidget] : undefined;
  const eligible = fidgetEligible({ state: snapshot?.state, level: appPrefs?.proactive_level,
    clip: !!clip, visible: visibleWindow(), reduced: reducedMotion, docked: !!appPrefs?.docked || clickThrough,
    walking: !!roaming || !!pendingRoam || !!approachSit || transitionPlaying, interacting: dragging || !!press || pointerInside || menuClipActive });
  if (!eligible) { stopFidget(); return false; }
  if (fidgetPlaying || fidgetLoading || fidgetTimer !== undefined) return true;
  const now = performance.now();
  const due = fidget.schedule(now, true)!;
  const token = ++fidgetToken;
  fidgetTimer = setTimeout(() => {
    if (token !== fidgetToken) return;
    fidgetTimer = undefined;
    if (canvas) {
      fidget.cancel();
      avatar?.rose.fidget(new Date().getHours());
      return;
    }
    fidgetLoading = true;
    fidgetDecode = new AbortController();
    void preload(clip!.sheet, fidgetDecode.signal).then(() => {
      if (token !== fidgetToken) return;
      fidgetLoading = false;
      stopStateClip();
      stopRig();
      releaseHeldClip();
      fidgetPlaying = true;
      document.documentElement.dataset.fidget = 'clip';
      rigRoot.style.setProperty('background-image', `url(${JSON.stringify(clip!.sheet)})`);
      rigRoot.style.setProperty('background-size', `${clip!.columns * 100}% ${clip!.columns * 100}%`);
      const duration = clip!.durations_ms.reduce((a, b) => a + b, 0);
      const began = performance.now();
      const step = 100 / Math.max(1, clip!.columns - 1);
      let lastFrame = -1;
      const draw = (time: number) => {
        if (time - began >= 2 * duration) { stopFidget(); return; }
        const { index } = clipFrameAt({ ...clip!, loop_mode: 'loop' }, time - began);
        if (index !== lastFrame) {
          lastFrame = index;
          rigRoot.style.setProperty('background-position', `${index % clip!.columns * step}% ${Math.floor(index / clip!.columns) * step}%`);
        }
        fidgetFrame = requestAnimationFrame(draw);
      };
      draw(began);
    }).catch(() => { if (token === fidgetToken) { fidgetLoading = false; fidget.cancel(); render(); } });
  }, Math.max(0, due - now));
  return true;
}

function observeProactive(snapshot: UiSnapshot, level: Prefs['proactive_level']) {
  return proactive.tick({
    snapshot, nowMs: performance.now(), level, reduced: reducedMotion,
    docked: !!appPrefs?.docked || clickThrough || dragging || buttonId !== undefined || !pack,
    walking: !!roaming, speechSilent: appPrefs?.speech_mode === 'silent',
  });
}

function tickProactive() {
  const level = appPrefs?.proactive_level;
  if (!snapshot || !level || level === 'off' || menuClipActive || avatar?.rose.occupied || pendingRoam || approachSit || pageRoamCancellation || transitionPlaying || !roamListener?.unlisten) return;
  const intent = observeProactive(snapshot, level);
  if (!intent) return;
  if (intent.kind === 'invite') {
    speech.update({ type: 'invite.game' });
    return;
  }
  if (!walkAllowed()) return;
  const isApproach = intent.kind === 'approach';
  const request: PendingRoam = { ended: new Map<number, RoamEnded['reason']>(), present: true,
    completeOnArrival: isApproach && snapshot.state === 'completed', isApproach };
  pendingRoam = request;
  stopFidget();
  const cancelling = intent.kind === 'approach' ? approachCancellation : undefined;
  approachCancellation = undefined;
  const start = () => invoke<RoamStarted>('roam', { kind: intent.kind });
  const motion = pack?.motion;
  const walkClip = motion?.walk ? motion.clips[motion.walk] : undefined;
  const candidate = snapshot.state === 'idle' && walkClip && motion?.walk_transition
    ? motion.clips[motion.walk_transition] : undefined;
  const duration = candidate?.durations_ms.reduce((a, b) => a + b, 0) ?? 0;
  // shortcut: transitions under 2.5 s fit the 3 s native preparation lease; extend the lease for longer clips.
  const transition = candidate?.loop_mode === 'once' && duration > 0 && duration < 2500 ? candidate : undefined;
  let usedTransition = false;
  let cancelPreparation!: () => void;
  const preparationDecode = new AbortController();
  const cancelled = new Promise<null>(resolve => { cancelPreparation = () => { resolve(null); preparationDecode.abort(); }; });
  request.cancel = cancelPreparation;
  const begin = async (): Promise<RoamStarted | undefined> => {
    if (!transition) return start();
    const decoded = avatar ? true : await Promise.race([
      Promise.all([preload(transition.sheet, preparationDecode.signal), preload(walkClip!.sheet, preparationDecode.signal)]).then(() => true, () => false), cancelled,
    ]);
    if (decoded === null || pendingRoam !== request || !request.present || !walkAllowed()) return undefined;
    if (!decoded) return start();
    const prepared = await invoke<RoamStarted>('prepare_roam', { kind: intent.kind });
    if (pendingRoam !== request || !request.present || !walkAllowed()) {
      await invoke('cancel_roam', { generation: prepared.generation }).catch(() => {});
      return undefined;
    }
    const completed = await playWalkTransition(transition, prepared.facing, false);
    if (!completed || pendingRoam !== request || !request.present || !walkAllowed()) {
      await invoke('cancel_roam', { generation: prepared.generation }).catch(() => {});
      return undefined;
    }
    await invoke('start_prepared_roam', { generation: prepared.generation });
    usedTransition = true;
    return prepared;
  };
  request.done = (cancelling ? cancelling.then(ok => ok && pendingRoam === request && request.present && walkAllowed() ? begin() : undefined) : begin()).then(started => {
    if (pendingRoam !== request) {
      if (started) void invoke('cancel_roam', { generation: started.generation }).catch(() => {});
      return request.menuCancels ? started : undefined;
    }
    pendingRoam = undefined;
    if (started && !request.present && !request.menuCancels) void invoke('cancel_roam', { generation: started.generation }).catch(() => {});
    if (!started) return undefined;
    const reason = request.ended.get(started.generation);
    if (reason) {
      if (request.present) {
        roaming = { ...started, completeOnArrival: request.completeOnArrival, isApproach: request.isApproach, transition: usedTransition ? transition : undefined };
        onRoamEnded({ generation: started.generation, reason });
      }
      return started;
    }
    if (!usedTransition) stopWalkPresentation();
    const walk = { ...started, completeOnArrival: request.completeOnArrival, isApproach: request.isApproach, transition: usedTransition ? transition : undefined };
    roaming = walk;
    if (request.present && walkAllowed()) showWalk(walk);
    return started;
  }, () => {
    if (pendingRoam === request) { pendingRoam = undefined; stopWalkPresentation(); render(); }
    return undefined;
  }); // Rejection (e.g. native drag) creates no generation.
}

function showArrivalCompletion() {
  arrivalCompletionUntil = performance.now() + 2000;
  render();
}

function clearArrivalCompletion() {
  clearApproachSit();
  if (pendingRoam) pendingRoam.completeOnArrival = false;
  if (roaming) { roaming.completeOnArrival = false; roaming.pointerCancelled = false; }
  const hadReplay = arrivalCompletionUntil !== -Infinity;
  arrivalCompletionUntil = -Infinity;
  return hadReplay;
}

function onRoamEnded({ generation, reason }: RoamEnded) {
  if (roaming?.generation !== generation) {
    // A very short native walk can end before its invoke response reaches the webview.
    pendingRoam?.ended.set(generation, reason);
    return;
  }
  const { completeOnArrival, isApproach, pointerCancelled, transition, facing } = roaming;
  roaming = undefined;
  stopWalkPresentation();
  if (transition && snapshot?.state === 'idle' && walkAllowed() && !menuClipActive && !dragging && buttonId === undefined) {
    void playWalkTransition(transition, facing, true).then(completed => {
      if (!completed) return;
      stopWalkPresentation();
      if (completeOnArrival) showArrivalCompletion();
      else render();
    });
  } else {
    const sits = isApproach && snapshot?.state === 'idle' &&
      (reason === 'arrived' || (reason === 'cancelled' && pointerCancelled)) &&
      walkAllowed() && !dragging && !menuClipActive && buttonId === undefined;
    const motion = pack?.motion;
    const clip = !canvas && sits && motion?.walk_transition ? motion.clips[motion.walk_transition] : undefined;
    if (clip && !reducedMotion) approachSit = { clip, facing, loading: false, controller: new AbortController() };
    if (reason === 'arrived' && completeOnArrival) showArrivalCompletion();
    else render();
  }
}

async function listenForRoamEnd() {
  if (pageSuspended || roamListener) return;
  const registration: RoamListener = {};
  roamListener = registration;
  try {
    const unlisten = await listen<RoamEnded>('u2ac://roam-ended', ({ payload }) => {
      if (roamListener === registration) onRoamEnded(payload);
    });
    if (roamListener === registration) registration.unlisten = unlisten;
    else unlisten();
  } catch {
    if (roamListener === registration) roamListener = undefined;
  }
}

function visibleArt(): HTMLElement {
  return rig.visible() || document.documentElement.dataset.heldClip ? rigRoot : layers[active];
}

function stopRig() {
  clearTimeout(rigTimer);
  rigTimer = undefined;
  rigRunning = false;
}

function cancelRigDecode() {
  rigDecode?.abort();
  rigDecode = undefined;
  rigReady = undefined;
}

function clearRig() {
  cancelRigDecode();
  rig.hide();
  rig.clear();
  rigReady = undefined;
  retiringRig = false;
}

function rigPose(rigLayers: RigLayerView[], tMs = rigClock.elapsed()) {
  return evaluateRig(rigLayers, tMs, {
    mood: performance.now() < happyUntil ? 'happy' : 'calm', lookX, reduced: reducedMotion,
  }, Math.random, undefined, pack?.canvas.width);
}

function startRig(rigLayers: RigLayerView[]) {
  if (rigRunning || document.documentElement.dataset.walk === 'clip' || fidgetPlaying || document.documentElement.dataset.menuClip || document.documentElement.dataset.stateClip) return;
  rigRunning = true;
  const animate = !reducedMotion && rigLayers.some(({ role }) => role === 'body' || role === 'head' || role === 'tail');
  const draw = (maxStepMs?: number) => {
    if (!visibleWindow()) { stopRig(); return; }
    const frameStart = performance.now();
    const tMs = rigClock.elapsed(maxStepMs);
    rig.show(rigPose(rigLayers, tMs), reducedMotion);
    const delay = nextRigDelay(tMs, nextBlinkEdge(rigLayers, tMs), animate);
    if (delay !== null) {
      const wait = Math.max(0, Math.ceil(delay - (performance.now() - frameStart)));
      rigTimer = setTimeout(() => {
        rigTimer = undefined;
        // Cap only the delay beyond the scheduled wait, not the wait itself.
        draw(delay + 250);
      }, wait);
    }
  };
  draw();
}

function requestArtSwap(from: HTMLElement, to: HTMLElement, animation: string, land: () => void, request: number) {
  swapper.request(land, () => {
    from.className = 'anim-squash';
    syncBodyEffect(from);
  }, () => {
    if (generation !== request) return;
    to.className = 'anim-pop';
    syncBodyEffect(to);
    popTimer = setTimeout(() => { to.className = animation; syncBodyEffect(to); }, 180);
  });
}

function renderRig(rigLayers: RigLayerView[], current: HTMLElement, place: () => void, badgeKind: Parameters<typeof showBadge>[0], request: number) {
  if (rig.visible()) {
    startRig(rigLayers);
    releaseHeldClip();
    place();
    showBadge(badgeKind);
    return;
  }
  // Validate later variants as well as the actual images in the hidden rig.
  if (!rigReady) {
    rigDecode = new AbortController();
    const signal = rigDecode.signal;
    rigReady = Promise.all([
      withDecodeTimeout(rig.prepare(rigPose(rigLayers)), signal),
      ...rigLayers.flatMap(layer => Object.values(layer.variants)).map(asset => preload(asset, signal)),
    ]).then(() => true, () => false);
  }
  void rigReady.then(ready => {
    if (generation !== request) return;
    if (!ready) {
      clearRig();
      rigUnavailable = true;
      console.warn('Không tải được lớp ảnh chuyển động; dùng ảnh tĩnh');
      render();
      return;
    }
    const land = () => {
      if (generation !== request) return;
      place();
      rigRoot.className = '';
      rigRoot.style.setProperty('--tilt', `${tilt}deg`);
      startRig(rigLayers);
      if (current !== rigRoot) current.hidden = true;
      releaseHeldClip();
      status.hidden = true;
      showBadge(badgeKind);
      syncBodyEffect(rigRoot);
    };
    if (current.hidden) land();
    else requestArtSwap(current, rigRoot, '', land, request);
  });
}

function cancelStaticDecode() {
  staticDecode?.controller.abort();
  staticDecode = undefined;
  layerDecodes = new WeakMap();
}

function render() {
  const canFidget = syncFidget();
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
  let pose: ReturnType<typeof director.pick>;
  if (pack && visibleWindow() && snapshot) {
    if (performance.now() < arrivalCompletionUntil) {
      pose = { ...resolvePose({ ...snapshot, state: 'completed' }, pack, { reducedMotion }), reason: 'state', inset: 0, dock: null, growthPose: undefined };
    } else pose = director.pick(now, reducedMotion);
  }
  const clipState = !canvas && pose && !dragging && !roaming && !pendingRoam && !menuClipActive && !fidgetPlaying && usesClip(pack, pose, reducedMotion)
    ? pose.state : undefined;
  syncStateClip(clipState ? pack?.motion?.state_clips[clipState] : undefined, clipState);
  const growthSwap = awaitingGrowthPose && pose?.growthPose
    ? JSON.stringify([pose.growthPose, pose.asset, pose.animation, pose.settle, pose.badge]) : undefined;
  // A tick must not restart an in-flight decode of the same celebration.
  if (growthSwap && pendingGrowthSwap === growthSwap) return;
  pendingGrowthSwap = growthSwap;
  const request = ++generation;
  swapper.cancel();
  clearTimeout(popTimer);
  const current = visibleArt();
  if (/^anim-(squash|pop)\b/.test(current.className)) {
    current.className = current === rigRoot ? '' : currentAnimation;
    syncBodyEffect(current);
  }
  if (!visibleWindow() || !snapshot) { cancelStaticDecode(); return; }
  const modeText = modeLabel(snapshot.source, snapshot.state, scale);
  const hideGlow = !showBusyGlow(snapshot.source, snapshot.state);
  if (glow.hidden !== hideGlow) glow.hidden = hideGlow;
  if (mode.textContent !== modeText) {
    mode.textContent = modeText;
    mode.hidden = !modeText;
  }
  if (!pose) { cancelStaticDecode(); return; }
  if (staticDecode && staticDecode.asset !== pose.asset) cancelStaticDecode();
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
  if (canvas) {
    place();
    showBadge(pose.state === 'waiting' || pose.state === 'error' || pose.state === 'disconnected' ? pose.state : pose.badge);
    const rose = avatar?.rose;
    rose?.sync(pose.state, reducedMotion, pose.dock, pose.idleShow, canFidget);
    if (growthSwap && rose) {
      if (!rose.occupied) rose.gesture(pose.growthPose === 'game_lose' ? 'belly' : 'praise');
      finishGrowthSwap(true);
    } else if (growthSwap) pendingGrowthSwap = undefined;
    return;
  }
  if (approachSit && snapshot.state === 'idle' && performance.now() >= arrivalCompletionUntil &&
      (!usesRig(pack, pose, reducedMotion) || retiringRig || rigUnavailable)) clearApproachSit();
  if (approachSit && snapshot.state === 'idle' && usesRig(pack, pose, reducedMotion) && !retiringRig && !rigUnavailable && !dragging && !menuClipActive && buttonId === undefined) {
    const sit = approachSit;
    if (!sit.loading) {
      sit.loading = true;
      void preload(sit.clip.sheet, sit.controller.signal).then(() => {
        if (approachSit !== sit) return;
        const nextPose = director.pick(new Date(), reducedMotion);
        if (!snapshot || snapshot.state !== 'idle' || !visibleWindow() || !nextPose || !usesRig(pack, nextPose, reducedMotion) || !walkAllowed() || dragging || menuClipActive || buttonId !== undefined) {
          clearApproachSit();
          render();
          return;
        }
        clearApproachSit();
        void playWalkTransition(sit.clip, sit.facing, true).then(completed => {
          if (!completed) return;
          stopWalkPresentation();
          render();
        });
      }).catch(() => { if (approachSit === sit) { clearApproachSit(); render(); } });
    }
    place();
    showBadge(pose.badge);
    return;
  }
  if (clipState && !stateClipFailed && !document.documentElement.dataset.stateClip && !current.hidden) {
    place();
    showBadge(pose.badge);
    return;
  }
  const rigLayers = pack?.motion?.rig?.layers;
  const walkingWithRig = document.documentElement.dataset.walk === 'rig-bob' && !growthSwap;
  if (rigLayers?.length && !retiringRig && !rigUnavailable && (walkingWithRig || usesRig(pack, pose, reducedMotion))) {
    cancelStaticDecode();
    renderRig(rigLayers, current, place, pose.badge, request);
    return;
  }
  // Freeze the last rig frame until the decoded static pose lands, avoiding an empty frame.
  cancelRigDecode();
  stopRig();
  const attention = pose.state === 'waiting' || pose.state === 'error' || pose.state === 'disconnected' ? pose.state : null;
  const settle = pose.settle && pose.animation !== 'none' ? ' anim-settle' : '';
  const animation = `anim-${pose.animation}${settle}`;
  const visible = layers[active];
  if (current === visible && visible.getAttribute('src') === pose.asset && !visible.hidden) {
    cancelStaticDecode();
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
  staticDecode ??= { asset: pose.asset, controller: new AbortController() };
  const signal = staticDecode.controller.signal;
  void preload(pose.asset, signal).catch(() => {}).then(async () => {
    if (generation !== request) return;
    if (next.getAttribute('src') !== pose.asset) {
      layerDecodes.delete(next);
      next.src = pose.asset;
    }
    await decodeLayer(next, pose.asset, signal);
    if (generation !== request) return;
    const land = () => {
      if (generation !== request) return;
      place();
      next.className = animation;
      currentAnimation = animation;
      next.hidden = false;
      releaseHeldClip();
      if (current === rigRoot) clearRig();
      else visible.hidden = true;
      showBadge(pose.badge);
      status.hidden = true;
      active = 1 - active;
      syncBodyEffect(next);
      finishGrowthSwap(true);
    };
    if (attention) { land(); return; }
    requestArtSwap(current, next, animation, land, request);
  }).catch(() => {
    if (generation !== request) return;
    swapper.cancel();
    showBadge(attention ?? 'error');
    const message = 'Không hiển thị được ảnh nhân vật';
    showStatus(message);
    finishGrowthSwap(false);
    console.error(message);
  });
}

function showBadge(kind: keyof typeof badgeText | null) {
  if (badge.hidden ? !kind : badge.dataset.kind === kind) return;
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
  if (next.state === 'completed' && previous?.state !== 'completed') happyUntil = performance.now() + 10_000;
  if (next.source === 'live' && liveState !== next.state) {
    liveState = next.state;
    live.textContent = stateLabels[next.state];
  }
  snapshot = next;
  syncFidget();
  const approachEdge = (previous?.state !== next.state && (next.state === 'waiting' || next.state === 'completed')) ||
    (previous !== undefined && next.pending_approvals > previous.pending_approvals);
  if (approachEdge) {
    // Stop the old walk even if the director or native pathfinder declines an approach.
    approachCancellation = roaming || pendingRoam ? invoke('cancel_roam').then(() => true, () => false) : undefined;
  }
  if (!walkAllowed() || approachEdge) suppressWalkPresentation();
  if (next.source !== 'live' || speechBlocked(next) || showBusyGlow(next.source, next.state)) clearArrivalCompletion();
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
  speech.watchMotion();
  await listen<UiSnapshot>('u2ac://snapshot', ({ payload }) => update(payload));
  await listen('u2ac://keyboard-focus', focusAvatar);
  await listen<number>('u2ac://bubble-hidden', ({ payload }) => speech.stopVoice(payload));
  void listenForRoamEnd();
  await watchPrefs((prefs) => {
    const previousLevel = appPrefs?.proactive_level;
    appPrefs = prefs;
    if (snapshot && previousLevel !== 'off' && prefs.proactive_level === 'off') observeProactive(snapshot, 'off');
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
    if (scale !== prefs.scale) stopRig();
    scale = prefs.scale;
    clickThrough = prefs.click_through;
    if (clickThrough) cancelNativeDrag();
    director.setDock(prefs.docked);
    speech.setPrefs({ mode: prefs.speech_mode, address: prefs.speech_address });
    updateMotion();
  });
  await watchPack((result) => {
    stopStateClip();
    stopMenuClip(false);
    stopFidget(false);
    suppressWalkPresentation();
    discardGrowth();
    stopRig();
    rigClock.reset();
    // Keep the outgoing frame until the replacement static pose has decoded.
    if (rig.visible()) retiringRig = true;
    else if (rigReady) clearRig();
    rigUnavailable = false;
    lookX = null;
    cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
    pack = 'states' in result ? result : undefined;
    switchAvatar('states' in result && result.selectable === true);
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
  await listen<{ x: number; y: number }>('tauri://move', ({ payload }) => onWindowMove(payload.x));
  await listen<{ id: number; flung: boolean }>('u2ac://drag-released', ({ payload }) => {
    if (payload.id === nativeDrag?.id) setDragging(false);
  });
  await listen<number>('u2ac://drag-cancelled', ({ payload }) => {
    if (payload === nativeDrag?.id || payload === buttonId) cancelNativeDrag();
  });
  await listen<string>('u2ac://pose-menu', ({ payload }) => {
    preparePoseMenu();
    const [x, y] = menuOrigin;
    menuOrigin = [0.5, 0.5];
    if (payload === 'praise') happyUntil = performance.now() + 10_000;
    showReaction(director.menu(payload, Date.now()), x, y);
    const item = pack?.interactions.menu.find(({ id }) => id === payload);
    if (avatar) {
      avatar.rose.menu(payload);
      if (!item) return;
    } else if (!canvas && item?.clip) playMenuClip(item.clip);
    const action = item?.growth;
    if (action && acceptsGrowthInput()) reportGrowth(`menu.${action}`);
    speech.update({ type: 'menu', id: payload });
    render();
  });
  update(await invoke<UiSnapshot>('get_snapshot'));
  void watchGrowth(updateGrowth).catch(() => {});
}

// The existing visible pose tick also advances speech and polls for user presence.
let ticker: ReturnType<typeof setInterval> | undefined;
let pageSuspended = false;
function visibleWindow() { return avatarVisible && !document.hidden && !pageSuspended; }
function syncVisibility() {
  const visible = visibleWindow();
  document.documentElement.classList.toggle('hidden-window', !visible);
  clearInterval(ticker);
  ticker = visible ? setInterval(() => { speech.tick(); tickProactive(); render(); }, 1000) : undefined;
  speech.update();
  if (!visible) {
    avatar?.rose.hide();
    stopStateClip();
    pointerInside = false;
    stopMenuClip(false);
    stopFidget();
    suppressWalkPresentation();
    releaseHeldClip();
    stopRig();
    rigClock.reset();
    lookX = null;
    cancelNativeDrag();
    director.clearKeyword();
    clearEffects();
  }
  render();
}

document.addEventListener('visibilitychange', syncVisibility);
globalThis.addEventListener?.('pagehide', () => {
  pageSuspended = true;
  for (const cancel of decodeCancellations) cancel();
  cache = new LruCache<Promise<HTMLImageElement> | undefined>(2);
  cancelStaticDecode();
  cancelRigDecode();
  if (pendingRoam || roaming) {
    const cancellation = invoke<void>('cancel_roam').catch(() => {});
    pageRoamCancellation = cancellation;
    void cancellation.finally(() => { if (pageRoamCancellation === cancellation) pageRoamCancellation = undefined; });
  }
  suppressWalkPresentation();
  const registration = roamListener;
  roamListener = undefined;
  registration?.unlisten?.();
  pendingRoam = undefined;
  roaming = undefined;
  approachCancellation = undefined;
  arrivalCompletionUntil = -Infinity;
  syncVisibility();
  speech.stopVoice();
});
globalThis.addEventListener?.('pageshow', (event) => {
  if (!event.persisted) return;
  rigClock.reset();
  pageSuspended = false;
  void listenForRoamEnd();
  syncVisibility();
});
document.documentElement.classList.toggle('hidden-window', !visibleWindow());
systemMotion?.addEventListener('change', updateMotion);
// WebKitGTK keeps stale pixels in transparent areas (docs/upstream/webkitgtk-transparent-ghost.md);
// an opaque backdrop is repainted on every swap, so no ghost can show through it.
document.documentElement.classList.toggle('opaque-backdrop', /Linux/.test(navigator.userAgent));

// Wait for motion before dragging so a stationary press still emits a click.
let press: [number, number] | undefined;
let buttonId: number | undefined;
let buttonDown: Promise<void> | undefined;
let buttonEdge: Promise<void> | undefined;
let dragged = false;
let menuOrigin: [number, number] = [0.5, 0.5];

function touchProactive() {
  stopFidget();
  proactive.touched(performance.now());
  if (clearArrivalCompletion()) render();
}

document.addEventListener('pointerdown', (event) => {
  if (event.button !== 0 || event.isPrimary === false || event.isTrusted === false || clickThrough || !visibleWindow()) return;
  stopMenuClip();
  touchProactive();
  // Invalidate queued native work immediately, not after crossing the drag threshold.
  if (dragging) cancelNativeDrag();
  buttonId = dragId = (dragId + 1) >>> 0;
  buttonDown = sendButtonEdge(buttonId, true);
  press = [event.screenX, event.screenY];
  syncFidget();
  dragged = false;
});
document.addEventListener('pointerenter', (event) => {
  if (event.target !== document.documentElement || event.isTrusted === false || clickThrough || !visibleWindow()) return;
  pointerInside = true;
  touchProactive();
  if (roaming?.isApproach) roaming.pointerCancelled = true;
  if (pendingRoam || transitionPlaying) { suppressWalkPresentation(); render(); }
  void invoke('cancel_roam').catch(() => {});
}, true);
document.addEventListener('pointerleave', (event) => {
  if (event.target === document.documentElement) { pointerInside = false; lookX = null; avatar?.rose.look(0, 0); syncFidget(); }
}, true);
document.addEventListener('pointermove', (event) => {
  if (event.isPrimary === false || event.isTrusted === false) return;
  if (pack?.motion?.rig) lookX = Math.max(-1, Math.min(1, 2 * event.clientX / innerWidth - 1));
  if (!(event.buttons & 1)) {
    if (avatar && !clickThrough) avatar.rose.look(2 * event.clientX / innerWidth - 1, 1 - 2 * event.clientY / innerHeight);
    releasePress();
    return;
  }
  if (press && buttonId !== undefined && buttonDown && Math.hypot(event.screenX - press[0], event.screenY - press[1]) >= 4) {
    press = undefined;
    dragged = true;
    const id = buttonId;
    lastStartedDragId = id;
    clearNativeDrag();
    const drag: NativeDrag = {
      id, revision: speech.revision(),
      start: buttonDown.then(() => {
        if (buttonId !== id || nativeDrag !== drag) throw new Error('drag superseded');
        return invoke('start_drag', { id });
      }),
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
  if (event.button !== 0 || event.isPrimary === false || event.isTrusted === false) return;
  releasePress();
});
document.addEventListener('pointercancel', cancelPress);
document.addEventListener('click', (event) => {
  if (dragged || event.button > 0 || event.isTrusted === false) return;
  stopMenuClip();
  stopFidget();
  // The square canvas fills the square window (object-fit: contain).
  const x = event.clientX / innerWidth, y = event.clientY / innerHeight;
  if (avatar?.rose.interactive) avatar.rose.respond(x, y);
  else pat(x, y);
});

function focusAvatar() {
  if (keyboardMode) document.body.focus({ preventScroll: true });
}

globalThis.addEventListener?.('focus', focusAvatar);
document.addEventListener('keydown', (event) => {
  if (event.isTrusted === false) return;
  stopMenuClip();
  if (!keyboardMode) { stopFidget(); return; }
  touchProactive();
  const action = keyAction(event);
  // A GTK popup may leave focus on the webview, but no longer on its body.
  if (!action || (action.type !== 'release' && !document.body.matches(':focus'))) return;
  if (action.type === 'pat' && (clickThrough || !visibleWindow() || event.repeat)) {
    event.preventDefault();
    return;
  }
  event.preventDefault();
  switch (action.type) {
    case 'pat':
      if (avatar?.rose.interactive) avatar.rose.respond();
      else pat(0.5, 0.5);
      break;
    case 'nudge':
      // A keyboard move is not a native drag/drop.
      cancelNativeDrag();
      void invoke('nudge_window', { dx: action.dx, dy: action.dy }).catch(() => {});
      break;
    case 'menu':
      menuOrigin = [0.5, 0.5];
      openPoseMenu();
      break;
    case 'release':
      avatar?.rose.cancelAction();
      document.body.blur();
      void invoke('release_focus').catch(() => {});
      break;
  }
});

function preparePoseMenu() {
  avatar?.rose.cancelAction();
  stopMenuClip();
  stopFidget();
  const stopped = transitionPlaying;
  if (stopped) suppressWalkPresentation();
  if (clearArrivalCompletion() || stopped) render();
}

function openPoseMenu() {
  preparePoseMenu();
  if (avatar && !reducedMotion && snapshot?.state === 'idle') {
    void invoke('show_pose_menu', { rose3d: true }).catch(() => {});
  } else void invoke('show_pose_menu').catch(() => {});
}

function pat(x: number, y: number) {
  const interrupted = clearArrivalCompletion();
  if (speech.takeInvite()) {
    if (interrupted) render();
    void invoke('open_games').catch(() => {});
    return;
  }
  void invoke('report_click').catch(() => {});
  const reaction = director.click(x, y, Date.now());
  showReaction(reaction, x, y);
  const zone = pack && zoneAt(pack.interactions.zones, x, y);
  const burst = director.takeBurst();
  if (avatar) {
    const zoneId = zone?.id;
    avatar.rose.gesture(burst ? 'burst' : reaction?.kind === 'busy' ? 'head'
      : zoneId === 'belly' || zoneId === 'tail' ? zoneId : 'head');
  }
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
  openPoseMenu();
});
globalThis.addEventListener?.('blur', cancelPress);

function sendButtonEdge(id: number, pressed: boolean) {
  const send = () => invoke<void>('drag_button', { id, pressed });
  // Tauri's fetch-based IPC is asynchronous; deliver edges in DOM order.
  const edge = buttonEdge ? buttonEdge.then(send, send) : send();
  buttonEdge = edge;
  const settled = () => {
    if (buttonEdge !== edge) return;
    buttonEdge = undefined;
    advanceDrop();
  };
  void edge.then(settled, settled);
  return edge;
}

function releasePress() {
  if (buttonId !== undefined) sendButtonEdge(buttonId, false);
  buttonId = undefined;
  buttonDown = undefined;
  press = undefined;
  advanceDrop();
  syncFidget();
}

function cancelPress() {
  if (!press) return; // An active native drag still tracks its own release.
  // Losing the stream doesn't prove release; discard the blocked drop instead of snapping.
  press = undefined;
  clearNativeDrag();
  syncFidget();
}

function cancelNativeDrag() {
  buttonId = undefined;
  buttonDown = undefined;
  press = undefined;
  clearNativeDrag();
  setDragging(false);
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
  avatar?.rose.gesture(on ? 'drag' : 'drop');
  if (on) { suppressWalkPresentation(); clearArrivalCompletion(); }
  else {
    lastMove = undefined;
    clearTimeout(tiltIdle);
    setTilt(0);
    if (nativeDrag && !nativeDrag.drop) queueDrop(nativeDrag);
  }
  render();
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
  if (!drag) return;
  if (!visibleWindow() || clickThrough) {
    cancelNativeDrag();
    return;
  }
  if (press || buttonEdge) return; // Native must see button-up before docking.
  if (drag.drop === 'ready-to-hop' && !reducedMotion && !visibleArt().hidden) {
    playBodyEffect('hop-soft');
    drag.drop = 'hopping';
    dragTimer = setTimeout(() => finishHop(drag), HOP_FALLBACK_MS);
    return;
  }
  if (drag.drop === 'ready-to-hop' || drag.drop === 'ready-to-dock') {
    clearNativeDrag(); // Consume before invoking: a snap can itself emit move events.
    void invoke<Position | null>('dock_on_drop', { id: drag.id }).catch((error) => error === 'drop-cancelled' ? undefined : null).then((target) => {
      if (target === undefined || !visibleWindow() || clickThrough) return;
      if (target) reportDragGrowth(drag, 'dock');
      if (drag.id === lastStartedDragId && drag.revision === speech.revision()) {
        speech.update({ type: target ? 'dock.enter' : 'drag.drop' });
      }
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

function onWindowMove(x: number) {
  if (!dragging || reducedMotion || !visibleWindow()) return;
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
  if (canvas) canvas.style.setProperty('--tilt', `${tilt}deg`);
  if (pack?.motion?.rig) rigRoot.style.setProperty('--tilt', `${tilt}deg`);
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
let bodyEffect: { name: BodyAnimation; time: number; layer?: HTMLElement } | undefined;

function clearBodyEffect() {
  bodyEffect?.layer?.classList.remove('body-effect', `anim-${bodyEffect.name}`);
  bodyEffect = undefined;
}

function playBodyEffect(name: BodyAnimation) {
  if (reducedMotion || !visibleWindow()) return;
  const layer = visibleArt();
  const restart = layer.classList.contains(`anim-${name}`);
  clearBodyEffect();
  if (restart) {
    layer.classList.remove(`anim-${name}`);
    void layer.offsetWidth;
  }
  bodyEffect = { name, time: performance.now() };
  syncBodyEffect(layer);
}

function syncBodyEffect(layer: HTMLElement) {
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
  const reduced = prefersReducedMotion || (systemMotion?.matches ?? false);
  if (reduced !== reducedMotion) stopRig();
  reducedMotion = reduced;
  if (reducedMotion) stopMenuClip();
  document.documentElement.classList.toggle('reduced-motion', reducedMotion);
  if (!walkAllowed()) suppressWalkPresentation();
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
  let inviteUntil = -Infinity;
  let inviteRevision = 0;

  function inviteAllowed() {
    return !!snapshot && growthIsSafe() && !showBusyGlow(snapshot.source, snapshot.state);
  }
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
      avatar?.rose.stopSpeaking();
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
    inviteUntil = -Infinity;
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
    if (desiredMotion === undefined || motionReady || motionInFlight) return;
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
    const invite = offer.key === 'invite.game';
    if (!growthIsSafe() || !cueEnabled(offer.key) || (invite && !inviteAllowed())) {
      selector.settle(offer.offerId, null);
      return;
    }
    const requested = revision;
    const inviteRequested = inviteRevision;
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
    const displayedAt = ack?.displayed === true ? performance.now() : null;
    const settled = requested === revision && growthIsSafe() && selector.settle(offer.offerId, displayedAt);
    if (settled && (!invite || (inviteRequested === inviteRevision && inviteAllowed()))) {
      if (invite && displayedAt !== null) inviteUntil = displayedAt + 20_000;
      stopVoice(); // A replacement needs to stop the previous line even if the new one has no clip.
      const clap = offer.key === 'menu.praise' && offer.text.includes('vỗ tay bé xíu');
      if (ack?.voiceAuthorized === true && voiceCurrent && offer.audioUrl && voiceAllowed()) {
        voicePlayer ??= createVoicePlayer(new Audio(), () => console.error('Không phát được giọng đọc Rose'));
        playingVoiceId = voiceId;
        const url = offer.audioUrl;
        voicePlayer.start(url, appPrefs?.voice_volume ?? 60, audio => avatar?.speaking(audio, url, clap));
      } else if (clap && (voiceId === undefined || voiceCurrent)) avatar?.rose.clapAfterPraise();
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

  function update(eventInput?: SpeechEvent, idleSampleMs?: number | null, hungryTick = false, cue?: ExtendedSpeechKey) {
    let event = eventInput;
    if (!voiceAllowed()) stopVoice();
    if (!inviteAllowed()) {
      if (queued?.type === 'invite.game') queued = undefined;
      if (event?.type === 'invite.game') event = undefined;
      ++inviteRevision;
      inviteUntil = -Infinity;
    }
    if (inFlightKey && !cueEnabled(inFlightKey) && active) invalidate();
    const snap = snapshot && speechSnapshot(snapshot);
    if (!snap || !canPresentGrowth(snap, visibleWindow(), clickThrough)) {
      if (active) invalidate();
      return;
    }
    if (pack?.dialogue) active = true;
    const nowMs = performance.now();
    if (active && idleSampleMs === undefined) probe(nowMs);
    const blocked = showInFlight || !motionReady;
    // An invite is one attempt, not a line to replay when the overlay becomes free.
    if (event?.type === 'invite.game' && (blocked || queued || readyBursts.length)) return;
    if (event) queued = event;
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
    takeInvite() {
      const open = performance.now() < inviteUntil && inviteAllowed();
      inviteUntil = -Infinity;
      return open;
    },
    watchMotion,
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
