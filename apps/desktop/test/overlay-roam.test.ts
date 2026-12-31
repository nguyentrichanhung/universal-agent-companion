import { afterEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { MotionView, PackView, UiSnapshot } from '@u2ac/character-engine';
import view from '../../../fixtures/golden/pack-view.test-pack.json';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const base = view as PackView;
const motion: MotionView = { rig: null, clips: {}, idle_rig: false, walk: null, state_clips: {} };
const walkPack: PackView = { ...base, motion: {
  ...motion, walk: 'walk', clips: { walk: {
    sheet: 'walk.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [],
  } },
} };

let tick: () => void;
let hidePage: (() => void) | undefined;
afterEach(() => {
  hidePage?.();
  hidePage = undefined;
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
  vi.doUnmock('../src/rose3d/avatar');
  vi.resetModules();
});

async function setup(pack = base, firstRoamListen?: Promise<void>, speechMode = 'silent', decode?: (src: string) => Promise<void>) {
  const listeners = new Map<string, (event: { payload: unknown }) => void>();
  const emit = (event: string, payload: unknown) => listeners.get(`u2ac://${event}`)?.({ payload });
  const snapshot: UiSnapshot = {
    schema_version: '1.0', state: 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  const prefs = { proactive_level: 'strong', speech_mode: speechMode, reduced_motion: false };
  const element = () => ({
    src: '', hidden: true, dataset: {}, after: vi.fn(), remove: vi.fn(), className: '',
    classList: { toggle: vi.fn(), add: vi.fn(), remove: vi.fn() },
    style: { setProperty: vi.fn(), removeProperty: vi.fn() },
    getAttribute() { return this.src; }, decode: async () => {}, setAttribute() {}, replaceChildren() {},
  });
  const root = element();
  const rig = { ...element(), clientWidth: 512, append: vi.fn(), ownerDocument: { createElement: element } };
  const badge = element();
  const layers = [element(), element()];
  const nodes = new Map([['#rig', rig], ['#badge', badge]]);
  const images: { src: string; decode: () => Promise<void> }[] = [];
  vi.stubGlobal('Image', class {
    src = '';
    decode = vi.fn(async () => { await decode?.(this.src); });
    constructor() { images.push(this); }
  });
  type InputEvent = { target: unknown; isTrusted: boolean } & Partial<PointerEvent>;
  const domListeners = new Map<string, (event: InputEvent) => void>();
  vi.stubGlobal('document', {
    documentElement: root, createElement: element,
    addEventListener: (name: string, callback: (event: InputEvent) => void) => domListeners.set(name, callback),
    querySelectorAll: () => layers,
    querySelector: (id: string) => {
      if (!nodes.has(id)) nodes.set(id, element());
      return nodes.get(id);
    },
  });
  vi.stubGlobal('setInterval', (fn: () => void) => { tick = fn; });
  vi.stubGlobal('requestAnimationFrame', vi.fn(() => 42));
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  const pageEvents = new Map<string, (event: { persisted: boolean }) => void>();
  vi.stubGlobal('addEventListener', (name: string, callback: (event: { persisted: boolean }) => void) => pageEvents.set(name, callback));
  const unlistenRoam = vi.fn();
  const listenRoam = vi.fn().mockImplementationOnce(() => firstRoamListen);
  vi.mocked(listen).mockImplementation(async (name, callback) => {
    const handler = callback as (event: { payload: unknown }) => void;
    if (name === 'u2ac://roam-ended') await listenRoam();
    listeners.set(name, handler);
    return () => {
      if (name === 'u2ac://roam-ended') unlistenRoam();
      if (listeners.get(name) === handler) listeners.delete(name);
    };
  });
  const roam = vi.fn<() => Promise<{ generation: number; facing: 'left'; duration_ms: number }>>();
  const showBubble = vi.fn<() => Promise<{ displayed: boolean }>>();
  vi.mocked(invoke).mockImplementation(async (name) => {
    if (name === 'roam') return roam();
    if (name === 'show_bubble') return showBubble();
    if (name === 'get_pack_view') return pack;
    if (name === 'get_prefs') return prefs;
    if (name === 'get_snapshot') return snapshot;
    if (name === 'get_avatar_visible') return true;
    if (name === 'get_user_idle_ms') return 'unknown';
  });
  const { ProactiveDirector } = await import('@u2ac/character-engine');
  const director = vi.spyOn(ProactiveDirector.prototype, 'tick');
  await import('../src/overlay');
  hidePage = () => pageEvents.get('pagehide')?.({ persisted: false });
  if (!firstRoamListen) await vi.waitFor(() => expect(!rig.hidden || layers.some(layer => !layer.hidden)).toBe(true));
  return { emit, roam, showBubble, root, rig, layers, badge, snapshot, prefs, director, domListeners, pageEvents, listenRoam, unlistenRoam, images };
}

it('plays two fidget loops and interrupts on interaction and ineligibility', async () => {
  vi.spyOn(Math, 'random').mockReturnValue(0);
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const realTimeout = globalThis.setTimeout;
  let trigger: (() => void) | undefined;
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 40000) trigger = fn;
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  const fidgetPack: PackView = { ...base, motion: { ...motion, fidget: 'fidget', clips: {
    fidget: { sheet: 'fidget.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] },
  } } };
  const { root, domListeners, emit, snapshot, images } = await setup(fidgetPack);
  expect(trigger).toBeDefined();
  time.mockReturnValue(41000);
  trigger!();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('fidget', 'clip'));
  const raf = vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0];
  raf(41400);
  expect(root.dataset).not.toHaveProperty('fidget');
  time.mockReturnValue(81000);
  trigger!();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('fidget', 'clip'));
  expect(images.filter(image => image.src === 'fidget.png')).toHaveLength(1);
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  expect(root.dataset).not.toHaveProperty('fidget');
  domListeners.get('pointerleave')!({ target: root, isTrusted: true });
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  trigger!();
  await Promise.resolve();
  expect(root.dataset).not.toHaveProperty('fidget');
});

const fidgetPack: PackView = { ...base, motion: { ...motion, fidget: 'fidget', clips: {
  fidget: { sheet: 'fidget.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] },
} } };

it.each(['pointercancel', 'blur'] as const)('reschedules fidget after a cancelled press via %s', async event => {
  const { FidgetScheduler } = await import('@u2ac/character-engine');
  const schedule = vi.spyOn(FidgetScheduler.prototype, 'schedule');
  const { root, domListeners, pageEvents } = await setup(fidgetPack);
  domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
  schedule.mockClear();
  if (event === 'blur') pageEvents.get('blur')!({ persisted: false });
  else domListeners.get(event)!({ target: root, isTrusted: true });
  tick();
  expect(schedule).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalledWith('drag_button', expect.objectContaining({ pressed: false }));
});

it.each(['avatar', 'document', 'pagehide'] as const)('forgets stale hover after %s and resumes scheduling', async mode => {
  const { FidgetScheduler } = await import('@u2ac/character-engine');
  const schedule = vi.spyOn(FidgetScheduler.prototype, 'schedule');
  const { root, domListeners, pageEvents, emit } = await setup(fidgetPack);
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  if (mode === 'avatar') { emit('avatar-visible', false); emit('avatar-visible', true); }
  else if (mode === 'document') {
    Object.defineProperty(document, 'hidden', { value: true, configurable: true });
    domListeners.get('visibilitychange')!({ target: root, isTrusted: true });
    Object.defineProperty(document, 'hidden', { value: false, configurable: true });
    domListeners.get('visibilitychange')!({ target: root, isTrusted: true });
  } else { pageEvents.get('pagehide')!({ persisted: true }); pageEvents.get('pageshow')!({ persisted: true }); }
  expect(schedule).toHaveBeenCalledTimes(2);
});

it('does not touch proactive scheduling for keys with keyboard mode off', async () => {
  vi.spyOn(Math, 'random').mockReturnValue(0);
  const realTimeout = globalThis.setTimeout;
  let trigger: (() => void) | undefined;
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 40000) trigger = fn;
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  const { ProactiveDirector } = await import('@u2ac/character-engine');
  const touched = vi.spyOn(ProactiveDirector.prototype, 'touched');
  const { root, domListeners } = await setup(fidgetPack);
  trigger!();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('fidget', 'clip'));
  domListeners.get('keydown')!({ target: root, isTrusted: true });
  expect(root.dataset).not.toHaveProperty('fidget');
  expect(touched).not.toHaveBeenCalled();
});

const started = (generation: number) => ({ generation, facing: 'left' as const, duration_ms: 1000 });

it.each([
  { displayed: true, delay: 19_999, opens: true },
  { displayed: true, delay: 20_000, opens: false },
  { displayed: false, delay: 1, opens: false },
  { displayed: true, delay: 1, opens: false, busy: 'before-ack' },
  { displayed: true, delay: 1, opens: false, busy: 'at-click' },
  { displayed: true, delay: 1, opens: false, busy: 'before-recovery' },
])('opens Games only for a current displayed invite ($displayed, $delay ms, $busy)', async ({ displayed, delay, opens, busy }) => {
  vi.spyOn(Date.prototype, 'getHours').mockReturnValue(12);
  const pack: PackView = { ...base, dialogue: {
    schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] },
    lines: { 'invite.game': [{ text: 'Chơi với em một ván không?' }] },
  } };
  const { director, showBubble, domListeners, root, emit, snapshot } = await setup(pack, undefined, 'quiet');
  const work = () => emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  const recover = () => emit('snapshot', { ...snapshot, seq: 3 });
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  let ack!: (value: { displayed: boolean }) => void;
  showBubble.mockImplementationOnce(() => new Promise(resolve => { ack = resolve; }));
  director.mockReturnValueOnce({ kind: 'invite' });
  vi.mocked(invoke).mockClear();
  tick();
  expect(showBubble).toHaveBeenCalledOnce();
  const click = () => domListeners.get('click')!({ target: root, isTrusted: true });
  vi.stubGlobal('innerWidth', 512);
  vi.stubGlobal('innerHeight', 512);
  click();
  expect(invoke).toHaveBeenCalledWith('report_click');
  expect(invoke).not.toHaveBeenCalledWith('open_games');

  time.mockReturnValue(2000);
  if (busy === 'before-ack') { work(); recover(); }
  ack({ displayed });
  await new Promise(resolve => setTimeout(resolve, 0));
  if (busy === 'at-click' || busy === 'before-recovery') work();
  if (busy === 'before-recovery') recover();
  expect(invoke).not.toHaveBeenCalledWith('open_games');
  time.mockReturnValue(2000 + delay);
  vi.mocked(invoke).mockClear();
  click();
  expect(invoke).toHaveBeenCalledWith(opens ? 'open_games' : 'report_click');
  expect(invoke).not.toHaveBeenCalledWith(opens ? 'report_click' : 'open_games');
  if (opens) {
    click();
    expect(vi.mocked(invoke).mock.calls.filter(([name]) => name === 'open_games')).toHaveLength(1);
    expect(invoke).toHaveBeenCalledWith('report_click');
  }
});

it('cancels a roam when the pointer enters Rose, not a descendant', async () => {
  const { domListeners, root, rig } = await setup();
  const enter = domListeners.get('pointerenter')!;
  vi.mocked(invoke).mockClear();
  enter({ target: rig, isTrusted: true });
  enter({ target: root, isTrusted: false });
  expect(invoke).not.toHaveBeenCalled();
  enter({ target: root, isTrusted: true });
  expect(invoke).toHaveBeenCalledExactlyOnceWith('cancel_roam');
});

it('selects clip, rig bob or static bob and always falls back for reduced motion', async () => {
  await setup();
  const { walkPresentation } = await import('../src/overlay');
  const rigPack: PackView = { ...base, motion: { ...motion, rig: { layers: [] } } };
  expect(walkPresentation(walkPack, false)).toBe('clip');
  expect(walkPresentation(rigPack, false)).toBe('rig-bob');
  expect(walkPresentation(base, false)).toBe('static-bob');
  expect(walkPresentation(undefined, false)).toBe('static-bob');
  for (const pack of [walkPack, rigPack, base]) expect(walkPresentation(pack, true)).toBe('static-bob');
});

it('lets approach replace the current roam without letting a stale end clear the new walk', async () => {
  const { emit, roam, root, badge, snapshot, director } = await setup();
  tick(); // Establish the initial state before testing a real director edge.
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1)).mockResolvedValueOnce(started(2));
  tick();
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'static-bob' }));
  expect(root.style.setProperty).toHaveBeenCalledWith('--walk-facing', '-1');
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  tick();
  expect(invoke).toHaveBeenCalledWith('cancel_roam');
  expect(invoke).not.toHaveBeenCalledWith('roam', { kind: 'approach' });
  emit('roam-ended', { generation: 1, reason: 'cancelled' });
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('roam', { kind: 'approach' }));
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'static-bob' }));
  emit('roam-ended', { generation: 1, reason: 'cancelled' });
  expect(root.dataset).toMatchObject({ walk: 'static-bob' });
  emit('roam-ended', { generation: 2, reason: 'arrived' });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'waiting' } });
});

it.each(['waiting', 'completed'] as const)('cancels the old native walk even if the %s approach has no path', async state => {
  const { emit, roam, root, snapshot, director } = await setup();
  tick();
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1)).mockRejectedValueOnce('no-path');
  tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  const cancelled = Promise.withResolvers<void>();
  vi.mocked(invoke).mockClear().mockReturnValueOnce(cancelled.promise);
  emit('snapshot', { ...snapshot, seq: 2, state, pending_approvals: state === 'waiting' ? 1 : 0 });
  tick();
  expect(invoke).toHaveBeenCalledWith('cancel_roam');
  expect(invoke).not.toHaveBeenCalledWith('roam', { kind: 'approach' });
  emit('roam-ended', { generation: 1, reason: 'cancelled' });
  cancelled.resolve();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('roam', { kind: 'approach' }));
  expect(root.dataset).not.toHaveProperty('walk');
});

it.each([undefined, 'waiting', 'working', 'error', 'drag'] as const)('plays the expired completed pose on rig-bob arrival unless interrupted (%s)', async interrupt => {
  const dragPose = { ...base.states.idle, asset_url: 'poses/drag.png' };
  const rigPack: PackView = { ...base, poses: { ...base.poses, drag: dragPose },
    interactions: { ...base.interactions, drag: 'drag' }, motion: { ...motion, idle_rig: true, rig: { layers: [
    { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
  ] } } };
  const clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { emit, roam, root, layers, rig, snapshot, domListeners } = await setup(rigPack);
  tick();
  roam.mockResolvedValueOnce(started(1));
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  tick();
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'rig-bob' }));
  clock.mockReturnValue(4000);
  if (interrupt && interrupt !== 'drag') emit('snapshot', { ...snapshot, seq: 3, state: interrupt });
  emit('snapshot', { ...snapshot, seq: 4 });
  emit('roam-ended', { generation: 1, reason: 'arrived' });
  const completed = () => layers.some(layer => !layer.hidden && layer.src === base.states.completed.asset_url);
  if (interrupt === 'drag') {
    await vi.waitFor(() => expect(completed()).toBe(true));
    vi.stubGlobal('innerWidth', 512);
    const pointer = { target: root, isTrusted: true, button: 0, buttons: 1, screenX: 0, screenY: 0, clientX: 0 };
    domListeners.get('pointerdown')!(pointer);
    domListeners.get('pointermove')!({ ...pointer, screenX: 10 });
    await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === dragPose.asset_url)).toBe(true));
    expect(completed()).toBe(false);
  } else if (interrupt) {
    // Allow an erroneous arrival swap enough time to land before asserting its absence.
    await new Promise(resolve => setTimeout(resolve, 150));
    expect(rig.hidden).toBe(false);
    expect(completed()).toBe(false);
  } else {
    await vi.waitFor(() => expect(completed()).toBe(true));
    clock.mockReturnValue(6000);
    tick();
    await vi.waitFor(() => expect(rig.hidden).toBe(false));
    expect(completed()).toBe(false);
  }
});

it('stops clip frames on pack changes and ignores an end that arrives before the IPC reply', async () => {
  const { emit, roam, root, rig, director } = await setup(walkPack);
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  director.mockReturnValueOnce({ kind: 'follow' });
  roam.mockResolvedValueOnce(started(1));
  tick();
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'clip' }));
  expect(rig.style.setProperty).toHaveBeenCalledWith('background-size', '200% 200%');
  expect(rig.style.setProperty).toHaveBeenCalledWith('background-position', '0% 0%');
  const draw = vi.mocked(requestAnimationFrame).mock.lastCall![0];
  draw(1120);
  expect(rig.style.setProperty).toHaveBeenCalledWith('background-position', '100% 0%');
  emit('pack', base);
  expect(root.dataset).not.toHaveProperty('walk');
  expect(cancelAnimationFrame).toHaveBeenCalledWith(42);
  tick();
  expect(director).toHaveBeenLastCalledWith(expect.objectContaining({ walking: true }));
  emit('roam-ended', { generation: 1, reason: 'cancelled' });

  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(2));
  tick();
  emit('roam-ended', { generation: 2, reason: 'cancelled' });
  await vi.waitFor(() => {
    tick();
    expect(director).toHaveBeenLastCalledWith(expect.objectContaining({ walking: false }));
  });
  expect(root.dataset).not.toHaveProperty('walk');
});

it('blocks visual and native walks for reduced motion or a busy agent and recovers from drag rejection', async () => {
  const { emit, roam, root, director, prefs, snapshot } = await setup();
  emit('prefs', { ...prefs, reduced_motion: true });
  director.mockReturnValueOnce({ kind: 'wander' });
  tick();
  expect(roam).not.toHaveBeenCalled();
  emit('prefs', prefs);
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  director.mockReturnValueOnce({ kind: 'wander' });
  tick();
  expect(roam).not.toHaveBeenCalled();
  emit('snapshot', { ...snapshot, seq: 3 });
  roam.mockRejectedValueOnce('dragging').mockResolvedValueOnce(started(1));
  director.mockReturnValueOnce({ kind: 'wander' });
  tick();
  director.mockClear();
  await vi.waitFor(() => {
    tick();
    expect(director).toHaveBeenLastCalledWith(expect.objectContaining({ walking: false }));
  });
  expect(root.dataset).not.toHaveProperty('walk');
  director.mockReturnValueOnce({ kind: 'wander' });
  tick();
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'static-bob' }));
  expect(roam).toHaveBeenCalledTimes(2);
});

it('preserves the approach edge while wander IPC is pending', async () => {
  const { emit, roam, director, snapshot, root } = await setup();
  const wander = Promise.withResolvers<ReturnType<typeof started>>();
  tick();
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockReturnValueOnce(wander.promise).mockResolvedValueOnce(started(2));
  tick();
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  tick();
  expect(roam).toHaveBeenCalledTimes(1);
  wander.resolve(started(1));
  await vi.waitFor(() => {
    tick();
    expect(invoke).toHaveBeenCalledWith('roam', { kind: 'approach' });
  });
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'static-bob' }));
});

it('suspends rig paints behind a walk clip and resumes on arrival', async () => {
  const rigPack: PackView = { ...walkPack, motion: { ...walkPack.motion!, idle_rig: true, rig: { layers: [
    { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
  ] } } };
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const timeouts = vi.spyOn(globalThis, 'setTimeout');
  const clears = vi.spyOn(globalThis, 'clearTimeout');
  const { emit, roam, root, director } = await setup(rigPack);
  const rigTimers = () => timeouts.mock.calls.flatMap(([, delay], index) => delay === 100 ? [timeouts.mock.results[index].value] : []);
  const timer = rigTimers().at(-1);
  expect(timer).toBeDefined();
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1));
  tick();
  await vi.waitFor(() => expect(root.dataset).toMatchObject({ walk: 'clip' }));
  expect(clears).toHaveBeenCalledWith(timer);
  const timersBeforeTick = rigTimers().length;
  tick();
  expect(rigTimers()).toHaveLength(timersBeforeTick);
  emit('roam-ended', { generation: 1, reason: 'arrived' });
  expect(rigTimers()).toHaveLength(timersBeforeTick + 1);
});

it('unlistens on pagehide, including late registration, and restores without old walking state', async () => {
  const first = Promise.withResolvers<void>();
  const { emit, roam, root, director, pageEvents, listenRoam, unlistenRoam } = await setup(base, first.promise);
  await vi.waitFor(() => expect(listenRoam).toHaveBeenCalledTimes(1));
  pageEvents.get('pagehide')!({ persisted: true });
  first.resolve();
  await vi.waitFor(() => expect(unlistenRoam).toHaveBeenCalledTimes(1));
  pageEvents.get('pageshow')!({ persisted: true });
  const pending = Promise.withResolvers<ReturnType<typeof started>>();
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockReturnValueOnce(pending.promise);
  await vi.waitFor(() => {
    tick();
    expect(roam).toHaveBeenCalledTimes(1);
  });
  expect(listenRoam).toHaveBeenCalledTimes(2);
  pageEvents.get('pagehide')!({ persisted: true });
  expect(unlistenRoam).toHaveBeenCalledTimes(2);
  pageEvents.get('pageshow')!({ persisted: true });
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(2));
  await vi.waitFor(() => {
    tick();
    expect(root.dataset).toMatchObject({ walk: 'static-bob' });
  });
  expect(listenRoam).toHaveBeenCalledTimes(3);
  pending.resolve(started(1));
  await new Promise(resolve => setTimeout(resolve, 0));
  emit('roam-ended', { generation: 2, reason: 'arrived' });
  expect(root.dataset).not.toHaveProperty('walk');
  tick();
  expect(director).toHaveBeenLastCalledWith(expect.objectContaining({ walking: false }));
});

it('observes the off level once without stopping the pose ticker', async () => {
  const { emit, prefs, director } = await setup();
  const { PoseDirector } = await import('@u2ac/character-engine');
  const pick = vi.spyOn(PoseDirector.prototype, 'pick');
  tick();
  director.mockClear();
  emit('prefs', { ...prefs, proactive_level: 'off' });
  pick.mockClear();
  tick();
  tick();
  expect(director).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ level: 'off' }));
  expect(pick).toHaveBeenCalledTimes(2);
  emit('prefs', prefs);
  tick();
  expect(director).toHaveBeenLastCalledWith(expect.objectContaining({ level: 'strong' }));
});

it('plays a menu clip once and interrupts it on click', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, emit, domListeners, images } = await setup(menuPack);
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  const first = images.find(image => image.src === 'walk.png')!;
  const draw = vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0];
  time.mockReturnValue(1200);
  draw(1200);
  expect(root.dataset).not.toHaveProperty('menuClip');
  await vi.waitFor(() => expect(first.src).toBe(''));
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  const second = images.find(image => image.src === 'walk.png')!;
  expect(second).not.toBe(first);
  domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, isPrimary: true });
  expect(root.dataset).not.toHaveProperty('menuClip');
  await vi.waitFor(() => expect(second.src).toBe(''));
});

it('allows busy menu clips, blocks proactive ticks, and cleans up on pagehide', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, snapshot, director, pageEvents, images } = await setup(menuPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  director.mockClear();
  tick();
  expect(director).not.toHaveBeenCalled();
  const image = images.find(item => item.src === 'walk.png')!;
  pageEvents.get('pagehide')!({ persisted: false });
  expect(root.dataset).not.toHaveProperty('menuClip');
  expect(image.src).toBe('');
});

it('releases a menu image stopped while decoding without disrupting replay', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  let finish!: () => void;
  let pending = true;
  const { root, emit, images, domListeners } = await setup(menuPack, undefined, 'silent', src => {
    if (src === 'walk.png' && pending) { pending = false; return new Promise<void>(resolve => { finish = resolve; }); }
    return Promise.resolve();
  });
  emit('pose-menu', 'dance');
  const first = images.find(image => image.src === 'walk.png')!;
  expect(root.dataset).not.toHaveProperty('menuClip');
  domListeners.get('keydown')!({ target: root, isTrusted: true });
  expect(first.src).toBe('');
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  finish();
  await Promise.resolve();
  expect(root.dataset).toHaveProperty('menuClip', 'clip');
});

it('keeps the walk sheet cached across menu playback using the same sheet', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, images, director, roam, domListeners } = await setup(menuPack);
  director.mockReturnValueOnce({ kind: 'follow' });
  roam.mockResolvedValueOnce(started(1));
  tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const walkImage = images.find(image => image.src === 'walk.png')!;
  emit('roam-ended', { generation: 1, reason: 'arrived' });
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  domListeners.get('keydown')!({ target: root, isTrusted: true });
  expect(walkImage.src).toBe('walk.png');
  director.mockReturnValueOnce({ kind: 'follow' });
  roam.mockResolvedValueOnce(started(2));
  tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  expect(walkImage.decode).toHaveBeenCalledTimes(1);
  expect(images.filter(image => image.src === 'walk.png')).toEqual([walkImage]);
});

it('skips menu clips under reduced motion', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, prefs } = await setup(menuPack);
  emit('prefs', { ...prefs, reduced_motion: true });
  emit('pose-menu', 'dance');
  await Promise.resolve();
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('cancels an active roam before presenting a menu clip', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, roam, director } = await setup(menuPack);
  tick();
  director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1));
  tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  vi.mocked(invoke).mockClear();
  emit('pose-menu', 'dance');
  expect(invoke).toHaveBeenCalledWith('cancel_roam');
  expect(root.dataset).not.toHaveProperty('walk');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  emit('roam-ended', { generation: 1, reason: 'cancelled' });
  expect(root.dataset).toHaveProperty('menuClip', 'clip');
});

it('waits for pending roam and native cancellation before playing, preserving left facing', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, roam, director } = await setup(menuPack);
  tick();
  director.mockReturnValueOnce({ kind: 'wander' });
  let resolveRoam!: (value: ReturnType<typeof started>) => void;
  roam.mockReturnValueOnce(new Promise(resolve => { resolveRoam = resolve; }));
  tick();
  const original = vi.mocked(invoke).getMockImplementation()!;
  let resolveCancel!: () => void;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'cancel_roam'
    ? new Promise(resolve => { resolveCancel = () => resolve(undefined); }) : original(name, args));
  emit('pose-menu', 'dance');
  await Promise.resolve();
  expect(root.dataset).not.toHaveProperty('menuClip');
  resolveRoam(started(1));
  await vi.waitFor(() => expect(resolveCancel).toBeDefined());
  expect(root.dataset).not.toHaveProperty('menuClip');
  resolveCancel();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  expect(root.style.setProperty).toHaveBeenCalledWith('--menu-facing', '-1');
});

it('keeps menu playback on hover and stops it on a trusted key', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, domListeners } = await setup(menuPack);
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  expect(root.dataset).toHaveProperty('menuClip', 'clip');
  domListeners.get('keydown')!({ target: root, isTrusted: true });
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('waits for active roam cancellation and keeps the left-facing walk direction', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, roam, director } = await setup(menuPack);
  tick(); director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const original = vi.mocked(invoke).getMockImplementation()!;
  let finish!: () => void;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'cancel_roam'
    ? new Promise(resolve => { finish = () => resolve(undefined); }) : original(name, args));
  emit('pose-menu', 'dance');
  await Promise.resolve();
  expect(root.dataset).not.toHaveProperty('menuClip');
  finish();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  expect(root.style.setProperty).toHaveBeenCalledWith('--menu-facing', '-1');
});

it('hands off from a fidget to a menu clip and restarts the idle rig', async () => {
  vi.spyOn(Math, 'random').mockReturnValue(0);
  const clock = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const realTimeout = globalThis.setTimeout;
  let trigger!: () => void;
  const timer = vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 40000) trigger = fn;
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  const rigPack: PackView = { ...fidgetPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'fidget' }] }, motion: {
    ...fidgetPack.motion!, idle_rig: true, rig: { layers: [
      { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
    ] },
  } };
  const { root, rig, emit } = await setup(rigPack);
  await vi.waitFor(() => expect(rig.hidden).toBe(false));
  clock.mockReturnValue(41000); trigger();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('fidget', 'clip'));
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  expect(root.dataset).not.toHaveProperty('fidget');
  timer.mockClear();
  clock.mockReturnValue(41200);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](41200);
  expect(root.dataset).not.toHaveProperty('menuClip');
  expect(rig.hidden).toBe(false);
  expect(timer).toHaveBeenCalledWith(expect.any(Function), expect.any(Number));
});

it('does not start a menu clip when native cancellation fails', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, roam, director } = await setup(menuPack);
  tick(); director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'cancel_roam'
    ? Promise.reject(new Error('native failure')) : original(name, args));
  emit('pose-menu', 'dance');
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('cancels a late pending roam after pagehide without starting the clip', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const { root, emit, roam, director, pageEvents } = await setup(menuPack);
  tick(); director.mockReturnValueOnce({ kind: 'wander' });
  let finish!: (value: ReturnType<typeof started>) => void;
  roam.mockReturnValueOnce(new Promise(resolve => { finish = resolve; })); tick();
  vi.mocked(invoke).mockClear();
  emit('pose-menu', 'dance');
  pageEvents.get('pagehide')!({ persisted: false });
  finish(started(1));
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam'));
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('clears menu state on active cancel failure while independently cancelling a late pending roam', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] }, motion: {
    ...walkPack.motion!, idle_rig: true, rig: { layers: [
      { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
    ] },
  } };
  const timer = vi.spyOn(globalThis, 'setTimeout');
  const { root, emit, roam, director } = await setup(menuPack);
  tick(); director.mockReturnValueOnce({ kind: 'wander' });
  roam.mockResolvedValueOnce(started(1)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  let finish!: (value: ReturnType<typeof started>) => void;
  roam.mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  expect(roam).toHaveBeenCalledTimes(2);
  const original = vi.mocked(invoke).getMockImplementation()!;
  let cancels = 0;
  vi.mocked(invoke).mockImplementation((name, args) => {
    if (name === 'cancel_roam') return ++cancels === 1 ? Promise.reject(new Error('native failure')) : Promise.resolve(undefined);
    return original(name, args);
  });
  timer.mockClear();
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(timer).toHaveBeenCalledWith(expect.any(Function), expect.any(Number)));
  expect(root.dataset).not.toHaveProperty('menuClip');
  finish(started(2));
  await vi.waitFor(() => expect(cancels).toBe(2));
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('does not start a stale state clip after its sheet finishes decoding', async () => {
  let ready!: () => void;
  const loading = new Promise<void>(resolve => { ready = resolve; });
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: {
    sheet: 'typing.png', columns: 1, frames: 1, durations_ms: [100], loop_mode: 'loop', anchor: [0, 0], locks: [],
  } }, state_clips: { working: 'typing' } } };
  const { root, emit, snapshot } = await setup(pack, undefined, 'silent', src => src === 'typing.png' ? loading : Promise.resolve());
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  ready();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('stateClip');
});

it('loops a state clip, interrupts for menu and visibility, and resumes only in that state', async () => {
  const clip = { sheet: 'typing.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'once' as const, anchor: [0, 0] as [number, number], locks: [] };
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: clip, menu: { ...clip, sheet: 'menu.png' } }, state_clips: { working: 'typing' } }, interactions: { ...base.interactions, menu: [{ id: 'test', label: 'Thử', poses: [], clip: 'menu' }] } };
  const { root, emit, snapshot, pageEvents, domListeners, prefs } = await setup(pack);
  let nextFrame = 100;
  vi.mocked(requestAnimationFrame).mockImplementation(() => ++nextFrame);
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const frame = vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0];
  frame(performance.now() + 500);
  expect(root.dataset).toHaveProperty('stateClip', 'clip');
  const beforeMenu = nextFrame;
  emit('pose-menu', 'test');
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforeMenu);
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  expect(root.dataset).not.toHaveProperty('stateClip');
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](performance.now() + 500);
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const beforeDrag = nextFrame;
  domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
  domListeners.get('pointermove')!({ target: root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0 });
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforeDrag);
  expect(root.dataset).not.toHaveProperty('stateClip');
  emit('drag-released', { id: 1, flung: false });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const beforeReduced = nextFrame;
  emit('prefs', { ...prefs, reduced_motion: true });
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforeReduced);
  expect(root.dataset).not.toHaveProperty('stateClip');
  emit('prefs', prefs);
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const beforeHide = nextFrame;
  emit('avatar-visible', false);
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforeHide);
  expect(root.dataset).not.toHaveProperty('stateClip');
  emit('avatar-visible', true);
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const beforePagehide = nextFrame;
  pageEvents.get('pagehide')!({ persisted: true });
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforePagehide);
  expect(root.dataset).not.toHaveProperty('stateClip');
  pageEvents.get('pageshow')!({ persisted: true });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const beforeIdle = nextFrame;
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  expect(root.dataset).not.toHaveProperty('stateClip');
  expect(cancelAnimationFrame).toHaveBeenCalledWith(beforeIdle);
});

it('keeps the old rig visible while the work sheet and static pose decode', async () => {
  let ready!: () => void;
  const loading = new Promise<void>(resolve => { ready = resolve; });
  const pack: PackView = { ...walkPack, motion: { ...walkPack.motion!, idle_rig: true, rig: { layers: [
    { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
  ] }, clips: { ...walkPack.motion!.clips, typing: { sheet: 'typing.png', columns: 2, frames: 2,
    durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] } }, state_clips: { working: 'typing' } } };
  const { rig, layers, root, emit, snapshot } = await setup(pack, undefined, 'silent', src => src === 'typing.png' ? loading : Promise.resolve());
  expect(rig.hidden).toBe(false);
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  await new Promise(resolve => setTimeout(resolve, 300));
  expect(root.dataset).not.toHaveProperty('stateClip');
  expect(rig.hidden).toBe(false);
  expect(!rig.hidden || layers.some(layer => !layer.hidden)).toBe(true);
  ready();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
});

it('restarts shared state clips on coding to working and wraps frames', async () => {
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const clip = { sheet: 'typing.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'once' as const, anchor: [0, 0] as [number, number], locks: [] };
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: clip }, state_clips: { coding: 'typing', working: 'typing' } } };
  const { root, rig, emit, snapshot } = await setup(pack);
  let nextId = 100;
  vi.mocked(requestAnimationFrame).mockImplementation(() => ++nextId);
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1100);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  const oldId = nextId;
  emit('snapshot', { ...snapshot, seq: 3, state: 'working' });
  expect(cancelAnimationFrame).toHaveBeenCalledWith(oldId);
  await vi.waitFor(() => expect(nextId).toBeGreaterThan(oldId));
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
});

it('does not start a work clip until a pending roam ends', async () => {
  const pack: PackView = { ...walkPack, motion: { ...walkPack.motion!, state_clips: { working: 'walk' } } };
  const { root, emit, snapshot, roam, director } = await setup(pack);
  let finish!: (value: ReturnType<typeof started>) => void;
  roam.mockReturnValueOnce(new Promise(resolve => { finish = resolve; }));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  expect(root.dataset).not.toHaveProperty('stateClip');
  finish(started(10));
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam', { generation: 10 }));
  emit('roam-ended', { generation: 10, reason: 'cancelled' });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
});

it('invalidates a pending shared sheet when the work state changes', async () => {
  let ready!: () => void;
  const loading = new Promise<void>(resolve => { ready = resolve; });
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: {
    sheet: 'typing.png', columns: 1, frames: 1, durations_ms: [100], loop_mode: 'loop', anchor: [0, 0], locks: [],
  } }, state_clips: { coding: 'typing', working: 'typing' } } };
  const { emit, snapshot, root } = await setup(pack, undefined, 'silent', src => src === 'typing.png' ? loading : Promise.resolve());
  vi.mocked(requestAnimationFrame).mockClear();
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  emit('snapshot', { ...snapshot, seq: 3, state: 'working' });
  ready();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  expect(requestAnimationFrame).toHaveBeenCalledTimes(1);
});

it('falls back to the static work pose when the state sheet fails to decode', async () => {
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: {
    sheet: 'bad.png', columns: 1, frames: 1, durations_ms: [100], loop_mode: 'loop', anchor: [0, 0], locks: [],
  } }, state_clips: { working: 'typing' } } };
  const { root, emit, snapshot, layers, images } = await setup(pack, undefined, 'silent', src => src === 'bad.png' ? Promise.reject(new Error('decode')) : Promise.resolve());
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === pack.states.working.asset_url)).toBe(true));
  expect(root.dataset).not.toHaveProperty('stateClip');
  tick();
  expect(images.filter(image => image.src === 'bad.png')).toHaveLength(1);
});

const transitionPack: PackView = { ...walkPack, motion: { ...walkPack.motion!, walk_transition: 'stand', clips: {
  ...walkPack.motion!.clips, stand: { sheet: 'stand.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'once', anchor: [0, 0], locks: [] },
} } };

it('prepares without moving, stands forward, starts movement, then sits in reverse', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, director } = await setup(transitionPack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(77)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  expect(invoke).toHaveBeenCalledWith('prepare_roam', { kind: 'wander' });
  expect(invoke).not.toHaveBeenCalledWith('start_prepared_roam', expect.anything());
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1100);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  time.mockReturnValue(1200);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_prepared_roam', { generation: 77 }));
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("walk.png")'));
  emit('roam-ended', { generation: 77, reason: 'arrived' });
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%'));
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1300);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  time.mockReturnValue(1400);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1400);
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('walk'));
});

it('cancels a pending stand when work begins without starting movement', async () => {
  const { root, emit, snapshot, director } = await setup(transitionPack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(78)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(invoke).not.toHaveBeenCalledWith('start_prepared_roam', expect.anything());
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam', { generation: 78 }));
});

it('falls back to normal roaming if stand decode fails', async () => {
  const { roam, director } = await setup(transitionPack, undefined, 'silent', src => src === 'stand.png' ? Promise.reject(new Error('bad sheet')) : Promise.resolve());
  roam.mockResolvedValueOnce(started(79));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('roam', { kind: 'wander' }));
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
});

it.each(['drag', 'menu', 'hide', 'pagehide', 'reduced'] as const)('cancels stand-up on %s', async interrupt => {
  const pack: PackView = { ...transitionPack, interactions: { ...base.interactions, menu: [{ id: 'test', label: 'Thử', poses: [], clip: 'stand' }] } };
  const { root, emit, director, pageEvents, domListeners, prefs } = await setup(pack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(80)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  if (interrupt === 'drag') {
    domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
    domListeners.get('pointermove')!({ target: root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0 });
  } else if (interrupt === 'menu') emit('pose-menu', 'test');
  else if (interrupt === 'hide') emit('avatar-visible', false);
  else if (interrupt === 'pagehide') pageEvents.get('pagehide')!({ persisted: false });
  else emit('prefs', { ...prefs, reduced_motion: true });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(cancelAnimationFrame).toHaveBeenCalled();
  expect(invoke).not.toHaveBeenCalledWith('start_prepared_roam', expect.anything());
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam', { generation: 80 }));
});

it('skips stand and roaming in reduced motion', async () => {
  const { emit, prefs, director } = await setup(transitionPack);
  emit('prefs', { ...prefs, reduced_motion: true });
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  expect(invoke).not.toHaveBeenCalledWith('roam', expect.anything());
});

it('cancels pending sheet decode without preparing or moving', async () => {
  let ready!: () => void;
  const loading = new Promise<void>(resolve => { ready = resolve; });
  const { emit, snapshot, director } = await setup(transitionPack, undefined, 'silent', src => src === 'stand.png' ? loading : Promise.resolve());
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  ready();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  expect(invoke).not.toHaveBeenCalledWith('roam', expect.anything());
});

it('cancels sit-down on reduced motion without restarting roaming', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, emit, director, prefs } = await setup(transitionPack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(81)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  time.mockReturnValue(1200);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_prepared_roam', { generation: 81 }));
  await vi.waitFor(() => expect(vi.mocked(requestAnimationFrame).mock.calls.length).toBeGreaterThan(1));
  emit('roam-ended', { generation: 81, reason: 'arrived' });
  expect(root.dataset).toHaveProperty('walk', 'clip');
  emit('prefs', { ...prefs, reduced_motion: true });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(cancelAnimationFrame).toHaveBeenCalled();
});

it('returns to idle when a pointer interrupts stand-up', async () => {
  const { root, director, domListeners } = await setup(transitionPack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(82)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(invoke).not.toHaveBeenCalledWith('start_prepared_roam', expect.anything());
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam'));
  expect(root.dataset).not.toHaveProperty('walk');
});

it.each(['prepare', 'start'] as const)('cleans up only the old generation after a deferred %s reply crosses pagehide', async phase => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, director, pageEvents } = await setup(transitionPack);
  const oldPrepare = Promise.withResolvers<ReturnType<typeof started>>();
  const oldStart = Promise.withResolvers<void>();
  const original = vi.mocked(invoke).getMockImplementation()!;
  let prepares = 0;
  vi.mocked(invoke).mockImplementation((name, args) => {
    if (name === 'prepare_roam') return ++prepares === 1 && phase === 'prepare' ? oldPrepare.promise : Promise.resolve(started(prepares === 1 ? 91 : 92));
    if (name === 'start_prepared_roam' && phase === 'start' && (args as { generation: number }).generation === 91) return oldStart.promise;
    return original(name, args);
  });
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('prepare_roam', expect.anything()));
  if (phase === 'start') {
    await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
    time.mockReturnValue(1200);
    vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_prepared_roam', { generation: 91 }));
  }
  pageEvents.get('pagehide')!({ persisted: true });
  expect(invoke).toHaveBeenCalledWith('cancel_roam');
  pageEvents.get('pageshow')!({ persisted: true });
  await vi.waitFor(() => { director.mockReturnValueOnce({ kind: 'wander' }); tick(); expect(prepares).toBe(2); });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  if (phase === 'prepare') oldPrepare.resolve(started(91)); else oldStart.resolve();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('cancel_roam', { generation: 91 }));
  expect(root.dataset).toHaveProperty('walk', 'clip');
  expect(invoke).not.toHaveBeenCalledWith('cancel_roam', { generation: 92 });
});

it('sits down after a pointer cancels an active walk', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, director, domListeners } = await setup(transitionPack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(93)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  time.mockReturnValue(1200);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("walk.png")'));
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  emit('roam-ended', { generation: 93, reason: 'cancelled' });
  expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")');
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  time.mockReturnValue(1400);
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1400);
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('walk'));
});

it.each(['busy', 'drag', 'menu', 'hide', 'reduced'] as const)('skips sit-down when an active walk is interrupted by %s', async interrupt => {
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const pack: PackView = { ...transitionPack, motion: { ...transitionPack.motion!, clips: {
    ...transitionPack.motion!.clips, menu: { ...transitionPack.motion!.clips.stand, sheet: 'menu.png' },
  } }, interactions: { ...base.interactions, menu: [{ id: 'test', label: 'Thử', poses: [], clip: 'menu' }] } };
  const { root, rig, emit, snapshot, director, domListeners, prefs } = await setup(pack);
  const original = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((name, args) => name === 'prepare_roam' ? Promise.resolve(started(94)) : original(name, args));
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("walk.png")'));
  rig.style.setProperty.mockClear();
  if (interrupt === 'busy') emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  else if (interrupt === 'drag') {
    domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
    domListeners.get('pointermove')!({ target: root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0 });
  } else if (interrupt === 'menu') emit('pose-menu', 'test');
  else if (interrupt === 'hide') emit('avatar-visible', false);
  else emit('prefs', { ...prefs, reduced_motion: true });
  emit('roam-ended', { generation: 94, reason: 'cancelled' });
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
});

const approachTransitionPack: PackView = { ...transitionPack, motion: { ...transitionPack.motion!, idle_rig: true, rig: { layers: [
  { id: 'body', role: 'body', asset: 'body.png', parent: null, z: 0, pivot: [0.5, 0.9], variants: {} },
] } } };

it('replays completion then sits down before the idle rig after a completed approach', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, layers, emit, snapshot, director, roam } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' });
  roam.mockResolvedValueOnce(started(100)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 100, reason: 'arrived' });
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === base.states.completed.asset_url)).toBe(true));
  time.mockReturnValue(3000); tick();
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
  expect(root.dataset).toHaveProperty('walk', 'clip');
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  time.mockReturnValue(3100); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](3100);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  time.mockReturnValue(3200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](3200);
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('walk'));
  await vi.waitFor(() => expect(rig.hidden).toBe(false));
});

it('keeps waiting art without a sit-down on a waiting approach arrival', async () => {
  const { root, rig, emit, snapshot, director, roam, badge } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(101)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  emit('roam-ended', { generation: 101, reason: 'arrived' });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('walk');
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
  expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'waiting' } });
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
});

it('skips approach sit-down when reduced motion becomes enabled', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, prefs, director, roam } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(102)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 102, reason: 'arrived' });
  emit('prefs', { ...prefs, reduced_motion: true });
  time.mockReturnValue(4000); tick();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
  expect(root.dataset).not.toHaveProperty('walk');
});

it('keeps completed state art at arrival without a delayed sit-down', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, director, roam } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(103)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  emit('roam-ended', { generation: 103, reason: 'arrived' });
  time.mockReturnValue(4000); tick();
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
});

it.each(['busy', 'drag', 'menu', 'hide', 'reduced'] as const)('immediately cancels an approach sit-down on %s', async interrupt => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const pack: PackView = { ...approachTransitionPack, motion: { ...approachTransitionPack.motion!, clips: {
    ...approachTransitionPack.motion!.clips, menu: { ...approachTransitionPack.motion!.clips.stand, sheet: 'menu.png' },
  } }, interactions: { ...base.interactions, menu: [{ id: 'test', label: 'Thử', poses: [], clip: 'menu' }] } };
  const { root, rig, emit, snapshot, prefs, director, roam, domListeners } = await setup(pack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(104)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 104, reason: 'arrived' });
  time.mockReturnValue(3000); tick();
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
  if (interrupt === 'busy') emit('snapshot', { ...snapshot, seq: 4, state: 'working' });
  else if (interrupt === 'drag') {
    vi.stubGlobal('innerWidth', 512);
    domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
    domListeners.get('pointermove')!({ target: root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0, clientX: 10 });
  } else if (interrupt === 'menu') emit('pose-menu', 'test');
  else if (interrupt === 'hide') emit('avatar-visible', false);
  else emit('prefs', { ...prefs, reduced_motion: true });
  expect(root.dataset).not.toHaveProperty('walk');
  expect(cancelAnimationFrame).toHaveBeenCalled();
});

it('falls back to idle if the approach sit-down sheet cannot decode', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, director, roam } = await setup(approachTransitionPack, undefined, 'silent', src => src === 'stand.png' ? Promise.reject(new Error('bad sheet')) : Promise.resolve());
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(105)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 105, reason: 'arrived' });
  time.mockReturnValue(3000); tick();
  await vi.waitFor(() => expect(rig.hidden).toBe(false));
  expect(root.dataset).not.toHaveProperty('walk');
});

it('sits down when the pointer cancels a completed approach after the state returns to idle', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, director, roam, domListeners } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(106)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  emit('roam-ended', { generation: 106, reason: 'cancelled' });
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  time.mockReturnValue(1200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('walk'));
});

it.each(['waiting', 'drag'] as const)('does not sit after a pointer-cancelled completed approach is interrupted by %s', async interrupt => {
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, director, roam, domListeners } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(107)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  if (interrupt === 'waiting') emit('snapshot', { ...snapshot, seq: 4, state: 'waiting', pending_approvals: 1 });
  else {
    vi.stubGlobal('innerWidth', 512);
    domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
    domListeners.get('pointermove')!({ target: root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0, clientX: 10 });
  }
  emit('roam-ended', { generation: 107, reason: 'cancelled' });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
});

it.each(['arrived', 'pointer-cancelled'] as const)('sits after a waiting approach ends idle (%s)', async ending => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, emit, snapshot, director, roam, domListeners } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(108)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'static-bob'));
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  if (ending === 'pointer-cancelled') domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  emit('roam-ended', { generation: 108, reason: ending === 'arrived' ? 'arrived' : 'cancelled' });
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '100% 0%');
  time.mockReturnValue(1100); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1100);
  expect(rig.style.setProperty).toHaveBeenLastCalledWith('background-position', '0% 0%');
  time.mockReturnValue(1200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('walk'));
});

it('sits when pointer entry cancels a waiting approach that becomes idle before the native end', async () => {
  const { root, rig, emit, snapshot, director, roam, domListeners } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(109)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 109, reason: 'cancelled' });
  await vi.waitFor(() => expect(rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
});

it('does not sit when pointer cancellation ends a waiting approach on waiting art', async () => {
  const { root, rig, emit, snapshot, director, roam, domListeners } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(110)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk'));
  domListeners.get('pointerenter')!({ target: root, isTrusted: true });
  emit('roam-ended', { generation: 110, reason: 'cancelled' });
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(rig.style.setProperty).not.toHaveBeenCalledWith('background-image', 'url("stand.png")');
});

async function postApproachSit(pack = approachTransitionPack, decode?: (src: string) => Promise<void>) {
  vi.spyOn(performance, 'now').mockReturnValue(1000);
  const ctx = await setup(pack, undefined, 'silent', decode);
  const frames = new Map<number, FrameRequestCallback>();
  let id = 100;
  vi.mocked(requestAnimationFrame).mockImplementation(fn => { frames.set(++id, fn); return id; });
  vi.mocked(cancelAnimationFrame).mockImplementation(frame => { frames.delete(frame); });
  ctx.emit('snapshot', { ...ctx.snapshot, seq: 2, state: 'waiting', pending_approvals: 1 });
  ctx.director.mockReturnValueOnce({ kind: 'approach' }); ctx.roam.mockResolvedValueOnce(started(120)); tick();
  await vi.waitFor(() => expect(ctx.root.dataset).toHaveProperty('walk', 'static-bob'));
  ctx.emit('snapshot', { ...ctx.snapshot, seq: 3, state: 'idle' });
  ctx.emit('roam-ended', { generation: 120, reason: 'arrived' });
  await vi.waitFor(() => expect(ctx.rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("stand.png")'));
  expect(ctx.root.dataset).toHaveProperty('walk', 'clip');
  expect(frames.size).toBe(1);
  return { ...ctx, frames, sitFrame: id };
}

it.each(['coding', 'waiting'] as const)('stops post-approach sit-down on %s without exposing the idle rig while state art decodes', async state => {
  const ctx = await postApproachSit();
  const gate = Promise.withResolvers<void>();
  for (const layer of ctx.layers) layer.decode = () => gate.promise;
  ctx.emit('snapshot', { ...ctx.snapshot, seq: 4, state, pending_approvals: state === 'waiting' ? 1 : 0 });
  expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
  expect(ctx.frames.size).toBe(0);
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.root.dataset).not.toHaveProperty('walk');
  // The idle rig must not become visible before the incoming state image is ready.
  await vi.waitFor(() => expect(ctx.layers.some(layer => layer.src === base.states[state].asset_url)).toBe(true));
  expect(ctx.rig.hidden).toBe(true);
  gate.resolve();
  await vi.waitFor(() => expect(ctx.layers.some(layer => !layer.hidden && layer.src === base.states[state].asset_url)).toBe(true));
  if (state === 'waiting') expect(ctx.badge).toMatchObject({ hidden: false, dataset: { kind: 'waiting' } });
  expect(ctx.frames.size).toBe(0);
});

it.each(['drag', 'menu', 'pagehide'] as const)('stops the post-approach sit-down RAF immediately on %s', async interrupt => {
  const pack: PackView = { ...approachTransitionPack, motion: { ...approachTransitionPack.motion!, clips: {
    ...approachTransitionPack.motion!.clips, menu: { ...approachTransitionPack.motion!.clips.stand, sheet: 'menu.png' },
  } }, interactions: { ...base.interactions, menu: [{ id: 'test', label: 'Thử', poses: [], clip: 'menu' }] } };
  const ctx = await postApproachSit(pack);
  if (interrupt === 'drag') {
    vi.stubGlobal('innerWidth', 512);
    ctx.domListeners.get('pointerdown')!({ target: ctx.root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
    ctx.domListeners.get('pointermove')!({ target: ctx.root, isTrusted: true, buttons: 1, screenX: 10, screenY: 0, clientX: 10 });
  } else if (interrupt === 'menu') ctx.emit('pose-menu', 'test');
  else ctx.pageEvents.get('pagehide')!({ persisted: false });
  expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.root.dataset).not.toHaveProperty('walk');
  if (interrupt === 'menu') {
    await vi.waitFor(() => expect(ctx.root.dataset).toHaveProperty('menuClip', 'clip'));
    expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
    expect(ctx.frames.size).toBe(1); // The menu clip owns its separate frame.
  } else expect(ctx.frames.size).toBe(0);
});

it('replaces the cancelled post-approach sit-down RAF with the coding clip RAF', async () => {
  const gate = Promise.withResolvers<void>();
  const pack: PackView = { ...approachTransitionPack, motion: { ...approachTransitionPack.motion!, clips: {
    ...approachTransitionPack.motion!.clips, typing: { sheet: 'typing.png', columns: 2, frames: 2,
      durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] },
  }, state_clips: { coding: 'typing' } } };
  const ctx = await postApproachSit(pack, src => src === 'typing.png' ? gate.promise : Promise.resolve());
  ctx.emit('snapshot', { ...ctx.snapshot, seq: 4, state: 'coding' });
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.frames.size).toBe(0);
  expect(ctx.rig.hidden).toBe(true);
  gate.resolve();
  await vi.waitFor(() => expect(ctx.root.dataset).toHaveProperty('stateClip', 'clip'));
  expect(ctx.rig.style.setProperty).toHaveBeenCalledWith('background-image', 'url("typing.png")');
  expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
  expect(ctx.frames.size).toBe(1);
});

it('stops the post-approach sit-down RAF for a menu action without a clip', async () => {
  const pack: PackView = { ...approachTransitionPack, interactions: { ...base.interactions,
    menu: [{ id: 'test', label: 'Thử', poses: [] }] } };
  const ctx = await postApproachSit(pack);
  ctx.emit('pose-menu', 'test');
  expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.frames.size).toBe(0);
  expect(ctx.root.dataset).not.toHaveProperty('walk');
});

it('stops the post-approach sit-down RAF when opening the interaction menu', async () => {
  const ctx = await postApproachSit();
  vi.stubGlobal('innerWidth', 512);
  vi.stubGlobal('innerHeight', 512);
  ctx.domListeners.get('contextmenu')!({ target: ctx.root, isTrusted: true, clientX: 10, clientY: 10, preventDefault: vi.fn() });
  expect(ctx.frames.has(ctx.sitFrame)).toBe(false);
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.frames.size).toBe(0);
  expect(ctx.root.dataset).not.toHaveProperty('walk');
  expect(invoke).toHaveBeenCalledWith('show_pose_menu');
});

it.each([{ key: 'ContextMenu', shiftKey: false }, { key: 'F10', shiftKey: true }])('stops the post-approach sit-down before opening the keyboard menu ($key)', async key => {
  const ctx = await postApproachSit();
  Object.assign(document, { body: { matches: () => true, focus: vi.fn(), blur: vi.fn(), removeAttribute: vi.fn() }, hasFocus: () => false });
  ctx.emit('prefs', { ...ctx.prefs, keyboard_mode: true });
  const original = vi.mocked(invoke).getMockImplementation()!;
  let stoppedBeforeOpen = false;
  vi.mocked(invoke).mockImplementation((name, args) => {
    if (name === 'show_pose_menu') stoppedBeforeOpen = !ctx.frames.has(ctx.sitFrame) && !('walk' in ctx.root.dataset);
    return original(name, args);
  });
  const preventDefault = vi.fn();
  ctx.domListeners.get('keydown')!({ target: ctx.root, isTrusted: true, ...key, preventDefault });
  expect(preventDefault).toHaveBeenCalledOnce();
  expect(invoke).toHaveBeenCalledWith('show_pose_menu');
  expect(cancelAnimationFrame).toHaveBeenCalledWith(ctx.sitFrame);
  expect(ctx.frames.size).toBe(0);
  expect(stoppedBeforeOpen).toBe(true);
});

it('keeps the last walk frame visible while completion art decodes at approach arrival', async () => {
  const { root, rig, layers, emit, snapshot, director, roam } = await setup(walkPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(130)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gate.promise;
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 130, reason: 'arrived' });
  expect(cancelAnimationFrame).toHaveBeenCalled();
  expect(root.dataset).toHaveProperty('heldClip', 'walk');
  expect(rig.style.removeProperty).not.toHaveBeenCalledWith('background-image');
  await vi.waitFor(() => expect(layers.some(layer => layer.src === base.states.completed.asset_url)).toBe(true));
  expect(root.dataset).toHaveProperty('heldClip', 'walk');
  gate.resolve();
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === base.states.completed.asset_url)).toBe(true));
  expect(root.dataset).not.toHaveProperty('heldClip');
});

it('keeps the sit-down frame visible until the idle rig images decode', async () => {
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, rig, layers, emit, snapshot, director, roam } = await setup(approachTransitionPack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(133)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 133, reason: 'arrived' });
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === base.states.completed.asset_url)).toBe(true));
  expect(rig.hidden).toBe(true);
  const gate = Promise.withResolvers<void>();
  const create = rig.ownerDocument.createElement;
  rig.ownerDocument.createElement = () => ({ ...create(), decode: () => gate.promise });
  rig.append.mockClear();
  time.mockReturnValue(3000); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  time.mockReturnValue(3200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](3200);
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('heldClip', 'walk'));
  await vi.waitFor(() => expect(rig.append).toHaveBeenCalled());
  expect(rig.hidden).toBe(true);
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('heldClip'));
  expect(rig.hidden).toBe(false);
});

it('keeps a completed menu frame until the next static image decodes, then releases it', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, layers, emit, images } = await setup(menuPack);
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  const menuImage = images.find(image => image.src === 'walk.png')!;
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gate.promise;
  time.mockReturnValue(1200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  expect(root.dataset).toHaveProperty('heldClip', 'menu');
  expect(menuImage.src).toBe('walk.png');
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).toHaveProperty('heldClip', 'menu');
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('heldClip'));
  expect(menuImage.src).toBe('');
});

it('keeps the typing frame while the next state image decodes', async () => {
  const pack: PackView = { ...base, motion: { ...motion, clips: { typing: {
    sheet: 'typing.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [],
  } }, state_clips: { coding: 'typing' } } };
  const { root, layers, emit, snapshot } = await setup(pack);
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gate.promise;
  emit('snapshot', { ...snapshot, seq: 3, state: 'waiting', pending_approvals: 1 });
  expect(root.dataset).toHaveProperty('heldClip', 'other');
  await vi.waitFor(() => expect(layers.some(layer => layer.src === base.states.waiting.asset_url)).toBe(true));
  expect(root.dataset).toHaveProperty('heldClip', 'other');
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('heldClip'));
  expect(layers.some(layer => !layer.hidden && layer.src === base.states.waiting.asset_url)).toBe(true);
});

it('keeps static art visible while the walk sheet decodes', async () => {
  const gate = Promise.withResolvers<void>();
  const { root, layers, director, roam } = await setup(walkPack, undefined, 'silent', src => src === 'walk.png' ? gate.promise : Promise.resolve());
  director.mockReturnValueOnce({ kind: 'wander' }); roam.mockResolvedValueOnce(started(131)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'static-bob'));
  expect(layers.some(layer => !layer.hidden)).toBe(true);
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
});

it('keeps a static or rig pose visible while the menu sheet decodes', async () => {
  const menuPack: PackView = { ...approachTransitionPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'stand' }] } };
  const gate = Promise.withResolvers<void>();
  const { root, rig, layers, emit } = await setup(menuPack, undefined, 'silent', src => src === 'stand.png' ? gate.promise : Promise.resolve());
  emit('pose-menu', 'dance');
  await new Promise(resolve => setTimeout(resolve, 120));
  expect(root.dataset).not.toHaveProperty('menuClip');
  expect(!rig.hidden || layers.some(layer => !layer.hidden)).toBe(true);
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
});

it('bounds a stuck static decode and keeps the held walk frame as an error fallback', async () => {
  const { root, layers, emit, snapshot, director, roam } = await setup(walkPack);
  const realTimeout = globalThis.setTimeout;
  const deadlines: (() => void)[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 1600) deadlines.push(fn);
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  vi.spyOn(console, 'error').mockImplementation(() => {});
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(132)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const gate = Promise.withResolvers<void>();
  const stalled = vi.fn(() => gate.promise);
  for (const layer of layers) { layer.src = 'older.png'; layer.decode = stalled; }
  emit('snapshot', { ...snapshot, seq: 3, state: 'idle' });
  emit('roam-ended', { generation: 132, reason: 'arrived' });
  await vi.waitFor(() => expect(stalled).toHaveBeenCalled());
  const attempts = stalled.mock.calls.length;
  tick();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(stalled).toHaveBeenCalledTimes(attempts);
  deadlines.at(-1)!();
  await vi.waitFor(() => expect(console.error).toHaveBeenCalled());
  expect(root.dataset).toHaveProperty('heldClip', 'walk');
  gate.resolve();
});

it('keeps the previous state clip until the replacement clip or state art is ready', async () => {
  const gateClip = Promise.withResolvers<void>();
  const pack: PackView = { ...base, motion: { ...motion, clips: {
    typing: { sheet: 'typing.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] },
    work: { sheet: 'work.png', columns: 2, frames: 2, durations_ms: [100, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] },
  }, state_clips: { coding: 'typing', working: 'work' } } };
  const { root, layers, emit, snapshot } = await setup(pack, undefined, 'silent', src => src === 'work.png' ? gateClip.promise : Promise.resolve());
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  const gateStatic = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gateStatic.promise;
  emit('snapshot', { ...snapshot, seq: 3, state: 'working' });
  expect(root.dataset).toHaveProperty('heldClip', 'other');
  expect(root.dataset).not.toHaveProperty('stateClip');
  gateClip.resolve();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('stateClip', 'clip'));
  expect(root.dataset).not.toHaveProperty('heldClip');
  gateStatic.resolve();
});

it('releases a held menu image on pagehide while the next art is still decoding', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const { root, layers, emit, images, pageEvents } = await setup(menuPack);
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  const image = images.find(item => item.src === 'walk.png')!;
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gate.promise;
  time.mockReturnValue(1200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  expect(root.dataset).toHaveProperty('heldClip', 'menu');
  pageEvents.get('pagehide')!({ persisted: false });
  expect(root.dataset).not.toHaveProperty('heldClip');
  expect(image.src).toBe('');
  gate.resolve();
});

it('holds the last fidget frame while idle art decodes', async () => {
  vi.spyOn(Math, 'random').mockReturnValue(0);
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const realTimeout = globalThis.setTimeout;
  let trigger: (() => void) | undefined;
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 40000) trigger = fn;
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  const { root, layers } = await setup(fidgetPack);
  time.mockReturnValue(41000); trigger!();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('fidget', 'clip'));
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => gate.promise;
  time.mockReturnValue(41400); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](41400);
  expect(root.dataset).toHaveProperty('heldClip', 'other');
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).not.toHaveProperty('heldClip'));
});

it('does not restart a cancelled walk when its sheet times out and clears the deadline', async () => {
  const gate = Promise.withResolvers<void>();
  const { root, emit, snapshot, director, roam } = await setup(walkPack, undefined, 'silent', src => src === 'walk.png' ? gate.promise : Promise.resolve());
  const realTimeout = globalThis.setTimeout;
  const deadlines: { callback: () => void; handle: ReturnType<typeof setTimeout> }[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((callback: () => void, delay?: number) => {
    const handle = realTimeout(callback, delay);
    if (delay === 1600) deadlines.push({ callback, handle });
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  director.mockReturnValueOnce({ kind: 'wander' }); roam.mockResolvedValueOnce(started(140)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'static-bob'));
  const walkDeadline = deadlines.at(-1)!;
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  expect(clear).toHaveBeenCalledWith(walkDeadline.handle);
  const adds = vi.mocked(root.classList.add).mock.calls.length;
  walkDeadline.callback();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('walk');
  expect(root.classList.add).toHaveBeenCalledTimes(adds);
  gate.resolve();
});

it('keeps the previous static image visible when the next static image times out', async () => {
  const { layers, emit, snapshot } = await setup();
  const visible = layers.find(layer => !layer.hidden)!;
  const gate = Promise.withResolvers<void>();
  for (const layer of layers) if (layer !== visible) layer.decode = () => gate.promise;
  const realTimeout = globalThis.setTimeout;
  const deadlines: (() => void)[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    if (delay === 1600) deadlines.push(fn);
    return realTimeout(fn, delay);
  }) as typeof setTimeout);
  vi.spyOn(console, 'error').mockImplementation(() => {});
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(deadlines.length).toBeGreaterThan(0));
  await vi.waitFor(() => expect(layers.some(layer => layer.src === base.states.coding.asset_url)).toBe(true));
  deadlines.at(-1)!();
  await vi.waitFor(() => expect(console.error).toHaveBeenCalled());
  expect(visible.hidden).toBe(false);
  gate.resolve();
});

it('keeps the new walk facing when releasing a held menu frame', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const time = vi.spyOn(performance, 'now').mockReturnValue(1000);
  const gate = Promise.withResolvers<void>();
  let blockWalk = false;
  const { root, layers, emit, director, roam } = await setup(menuPack, undefined, 'silent', src => blockWalk && src === 'walk.png' ? gate.promise : Promise.resolve());
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('menuClip', 'clip'));
  const staticGate = Promise.withResolvers<void>();
  for (const layer of layers) layer.decode = () => staticGate.promise;
  time.mockReturnValue(1200); vi.mocked(requestAnimationFrame).mock.calls.at(-1)![0](1200);
  expect(root.dataset).toHaveProperty('heldClip', 'menu');
  blockWalk = true;
  director.mockReturnValueOnce({ kind: 'wander' }); roam.mockResolvedValueOnce(started(141)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'static-bob'));
  gate.resolve();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'clip'));
  const facing = vi.mocked(root.style.setProperty).mock;
  const setIndex = facing.calls.findLastIndex(([name]) => name === '--walk-facing');
  const removeIndex = vi.mocked(root.style.removeProperty).mock.calls.findLastIndex(([name]) => name === '--walk-facing');
  expect(facing.calls[setIndex]).toEqual(['--walk-facing', '-1']);
  expect(facing.invocationCallOrder[setIndex]).toBeGreaterThan(vi.mocked(root.style.removeProperty).mock.invocationCallOrder[removeIndex]);
  staticGate.resolve();
});

it('clears outstanding decode deadlines on pagehide and can decode again after pageshow', async () => {
  const { layers, emit, snapshot, pageEvents } = await setup();
  const gate = Promise.withResolvers<void>();
  const visible = layers.find(layer => !layer.hidden)!;
  for (const layer of layers) if (layer !== visible) layer.decode = () => gate.promise;
  const realTimeout = globalThis.setTimeout;
  const deadlines: ReturnType<typeof setTimeout>[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    const handle = realTimeout(fn, delay);
    if (delay === 1600) deadlines.push(handle);
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(layers.some(layer => layer.src === base.states.coding.asset_url)).toBe(true));
  const deadline = deadlines.at(-1)!;
  pageEvents.get('pagehide')!({ persisted: true });
  expect(clear).toHaveBeenCalledWith(deadline);
  gate.resolve();
  pageEvents.get('pageshow')!({ persisted: true });
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === base.states.coding.asset_url)).toBe(true));
});

it('clears the menu decode deadline when the menu clip is cancelled', async () => {
  const menuPack: PackView = { ...walkPack, interactions: { ...base.interactions,
    menu: [{ id: 'dance', label: 'Múa', poses: [], clip: 'walk' }] } };
  const gate = Promise.withResolvers<void>();
  const { emit, root, domListeners } = await setup(menuPack, undefined, 'silent', src => src === 'walk.png' ? gate.promise : Promise.resolve());
  const realTimeout = globalThis.setTimeout;
  const deadlines: ReturnType<typeof setTimeout>[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    const handle = realTimeout(fn, delay);
    if (delay === 1600) deadlines.push(handle);
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  emit('pose-menu', 'dance');
  await vi.waitFor(() => expect(deadlines.length).toBeGreaterThan(0));
  const deadline = deadlines[0];
  domListeners.get('pointerdown')!({ target: root, isTrusted: true, button: 0, screenX: 0, screenY: 0 });
  expect(clear).toHaveBeenCalledWith(deadline);
  gate.resolve();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('menuClip');
});

it('clears a superseded static decode deadline without reporting an error', async () => {
  const { layers, emit, snapshot } = await setup();
  const gate = Promise.withResolvers<void>();
  const target = layers.find(layer => layer.hidden)!;
  target.decode = vi.fn(() => target.src === base.states.coding.asset_url ? gate.promise : Promise.resolve());
  const realTimeout = globalThis.setTimeout;
  const deadlines: ReturnType<typeof setTimeout>[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    const handle = realTimeout(fn, delay);
    if (delay === 1600) deadlines.push(handle);
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  const error = vi.spyOn(console, 'error').mockImplementation(() => {});
  emit('snapshot', { ...snapshot, seq: 2, state: 'coding' });
  await vi.waitFor(() => expect(target.src).toBe(base.states.coding.asset_url));
  const deadline = deadlines.at(-1)!;
  emit('snapshot', { ...snapshot, seq: 3, state: 'working' });
  expect(clear).toHaveBeenCalledWith(deadline);
  await vi.waitFor(() => expect(layers.some(layer => !layer.hidden && layer.src === base.states.working.asset_url)).toBe(true));
  expect(error).not.toHaveBeenCalled();
  gate.resolve();
});

it('does not restart cancelled walk when a shared sheet later times out', async () => {
  const gate = Promise.withResolvers<void>();
  const pack: PackView = { ...walkPack, states: { ...walkPack.states,
    completed: { ...walkPack.states.completed, asset_url: 'walk.png' },
    working: { ...walkPack.states.working, asset_url: 'walk.png' },
  } };
  const { root, images, emit, snapshot, director, roam } = await setup(pack, undefined, 'silent', src => src === 'walk.png' ? gate.promise : Promise.resolve());
  const realTimeout = globalThis.setTimeout;
  const deadlines: { callback: () => void; handle: ReturnType<typeof setTimeout> }[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((callback: () => void, delay?: number) => {
    const handle = realTimeout(callback, delay);
    if (delay === 1600) deadlines.push({ callback, handle });
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  emit('snapshot', { ...snapshot, seq: 2, state: 'completed' });
  await vi.waitFor(() => expect(images.some(image => image.src === 'walk.png')).toBe(true));
  const deadline = deadlines.at(-1)!;
  director.mockReturnValueOnce({ kind: 'approach' }); roam.mockResolvedValueOnce(started(142)); tick();
  await vi.waitFor(() => expect(root.dataset).toHaveProperty('walk', 'static-bob'));
  emit('snapshot', { ...snapshot, seq: 3, state: 'working' });
  expect(clear).not.toHaveBeenCalledWith(deadline.handle);
  deadline.callback();
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(root.dataset).not.toHaveProperty('walk');
  gate.resolve();
});

it('clears preparation decode deadlines when a pending roam is cancelled', async () => {
  const gate = Promise.withResolvers<void>();
  const { emit, snapshot, director } = await setup(approachTransitionPack, undefined, 'silent', src => src === 'stand.png' || src === 'walk.png' ? gate.promise : Promise.resolve());
  const realTimeout = globalThis.setTimeout;
  const deadlines: ReturnType<typeof setTimeout>[] = [];
  vi.spyOn(globalThis, 'setTimeout').mockImplementation(((fn: () => void, delay?: number) => {
    const handle = realTimeout(fn, delay);
    if (delay === 1600) deadlines.push(handle);
    return handle;
  }) as typeof setTimeout);
  const clear = vi.spyOn(globalThis, 'clearTimeout');
  director.mockReturnValueOnce({ kind: 'wander' }); tick();
  await vi.waitFor(() => expect(deadlines.length).toBeGreaterThanOrEqual(2));
  const preparationDeadlines = deadlines.slice(-2);
  emit('snapshot', { ...snapshot, seq: 2, state: 'working' });
  for (const deadline of preparationDeadlines) expect(clear).toHaveBeenCalledWith(deadline);
  expect(invoke).not.toHaveBeenCalledWith('prepare_roam', expect.anything());
  gate.resolve();
});


it('loads only bundled Rose in the trial and discards a stage that finishes after a pack switch', async () => {
  vi.stubEnv('VITE_ROSE_3D', '1');
  const dispose = vi.fn();
  let finish!: () => void;
  const createAvatar = vi.fn(() => new Promise(resolve => { finish = () => resolve({ dispose }); }));
  vi.doMock('../src/rose3d/avatar', () => ({ createAvatar }));
  const { emit, layers } = await setup();
  const rose = { ...base, id: 'rose-chibi' };
  emit('pack', { ...rose, selectable: false });
  expect(createAvatar).not.toHaveBeenCalled();
  emit('pack', { ...rose, selectable: true });
  await vi.waitFor(() => expect(createAvatar).toHaveBeenCalledOnce());
  emit('pack', base);
  finish();
  await vi.waitFor(() => {
    expect(dispose).toHaveBeenCalledOnce();
    expect(layers.some(layer => !layer.hidden)).toBe(true);
  });
});

it('routes taps on an active duet exclusively to Rose 3D, including a miss', async () => {
  vi.stubEnv('VITE_ROSE_3D', '1');
  const rose = { interactive: true, respond: vi.fn(() => false), sync: vi.fn(), hide: vi.fn(), stopSpeaking: vi.fn() };
  vi.doMock('../src/rose3d/avatar', () => ({ createAvatar: async () => ({ rose, dispose: vi.fn() }) }));
  const { emit, domListeners, layers } = await setup();
  emit('pack', { ...base, id: 'rose-chibi', selectable: true });
  await vi.waitFor(() => expect(rose.sync).toHaveBeenCalled());
  expect(layers.every(layer => layer.hidden)).toBe(true);
  vi.stubGlobal('innerWidth', 320);
  vi.stubGlobal('innerHeight', 320);
  vi.mocked(invoke).mockClear();
  domListeners.get('click')!({ target: null, button: 0, clientX: 20, clientY: 20, isTrusted: true });
  expect(rose.respond).toHaveBeenCalledWith(20 / 320, 20 / 320);
  expect(invoke).not.toHaveBeenCalledWith('report_click');
  expect(invoke).not.toHaveBeenCalledWith('growth_event', expect.anything());
});

it.each(['silent', 'playing-drums', 'hidden'] as const)('handles a late praise acknowledgement while %s', async mode => {
  vi.stubEnv('VITE_ROSE_3D', '1');
  vi.spyOn(Date.prototype, 'getHours').mockReturnValue(12);
  const { RoseController } = await import('../src/rose3d/controller');
  const rose = new RoseController({ draw: vi.fn(), dispose: vi.fn(), hit: () => null });
  const gesture = vi.spyOn(rose, 'gesture');
  vi.doMock('../src/rose3d/avatar', () => ({ createAvatar: async () => ({ rose, dispose: () => rose.dispose() }) }));
  const { emit, prefs, showBubble } = await setup(base, undefined, 'chatty');
  const voice = mode === 'hidden';
  emit('prefs', { ...prefs, speech_address: 'anh', features: { voice }, feature_consents: { voice } });
  emit('weather', { kind: null, visible: true });
  emit('pack', { ...base, id: 'rose-chibi', selectable: true,
    interactions: { ...base.interactions, menu: [{ id: 'praise', label: 'Khen', poses: [] }] },
    dialogue: { schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] }, lines: {
      'menu.praise': [{ text: 'Em vỗ tay bé xíu!', audio: { anh: 'asset://a.mp3', chị: 'asset://b.mp3' } }],
    } },
  });
  await vi.dynamicImportSettled();
  const ack = Promise.withResolvers<{ displayed: boolean }>();
  showBubble.mockReturnValueOnce(ack.promise);
  emit('pose-menu', 'praise');
  expect(showBubble).toHaveBeenCalledOnce();
  if (mode === 'playing-drums') emit('pose-menu', 'drum-demo');
  if (mode === 'hidden') {
    const id = vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'show_bubble').at(-1)?.[1]?.voiceId;
    expect(id).toEqual(expect.any(Number));
    emit('bubble-hidden', id);
  }
  ack.resolve({ displayed: true });
  await new Promise(resolve => setTimeout(resolve, 0));
  expect(gesture.mock.calls.some(([id]) => id === 'clap')).toBe(mode === 'silent');
  expect(rose.interactive).toBe(mode === 'playing-drums');
});
