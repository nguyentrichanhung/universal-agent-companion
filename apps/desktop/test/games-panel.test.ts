import { afterEach, expect, it, vi } from 'vitest';
import { mountGamePanel, roundClock, type GamePanelOptions } from '../src/games/panel';

it('freezes the clock during blur and scales only simulation time', () => {
  const clock = roundClock(100, 1);
  clock.focus(false, 600);
  clock.focus(false, 1600);
  expect(clock.read(2600)).toEqual({ activeMs: 500, simulationMs: 500 });
  clock.focus(true, 2600);
  expect(clock.read(3100)).toEqual({ activeMs: 1000, simulationMs: 1000 });
  expect(roundClock(100, .7).read(1100)).toEqual({ activeMs: 1000, simulationMs: 700 });
  expect(roundClock(100, 1).read(1100)).toEqual({ activeMs: 1000, simulationMs: 1000 });
});

class ElementStub extends EventTarget {
  children: ElementStub[] = [];
  attributes = new Map<string, string>();
  textContent = '';
  className = '';
  src = '';
  tabIndex = 0;
  disabled = false;
  hidden = false;
  constructor(readonly tag: string, readonly ownerDocument: DocumentStub) { super(); }
  setAttribute(key: string, value: string) { this.attributes.set(key, value); }
  getAttribute(key: string) { return this.attributes.get(key) ?? null; }
  append(...nodes: ElementStub[]) { this.children.push(...nodes); }
  replaceChildren(...nodes: ElementStub[]) { this.children = nodes; }
  contains(node: ElementStub | null): boolean { return node === this || this.children.some(child => child.contains(node)); }
  focus() { this.ownerDocument.activeElement = this; this.dispatchEvent(new Event('focus')); }
  click() { if (!this.disabled) this.dispatchEvent(new Event('click')); }
  key(key: string) {
    const runDefault = this.dispatchEvent(Object.assign(new Event('keydown', { cancelable: true }), { key }));
    // Native buttons synthesize one click for keyboard activation.
    if (runDefault && this.tag === 'button' && (key === 'Enter' || key === ' ')) this.click();
  }
  getBoundingClientRect() { return { left: 10, width: 200 }; }
}

class DocumentStub extends EventTarget {
  activeElement: ElementStub | null = null;
  hidden = false;
  focused = true;
  defaultView = new EventTarget();
  hasFocus() { return this.focused; }
  createElement(tag: string) { return new ElementStub(tag, this); }
  createElementNS(_ns: string, tag: string) { return this.createElement(tag); }
}

const descendants = (node: ElementStub): ElementStub[] => [node, ...node.children.flatMap(descendants)];
const faces = Array.from({ length: 8 }, (_, i) => ({ id: `face-${i}`, url: `pack://face-${i}.webp` }));
const cleanups: (() => void)[] = [];
afterEach(() => { cleanups.splice(0).forEach(dispose => dispose()); vi.restoreAllMocks(); vi.unstubAllGlobals(); });

function setup(overrides: Partial<GamePanelOptions> = {}) {
  const doc = new DocumentStub();
  const root = doc.createElement('main');
  let now = 0;
  let nextFrame = 0;
  const frames = new Map<number, FrameRequestCallback>();
  vi.stubGlobal('performance', { now: () => now });
  vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => { frames.set(++nextFrame, cb); return nextFrame; });
  vi.stubGlobal('cancelAnimationFrame', (id: number) => frames.delete(id));
  const rng = vi.spyOn(Math, 'random').mockReturnValue(.5);
  const begin = vi.fn<GamePanelOptions['begin']>().mockResolvedValue('round-1');
  const finish = vi.fn<GamePanelOptions['finish']>().mockResolvedValue({ grade: 'draw', rewarded: false });
  const mount = (options = overrides) => mountGamePanel(root as unknown as HTMLElement, {
    portraitUrl: 'pack://portrait.webp', memoryFaces: faces, reducedMotion: false, begin, finish, ...options,
  });
  const dispose = mount();
  cleanups.push(dispose);
  const find = (predicate: (node: ElementStub) => boolean) => descendants(root).find(predicate);
  const button = (text: string) => find(n => n.tag === 'button' && n.textContent === text);
  const part = (name: string) => find(n => (n.getAttribute('class') ?? n.className) === `game-${name}`)!;
  const tiles = () => part('tiles').children;
  return {
    doc, rng, begin, finish, dispose, mount, button, part, tiles, frames,
    start: async (title: string) => { button(title)!.click(); await Promise.resolve(); },
    clockAt(ms: number) { now = ms; },
    frameAt(ms: number) { now = ms; const run = [...frames.values()]; frames.clear(); run.forEach(cb => cb(ms)); },
    focus(focused: boolean) { doc.focused = focused; doc.defaultView.dispatchEvent(new Event(focused ? 'focus' : 'blur')); },
    hide(hidden: boolean) { doc.hidden = hidden; doc.dispatchEvent(new Event('visibilitychange')); },
    score: () => Number(part('score').textContent.match(/\d+/)?.[0]),
  };
}

it.each([
  { game: 'bubble', title: 'Bong bóng', spawn: 500, rate: 1 },
  { game: 'bubble', title: 'Bong bóng', spawn: 500, rate: .7 },
  { game: 'catch', title: 'Hứng bánh', spawn: 900, rate: 1 },
  { game: 'catch', title: 'Hứng bánh', spawn: 900, rate: .7 },
])('$game at $rate× finishes exactly at the active deadline without another tick or input', async ({ game, title, spawn, rate }) => {
  const s = setup({ reducedMotion: rate === .7 });
  await s.start(title);
  const previousSpawn = (30_000 * rate - spawn) / rate;
  s.frameAt(previousSpawn);
  expect(s.rng).toHaveBeenCalledTimes(2);
  s.frameAt(29_999);
  expect(s.finish).not.toHaveBeenCalled();
  const activate = game === 'bubble' ? () => s.tiles()[8].click() : () => s.part('arena').key('ArrowRight');
  const score = s.score();
  s.frameAt(30_000);
  s.frameAt(30_001);
  activate();
  expect(s.finish).toHaveBeenCalledExactlyOnceWith('round-1', expect.objectContaining({ game, score }));
  expect(s.rng).toHaveBeenCalledTimes(2);
  expect(s.score()).toBe(score);
  await Promise.resolve();
  expect(s.part('status').textContent).toContain('Hòa');
  expect(s.part('status').textContent).toContain('Không có thưởng');
  await s.start(title);
  expect(s.begin).toHaveBeenCalledTimes(2);
});

it('checks the deadline even if a click beats the next frame', async () => {
  const s = setup();
  await s.start('Bong bóng');
  s.frameAt(29_999);
  expect(s.finish).not.toHaveBeenCalled();
  s.clockAt(30_000);
  s.tiles()[8].click();
  expect(s.finish).toHaveBeenCalledExactlyOnceWith('round-1', { game: 'bubble', score: 0, combo_max: 0 });
  expect(s.frames.size).toBe(0);
});

it('does not score a Catch collision in the time skipped by a late deadline frame', async () => {
  const s = setup();
  await s.start('Hứng bánh');
  s.frameAt(27_400); // One cake spawns above the centre of the basket.
  s.frameAt(27_500);
  expect(s.score()).toBe(0);
  s.frameAt(30_000); // With another tick the cake could reach the basket.
  expect(s.finish).toHaveBeenCalledExactlyOnceWith('round-1', {
    game: 'catch', score: 0, combo_max: 0, caught: 0, missed: 0,
  });
});

it('uses active time for the reduced-motion countdown and simulation time for the first spawn', async () => {
  const s = setup({ reducedMotion: true });
  await s.start('Bong bóng');
  s.frameAt(500);
  expect(s.rng).not.toHaveBeenCalled();
  s.frameAt(715);
  expect(s.rng).toHaveBeenCalledTimes(2);
  s.tiles()[8].click();
  expect(s.score()).toBe(12);
  expect(s.part('spark')).toBeUndefined();
  s.frameAt(1000);
  expect(s.part('hud').children[1].textContent).toBe('Còn 29 giây');
  s.focus(false);
  s.frameAt(3000);
  expect(s.part('hud').children[1].textContent).toBe('Còn 29 giây');
  s.focus(true);
  s.frameAt(4000);
  expect(s.part('hud').children[1].textContent).toBe('Còn 28 giây');
});

it('uses one Bubble activation path and keeps the same roving buttons across frames', async () => {
  const s = setup();
  await s.start('Bong bóng');
  const cells = s.tiles();
  expect(cells.filter(tile => tile.tabIndex === 0)).toEqual([cells[0]]);
  cells[3].focus();
  cells[3].key('ArrowRight');
  expect(s.doc.activeElement).toBe(cells[0]);
  cells[0].key('ArrowUp');
  expect(s.doc.activeElement).toBe(cells[12]);
  s.frameAt(500);
  expect(s.doc.activeElement).toBe(s.tiles()[12]);
  cells[8].click();
  const pointerPopScore = s.score();
  expect(pointerPopScore).toBe(12);
  s.frameAt(2000);
  cells[8].key(' ');
  expect(s.score() - pointerPopScore).toBe(pointerPopScore);
});

it('moves the basket by pointer or .07 per arrow, but not while the document is blurred', async () => {
  const s = setup();
  await s.start('Hứng bánh');
  const arena = s.part('arena');
  const basketX = () => Number(arena.children.at(-1)?.getAttribute('x')) / 100 + .09;
  expect(basketX()).toBeCloseTo(.5);
  arena.key('ArrowRight');
  expect(basketX()).toBeCloseTo(.57);
  const pointer = () => arena.dispatchEvent(Object.assign(new Event('pointermove'), { clientX: 60 }));
  pointer();
  expect(basketX()).toBeCloseTo(.25);
  s.focus(false);
  arena.key('ArrowLeft');
  expect(basketX()).toBeCloseTo(.25);
  expect(s.frames.size).toBe(0);
});

it('does not let a hidden deadline frame submit before tab exit', async () => {
  const s = setup();
  await s.start('Hứng bánh');
  s.frameAt(29_999);
  s.clockAt(30_000);
  s.hide(true);
  s.frameAt(32_000);
  s.part('arena').key('ArrowRight');
  s.dispose();
  s.hide(false);
  s.frameAt(33_000);
  expect(s.finish).not.toHaveBeenCalled();
  expect(s.frames.size).toBe(0);
});

async function flipMismatch(s: ReturnType<typeof setup>) {
  s.rng.mockReturnValue(.999); // Fisher–Yates leaves the supplied order intact.
  await s.start('Lật hình');
  s.tiles()[0].key('Enter');
  s.tiles()[1].click();
  expect(s.tiles().slice(0, 2).map(tile => tile.children[0]?.src)).toEqual([faces[0].url, faces[1].url]);
}

it('pauses the Memory mismatch and time left until the window is focused and visible', async () => {
  const s = setup({ reducedMotion: true });
  await flipMismatch(s);
  s.frameAt(400);
  s.focus(false);
  s.hide(true);
  s.clockAt(2000);
  s.focus(true);
  s.frameAt(2400);
  s.tiles()[2].key('Enter');
  expect(s.tiles()[0].children[0]?.src).toBe(faces[0].url);
  expect(s.tiles()[2].children.some(child => child.tag === 'img')).toBe(false);
  s.hide(false);
  s.frameAt(2899);
  expect(s.tiles()[1].children[0]?.src).toBe(faces[1].url);
  s.frameAt(2900);
  expect(s.tiles()[0].children.some(child => child.tag === 'img')).toBe(false);
  s.frameAt(61_999);
  expect(s.finish).not.toHaveBeenCalled();
  s.frameAt(62_000);
  expect(s.finish).toHaveBeenCalledExactlyOnceWith('round-1', { game: 'memory', score: 0, combo_max: 0, matched: 0, moves: 1, remaining_ms: 0 });
});

it('disposes a paused mismatch without submitting and starts fresh with the new pack', async () => {
  const s = setup();
  await flipMismatch(s);
  s.focus(false);
  s.dispose();
  s.focus(true);
  s.frameAt(61_000);
  expect(s.finish).not.toHaveBeenCalled();
  expect(s.frames.size).toBe(0);
  const newFaces = faces.map(face => ({ ...face, url: `${face.url}?next` }));
  cleanups.push(s.mount({ memoryFaces: newFaces }));
  await s.start('Lật hình');
  s.tiles()[0].click();
  expect(s.tiles()[0].children[0]?.src).toBe(newFaces[0].url);
});

it('finishes Memory on the eighth pair without waiting for time to expire', async () => {
  const s = setup();
  s.rng.mockReturnValue(.999);
  await s.start('Lật hình');
  for (let i = 0; i < 8; i++) { s.tiles()[i].click(); s.tiles()[i + 8].click(); }
  expect(s.finish).toHaveBeenCalledExactlyOnceWith('round-1', expect.objectContaining({ game: 'memory', matched: 8, remaining_ms: 60_000 }));
});

it('hides Memory when there are fewer than eight distinct face IDs', () => {
  const s = setup({ memoryFaces: [...faces.slice(0, 7), faces[0]] });
  expect(s.button('Lật hình')).toBeUndefined();
  expect(s.button('Bong bóng')).toBeDefined();
});

it('holds one pending start, and ignores its reply after disposal', async () => {
  let reply!: (roundId: string) => void;
  const begin = vi.fn(() => new Promise<string>(resolve => { reply = resolve; }));
  const s = setup({ begin });
  await s.start('Bong bóng');
  await s.start('Hứng bánh');
  expect(begin).toHaveBeenCalledExactlyOnceWith('bubble');
  expect(s.frames.size).toBe(0);
  s.dispose();
  reply('stale-round');
  await Promise.resolve();
  s.frameAt(31_000);
  expect(s.frames.size).toBe(0);
  expect(s.finish).not.toHaveBeenCalled();
  expect(s.button('Bong bóng')).toBeUndefined();
});

it('ignores a finish reply after disposal and cancels listeners', async () => {
  let reply!: (result: { grade: 'win'; rewarded: boolean }) => void;
  const finish = vi.fn(() => new Promise<{ grade: 'win'; rewarded: boolean }>(resolve => { reply = resolve; }));
  const s = setup({ finish });
  await s.start('Bong bóng');
  const oldButton = s.button('Bong bóng')!;
  const oldStatus = s.part('status');
  s.frameAt(30_000);
  expect(finish).toHaveBeenCalledOnce();
  oldButton.click();
  expect(s.begin).toHaveBeenCalledOnce();
  s.dispose();
  reply({ grade: 'win', rewarded: true });
  await Promise.resolve();
  oldButton.click();
  expect(s.begin).toHaveBeenCalledOnce();
  expect(oldStatus.textContent).not.toContain('Đã nhận thưởng');
  expect(s.frames.size).toBe(0);
});
