import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { PoseDirector, SpeechDirector } from '@u2ac/character-engine';
import type { Dialogue, UiSnapshot } from '@u2ac/character-engine';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const intervals: ReturnType<typeof setInterval>[] = [];
const realSetInterval = globalThis.setInterval;
beforeEach(() => {
  vi.spyOn(globalThis, 'setInterval').mockImplementation(((...args: Parameters<typeof setInterval>) => {
    const interval = realSetInterval(...args);
    intervals.push(interval);
    return interval;
  }) as typeof setInterval);
});
afterEach(() => {
  intervals.splice(0).forEach(clearInterval);
  vi.useRealTimers();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it('keeps the previous pose and shows the error badge when decoding fails', async () => {
  const broken = 'broken.png';
  class ImageStub {
    src = '';
    hidden = true;
    getAttribute() { return this.src; }
    async decode() { if (this.src === broken) throw new Error('decode failed'); }
  }
  const layers = [new ImageStub(), new ImageStub()];
  const badge = { hidden: true, dataset: {}, setAttribute() {} };
  const status = { hidden: true };
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#badge' ? badge : id === '#overlay-status' ? status : {},
    addEventListener() {},
    documentElement: { classList: { toggle() {} }, dataset: {}, style: { setProperty() {} } },
  });
  const previous: UiSnapshot = {
    schema_version: '1.0', state: 'completed', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  let update!: (event: { payload: UiSnapshot }) => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://snapshot') update = handler as typeof update;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_prefs') return { reduced_motion: false };
    if (cmd === 'get_snapshot') return previous;
    return { ...view, states: { ...view.states, error: { ...view.states.error, from_state: 'error', asset_url: broken } } };
  });
  const error = vi.spyOn(console, 'error').mockImplementation(() => {});
  try {
    await import('../src/overlay');
    await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.completed.asset_url)).toBe(true));
    update({ payload: { ...previous, seq: 2, state: 'error' } });
    await vi.waitFor(() => expect(status.hidden).toBe(false));
    expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'error' } });
    expect(layers.some((layer) => !layer.hidden && layer.src === view.states.completed.asset_url)).toBe(true);
    expect(error).toHaveBeenCalled();
  } finally {
    error.mockRestore();
    vi.unstubAllGlobals();
  }
});

async function setupSwitch(reducedMotion: boolean, holdDecode = false) {
  vi.resetModules();
  const newAsset = 'new-idle.png';
  let release!: () => void;
  const pending = new Promise<void>((resolve) => { release = resolve; });
  let releaseDisplay!: () => void;
  const pendingDisplay = new Promise<void>((resolve) => { releaseDisplay = resolve; });
  let decodingNew = false;
  let decodingDisplay = false;
  const offDomDecodes: string[] = [];
  class ImageStub {
    src = '';
    hidden = true;
    className = '';
    getAttribute() { return this.src; }
    async decode() {
      if (!layers.includes(this)) offDomDecodes.push(this.src);
      if (holdDecode && this.src === newAsset) {
        if (layers.includes(this)) { decodingDisplay = true; await pendingDisplay; }
        else { decodingNew = true; await pending; }
      }
    }
  }
  const layers = [new ImageStub(), new ImageStub()];
  const root = { classList: { toggle() {} }, dataset: {} as Record<string, string>, style: { setProperty: vi.fn() } };
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#badge' ? { hidden: true, dataset: {}, setAttribute() {} } : id === '#fx' ? { replaceChildren() {} } : {},
    addEventListener() {},
    documentElement: root,
  });
  const snapshot: UiSnapshot = {
    schema_version: '1.0', state: 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  let switchPack!: (event: { payload: unknown }) => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://pack') switchPack = handler as typeof switchPack;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_prefs') return { reduced_motion: reducedMotion };
    if (cmd === 'get_snapshot') return snapshot;
    return view;
  });
  await import('../src/overlay');
  await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.idle.asset_url)).toBe(true));
  return { root, layers, switchToAsset: (asset: string) => switchPack({ payload: { ...view, states: { ...view.states, idle: { ...view.states.idle, asset_url: asset } } } }), switchToNew: (sameIdle = false) => switchPack?.({ payload: { ...view, states: { ...view.states, idle: { ...view.states.idle, asset_url: sameIdle ? view.states.idle.asset_url : newAsset } } } }), release, releaseDisplay, isDisplayDecoding: () => decodingDisplay, newAsset, isDecoding: () => decodingNew, offDomDecodes: () => [...offDomDecodes] };
}

it("keeps the old pose visible until the new pack's pose decodes", async () => {
  try {
    const { layers, switchToNew, release, releaseDisplay, newAsset, isDecoding, isDisplayDecoding } = await setupSwitch(false, true);
    switchToNew();
    await vi.waitFor(() => expect(isDecoding()).toBe(true));
    expect(layers.filter((layer) => !layer.hidden).map((layer) => layer.src)).toEqual([view.states.idle.asset_url]);
    release();
    await vi.waitFor(() => expect(isDisplayDecoding()).toBe(true));
    expect(layers.filter((layer) => !layer.hidden).map((layer) => layer.src)).toEqual([view.states.idle.asset_url]);
    releaseDisplay();
    await vi.waitFor(() => expect(layers.filter((layer) => !layer.hidden).map((layer) => layer.src)).toEqual([newAsset]));
  } finally { vi.unstubAllGlobals(); }
});

it('applies reduced motion to the new pack', async () => {
  try {
    const { layers, switchToNew, newAsset } = await setupSwitch(true);
    switchToNew();
    await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === newAsset && layer.className === 'anim-none')).toBe(true));
  } finally { vi.unstubAllGlobals(); }
});

it('does not preload core assets when switching to a pack that shares the shown pose', async () => {
  try {
    const { switchToNew, offDomDecodes } = await setupSwitch(false);
    // Only the shown pose is decoded off-DOM; no other core pose is preloaded.
    expect(offDomDecodes()).toEqual([view.states.idle.asset_url]);
    switchToNew(true);
    expect(offDomDecodes()).toEqual([view.states.idle.asset_url]);
  } finally { vi.unstubAllGlobals(); }
});

it('settles the looping idle pose', async () => {
  try {
    const { layers } = await setupSwitch(false);
    const idle = layers.find((layer) => !layer.hidden && layer.src === view.states.idle.asset_url);
    await vi.waitFor(() => expect(idle?.className).toBe(`anim-${view.states.idle.animation} anim-settle`));
  } finally { vi.unstubAllGlobals(); }
});

async function setupInteractive(failDrag = true, reducedMotion = false, systemReducedMotion = false) {
  vi.resetModules();
  vi.mocked(invoke).mockReset();
  class ImageStub extends EventTarget {
    src = '';
    hidden = true;
    className = '';
    properties = new Map<string, string>();
    style = { setProperty: (key: string, value: string) => this.properties.set(key, value) };
    classList = {
      add: (...names: string[]) => { this.className = [...new Set([...this.className.split(' '), ...names])].join(' '); },
      remove: (...names: string[]) => { this.className = this.className.split(' ').filter((name) => !names.includes(name)).join(' '); },
      contains: (name: string) => this.className.split(' ').includes(name),
    };
    getAttribute() { return this.src; }
    async decode() {}
  }
  const layers = [new ImageStub(), new ImageStub()];
  const handlers: Record<string, (event: Record<string, unknown>) => void> = {};
  vi.stubGlobal('addEventListener', (name: string, handler: (event: Record<string, unknown>) => void) => {
    handlers[name] = handler;
  });
  const particles: SvgStub[] = [];
  class SvgStub extends EventTarget {
    style = { setProperty() {} };
    classList = { add() {} };
    setAttribute() {}
    append() {}
    remove() { const index = particles.indexOf(this); if (index >= 0) particles.splice(index, 1); }
  }
  const fx = {
    get childElementCount() { return particles.length; },
    get firstElementChild() { return particles[0]; },
    append: (particle: SvgStub) => particles.push(particle),
    replaceChildren: () => { particles.length = 0; },
  };
  vi.stubGlobal('matchMedia', () => ({ matches: systemReducedMotion, addEventListener() {} }));
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('innerWidth', 320);
  vi.stubGlobal('innerHeight', 320);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#badge' ? { hidden: true, dataset: {}, setAttribute() {} } : id === '#fx' ? fx : {},
    createElementNS: () => new SvgStub(),
    addEventListener(name: string, handler: (event: Record<string, unknown>) => void) { handlers[name] = handler; },
    documentElement: { classList: { toggle() {} }, dataset: {}, style: { setProperty() {} } },
  });
  const snapshot: UiSnapshot = {
    schema_version: '1.0', state: 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  const menuHandlers: ((event: { payload: string }) => void)[] = [];
  const moveHandlers: ((event: { payload: unknown }) => void)[] = [];
  let onRelease: ((event: { payload: unknown }) => void) | undefined;
  let onPrefs: ((event: { payload: unknown }) => void) | undefined;
  const prefs = { reduced_motion: reducedMotion, scale: 1, docked: null, keyboard_mode: false, click_through: false };
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://pose-menu') menuHandlers.push(handler as (event: { payload: string }) => void);
    if (name === 'tauri://move') moveHandlers.push(handler as (event: { payload: unknown }) => void);
    if (name === 'u2ac://drag-released') onRelease = handler as typeof onRelease;
    if (name === 'u2ac://prefs') onPrefs = handler as typeof onPrefs;
    return () => {};
  });
  const interactive = {
    ...view,
    poses: { r: { asset_url: 'r.png', animation: 'react-soft' }, m: { asset_url: 'm.png', animation: 'react-soft' }, d: { asset_url: 'd.png', animation: 'react-soft' } },
    interactions: { ...view.interactions, drag: 'd', burst: ['r'], zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 0.5, poses: ['r'] }], menu: [{ id: 'feed', label: 'Cho ăn', poses: ['m'] }] },
  };
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_prefs') return prefs;
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'get_pack_view') return interactive;
    if (cmd === 'start_drag' && failDrag) throw new Error('no drag');
    return undefined;
  });
  await import('../src/overlay');
  await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.idle.asset_url)).toBe(true));
  const shown = () => layers.filter((layer) => !layer.hidden).map((layer) => layer.src);
  const release = (id = 1, flung = false) => onRelease?.({ payload: { id, flung } });
  const setPrefs = (next: Partial<typeof prefs>) => onPrefs?.({ payload: { ...prefs, ...next } });
  return { handlers, menuHandlers, moveHandlers, release, setPrefs, shown, particles, visible: () => layers.find((image) => !image.hidden)! };
}

it('click_on_head_shows_zone_pose', async () => {
  try {
    const { handlers, shown } = await setupInteractive();
    handlers.click({ clientX: 160, clientY: 40, button: 0 });
    await vi.waitFor(() => expect(shown()).toEqual(['r.png']));
    expect(invoke).toHaveBeenCalledWith('report_click');
  } finally { vi.unstubAllGlobals(); }
});

it('contextmenu_invokes_show_pose_menu_and_menu_event_reacts', async () => {
  try {
    const { handlers, menuHandlers, shown, visible } = await setupInteractive();
    const event = { preventDefault: vi.fn() };
    handlers.contextmenu(event);
    expect(event.preventDefault).toHaveBeenCalled();
    expect(invoke).toHaveBeenCalledWith('show_pose_menu');
    menuHandlers.forEach((handler) => handler({ payload: 'feed' }));
    await vi.waitFor(() => expect(visible().classList.contains('anim-squash')).toBe(true), { interval: 5 });
    expect(shown()).toEqual([view.states.idle.asset_url]);
    await vi.waitFor(() => expect(shown()).toEqual(['m.png']));
    expect(visible().classList.contains('anim-pop')).toBe(true);
    await vi.waitFor(() => expect(visible().classList.contains('anim-react-soft')).toBe(true));
  } finally { vi.unstubAllGlobals(); }
});

it('failed_drag_returns_to_state_pose', async () => {
  try {
    const { handlers, shown } = await setupInteractive();
    handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
    handlers.pointermove({ buttons: 1, screenX: 120, screenY: 120 });
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_drag', { id: 1 }));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(shown()).toEqual([view.states.idle.asset_url]);
    expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  } finally { vi.unstubAllGlobals(); }
});

it('hidden_window_stops_the_tick', async () => {
  const set = vi.spyOn(globalThis, 'setInterval');
  const clear = vi.spyOn(globalThis, 'clearInterval');
  try {
    const { handlers } = await setupInteractive();
    const started = set.mock.calls.filter(([, ms]) => ms === 1000).length;
    expect(started).toBe(1);
    (document as unknown as { hidden: boolean }).hidden = true;
    handlers.visibilitychange({});
    expect(clear).toHaveBeenCalled();
    (document as unknown as { hidden: boolean }).hidden = false;
    handlers.visibilitychange({});
    expect(set.mock.calls.filter(([, ms]) => ms === 1000).length).toBe(2);
  } finally { set.mockRestore(); clear.mockRestore(); vi.unstubAllGlobals(); }
});

it('drag waits for its native release, even after pointerup and quiet', async () => {
  const { handlers, release, shown, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(90);
  expect(shown()).toEqual(['d.png']);
  handlers.pointerup({ button: 0 });
  handlers.pointermove({ buttons: 0, screenX: 130, screenY: 130 });
  await vi.advanceTimersByTimeAsync(1000);
  expect(shown()).toEqual(['d.png']);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  release(1, true);
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  expect(invoke).toHaveBeenCalledWith('dock_on_drop', { id: 1 });
});

async function setupMode(source: UiSnapshot['source'], state: UiSnapshot['state'], scale: number, { distinctWaiting = false, docked, decode }: {
  distinctWaiting?: boolean;
  docked?: UiSnapshot['state'];
  decode?: (asset: string) => Promise<void> | undefined;
} = {}) {
  vi.resetModules();
  class ImageStub {
    src = ''; hidden = true; className = '';
    getAttribute() { return this.src; }
    async decode() { await decode?.(this.src); }
  }
  const layers = [new ImageStub(), new ImageStub()];
  const mode = { hidden: true, textContent: '' };
  const glow = { hidden: true };
  const badge = { hidden: true, dataset: {}, setAttribute() {} };
  const status = { hidden: true };
  const root = { classList: { toggle() {} }, dataset: {} as Record<string, string>, style: { setProperty() {} } };
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#mode' ? mode : id === '#glow' ? glow : id === '#badge' ? badge : id === '#overlay-status' ? status : {},
    addEventListener() {},
    documentElement: root,
  });
  const snapshot: UiSnapshot = { schema_version: '1.0', state, seq: 1, active_sessions: 0, pending_approvals: 0, connection: 'listening', source, transient_until_ms: null };
  let update!: (event: { payload: UiSnapshot }) => void;
  let prefs!: (event: { payload: unknown }) => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://snapshot') update = handler as typeof update;
    if (name === 'u2ac://prefs') prefs = handler as typeof prefs;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_prefs') return { reduced_motion: false, scale, docked: docked ? 'left' : null, keyboard_mode: false };
    if (cmd === 'get_snapshot') return snapshot;
    if (docked) return {
      ...view,
      states: { ...view.states, [docked]: { ...view.states.idle, from_state: docked, asset_url: 'attention.png' } },
      poses: { peek: { asset_url: 'peek.png', animation: 'none' } },
      interactions: { ...view.interactions, dock: { left: { pose: 'peek', inset: 0.25 } } },
    };
    return distinctWaiting ? { ...view, states: { ...view.states, waiting: { ...view.states.waiting, from_state: 'waiting', asset_url: 'waiting.png' } } } : view;
  });
  await import('../src/overlay');
  await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden)).toBe(true));
  let seq = 1;
  return { layers, mode, glow, root, badge, status, update: (next: Partial<UiSnapshot>) => update({ payload: { ...snapshot, ...next, seq: ++seq } }), prefs: (nextScale: number) => prefs({ payload: { reduced_motion: false, scale: nextScale, docked: null, keyboard_mode: false } }) };
}

it('label_preview_beats_busy', async () => {
  try {
    const { mode, update } = await setupMode('preview', 'working', 0.5);
    expect(mode).toMatchObject({ hidden: false, textContent: 'Xem trước' });
    update({ source: 'demo' });
    expect(mode).toMatchObject({ hidden: false, textContent: 'Kịch bản mẫu' });
  } finally { vi.unstubAllGlobals(); }
});

it('label_busy_live_shows_dang_lam', async () => {
  try {
    const { mode } = await setupMode('live', 'working', 1);
    expect(mode).toMatchObject({ hidden: false, textContent: 'Đang làm' });
  } finally { vi.unstubAllGlobals(); }
});

it('label_hidden_in_mini', async () => {
  try {
    const { mode, glow, prefs } = await setupMode('live', 'working', 1);
    prefs(0.5);
    expect(mode.hidden).toBe(true);
    expect(glow.hidden).toBe(false);
    prefs(0.75);
    expect(mode.textContent).toBe('Đang làm');
  } finally { vi.unstubAllGlobals(); }
});

it('label_empty_when_idle', async () => {
  try {
    const { mode } = await setupMode('live', 'idle', 1);
    expect(mode).toMatchObject({ hidden: true, textContent: '' });
  } finally { vi.unstubAllGlobals(); }
});

it('glow_only_for_live_busy_states', async () => {
  try {
    const { glow, update } = await setupMode('live', 'idle', 1);
    for (const state of ['processing', 'planning', 'working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'multi_agent'] as const) {
      update({ state, source: 'live' });
      expect(glow.hidden, state).toBe(false);
      update({ state, source: 'preview' });
      expect(glow.hidden, `${state} preview`).toBe(true);
      update({ state, source: 'demo' });
      expect(glow.hidden, `${state} demo`).toBe(true);
    }
    for (const state of ['waiting', 'idle', 'completed', 'error', 'disconnected'] as const) {
      update({ state, source: 'live' });
      expect(glow.hidden, state).toBe(true);
    }
  } finally { vi.unstubAllGlobals(); }
});


it('dock_pose_sets_data_dock_and_inset', async () => {
  try {
    const { root, switchToNew } = await setupSwitch(true);
    const { PoseDirector } = await import('@u2ac/character-engine');
    const original = PoseDirector.prototype.pick;
    vi.spyOn(PoseDirector.prototype, 'pick').mockImplementation(function (...args) {
      const pose = original.apply(this, args);
      return pose && { ...pose, reason: 'dock', dock: 'left', inset: 0.25 };
    });
    switchToNew(true);
    expect(root.dataset.dock).toBe('left');
    expect(root.style.setProperty).toHaveBeenCalledWith('--inset', '0.25');
  } finally { vi.unstubAllGlobals(); }
});

it('non_dock_pose_clears_data_dock', async () => {
  try {
    const { root, switchToNew } = await setupSwitch(true);
    root.dataset.dock = 'right';
    switchToNew(true);
    expect(root.dataset.dock).toBeUndefined();
  } finally { vi.unstubAllGlobals(); }
});


it('attention_pose_lands_without_waiting_for_squash', async () => {
  try {
    const { layers, update, badge } = await setupMode('live', 'idle', 1, { distinctWaiting: true });
    update({ state: 'waiting' });
    expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'waiting' } });
    await new Promise((resolve) => setTimeout(resolve, 30));
    expect(layers.filter((layer) => !layer.hidden).map((layer) => layer.src)).toEqual(['waiting.png']);
    expect(badge.hidden).toBe(true); // The dedicated art now carries the cue.
  } finally { vi.unstubAllGlobals(); }
});


it('clears a superseded waiting badge before working art decodes', async () => {
  let releaseWaiting!: () => void;
  let releaseWorking!: () => void;
  const waiting = new Promise<void>((resolve) => { releaseWaiting = resolve; });
  const working = new Promise<void>((resolve) => { releaseWorking = resolve; });
  const workingAsset = view.states.working.asset_url;
  const decoding = new Set<string>();
  const { layers, update, badge } = await setupMode('live', 'idle', 1, {
    distinctWaiting: true,
    decode: (asset) => {
      decoding.add(asset);
      if (asset === 'waiting.png') return waiting;
      if (asset === workingAsset) return working;
    },
  });
  const shown = () => layers.filter((layer) => !layer.hidden).map((layer) => layer.src);
  try {
    update({ state: 'waiting', pending_approvals: 1 });
    await vi.waitFor(() => expect(decoding.has('waiting.png')).toBe(true));
    expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'waiting' } });

    update({ state: 'working', active_sessions: 1, pending_approvals: 0 });
    expect(badge.hidden).toBe(true);
    await vi.waitFor(() => expect(decoding.has(workingAsset)).toBe(true));
    expect(shown()).toEqual([view.states.idle.asset_url]);
    expect(badge.hidden).toBe(true);
  } finally {
    releaseWaiting();
    releaseWorking();
  }
  await vi.waitFor(() => expect(shown()).toEqual([workingAsset]));
  expect(badge.hidden).toBe(true);
});

it.each(['waiting', 'error', 'disconnected'] as const)('unpeeks and shows %s while attention art decodes and if it fails', async (state) => {
  let reject!: (reason: Error) => void;
  const pending = new Promise<void>((_, fail) => { reject = fail; });
  let decoding = false;
  const { layers, update, root, badge, status } = await setupMode('live', 'idle', 1, {
    decode: (asset) => {
      if (asset === 'attention.png') { decoding = true; return pending; }
    },
    docked: state,
  });
  vi.spyOn(console, 'error').mockImplementation(() => {});
  expect(root.dataset.dock).toBe('left');
  update({ state });
  try {
    expect(root.dataset.dock).toBeUndefined();
    expect(badge).toMatchObject({ hidden: false, dataset: { kind: state } });
    expect(status.hidden).toBe(true);
    await vi.waitFor(() => expect(decoding).toBe(true));
    expect(layers.some((layer) => !layer.hidden && layer.src === 'peek.png')).toBe(true);
  } finally {
    reject(new Error('decode failed'));
    await vi.waitFor(() => expect(status.hidden).toBe(false));
  }
  expect(layers.some((layer) => !layer.hidden && layer.src === 'peek.png')).toBe(true);
  expect(badge).toMatchObject({ hidden: false, dataset: { kind: state } });
});

it.each(['squash', 'pop'])('restores the visible pose when %s is superseded by a slow decode', async (phase) => {
  try {
    const { layers, switchToAsset, switchToNew, isDecoding } = await setupSwitch(false, true);
    const normal = `anim-${view.states.idle.animation} anim-settle`;
    await vi.waitFor(() => expect(layers.find((layer) => !layer.hidden)?.className).toBe(normal));
    switchToAsset('intermediate.png');
    await vi.waitFor(() => expect(layers.find((layer) => !layer.hidden)?.className).toBe(`anim-${phase}`), { interval: 5 });
    const visible = layers.find((layer) => !layer.hidden)!;
    const asset = visible.src;
    switchToNew();
    expect(visible.className).toBe(normal);
    await vi.waitFor(() => expect(isDecoding()).toBe(true));
    await new Promise((resolve) => setTimeout(resolve, 250));
    expect(visible.hidden).toBe(false);
    expect(visible.src).toBe(asset);
    expect(visible.className).toBe(normal);
  } finally { vi.unstubAllGlobals(); }
});

const dialogue: Dialogue = {
  schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] },
  lines: {
    'greet.morning': [{ text: 'Em đây, {goi}!', pose: 'speech' }],
    'click.head': [{ text: 'Chào chị!' }],
    'click.burst': [{ text: 'Ba lần rồi!' }],
    'menu.feed': [{ text: 'Em cảm ơn!' }],
    'drag.start': [{ text: 'Bắt đầu kéo!' }],
    'drag.drop': [{ text: 'Chạm đất!' }],
    'dock.enter': [{ text: 'Tới mép rồi!' }],
  },
};
const speechPack = {
  ...view,
  dialogue,
  states: { ...view.states, working: { ...view.states.working, asset_url: 'working.png' } },
  poses: { ...view.poses, speech: { asset_url: 'speech.png', animation: 'none' } },
  interactions: {
    ...view.interactions,
    zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 1, poses: [] }],
  },
};
const shown = { displayed: true, voiceAuthorized: false };
const greeting = { text: 'Em đây, chị!', durationMs: 3220 };

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => { resolve = r; });
  return { promise, resolve };
}

async function setupSpeech(options: {
  pack?: unknown; state?: UiSnapshot['state']; mode?: string;
  ipc?: (cmd: string) => unknown;
} = {}) {
  vi.resetModules();
  vi.useFakeTimers({ toFake: ['Date', 'performance', 'setTimeout', 'clearTimeout', 'setInterval', 'clearInterval'] });
  vi.setSystemTime(new Date(2026, 11, 7, 7));
  vi.mocked(invoke).mockReset();
  const visibility: boolean[] = [];
  const rigTransformsAtStaticHide: (string | undefined)[] = [];
  const decodes = vi.fn(async (_src: string, _image: ImageStub) => {});
  class ImageStub {
    src = ''; className = ''; style = {};
    private isHidden = true;
    get hidden() { return this.isHidden; }
    set hidden(value) { this.isHidden = value; if (value && layers.includes(this) && !rig.hidden) rigTransformsAtStaticHide.push((rig.children[0]?.style as { transform?: string })?.transform); recordVisibility(); }
    getAttribute() { return this.src; }
    decode() { return decodes(this.src, this); }
  }
  const layers = [new ImageStub(), new ImageStub()];
  function recordVisibility() {
    visibility.push((!rig.hidden && rig.children.length > 0) || layers.some(image => !image.hidden));
  }
  let rigHidden = true;
  const rig = {
    get hidden() { return rigHidden; },
    get clientWidth() { return rigHidden ? 0 : 256; },
    set hidden(value) { rigHidden = value; recordVisibility(); },
    className: '', style: { setProperty() {} }, children: [] as ImageStub[],
    ownerDocument: { createElement: () => new ImageStub() },
    append(image: ImageStub) { this.children.push(image); },
    replaceChildren() { this.children.length = 0; recordVisibility(); },
  };
  vi.stubGlobal('requestAnimationFrame', vi.fn(() => 1));
  vi.stubGlobal('cancelAnimationFrame', vi.fn());
  const handlers: Record<string, (event: Record<string, unknown>) => void> = {};
  const events: Record<string, (event: { payload: unknown }) => void> = {};
  const media = { matches: true, addEventListener: vi.fn() };
  const page = new EventTarget();
  vi.stubGlobal('addEventListener', page.addEventListener.bind(page));
  vi.stubGlobal('matchMedia', () => media);
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('innerWidth', 320);
  vi.stubGlobal('innerHeight', 320);
  let bodyFocused = false;
  const doc = {
    hidden: false,
    hasFocus: () => false,
    body: {
      focus() { bodyFocused = true; },
      blur() { bodyFocused = false; },
      matches: (selector: string) => selector === ':focus' && bodyFocused,
      removeAttribute() {},
    },
    querySelectorAll: () => layers,
    querySelector: (selector: string) => selector === '#rig' ? rig : ({ hidden: true, dataset: {}, setAttribute() {}, replaceChildren() {} }),
    addEventListener(name: string, handler: (event: Record<string, unknown>) => void) { handlers[name] = handler; },
    documentElement: { classList: { toggle() {} }, dataset: {}, style: { setProperty() {} } },
  };
  vi.stubGlobal('document', doc);
  let snapshot: UiSnapshot = {
    schema_version: '1.0', state: options.state ?? 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  let prefs = { reduced_motion: true, scale: 1, docked: null, keyboard_mode: true,
    speech_mode: options.mode ?? 'chatty', speech_address: 'chị', click_through: false };
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    events[name] = handler as (event: { payload: unknown }) => void;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_prefs') return prefs;
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'get_pack_view') return options.pack ?? speechPack;
    if (cmd === 'get_avatar_visible') return true;
    if (cmd === 'get_user_idle_ms') return options.ipc?.(cmd) ?? 'unknown';
    if (options.ipc) return options.ipc(cmd);
    if (cmd === 'show_bubble') return shown;
  });
  // Import spies after resetModules, so the overlay shares the same class prototypes.
  const engine = await import('@u2ac/character-engine');
  const pick = vi.spyOn(engine.SpeechDirector.prototype as SpeechDirector, 'pick');
  const react = vi.spyOn(engine.PoseDirector.prototype as PoseDirector, 'reactToSpeech');
  await import('../src/overlay');
  await vi.advanceTimersByTimeAsync(0);
  const emit = (name: string, payload?: unknown) => events[name]?.({ payload });
  return {
    emit, handlers, pick, react, decodes, rig, layers, visibility, rigTransformsAtStaticHide, page,
    setSystemMotion(matches: boolean) {
      media.matches = matches;
      for (const [, handler] of media.addEventListener.mock.calls) handler({ matches });
    },
    update(next: Partial<UiSnapshot>) {
      snapshot = { ...snapshot, ...next, seq: snapshot.seq + 1 };
      emit('u2ac://snapshot', snapshot);
    },
    prefs(next: Partial<typeof prefs>) { prefs = { ...prefs, ...next }; emit('u2ac://prefs', prefs); },
    hideDocument(hidden: boolean) { doc.hidden = hidden; handlers.visibilitychange({}); },
    calls: (cmd: string) => vi.mocked(invoke).mock.calls.filter(([name]) => name === cmd),
    tap: () => handlers.click({ clientX: 160, clientY: 160 }),
    keyPat: () => handlers.keydown?.({ key: 'Enter', preventDefault() {} }),
    drag: () => {
      handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
      handlers.pointermove({ buttons: 1, screenX: 120, screenY: 120 });
    },
  };
}

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); });
const advance = (ms = 0) => vi.advanceTimersByTimeAsync(ms);

const motionPack = {
  ...speechPack,
  motion: { idle_rig: true, rig: { layers: [{ id: 'body', asset: 'body.webp', z: 0, pivot: [0.5, 0.8], role: 'body', variants: {} }] } },
};

it('keeps static art until the actual rig image decodes and keeps the frozen rig until a new pack decodes', async () => {
  const overlay = await setupSpeech({ pack: speechPack, mode: 'silent' });
  const { decodes, layers, rig, visibility } = overlay;
  const rigDecode = deferred<void>();
  const staticDecode = deferred<void>();
  decodes.mockImplementation(async (src, image) => {
    if (src === 'body.webp' && rig.children.includes(image)) await rigDecode.promise;
    if (src === 'replacement.webp' && layers.includes(image)) await staticDecode.promise;
  });
  visibility.length = 0;
  overlay.emit('u2ac://pack', motionPack);
  await advance();
  expect(rig.children[0]?.src).toBe('body.webp');
  expect((rig.children[0]?.style as { transform?: string }).transform).toBeUndefined();
  expect(decodes).toHaveBeenCalledWith('body.webp', rig.children[0]);
  expect(rig.hidden).toBe(true);
  expect(layers.some(image => !image.hidden)).toBe(true);
  rigDecode.resolve();
  await advance();
  expect(rig.hidden).toBe(false);
  expect(overlay.rigTransformsAtStaticHide.at(-1)).toBe('matrix(1, 0, 0, 1, 0, 0)');

  overlay.emit('u2ac://pack', {
    ...speechPack, states: { ...speechPack.states, idle: { ...speechPack.states.idle, asset_url: 'replacement.webp' } },
  });
  await advance();
  expect(rig.hidden).toBe(false);
  expect(rig.children).toHaveLength(1);
  expect(decodes).toHaveBeenCalledWith('replacement.webp', layers.find(image => image.src === 'replacement.webp'));
  staticDecode.resolve();
  await advance();
  expect(rig.hidden).toBe(true);
  expect(rig.children).toHaveLength(0);
  expect(visibility).not.toContain(false);
});

async function setupBlinkRig() {
  const overlay = await setupSpeech({ mode: 'silent' });
  vi.spyOn(Math, 'random').mockReturnValue(0.5);
  const eye = {
    ...motionPack.motion.rig.layers[0], id: 'eyes', role: 'eyes', asset: 'open.webp',
    variants: { open: 'open.webp', closed: 'closed.webp' },
  };
  overlay.emit('u2ac://pack', { ...motionPack, motion: { ...motionPack.motion, rig: { layers: [eye, ...motionPack.motion.rig.layers] } } });
  await advance();
  expect(overlay.rig.children[0]?.src).toBe('open.webp');
  return { ...overlay, eye: overlay.rig.children[0] };
}

it('repaints only at blink edges under reduced motion and clears the pending timer when hidden', async () => {
  const overlay = await setupBlinkRig();
  const paint = vi.spyOn(overlay.rig, 'clientWidth', 'get');
  await advance(4499);
  expect(paint).not.toHaveBeenCalled();
  expect(overlay.eye.src).toBe('open.webp');
  await advance(1);
  expect(overlay.eye.src).toBe('closed.webp');
  await advance(119);
  expect(overlay.eye.src).toBe('closed.webp');
  await advance(1);
  expect(overlay.eye.src).toBe('open.webp');
  expect(vi.getTimerCount()).toBe(2); // Pose ticker and next blink edge.
  overlay.hideDocument(true);
  expect(vi.getTimerCount()).toBe(0);
});

it('keeps eyes open when the blink callback runs after both edges', async () => {
  const { eye } = await setupBlinkRig();
  const now = performance.now.bind(performance);
  // The timer is due at 4500 ms, but the monotonic clock reads 4650 ms when it runs.
  vi.spyOn(performance, 'now').mockImplementation(() => now() + 150);
  await advance(4500);
  expect(eye.src).toBe('open.webp');
});

it('clears the rig timer and pose ticker on pagehide and resumes on persisted pageshow', async () => {
  const overlay = await setupBlinkRig();
  expect(document.hidden).toBe(false);
  expect(vi.getTimerCount()).toBe(2);
  overlay.page.dispatchEvent(new Event('pagehide'));
  expect(vi.getTimerCount()).toBe(0);
  overlay.hideDocument(false);
  expect(vi.getTimerCount()).toBe(0);
  await advance(4500);
  expect(overlay.eye.src).toBe('open.webp');
  overlay.page.dispatchEvent(new Event('pageshow'));
  expect(vi.getTimerCount()).toBe(0);
  overlay.page.dispatchEvent(Object.assign(new Event('pageshow'), { persisted: true }));
  expect(vi.getTimerCount()).toBe(2);
  await advance(4499);
  expect(overlay.eye.src).toBe('open.webp');
  await advance(1);
  expect(overlay.eye.src).toBe('closed.webp');
});

it('keeps static art if the actual rig image fails to decode', async () => {
  const overlay = await setupSpeech({ pack: speechPack, mode: 'silent' });
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  overlay.decodes.mockImplementation(async (_src, image) => {
    if (overlay.rig.children.includes(image)) throw new Error('broken rig');
  });
  overlay.emit('u2ac://pack', motionPack);
  await advance();
  expect(overlay.rig.hidden).toBe(true);
  expect(overlay.layers.some(image => !image.hidden)).toBe(true);
  expect(warn).toHaveBeenCalledOnce();
});

it('keeps static art if a later eye variant fails to decode even though the open eyes decode', async () => {
  const overlay = await setupSpeech({ pack: speechPack, mode: 'silent' });
  const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
  const eye = {
    ...motionPack.motion.rig.layers[0], id: 'eyes', role: 'eyes', asset: 'open.webp',
    variants: { open: 'open.webp', half: 'half.webp', closed: 'closed.webp' },
  };
  overlay.decodes.mockImplementation(async (src) => {
    if (src === 'closed.webp') throw new Error('broken closed eyes');
  });
  overlay.emit('u2ac://pack', { ...motionPack, motion: { ...motionPack.motion, rig: { layers: [eye] } } });
  await advance();
  expect(overlay.rig.hidden).toBe(true);
  expect(overlay.layers.some(image => !image.hidden)).toBe(true);
  for (const url of Object.values(eye.variants)) {
    expect(overlay.decodes).toHaveBeenCalledWith(url, expect.anything());
  }
  expect(warn).toHaveBeenCalledOnce();
});

it('no_pack_does_not_poll_or_show', async () => {
  for (const pack of [{ warnings: [] }, view]) {
    const overlay = await setupSpeech({ pack });
    await advance(30_000);
    expect(overlay.calls('get_user_idle_ms')).toHaveLength(0);
    expect(overlay.calls('show_bubble')).toHaveLength(0);
    expect(overlay.calls('hide_bubble')).toHaveLength(0);
    vi.clearAllTimers();
    vi.useRealTimers();
  }
});

it.each(['visibility', 'document', 'pack'])('poll_visible_at_10s_and_ignore_stale_result (%s)', async (change) => {
  const old = deferred<{ millis: number }>();
  let queries = 0;
  const overlay = await setupSpeech({ state: 'working', ipc(cmd) {
    if (cmd === 'get_user_idle_ms') {
      if (++queries === 1) return old.promise;
      throw new Error('idle unavailable');
    }
  } });
  expect(queries).toBe(1);
  if (change === 'visibility') {
    overlay.emit('u2ac://avatar-visible', false);
    await advance(2000);
    overlay.emit('u2ac://avatar-visible', true);
  } else if (change === 'document') {
    overlay.hideDocument(true);
    await advance(2000);
    overlay.hideDocument(false);
  } else overlay.emit('u2ac://pack', { ...speechPack });
  old.resolve({ millis: 200_000 });
  await advance();
  expect(overlay.pick.mock.calls.some(([arg]) => arg.idleSampleMs === 200_000)).toBe(false);
  await advance(change === 'pack' ? 9999 : 7999);
  expect(queries).toBe(1);
  await advance(1);
  expect(queries).toBe(2);
  expect(overlay.pick.mock.calls.filter(([arg]) => arg.idleSampleMs !== undefined).map(([arg]) => arg.idleSampleMs)).toEqual([null]);
});

it('live_overlay_interaction_routes', async () => {
  const nativeStart = deferred<void>();
  const dock = deferred<[number, number]>();
  const overlay = await setupSpeech({ state: 'working', ipc(cmd) {
    if (cmd === 'show_bubble') return shown;
    if (cmd === 'start_drag') return nativeStart.promise;
    if (cmd === 'dock_on_drop') return dock.promise;
  } });
  overlay.tap(); await advance(100);
  overlay.emit('u2ac://keyboard-focus');
  overlay.keyPat(); await advance(100);
  overlay.keyPat(); await advance();
  overlay.emit('u2ac://pose-menu', 'feed'); await advance();
  expect(overlay.calls('report_click')).toHaveLength(3);
  expect(overlay.calls('show_bubble').map(([, args]) => args?.text)).toEqual([
    'Chào chị!', 'Chào chị!', 'Ba lần rồi!', 'Em cảm ơn!',
  ]);
  await advance(6000);
  overlay.drag();
  expect(overlay.calls('show_bubble')).toHaveLength(4);
  nativeStart.resolve(); await advance();
  expect(overlay.calls('show_bubble').at(-1)?.[1]?.text).toBe('Bắt đầu kéo!');
  // Keep the real drag active beyond the shared speech cooldown.
  for (let i = 0; i < 12; i++) {
    await advance(500);
    overlay.emit('tauri://move', { x: i, y: 0 });
  }
  overlay.emit('u2ac://drag-released', { id: 1, flung: false }); await advance();
  expect(overlay.calls('show_bubble').at(-1)?.[1]?.text).toBe('Bắt đầu kéo!');
  dock.resolve([0, 0]); await advance();
  expect(overlay.calls('show_bubble').at(-1)?.[1]?.text).toBe('Tới mép rồi!');
  overlay.emit('tauri://move', { x: 0, y: 0 });
  overlay.emit('tauri://resize', { width: 200, height: 200 });
  overlay.handlers.pointerup({ button: 0 }); await advance(1000);
  expect(overlay.calls('start_drag')).toHaveLength(1);
  expect(overlay.calls('dock_on_drop')).toHaveLength(1);
  expect(overlay.calls('show_bubble')).toHaveLength(6);
});

it.each(['not docked', 'sparse pack', 'dock failed'])('offers drop after the dock result (%s)', async (kind) => {
  const lines = { ...dialogue.lines };
  delete (lines as Partial<typeof lines>)['dock.enter'];
  const overlay = await setupSpeech({ state: 'working', pack: {
    ...speechPack, dialogue: { ...dialogue, lines: kind === 'sparse pack' ? lines : dialogue.lines },
  }, ipc(cmd) {
    if (cmd === 'show_bubble') return shown;
    if (cmd === 'dock_on_drop') {
      if (kind === 'dock failed') throw new Error('dock failed');
      return kind === 'not docked' ? null : [0, 0];
    }
  } });
  overlay.drag(); await advance();
  for (let i = 0; i < 12; i++) {
    await advance(500);
    overlay.emit('tauri://move', { x: i, y: 0 });
  }
  overlay.emit('u2ac://drag-released', { id: 1, flung: false }); await advance();
  expect(overlay.calls('show_bubble').map(([, args]) => args?.text)).toEqual(['Bắt đầu kéo!', 'Chạm đất!']);
});

it('preserves comeback when a poll reaches the native throttle early', async () => {
  let probes = 0;
  let lastArrival = -Infinity;
  const overlay = await setupSpeech({ state: 'working', pack: {
    ...speechPack, dialogue: { ...dialogue, lines: {
      ...dialogue.lines, 'greet.comeback': [{ text: 'Mừng chị trở lại!' }],
    } },
  }, ipc(cmd) {
    if (cmd === 'show_bubble') return shown;
    if (cmd !== 'get_user_idle_ms') return;
    const probe = ++probes;
    return new Promise((resolve) => setTimeout(() => {
      const arrival = performance.now();
      if (arrival - lastArrival < 10_000) return resolve('throttled');
      lastArrival = arrival;
      resolve({ millis: probe === 1 ? 200_000 : 400 });
    }, probe === 1 ? 60 : 20));
  } });
  await advance(20_100);
  expect(probes).toBe(3);
  expect(overlay.pick.mock.calls.filter(([arg]) => arg.idleSampleMs !== undefined).map(([arg]) => arg.idleSampleMs)).toEqual([200_000, 400]);
  expect(overlay.calls('show_bubble').map(([, args]) => args?.text)).toEqual(['Mừng chị trở lại!']);
});

it.each(['false', 'error'])('rejected_show_leaves_greeting_available (%s)', async (failure) => {
  let shows = 0;
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd !== 'show_bubble') return null;
    if (++shows > 1) return shown;
    if (failure === 'error') throw new Error('show failed');
    return { ...shown, displayed: false };
  } });
  expect(invoke).toHaveBeenCalledWith('show_bubble', { text: 'Em đây, chị!', durationMs: 3220 });
  expect(overlay.react).not.toHaveBeenCalled();
  await advance(1000);
  expect(overlay.calls('show_bubble')).toEqual([['show_bubble', greeting], ['show_bubble', greeting]]);
  expect(overlay.react).toHaveBeenCalledExactlyOnceWith('speech', expect.any(Number));
  await advance(30_000);
  expect(shows).toBe(2);
});

it.each(['attention', 'click-through'])('attention_hide_cancels_inflight_pose (%s)', async (kind) => {
  const first = deferred<typeof shown>();
  let shows = 0;
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd === 'show_bubble') return ++shows === 1 ? first.promise : shown;
    return null;
  } });
  const decode = deferred<void>();
  overlay.decodes.mockImplementation(() => decode.promise);
  const suppress = (on: boolean) => kind === 'attention'
    ? overlay.update({ state: on ? 'waiting' : 'idle' })
    : overlay.prefs({ click_through: on });
  expect(overlay.calls('show_bubble')).toEqual([['show_bubble', greeting]]);
  overlay.tap(); // must be discarded on suppression
  overlay.update({ state: 'working' });
  await advance();
  expect(overlay.decodes).toHaveBeenCalledWith('working.png', expect.anything());
  suppress(true);
  expect(invoke).toHaveBeenCalledWith('hide_bubble'); // before any pending decode or show acknowledgment
  await advance(2000);
  expect(overlay.calls('hide_bubble')).toHaveLength(1);
  suppress(false);
  overlay.update({ state: 'idle' });
  await advance(1000);
  expect(shows).toBe(1);
  first.resolve(shown);
  await advance();
  expect(overlay.calls('show_bubble')).toEqual([['show_bubble', greeting], ['show_bubble', greeting]]);
  expect(overlay.react).toHaveBeenCalledTimes(1);
  suppress(true);
  suppress(false);
  await advance(30_000);
  expect(shows).toBe(2);
  decode.resolve();
});

it('only the latest queued input is evaluated after settlement', async () => {
  const first = deferred<typeof shown>();
  let shows = 0;
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd === 'show_bubble') return ++shows === 1 ? first.promise : shown;
    return null;
  } });
  overlay.tap();
  overlay.emit('u2ac://pose-menu', 'feed');
  overlay.update({ state: 'working' });
  await advance();
  expect(shows).toBe(1);
  first.resolve(shown);
  await advance();
  expect(overlay.calls('show_bubble').map(([, args]) => args?.text)).toEqual(['Em đây, chị!', 'Em cảm ơn!']);
  expect(overlay.pick.mock.lastCall?.[0].snapshot.state).toBe('working');
});

it('reports system motion before showing without writing saved prefs', async () => {
  const motion = deferred<void>();
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd === 'set_bubble_system_motion') return motion.promise;
    if (cmd === 'show_bubble') return shown;
    return null;
  } });
  expect(overlay.calls('set_bubble_system_motion')).toEqual([['set_bubble_system_motion', { on: true }]]);
  expect(overlay.calls('show_bubble')).toHaveLength(0);
  motion.resolve(); await advance();
  expect(overlay.calls('show_bubble')).toHaveLength(1);
  overlay.setSystemMotion(false);
  await advance();
  expect(overlay.calls('set_bubble_system_motion').at(-1)).toEqual(['set_bubble_system_motion', { on: false }]);
  expect(overlay.calls('set_reduced_motion')).toHaveLength(0);
});

it('activity-only snapshots update speech without restarting a pending pose decode', async () => {
  const overlay = await setupSpeech({ state: 'working' });
  const decode = deferred<void>();
  overlay.decodes.mockImplementation(() => decode.promise);
  const engine = await import('@u2ac/character-engine');
  const posePick = vi.spyOn(engine.PoseDirector.prototype, 'pick');
  overlay.update({ state: 'idle' });
  const picks = posePick.mock.calls.length;
  overlay.update({ activity_seq: 9, tool_category: 'mcp' });
  expect(overlay.pick.mock.lastCall?.[0].snapshot.activity_seq).toBe(9);
  expect(posePick).toHaveBeenCalledTimes(picks);
  decode.resolve();
});

it('uses the latest media value if it changes before initial motion sync settles', async () => {
  const initial = deferred<void>();
  const changed = deferred<void>();
  let sends = 0;
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd === 'set_bubble_system_motion') return ++sends === 1 ? initial.promise : changed.promise;
    return null;
  } });
  overlay.setSystemMotion(false);
  initial.resolve(); await advance();
  expect(overlay.calls('set_bubble_system_motion').at(-1)).toEqual(['set_bubble_system_motion', { on: false }]);
  expect(overlay.calls('show_bubble')).toHaveLength(0);
  changed.resolve(); await advance();
  expect(overlay.calls('show_bubble')).toEqual([['show_bubble', greeting]]);
});

it('does not replay a drop from before a speech preference change if native start acknowledges late', async () => {
  const nativeStart = deferred<void>();
  const overlay = await setupSpeech({ state: 'working', ipc(cmd) {
    if (cmd === 'start_drag') return nativeStart.promise;
    if (cmd === 'dock_on_drop') return [0, 0];
    if (cmd === 'show_bubble') return shown;
    return null;
  } });
  overlay.drag();
  overlay.emit('u2ac://drag-released', { id: 1, flung: false });
  overlay.prefs({ speech_address: 'anh' });
  nativeStart.resolve(); await advance();
  expect(overlay.calls('dock_on_drop')).toHaveLength(1);
  expect(overlay.calls('show_bubble')).toHaveLength(0);
});

it.each(['startup', 'media change'])('blocks speech after failed motion sync until a tick retry succeeds (%s)', async (phase) => {
  const startup = phase === 'startup';
  const failOn = startup ? 1 : 2;
  const retry = deferred<void>();
  let sends = 0;
  const overlay = await setupSpeech({ ipc(cmd) {
    if (cmd === 'set_bubble_system_motion') {
      if (++sends === failOn) throw new Error('motion IPC unavailable');
      if (sends > failOn) return retry.promise;
    }
    if (cmd === 'show_bubble') return shown;
    return null;
  } });
  if (!startup) {
    expect(overlay.calls('show_bubble')).toEqual([['show_bubble', greeting]]);
    overlay.setSystemMotion(false);
    await advance();
    overlay.tap();
    await advance();
  }
  const previousShows = startup ? 0 : 1;
  expect(overlay.calls('show_bubble')).toHaveLength(previousShows);
  await advance(999);
  expect(sends).toBe(failOn);
  await advance(1);
  expect(sends).toBe(failOn + 1);
  expect(overlay.calls('set_bubble_system_motion').at(-1)).toEqual(['set_bubble_system_motion', { on: startup }]);
  expect(overlay.calls('show_bubble')).toHaveLength(previousShows);
  retry.resolve();
  await advance();
  expect(overlay.calls('show_bubble')).toHaveLength(previousShows + 1);
  expect(overlay.calls('show_bubble').at(-1)?.[1]?.text).toBe(startup ? 'Em đây, chị!' : 'Chào chị!');
});

function startDrag(handlers: Awaited<ReturnType<typeof setupInteractive>>['handlers']) {
  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  handlers.pointermove({ buttons: 1, screenX: 120, screenY: 120 });
}

it('stops a fling on primary press and measures the next threshold on screen', async () => {
  const { handlers, release, shown } = await setupInteractive(false);
  const calls = (command: string) => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === command);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(0);
  handlers.pointerup({ button: 0 });
  handlers.pointerdown({ button: 0, clientX: 100, clientY: 100, screenX: 300, screenY: 200 });
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('drag_button').map(([, args]) => args)).toEqual([
    { id: 1, pressed: true }, { id: 1, pressed: false }, { id: 2, pressed: true },
  ]);
  release(1, true); // The old native completion was already queued.
  handlers.pointermove({ buttons: 1, clientX: 130, clientY: 100, screenX: 301, screenY: 200 });
  await vi.advanceTimersByTimeAsync(800);
  expect(calls('start_drag')).toHaveLength(1);
  expect(calls('dock_on_drop')).toHaveLength(0);
  expect(shown()).toEqual([view.states.idle.asset_url]);
  handlers.pointermove({ buttons: 1, clientX: 130, clientY: 100, screenX: 304, screenY: 200 });
  await vi.advanceTimersByTimeAsync(0);
  expect(calls('start_drag').at(-1)?.[1]).toEqual({ id: 2 });
});

it('preserves up/down order when the first button IPC acknowledges late', async () => {
  const { handlers } = await setupInteractive(false);
  const down = deferred<void>();
  const ipc = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((cmd, args) => cmd === 'drag_button' && args?.id === 1 && args.pressed ? down.promise : ipc(cmd, args));
  const edges = () => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'drag_button').map(([, args]) => args);
  startDrag(handlers);
  handlers.pointerup({ button: 0 });
  startDrag(handlers);
  expect(edges()).toEqual([{ id: 1, pressed: true }]);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'start_drag')).toHaveLength(0);
  down.resolve();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_drag', { id: 2 }));
  expect(edges()).toEqual([{ id: 1, pressed: true }, { id: 1, pressed: false }, { id: 2, pressed: true }]);
  expect(invoke).not.toHaveBeenCalledWith('start_drag', { id: 1 });
});

it('click-through cancels a hop before it can dock', async () => {
  const { handlers, release, visible, setPrefs } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  release();
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  setPrefs({ click_through: true });
  await vi.advanceTimersByTimeAsync(800);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(0);
});

it('syncs OS reduced motion without pack dialogue', async () => {
  await setupInteractive(false, false, true);
  expect(invoke).toHaveBeenCalledWith('set_bubble_system_motion', { on: true });
});

it.each([[true, false], [false, true]])('reduced_motion_spawns_no_particles (pref %s, system %s)', async (pref, system) => {
  const { handlers, particles, visible, shown, moveHandlers, release } = await setupInteractive(false, pref, system);
  for (let i = 0; i < 3; i++) handlers.click({ clientX: 160, clientY: 40 });
  await vi.waitFor(() => expect(shown()).toEqual(['r.png']));
  expect(particles).toHaveLength(0);
  expect(visible().classList.contains('anim-spin-soft')).toBe(false);
  startDrag(handlers);
  await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
  const now = vi.spyOn(performance, 'now').mockReturnValue(100);
  moveHandlers.forEach((handler) => handler({ payload: { x: 40, y: 5 } }));
  now.mockReturnValue(150);
  moveHandlers.forEach((handler) => handler({ payload: { x: 90, y: 5 } }));
  expect(visible().properties.has('--tilt')).toBe(false);
  release();
  await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('dock_on_drop', { id: 1 }));
  expect(visible().classList.contains('anim-hop-soft')).toBe(false);
});

it('particles_capped_at_30', async () => {
  const { handlers, particles } = await setupInteractive();
  handlers.click({ clientX: 160, clientY: 40 });
  const oldest = particles[0];
  for (let i = 0; i < 12; i++) handlers.click({ clientX: 160, clientY: 40 });
  expect(particles).toHaveLength(30);
  expect(particles).not.toContain(oldest);
  particles[0].dispatchEvent(new Event('animationend'));
  expect(particles).toHaveLength(29);
});

it('hidden_window_clears_particles', async () => {
  const { handlers, particles } = await setupInteractive();
  handlers.click({ clientX: 160, clientY: 40 });
  expect(particles.length).toBeGreaterThan(0);
  Object.assign(document, { hidden: true });
  handlers.visibilitychange({});
  expect(particles).toHaveLength(0);
});

it('burst_spins_the_visible_layer', async () => {
  const { handlers, visible, shown } = await setupInteractive();
  for (let i = 0; i < 3; i++) handlers.click({ clientX: 160, clientY: 40 });
  await vi.waitFor(() => expect(shown()).toEqual(['r.png']));
  expect(visible().classList.contains('anim-spin-soft')).toBe(true);
  handlers.animationend({ target: visible(), animationName: 'spin-soft' });
  expect(visible().classList.contains('anim-spin-soft')).toBe(false);
});

it('drop_calls_dock_on_drop_once', async () => {
  const { handlers, release, shown, visible } = await setupInteractive(false);
  startDrag(handlers);
  await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
  handlers.pointerup({ button: 0 });
  handlers.pointercancel({});
  release();
  release(); // Duplicate completion cannot schedule another drop.
  await vi.waitFor(() => expect(shown()).toEqual([view.states.idle.asset_url]));
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});

it('own_moves_do_not_retrigger_drop', async () => {
  const { handlers, moveHandlers, release, shown, visible } = await setupInteractive(false);
  const move = (x: number) => moveHandlers.forEach((handler) => handler({ payload: { x, y: 0 } }));
  move(1);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  startDrag(handlers);
  await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
  move(2);
  release();
  await vi.waitFor(() => expect(shown()).toEqual([view.states.idle.asset_url]), { timeout: 1500 });
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
  move(3);
  move(4);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});

it('window_moves_tilt_against_the_drag_and_release_resets_it', async () => {
  const { handlers, moveHandlers, release, shown, visible } = await setupInteractive(false);
  startDrag(handlers);
  await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
  const now = vi.spyOn(performance, 'now').mockReturnValue(100);
  moveHandlers.forEach((handler) => handler({ payload: { x: 40, y: 5 } }));
  now.mockReturnValue(150);
  moveHandlers.forEach((handler) => handler({ payload: { x: 90, y: 5 } }));
  expect(visible().properties.get('--tilt')).toBe('-8deg');
  release();
  expect(visible().properties.get('--tilt')).toBe('0deg');
  await vi.waitFor(() => expect(shown()).toEqual([view.states.idle.asset_url]));
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
});


it('quick_click_after_native_release_still_docks_once', async () => {
  const { handlers, release, shown, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-squash')).toBe(true);
  await vi.advanceTimersByTimeAsync(90);
  expect(shown()).toEqual(['d.png']);

  // A completed native drop waits while a click is held, without reviving the fling.
  release(1, true);
  const click = { button: 0, clientX: 160, clientY: 40, screenX: 160, screenY: 40 };
  handlers.pointerdown(click);
  handlers.pointerup(click);
  handlers.click(click);
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-squash')).toBe(true);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  await vi.advanceTimersByTimeAsync(90);
  expect(shown()).toEqual(['r.png']);
  expect(visible().classList.contains('anim-pop')).toBe(true);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  await vi.advanceTimersByTimeAsync(800);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});

it('stale_release_and_start_response_cannot_dock_during_a_newer_drag', async () => {
  const { handlers, release, shown, visible } = await setupInteractive(false);
  let resolveStart!: () => void;
  const pending = new Promise<void>((resolve) => { resolveStart = resolve; });
  const ipc = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation((cmd, args) => cmd === 'start_drag' && args?.id === 1 ? pending : ipc(cmd, args));
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(0);
  handlers.pointerup({ button: 0 });
  startDrag(handlers);
  release(1, true);
  resolveStart();
  await vi.advanceTimersByTimeAsync(90);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  expect(shown()).toEqual(['d.png']);
  expect(visible().classList.contains('anim-hop-soft')).toBe(false);
  release(2);
  await vi.advanceTimersByTimeAsync(0);
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});

it.each(['hidden', 'interrupted'])('only docks the interrupted hop while visible (%s)', async (reason) => {
  const { handlers, release, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  release();
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  if (reason === 'hidden') {
    Object.assign(document, { hidden: true });
    handlers.visibilitychange({});
    expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  }
  await vi.advanceTimersByTimeAsync(800);
  expect(visible().classList.contains('anim-hop-soft')).toBe(false);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(reason === 'hidden' ? 0 : 1);
});

it.each([
  [false, 'click'], [true, 'click'], [false, 'drag'], [true, 'drag'],
] as const)('a held second press defers docking (reduced motion %s, then %s)', async (reduced, next) => {
  const { handlers, release, shown, visible } = await setupInteractive(false, reduced);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  const calls = (command: string) => vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === command);
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(90);
  expect(shown()).toEqual(['d.png']);

  // Native release was received before the next press, but the hop is not scheduled yet.
  release(1, true);
  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  await vi.advanceTimersByTimeAsync(800);
  expect(calls('dock_on_drop')).toHaveLength(0);
  if (next === 'drag') {
    handlers.pointermove({ buttons: 1, screenX: 120, screenY: 120 });
    await vi.advanceTimersByTimeAsync(90);
    expect(shown()).toEqual(['d.png']);
    expect(calls('dock_on_drop')).toHaveLength(0);
    release(2);
  }
  handlers.pointerup({ button: 0 });
  await vi.advanceTimersByTimeAsync(0);
  if (!reduced) {
    expect(visible().classList.contains('anim-hop-soft')).toBe(true);
    expect(calls('dock_on_drop')).toHaveLength(0);
    handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  }
  await vi.advanceTimersByTimeAsync(800);
  expect(calls('start_drag')).toHaveLength(next === 'drag' ? 2 : 1);
  expect(calls('dock_on_drop')).toHaveLength(1);
});

it.each(['pointercancel', 'blur'])('%s abandons a second press before native completion', async (event) => {
  const { handlers, release, shown, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(90);
  handlers[event]({}); // Losing the original drag stream is not a release.
  expect(shown()).toEqual(['d.png']);
  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  handlers[event]({});
  release(1, true);
  await vi.advanceTimersByTimeAsync(90);
  expect(shown()).toEqual([view.states.idle.asset_url]);
  expect(visible().classList.contains('anim-hop-soft')).toBe(false);
  await vi.advanceTimersByTimeAsync(800);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
});

it.each([
  ['pointercancel', false], ['pointercancel', true], ['blur', false], ['blur', true],
] as const)('%s abandons the drop blocked by a second press (reduced motion %s)', async (event, reduced) => {
  const { handlers, release, visible } = await setupInteractive(false, reduced);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  await vi.advanceTimersByTimeAsync(0);

  // The next press loses its stream while it is blocking the first drop.
  release();
  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  await vi.advanceTimersByTimeAsync(0);
  handlers[event]({});
  await vi.advanceTimersByTimeAsync(800);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  handlers.pointerup({ button: 0 });
  await vi.advanceTimersByTimeAsync(800);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });

  // Abandoning the old drop does not prevent the next native drag from docking.
  startDrag(handlers);
  release(3);
  await vi.advanceTimersByTimeAsync(0);
  if (!reduced) handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});

it('cancelling a second press abandons an already running hop', async () => {
  const { handlers, release, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  release();
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);

  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  handlers.pointercancel({});
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  await vi.advanceTimersByTimeAsync(800);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
});

it('a hop already running cannot dock while a later press is held', async () => {
  const { handlers, release, visible } = await setupInteractive(false);
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
  startDrag(handlers);
  release();
  await vi.advanceTimersByTimeAsync(0);
  expect(visible().classList.contains('anim-hop-soft')).toBe(true);

  handlers.pointerdown({ button: 0, screenX: 100, screenY: 100 });
  handlers.animationend({ target: visible(), animationName: 'hop-soft' });
  await vi.advanceTimersByTimeAsync(800);
  expect(invoke).not.toHaveBeenCalledWith('dock_on_drop', { id: 1 });
  handlers.pointerup({ button: 0 });
  await vi.advanceTimersByTimeAsync(0);
  expect(vi.mocked(invoke).mock.calls.filter(([cmd]) => cmd === 'dock_on_drop')).toHaveLength(1);
});
