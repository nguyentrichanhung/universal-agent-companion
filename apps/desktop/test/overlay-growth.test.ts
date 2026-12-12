import { afterEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { PackView, UiSnapshot } from '@u2ac/character-engine';
import fixture from '../../../fixtures/golden/pack-view.test-pack.json';
import type { GrowthSummary, InteractionAck } from '../src/growth-ipc';
import type { GameResult } from '../src/games/rules';
import type { NotebookView } from '../src/notebook';
import { mountGamePanel } from '../src/games/panel';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('../src/games/panel', () => ({ mountGamePanel: vi.fn() }));

afterEach(() => {
  vi.clearAllTimers();
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
const tick = (ms = 0) => vi.advanceTimersByTimeAsync(ms);
const keys = ['growth.achievement', 'growth.levelup', 'growth.egg', 'growth.hungry', 'click.burst'];
const pack: PackView = {
  ...fixture as PackView,
  dialogue: {
    schema_version: '1.0', address: { default: 'anh', choices: ['anh'] },
    lines: Object.fromEntries(keys.map(key => [key, [{ text: key }]])),
  },
  poses: Object.fromEntries(['burst', 'achievement', 'hungry', 'egg', 'win', 'drag'].map(key => [key, { asset_url: `${key}.png`, animation: 'none' }])),
  interactions: {
    ...fixture.interactions, drag: 'drag', burst: ['burst'],
    zones: [{ id: 'belly', x0: 0, y0: 0, x1: 1, y1: 1, poses: [] }],
    menu: [{ id: 'custom', label: 'Cho ăn', poses: [], growth: 'feed' }],
    growth_poses: { achievement: 'achievement', hungry: 'hungry', game_win: 'win' }, bond: { '7': { egg: 'egg' } },
  },
};
const initial: GrowthSummary = {
  seq: 1, epoch: 1, pack_generation: 0, mood: 50, mood_tier: 'mid', affinity: 0, satiety: 100,
  level: 7, nickname: 'Rose', newly_unlocked: ['old'], cues: ['achievement'],
};
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<T>((ok, fail) => { resolve = ok; reject = fail; });
  return { promise, resolve, reject };
}

const snapshot: UiSnapshot = {
  schema_version: '1.0', state: 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
  connection: 'listening', source: 'live', transient_until_ms: null,
};
async function overlay(options: { initial?: Partial<GrowthSummary>; mode?: string; dock?: readonly [number, number] | null; showBubble?: () => boolean | Promise<boolean> } = {}) {
  vi.resetModules();
  vi.useFakeTimers({ toFake: ['Date', 'performance', 'setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] });
  vi.setSystemTime(new Date(2026, 11, 7, 7));
  const handlers: Record<string, (event: Record<string, unknown>) => void> = {};
  const events: Record<string, (event: { payload: unknown }) => void> = {};
  const particles = { childElementCount: 0, append: vi.fn(), replaceChildren() {} };
  class ImageStub {
    src = ''; hidden = true; className = '';
    style = { setProperty() {} };
    classList = { contains: () => false, add: vi.fn(), remove() {} };
    getAttribute() { return this.src; }
    async decode() {}
  }
  const images = [new ImageStub(), new ImageStub()];
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('innerWidth', 320);
  vi.stubGlobal('innerHeight', 320);
  let bodyFocused = false;
  vi.stubGlobal('document', {
    hidden: false,
    hasFocus: () => false,
    body: {
      focus() { bodyFocused = true; },
      blur() { bodyFocused = false; },
      matches: (selector: string) => selector === ':focus' && bodyFocused,
      removeAttribute() {},
    },
    querySelectorAll: () => images,
    querySelector: (id: string) => id === '#fx' ? particles : { hidden: true, dataset: {}, setAttribute() {} },
    addEventListener(name: string, handler: typeof handlers[string]) { handlers[name] = handler; },
    createElementNS: () => ({ setAttribute() {}, append() {}, addEventListener() {}, classList: { add() {} }, style: { setProperty() {} } }),
    documentElement: { classList: { toggle() {} }, dataset: {}, style: { setProperty() {} } },
  });
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    events[name] = handler as typeof events[string];
    return () => {};
  });
  const prefs = { reduced_motion: false, scale: 1, docked: null, keyboard_mode: true, speech_mode: options.mode ?? 'chatty', speech_address: 'anh', click_through: false };
  const ack = deferred<InteractionAck>();
  vi.mocked(invoke).mockReset().mockImplementation(async (cmd, args) => {
    if (cmd === 'get_prefs') return prefs;
    if (cmd === 'get_pack_view') return pack;
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'show_bubble') return { displayed: await (options.showBubble?.() ?? true), voiceAuthorized: false };
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'get_growth_summary') {
      expect(handlers['u2ac://growth']).toBeDefined();
      return { ...initial, ...options.initial };
    }
    if (cmd === 'growth_event') return args?.kind === 'burst' ? ack.promise : { egg: false };
    if (cmd === 'dock_on_drop') return options.dock;
    if (cmd === 'get_user_idle_ms') return 'unknown';
  });
  const { PoseDirector, SpeechDirector } = await import('@u2ac/character-engine');
  const poses = vi.spyOn(PoseDirector.prototype, 'growthReaction');
  const pick = vi.spyOn(SpeechDirector.prototype, 'pick');
  const bond = vi.spyOn(PoseDirector.prototype, 'setBondLevel');
  const context = vi.spyOn(SpeechDirector.prototype, 'setGrowth');
  await import('../src/overlay');
  await tick();
  let seq = 1, growthSeq = 1;
  const emit = (name: string, payload?: unknown) => {
    if (name === 'u2ac://growth') handlers[name]?.({ detail: payload });
    else events[name]?.({ payload });
  };
  emit('u2ac://keyboard-focus');
  const calls = (name: string) => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === name);
  return {
    ack, bond, context, handlers, pick, poses, particles, images, calls, emit,
    prefs: (next: Partial<typeof prefs>) => emit('u2ac://prefs', { ...prefs, ...next }),
    update: (next: Partial<UiSnapshot>) => emit('u2ac://snapshot', { ...snapshot, ...next, seq: ++seq }),
    growth: (next: Partial<GrowthSummary>) => emit('u2ac://growth', { ...initial, cues: [], ...next, seq: ++growthSeq }),
    played: () => calls('show_bubble').map(([, args]) => args?.text),
    kinds: () => calls('growth_event').map(([, args]) => args?.kind),
    tap: () => handlers.click({ button: 0, clientX: 160, clientY: 160 }),
    key: () => handlers.keydown({ key: 'Enter', preventDefault() {} }),
  };
}

it('reports the actual zone for pointer and keyboard, and the declared custom menu action', async () => {
  const s = await overlay();
  s.tap(); s.key();
  expect(s.kinds()).toEqual(['click.belly', 'click.belly']);
  s.emit('u2ac://pose-menu', 'feed');
  s.emit('u2ac://pose-menu', 'custom');
  expect(s.kinds()).toEqual(['click.belly', 'click.belly', 'menu.feed']);
});

it('does not count synthesized clicks, keys, or drags', async () => {
  const s = await overlay();
  s.handlers.click({ clientX: 160, clientY: 160, isTrusted: false });
  s.handlers.keydown({ key: 'Enter', preventDefault() {}, isTrusted: false });
  s.handlers.pointerdown({ button: 0, screenX: 10, screenY: 10, isTrusted: false });
  s.handlers.pointermove({ buttons: 1, screenX: 20, screenY: 20, isTrusted: false });
  s.handlers.pointerup({ button: 0, isTrusted: false });
  await tick();
  expect(s.kinds()).toEqual([]);
});

it.each(['preview', 'demo'] as const)('does not report interactions in %s', async (source) => {
  const s = await overlay();
  s.update({ source });
  s.tap(); s.key(); s.emit('u2ac://pose-menu', 'custom');
  expect(s.kinds()).toEqual([]);
});

it.each([{ dock: [0, 0] }, { dock: null }] as const)('reports native drag once, and dock only on a successful snap ($dock)', async ({ dock }) => {
  const s = await overlay({ dock });
  s.emit('tauri://move', { x: 9, y: 0 });
  s.prefs({ reduced_motion: true });
  s.handlers.pointerdown({ button: 0, screenX: 10, screenY: 10 });
  s.handlers.pointermove({ buttons: 1, screenX: 20, screenY: 20 });
  await tick();
  s.emit('u2ac://drag-released', { id: 1, flung: false });
  await tick();
  s.emit('tauri://move', { x: 99, y: 0 });
  expect(s.kinds()).toEqual(dock ? ['drag', 'dock'] : ['drag']);
});

it.each(['waiting', 'error', 'disconnected'] as const)('defers and coalesces a celebration during %s', async (state) => {
  const s = await overlay();
  s.update({ state });
  s.growth({ cues: ['achievement', 'achievement'] });
  s.growth({ cues: ['achievement'] });
  await tick();
  expect(s.poses).not.toHaveBeenCalled();
  expect(s.played()).toEqual([]);
  s.update({});
  await tick();
  expect(s.poses).toHaveBeenCalledExactlyOnceWith('achievement', expect.any(Number), true);
  expect(s.played()).toEqual(['growth.achievement']);
  const hides = s.calls('hide_bubble').length;
  s.update({ state });
  expect(s.calls('hide_bubble')).toHaveLength(hides + 1);
  s.update({});
  await tick(7000);
  expect(s.played()).toEqual(['growth.achievement']);
});

it.each(['attention', 'false', 'rejection'] as const)('retains the head unlock after an unsatisfied bubble offer (%s)', async failure => {
  const first = deferred<boolean>();
  let attempts = 0;
  const s = await overlay({ showBubble: () => ++attempts === 1 ? first.promise : true });
  s.growth({ cues: ['achievement', 'levelup'] });
  await tick();
  expect(s.played()).toEqual(['growth.achievement']);
  if (failure === 'attention') s.update({ state: 'waiting' });
  if (failure === 'rejection') first.reject(new Error('bubble unavailable'));
  else first.resolve(failure === 'attention'); // A late success for an invalidated offer is stale.
  await tick();
  expect(s.played()).toEqual(['growth.achievement']);
  if (failure === 'attention') s.update({});
  await tick(1000);
  expect(s.played()).toEqual(['growth.achievement', 'growth.achievement']);
  expect(s.images.find(img => !img.hidden)?.src).toBe('achievement.png');
  await tick(7000);
  expect(s.played()).toEqual(['growth.achievement', 'growth.achievement', 'growth.levelup']);
});

it('does not resurrect an in-flight unlock after a pack replacement', async () => {
  const first = deferred<boolean>();
  const s = await overlay({ showBubble: () => first.promise });
  s.growth({ cues: ['achievement'] });
  await tick();
  s.emit('u2ac://pack', { ...pack });
  first.resolve(false);
  await tick(7000);
  expect(s.played()).toEqual(['growth.achievement']);
});

it.each(['pack', 'epoch', 'demo'] as const)('projects the initial summary but does not replay cues after %s changes', async (change) => {
  const s = await overlay();
  expect(s.bond).toHaveBeenLastCalledWith(7);
  expect(s.context).toHaveBeenLastCalledWith({ mood: 'mid', level: 7, satiety: 100, nickname: 'Rose' });
  expect(s.played()).toEqual([]);
  s.update({ state: 'waiting' });
  s.growth({ cues: ['achievement'] });
  if (change === 'pack') s.emit('u2ac://pack', { ...pack });
  if (change === 'epoch') s.growth({ epoch: 2 });
  if (change === 'demo') {
    s.update({ source: 'demo' });
    s.growth({ cues: ['achievement'] });
  }
  s.update({});
  await tick(7000);
  expect(s.poses).not.toHaveBeenCalled();
  expect(s.played()).toEqual([]);
});

it('maps all cue types to the selector keys and optional pack pose slots', async () => {
  await overlay();
  const { queuedGrowthCue, canPresentGrowth } = await import('../src/overlay');
  expect((['levelup', 'achievement', 'signin', 'quest', 'hungry', 'egg', 'game_start', 'game_win', 'game_draw', 'game_lose'] as const).map(queuedGrowthCue)).toEqual([
    { key: 'growth.levelup', pose: 'levelup' }, { key: 'growth.achievement', pose: 'achievement' },
    { key: 'growth.signin' }, { key: 'growth.quest' }, { key: 'growth.hungry', pose: 'hungry' }, { key: 'growth.egg', pose: 'egg' },
    { key: 'game.start' }, { key: 'game.win', pose: 'game_win' }, { key: 'game.draw' }, { key: 'game.lose', pose: 'game_lose' },
  ]);
  expect(canPresentGrowth(undefined, true, false)).toBe(false);
  expect(canPresentGrowth(snapshot, false, false)).toBe(false);
  expect(canPresentGrowth(snapshot, true, true)).toBe(false);
  expect(canPresentGrowth(snapshot, true, false)).toBe(true);
});

it('preserves cue order through click-through without replaying a posed cue', async () => {
  const s = await overlay();
  s.prefs({ click_through: true });
  s.growth({ cues: ['achievement', 'levelup'] });
  await tick(1000);
  expect(s.poses).not.toHaveBeenCalled();
  expect(s.played()).toEqual([]);
  s.prefs({ click_through: false });
  await tick(1000);
  expect(s.played()).toEqual(['growth.achievement']);
  s.prefs({ click_through: true });
  await tick(200);
  expect(s.images.find(img => !img.hidden)?.src).toBe(fixture.states.idle.asset_url);
  s.prefs({ click_through: false });
  await tick(6000);
  expect(s.played()).toEqual(['growth.achievement', 'growth.levelup']);
  expect(s.poses).toHaveBeenCalledTimes(1);
});

it('drops an exhausted cue and presents the next cue', async () => {
  const s = await overlay();
  s.emit('u2ac://pack', { ...pack, dialogue: { ...pack.dialogue!, lines: {
    ...pack.dialogue!.lines, 'growth.levelup': [{ text: 'ineligible', when: { mood: 'low' } }],
  } } });
  s.growth({ cues: ['levelup', 'achievement'] });
  await tick(1000);
  expect(s.played()).toEqual(['growth.achievement']);
});

it.each([29.99, 30] as const)('checks hunger on the visible tick at satiety %s, using monotonic time', async (satiety) => {
  const s = await overlay({ initial: { satiety } });
  let time = 0;
  vi.spyOn(performance, 'now').mockImplementation(() => time);
  const hungryCalls = [];
  for (time of satiety < 30 ? [0, 3599999, 3600000] : [0]) {
    const length = s.played().length;
    await tick(1000);
    hungryCalls.push(s.played().slice(length).includes('growth.hungry'));
  }
  expect(hungryCalls).toEqual(satiety < 30 ? [true, false, true] : [false]);
});

it('does not present hungry pose or speech while working or muted', async () => {
  const s = await overlay({ initial: { satiety: 29.99 } });
  s.update({ state: 'working' });
  await tick(1000);
  s.prefs({ speech_mode: 'silent' });
  s.update({});
  await tick(1000);
  expect(s.poses).not.toHaveBeenCalled();
  expect(s.played()).toEqual([]);
});

it('suppresses pose-only hunger during quiet hours and presents it after 06:00', async () => {
  const s = await overlay({ initial: { satiety: 29.99 } });
  s.emit('u2ac://pack', { ...pack, dialogue: undefined });
  vi.setSystemTime(new Date(2026, 11, 8, 5, 59, 58));
  await tick(1000);
  expect(s.poses).not.toHaveBeenCalled();
  await tick(1000);
  expect(s.poses).toHaveBeenCalledExactlyOnceWith('hungry', expect.any(Number), true);
  expect(s.played()).toEqual([]);
});

it('uses the regular nighttime response for a negatively acknowledged burst', async () => {
  const s = await overlay();
  s.emit('u2ac://pack', { ...pack, dialogue: { ...pack.dialogue!, lines: {
    ...pack.dialogue!.lines, 'care.late-night': [{ text: 'care.late-night' }], 'idle.night': [{ text: 'idle.night' }],
  } } });
  vi.setSystemTime(new Date(2026, 11, 7, 23));
  s.tap(); await tick(100);
  s.tap(); await tick(100);
  s.tap(); await tick(100);
  expect(s.played()).toEqual(['care.late-night', 'idle.night']);
  s.ack.resolve({ egg: false });
  await tick();
  expect(s.played()).toEqual(['care.late-night', 'idle.night', 'idle.night']);
});

it.each(['cue-before', 'cue-after', 'false', 'old-pack', 'old-epoch', 'attention', 'reject', 'no-egg-line'] as const)(
  'arbitrates a deferred burst ack (%s)', async (result) => {
    const s = await overlay();
    if (result === 'no-egg-line') s.emit('u2ac://pack', { ...pack, dialogue: { ...pack.dialogue!, lines: { 'click.burst': [{ text: 'click.burst' }] } } });
    s.tap(); await tick(100); s.key(); await tick(100); s.tap();
    await tick(250);
    expect(s.kinds()).toEqual(['click.belly', 'click.belly', 'click.belly', 'burst']);
    const nativeBurstEffects = s.images.filter(img => img.classList.add.mock.calls.some(args => args.includes('anim-spin-soft')));
    expect(nativeBurstEffects).not.toHaveLength(0);
    expect(s.particles.append).toHaveBeenCalledTimes(12);
    expect(s.images.find(img => !img.hidden)?.src).toBe('burst.png');
    expect(s.pick.mock.results.map(({ value }) => value?.key)).not.toContain('click.burst');
    if (result === 'cue-before' || result === 'no-egg-line') {
      s.growth({ cues: ['egg'] });
      await tick();
      expect(s.played()).toEqual(result === 'cue-before' ? ['growth.egg'] : []);
    }
    if (result === 'old-pack') s.emit('u2ac://pack', { ...pack });
    if (result === 'old-epoch') s.growth({ epoch: 2 });
    if (result === 'attention') s.update({ state: 'waiting' });
    if (result === 'reject') s.ack.reject(new Error('ack lost'));
    else s.ack.resolve({ egg: result === 'cue-before' || result === 'cue-after' || result === 'no-egg-line' });
    await tick();
    if (result === 'cue-after') s.growth({ cues: ['egg'] });
    await tick(1000);
    expect(s.played()).toEqual(result === 'false' ? ['click.burst'] : result === 'cue-before' || result === 'cue-after' ? ['growth.egg'] : []);
  },
);

it('mounts the real notebook game callback with system motion and disposes it on tab exit and close', async () => {
  vi.resetModules();
  class Element {
    children: Element[] = [];
    handlers: Record<string, () => void> = {};
    constructor(public textContent = '') {}
    ownerDocument = doc;
    setAttribute() {}
    replaceChildren(...nodes: Element[]) { this.children = nodes; }
    append(...nodes: Element[]) { this.children.push(...nodes); }
    addEventListener(name: string, fn: () => void) { this.handlers[name] = fn; }
  }
  const close = vi.fn();
  const doc = { getElementById: () => root, createElement: () => new Element(), addEventListener() {}, removeEventListener() {}, defaultView: { addEventListener: close, location: { search: '' } } };
  const root = new Element();
  const memoryFaces = [{ id: 'one', url: 'asset://localhost/one.png' }];
  const view: NotebookView = {
    growth: initial, display_name: 'Rose', title: null, portrait_url: null, companion_ms: 0,
    week: { week: '2026-12-07', days: [], rewarded1: false, rewarded3: false, rewarded7: false },
    quests: { day: '', slots: [] }, achievements: [], journal: [], recovered: false,
    rewarded_rounds_left: 3, memory_faces: memoryFaces, reduced_motion: false,
  };
  vi.stubGlobal('document', doc);
  vi.stubGlobal('matchMedia', () => ({ matches: true }));
  vi.mocked(listen).mockResolvedValue(() => {});
  vi.mocked(invoke).mockResolvedValue(view);
  const dispose = vi.fn();
  vi.mocked(mountGamePanel).mockReturnValue(dispose);
  await import('../src/notebook');
  await vi.waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith('get_growth_notebook'));
  const tab = (name: string) => root.children[0].children.find(node => node.textContent === name)!.handlers.click();
  tab('Trò chơi');
  const options = vi.mocked(mountGamePanel).mock.lastCall?.[1];
  expect(options).toMatchObject({ memoryFaces, reducedMotion: true });
  await options?.begin('bubble');
  expect(invoke).toHaveBeenCalledWith('game_start', { game: 'bubble' });
  const result: GameResult = { game: 'bubble', score: 0, combo_max: 0 };
  await options?.finish('round-id', result);
  expect(invoke).toHaveBeenCalledWith('game_result', { roundId: 'round-id', result });
  tab('Tổng quan');
  expect(dispose).toHaveBeenCalledTimes(1);
  tab('Trò chơi');
  close.mock.lastCall?.[1]();
  expect(dispose).toHaveBeenCalledTimes(2);
});


it('lands both same-batch celebration poses in order while muted', async () => {
  const s = await overlay({ mode: 'silent' });
  const visible = () => s.images.find(img => !img.hidden)?.src;
  s.growth({ cues: ['game_win', 'achievement'] });
  await tick(200);
  expect(visible()).toBe('win.png');
  await tick(3000);
  expect(visible()).toBe('achievement.png');
  expect(s.played()).toEqual([]);
});

it('retains an unseen celebration through a native drag', async () => {
  const s = await overlay({ mode: 'silent', dock: null });
  const visible = () => s.images.find(img => !img.hidden)?.src;
  s.handlers.pointerdown({ button: 0, screenX: 10, screenY: 10 });
  s.handlers.pointermove({ buttons: 1, screenX: 20, screenY: 20 });
  await tick(200); // Drain drag.start before the cue arrives.
  s.growth({ cues: ['game_win'] });
  await tick(200);
  expect(visible()).toBe('drag.png');
  s.emit('u2ac://drag-released', { id: 1, flung: false });
  await tick(1500);
  expect(visible()).toBe('win.png');
});
