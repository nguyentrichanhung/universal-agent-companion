import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { notebookApi } from '../src/notebook';
import { watchGrowth } from '../src/growth-ipc';

describe('notebook contract', () => {
  it('exposes notebook commands and growth watcher', () => {
    expect(notebookApi.claimQuest).toBeTypeOf('function');
    expect(notebookApi.previewImport).toBeTypeOf('function');
    expect(watchGrowth).toBeTypeOf('function');
  });
});

import { vi } from 'vitest';
import { listen } from '@tauri-apps/api/event';
import { mountNotebook, type NotebookView } from '../src/notebook';
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

class ElementStub {
  children: ElementStub[] = []; textContent = ''; attributes: Record<string, string> = {}; value = ''; disabled = false;
  handlers: Record<string, (event: { preventDefault(): void }) => void> = {};
  ownerDocument = documentStub;
  constructor(public tag: string) {}
  setAttribute(key: string, value: string) { this.attributes[key] = value; }
  append(...nodes: ElementStub[]) { this.children.push(...nodes); }
  replaceChildren(...nodes: ElementStub[]) { this.children = nodes; }
  addEventListener(name: string, cb: (event: { preventDefault(): void }) => void) { this.handlers[name] = cb; }
  click() { if (!this.disabled) this.handlers.click?.({ preventDefault() {} }); }
  contains(node: ElementStub | null) { return node !== null && descendants(this).includes(node); }
  focus() { documentStub.activeElement = this; this.handlers.focus?.({ preventDefault() {} }); }
  getAttribute(key: string) { return this.attributes[key] ?? null; }
  querySelectorAll(selector: string) { return selector === "[data-focus-key]" ? descendants(this).filter(x => x.attributes["data-focus-key"] !== undefined) : []; }
  set innerHTML(_: string) { throw new Error('HTML sink'); }
}
const documentStub = Object.assign(new EventTarget(), { createElement: (tag: string) => new ElementStub(tag), createElementNS: (_ns: string, tag: string) => new ElementStub(tag), activeElement: null as ElementStub | null });
function growthChanged() { documentStub.dispatchEvent(new CustomEvent('u2ac://growth')); }
const fixture: NotebookView = {
  growth: { seq: 1, epoch: 1, pack_generation: 0, mood: 39, mood_tier: 'low', affinity: 2000, satiety: 29.85, level: 5, nickname: '<b>tên</b>', newly_unlocked: [], cues: [] },
  display_name: 'Rose', title: 'Người giữ hoa hồng', portrait_url: null, companion_ms: 0,
  week: { week: '2026-12-07', days: [], rewarded1: false, rewarded3: false, rewarded7: false },
  quests: { day: '2026-12-07', slots: [{ id: 'signin-1', label: 'Điểm danh', target: 1, progress: 1, claimed: false }, { id: 'prompt', label: 'Prompt', target: 5, progress: 2, claimed: false }, { id: 'feed', label: 'Ăn', target: 1, progress: 0, claimed: false }] },
  achievements: Array.from({ length: 43 }, (_, i) => ({ id: `${i}`, title: `Thành tựu ${i}`, description: 'Mô tả', unlocked_at_ms: null })),
  journal: Array.from({ length: 12 }, (_, i) => ({ at_ms: i, text: `Dòng ${i}` })), recovered: false, rewarded_rounds_left: 3, memory_faces: [], reduced_motion: false,
};
function descendants(node: ElementStub): ElementStub[] { return [node, ...node.children.flatMap(descendants)]; }

it.each(['?tab=games', ''])('consumes notebook tab requests once the listener is ready (URL %j)', async (search) => {
  const root = new ElementStub('main');
  root.ownerDocument = Object.assign(new EventTarget(), {
    createElement: documentStub.createElement, createElementNS: documentStub.createElementNS,
    activeElement: null, defaultView: { location: { search } },
  });
  const ready = Promise.withResolvers<void>();
  let notify: (() => void) | undefined;
  let pending: string | null = null;
  const requestGames = () => { pending = 'games'; notify?.(); };
  const takeTab = vi.fn(async () => { const tab = pending; pending = null; return tab; });
  vi.mocked(listen).mockImplementation(async (event, cb) => {
    if (event === 'u2ac://notebook-tab') {
      await ready.promise;
      notify = () => cb({ event, id: 0, payload: null });
    }
    return () => {};
  });
  const api = { ...notebookApi, takeTab, get: vi.fn().mockResolvedValue(fixture) };
  const dispose = mountNotebook(root as unknown as HTMLElement, api);
  try {
    const tab = (label: string) => descendants(root).find(x => x.attributes.role === 'tab' && x.textContent === label)!;
    const games = tab('Trò chơi');
    expect(games.attributes['aria-selected']).toBe(search ? 'true' : 'false');
    tab('Tổng quan').click();
    requestGames(); // The notification is lost before listen resolves.
    expect(games.attributes['aria-selected']).toBe('false');
    expect(takeTab).not.toHaveBeenCalled();
    ready.resolve();
    await vi.waitFor(() => expect(games.attributes['aria-selected']).toBe('true'));
    tab('Tổng quan').click();
    notify?.(); // Repeated notification must not replay the consumed request.
    await vi.waitFor(() => expect(takeTab).toHaveBeenCalledTimes(2));
    expect(games.attributes['aria-selected']).toBe('false');
    requestGames();
    await vi.waitFor(() => expect(games.attributes['aria-selected']).toBe('true'));
  } finally { dispose(); }
});

it('renders the projection safely and forwards quest claims', async () => {
  vi.mocked(listen).mockResolvedValue(() => {});
  const claimQuest = vi.fn().mockResolvedValue(undefined);
  const api = { ...notebookApi, get: vi.fn().mockResolvedValue(fixture), claimQuest };
  const root = new ElementStub('main'); const dispose = mountNotebook(root as unknown as HTMLElement, api);
  await vi.waitFor(() => expect(descendants(root).some(x => x.textContent === '<b>tên</b>')).toBe(true));
  expect(descendants(root).filter(x => x.attributes.role === 'tab').map(x => x.textContent)).toEqual(['Tổng quan','Nhiệm vụ','Thành tựu','Nhật ký','Trò chơi','Cài đặt']);
  expect(descendants(root).some(x => x.textContent === 'Độ no: 30 / 100 ')).toBe(true);
  descendants(root).find(x => x.textContent === 'Nhiệm vụ' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => /^\d+\/\d+$/.test(x.textContent)).map(x => x.textContent)).toEqual(['1/1','2/5','0/1']);
  descendants(root).find(x => x.textContent === 'Nhận thưởng' && !x.disabled)!.click();
  await vi.waitFor(() => expect(claimQuest).toHaveBeenCalledWith({ day: '2026-12-07', id: 'signin-1' }));
  descendants(root).find(x => x.textContent === 'Thành tựu' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => x.attributes.role === 'gridcell')).toHaveLength(43);
  descendants(root).find(x => x.textContent === 'Nhật ký' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => x.tag === 'li')).toHaveLength(12);
  dispose();
});

function setup(apiOverrides: Partial<typeof notebookApi> = {}) {
  const events: Record<string, () => void> = {};
  vi.mocked(listen).mockImplementation(async (event, handler) => { events[event] = () => handler({ payload: undefined } as never); return () => {}; });
  const api = { ...notebookApi, get: vi.fn().mockResolvedValue(fixture), ...apiOverrides };
  const root = new ElementStub('main');
  const dispose = mountNotebook(root as unknown as HTMLElement, api);
  const button = (text: string) => descendants(root).find(x => x.tag === 'button' && x.textContent === text)!;
  return { root, api, events, dispose, button };
}
async function ready(s: ReturnType<typeof setup>) { await vi.waitFor(() => expect(s.api.get).toHaveBeenCalled()); await vi.waitFor(() => expect(s.button('Điểm danh')).toBeDefined()); }
function deferred<T>() { let resolve!: (value: T) => void; const promise = new Promise<T>(r => { resolve = r; }); return { promise, resolve }; }

it('preserves focused quest and achievement controls through invalidations', async () => {
  const s = setup(); await ready(s);
  s.button('Nhiệm vụ').click(); const claim = s.button('Nhận thưởng'); claim.focus();
  growthChanged(); await vi.waitFor(() => expect(s.api.get).toHaveBeenCalledTimes(2));
  await vi.waitFor(() => expect(documentStub.activeElement).toBe(s.button('Nhận thưởng')));
  s.button('Thành tựu').click();
  const cards = () => descendants(s.root).filter(x => x.attributes.role === 'gridcell');
  cards()[4].focus();
  s.events['u2ac://prefs'](); await vi.waitFor(() => expect(s.api.get).toHaveBeenCalledTimes(3));
  await vi.waitFor(() => expect(documentStub.activeElement).toBe(cards()[4]));
  expect((cards()[4] as unknown as HTMLButtonElement).tabIndex).toBe(0);
  s.dispose();
});

it('cancels a preview without importing', async () => {
  const importCode = vi.fn().mockResolvedValue(undefined);
  const s = setup({ importCode, previewImport: vi.fn().mockResolvedValue({ token: 'staged', level: 5, achievement_count: 4, first_seen: 0 }) }); await ready(s);
  s.button('Cài đặt').click(); s.button('Xem trước mã nhập').click();
  await vi.waitFor(() => expect(s.button('Hủy nhập')).toBeDefined());
  expect(importCode).not.toHaveBeenCalled(); s.button('Hủy nhập').click();
  expect(importCode).not.toHaveBeenCalled(); expect(s.button('Xác nhận nhập')).toBeUndefined(); s.dispose();
});

it('imports only the staged token after confirmation', async () => {
  const importCode = vi.fn().mockResolvedValue(undefined);
  const s = setup({ importCode, previewImport: vi.fn().mockResolvedValue({ token: 'staged', level: 5, achievement_count: 4, first_seen: 0 }) }); await ready(s);
  s.button('Cài đặt').click(); s.button('Xem trước mã nhập').click();
  await vi.waitFor(() => expect(s.button('Xác nhận nhập')).toBeDefined());
  expect(importCode).not.toHaveBeenCalled(); s.button('Xác nhận nhập').click();
  await vi.waitFor(() => expect(importCode).toHaveBeenCalledWith({ token: 'staged' })); s.dispose();
});

it('requires two separate reset confirmations', async () => {
  const reset = vi.fn().mockResolvedValue(undefined); const s = setup({ reset }); await ready(s);
  s.button('Cài đặt').click(); s.button('Đặt lại dữ liệu').click();
  expect(reset).not.toHaveBeenCalled(); expect(s.button('Xác nhận đặt lại')).toBeUndefined();
  s.button('Tiếp tục').click(); expect(reset).not.toHaveBeenCalled();
  s.button('Xác nhận đặt lại').click(); await vi.waitFor(() => expect(reset).toHaveBeenCalledOnce()); s.dispose();
});

it('discards an older projection that resolves after a newer one', async () => {
  const old = deferred<NotebookView>(); const recent = deferred<NotebookView>();
  const get = vi.fn().mockResolvedValueOnce(fixture).mockReturnValueOnce(old.promise).mockReturnValueOnce(recent.promise);
  const s = setup({ get }); await ready(s);
  growthChanged(); s.events['u2ac://pack']();
  recent.resolve({ ...fixture, growth: { ...fixture.growth, nickname: 'Mới' } });
  await vi.waitFor(() => expect(descendants(s.root).some(x => x.textContent === 'Mới')).toBe(true));
  old.resolve({ ...fixture, growth: { ...fixture.growth, nickname: 'Cũ' } });
  await old.promise; await Promise.resolve();
  expect(descendants(s.root).some(x => x.textContent === 'Cũ')).toBe(false); s.dispose();
});

it('reuses a game mount, updates rewards and remounts only when its inputs change', async () => {
  const events: Record<string, () => void> = {};
  vi.mocked(listen).mockImplementation(async (event, handler) => { events[event] = () => handler({ payload: undefined } as never); return () => {}; });
  const get = vi.fn().mockResolvedValue(fixture);
  const root = new ElementStub('main'); const cleanup = vi.fn(); const mount = vi.fn(() => cleanup);
  const dispose = mountNotebook(root as unknown as HTMLElement, { ...notebookApi, get }, mount);
  await vi.waitFor(() => expect(descendants(root).some(x => x.textContent === 'Điểm danh')).toBe(true));
  descendants(root).find(x => x.tag === 'button' && x.textContent === 'Trò chơi')!.click();
  expect(mount).toHaveBeenCalledTimes(1);
  get.mockResolvedValueOnce({ ...fixture, rewarded_rounds_left: 2 }); growthChanged();
  await vi.waitFor(() => expect(descendants(root).some(x => x.textContent === 'Lượt có thưởng còn lại: 2')).toBe(true));
  expect(mount).toHaveBeenCalledTimes(1); expect(cleanup).not.toHaveBeenCalled();
  get.mockResolvedValueOnce({ ...fixture, reduced_motion: true }); events['u2ac://prefs']();
  await vi.waitFor(() => expect(mount).toHaveBeenCalledTimes(2)); expect(cleanup).toHaveBeenCalledTimes(1);
  descendants(root).find(x => x.tag === 'button' && x.textContent === 'Tổng quan')!.click();
  expect(cleanup).toHaveBeenCalledTimes(2); dispose();
});

it('invalidates a game immediately on a pack switch, even if its faces are unchanged', async () => {
  const pending = deferred<NotebookView>();
  const get = vi.fn().mockResolvedValueOnce(fixture).mockReturnValueOnce(pending.promise);
  const events: Record<string, () => void> = {};
  vi.mocked(listen).mockImplementation(async (event, handler) => {
    events[event] = () => handler({ payload: undefined } as never);
    return () => {};
  });
  const cleanup = vi.fn();
  const mount = vi.fn(() => cleanup);
  const root = new ElementStub('main');
  const dispose = mountNotebook(root as unknown as HTMLElement, { ...notebookApi, get }, mount);
  await vi.waitFor(() => expect(descendants(root).some(x => x.textContent === 'Điểm danh')).toBe(true));
  const tab = (label: string) => descendants(root).find(x => x.tag === 'button' && x.textContent === label)!;
  tab('Trò chơi').click();
  events['u2ac://pack']();
  expect(cleanup).toHaveBeenCalledOnce();
  tab('Tổng quan').click();
  tab('Trò chơi').click();
  expect(mount).toHaveBeenCalledOnce();
  pending.resolve(fixture);
  await vi.waitFor(() => expect(mount).toHaveBeenCalledTimes(2));
  dispose();
});


it('rounds every displayed stat and its accessible value without changing the projection', async () => {
  const view = { ...fixture, growth: { ...fixture.growth, mood: 39.49, affinity: 2000.5, satiety: 29.5 } };
  const s = setup({ get: vi.fn().mockResolvedValue(view) }); await ready(s);
  const meters = descendants(s.root).filter(x => x.tag === 'meter');
  expect(meters.map(x => x.value)).toEqual([39, 2001, 30]);
  expect(meters.map(x => x.attributes['aria-valuenow'])).toEqual(['39', '2001', '30']);
  for (const text of ['Tâm trạng: 39 / 100 ', 'Độ thân: 2001 / 10000 ', 'Độ no: 30 / 100 ']) {
    expect(descendants(s.root).some(x => x.textContent === text)).toBe(true);
  }
  expect(view.growth.satiety).toBe(29.5); s.dispose();
});

it('declares flat meter track and fill styles', () => {
  const css = readFileSync(new URL('../src/notebook.css', import.meta.url), 'utf8');
  for (const selector of ['meter::-webkit-meter-bar', 'meter::-webkit-meter-optimum-value', 'meter::-webkit-meter-suboptimum-value', 'meter::-webkit-meter-even-less-good-value', 'meter::-moz-meter-bar']) {
    const block = css.split(`${selector} {`)[1]?.split('}')[0];
    expect(block).toBeDefined();
    const isTrack = selector === 'meter::-webkit-meter-bar';
    expect(block).toContain(`background: var(--book-${isTrack ? 'disabled-bg' : 'meter-fill'})`);
    expect(block).not.toMatch(/gradient/i);
  }
});

it('includes the notebook entry in the avatar popup', () => {
  const main = readFileSync(new URL('../src-tauri/src/main.rs', import.meta.url), 'utf8');
  const showMenu = main.split('fn show_pose_menu(')[1].split('fn dispatch_menu_event(')[0];
  expect(showMenu).toMatch(/notebook::MENU_ID[\s\S]*?menu\.append\(&notebook\)[\s\S]*?window\.popup_menu\(&menu\)/);
});

it('keeps the dark meter fill at least 3:1 against its track', () => {
  const css = readFileSync(new URL('../src/notebook.css', import.meta.url), 'utf8');
  const dark = css.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? '';
  const luminance = (selector: string) => {
    const token = css.match(new RegExp(`${selector}\\s*\\{\\s*background:\\s*var\\((--[\\w-]+)\\)`))?.[1];
    const hex = dark.match(new RegExp(`${token}:\\s*#([0-9a-f]{6})`, 'i'))?.[1];
    expect(hex).toBeDefined();
    return [0, 2, 4].reduce((sum, i, index) => {
      const c = parseInt(hex!.slice(i, i + 2), 16) / 255;
      return sum + [0.2126, 0.7152, 0.0722][index] * (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
    }, 0);
  };
  const track = luminance('meter::-webkit-meter-bar');
  for (const value of ['optimum', 'suboptimum', 'even-less-good']) {
    const fill = luminance(`meter::-webkit-meter-${value}-value`);
    expect((Math.max(track, fill) + 0.05) / (Math.min(track, fill) + 0.05)).toBeGreaterThanOrEqual(3);
  }
});
