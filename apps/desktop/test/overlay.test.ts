import { expect, it, vi } from 'vitest';
import type { UiSnapshot } from '@u2ac/character-engine';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

it('retires the previous pose and shows the error badge when decoding fails', async () => {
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
    documentElement: { classList: { toggle() {} } },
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
    if (cmd === 'get_prefs') return { reduced_motion: false };
    if (cmd === 'get_snapshot') return previous;
    return { ...view, states: { ...view.states, error: { ...view.states.error, from_state: 'error', asset_url: broken } } };
  });
  const error = vi.spyOn(console, 'error').mockImplementation(() => {});
  try {
    await import('../src/overlay');
    await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.completed.asset_url)).toBe(true));
    update({ payload: { ...previous, seq: 2, state: 'error' } });
    await vi.waitFor(() => expect(badge).toMatchObject({ hidden: false, dataset: { kind: 'error' } }));
    expect(layers.every((layer) => layer.hidden)).toBe(true);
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
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#badge' ? { hidden: true, dataset: {}, setAttribute() {} } : {},
    addEventListener() {},
    documentElement: { classList: { toggle() {} } },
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
    if (cmd === 'get_prefs') return { reduced_motion: reducedMotion };
    if (cmd === 'get_snapshot') return snapshot;
    return view;
  });
  await import('../src/overlay');
  await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.idle.asset_url)).toBe(true));
  return { layers, switchToNew: (sameIdle = false) => switchPack?.({ payload: { ...view, states: { ...view.states, idle: { ...view.states.idle, asset_url: sameIdle ? view.states.idle.asset_url : newAsset } } } }), release, releaseDisplay, isDisplayDecoding: () => decodingDisplay, newAsset, isDecoding: () => decodingNew, offDomDecodes: () => [...offDomDecodes] };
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
    expect(idle?.className).toBe(`anim-${view.states.idle.animation} anim-settle`);
  } finally { vi.unstubAllGlobals(); }
});

async function setupInteractive(failDrag = true) {
  vi.resetModules();
  vi.mocked(invoke).mockReset();
  class ImageStub {
    src = '';
    hidden = true;
    className = '';
    getAttribute() { return this.src; }
    async decode() {}
  }
  const layers = [new ImageStub(), new ImageStub()];
  const handlers: Record<string, (event: Record<string, unknown>) => void> = {};
  vi.stubGlobal('Image', ImageStub);
  vi.stubGlobal('innerWidth', 320);
  vi.stubGlobal('innerHeight', 320);
  vi.stubGlobal('document', {
    querySelectorAll: () => layers,
    querySelector: (id: string) => id === '#badge' ? { hidden: true, dataset: {}, setAttribute() {} } : {},
    addEventListener(name: string, handler: (event: Record<string, unknown>) => void) { handlers[name] = handler; },
    documentElement: { classList: { toggle() {} } },
  });
  const snapshot: UiSnapshot = {
    schema_version: '1.0', state: 'idle', seq: 1, active_sessions: 0, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null,
  };
  const menuHandlers: ((event: { payload: string }) => void)[] = [];
  const moveHandlers: ((event: { payload: unknown }) => void)[] = [];
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://pose-menu') menuHandlers.push(handler as (event: { payload: string }) => void);
    if (name === 'tauri://move') moveHandlers.push(handler as (event: { payload: unknown }) => void);
    return () => {};
  });
  const interactive = {
    ...view,
    poses: { r: { asset_url: 'r.png', animation: 'react-soft' }, m: { asset_url: 'm.png', animation: 'react-soft' }, d: { asset_url: 'd.png', animation: 'react-soft' } },
    interactions: { ...view.interactions, drag: 'd', zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 0.5, poses: ['r'] }], menu: [{ id: 'feed', label: 'Cho ăn', poses: ['m'] }] },
  };
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_prefs') return { reduced_motion: false };
    if (cmd === 'get_snapshot') return snapshot;
    if (cmd === 'get_pack_view') return interactive;
    if (cmd === 'start_drag' && failDrag) throw new Error('no drag');
    return undefined;
  });
  await import('../src/overlay');
  await vi.waitFor(() => expect(layers.some((layer) => !layer.hidden && layer.src === view.states.idle.asset_url)).toBe(true));
  const shown = () => layers.filter((layer) => !layer.hidden).map((layer) => layer.src);
  return { handlers, menuHandlers, moveHandlers, shown };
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
    const { handlers, menuHandlers, shown } = await setupInteractive();
    const event = { preventDefault: vi.fn() };
    handlers.contextmenu(event);
    expect(event.preventDefault).toHaveBeenCalled();
    expect(invoke).toHaveBeenCalledWith('show_pose_menu');
    menuHandlers.forEach((handler) => handler({ payload: 'feed' }));
    await vi.waitFor(() => expect(shown()).toEqual(['m.png']));
  } finally { vi.unstubAllGlobals(); }
});

it('failed_drag_returns_to_state_pose', async () => {
  try {
    const { handlers, shown } = await setupInteractive();
    handlers.pointerdown({ button: 0, clientX: 100, clientY: 100 });
    handlers.pointermove({ buttons: 1, clientX: 120, clientY: 120 });
    await vi.waitFor(() => expect(invoke).toHaveBeenCalledWith('start_drag'));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(shown()).toEqual([view.states.idle.asset_url]);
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

it('native_drag_ends_when_window_stops_moving', async () => {
  try {
    const { handlers, moveHandlers, shown } = await setupInteractive(false);
    handlers.pointerdown({ button: 0, clientX: 100, clientY: 100 });
    handlers.pointermove({ buttons: 1, clientX: 120, clientY: 120 });
    await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
    moveHandlers.forEach((handler) => handler({ payload: { x: 1, y: 2 } }));
    await new Promise((resolve) => setTimeout(resolve, 300));
    expect(shown()).toEqual(['d.png']);
    await vi.waitFor(() => expect(shown()).toEqual([view.states.idle.asset_url]), { timeout: 1500 });
  } finally { vi.unstubAllGlobals(); }
});

it('pointer_move_without_button_ends_drag', async () => {
  try {
    const { handlers, shown } = await setupInteractive(false);
    handlers.pointerdown({ button: 0, clientX: 100, clientY: 100 });
    handlers.pointermove({ buttons: 1, clientX: 120, clientY: 120 });
    await vi.waitFor(() => expect(shown()).toEqual(['d.png']));
    handlers.pointermove({ buttons: 0, clientX: 130, clientY: 130 });
    await vi.waitFor(() => expect(shown()).toEqual([view.states.idle.asset_url]));
  } finally { vi.unstubAllGlobals(); }
});
