import { expect, it } from 'vitest';
import golden from '../../../fixtures/golden/pack-view.test-pack.json';
import { PoseDirector, SpeechDirector } from '../src';
import type { Dialogue, GrowthContext, Interactions, PackView, UiSnapshot } from '../src';

const base = golden as unknown as PackView;
const noon = new Date(2026, 5, 10, 12);
const night = new Date(2026, 5, 10, 23);
const at = (ms: number) => new Date(noon.getTime() + ms);
const snapshot: UiSnapshot = {
  schema_version: '1.0', state: 'idle', active_sessions: 1, pending_approvals: 0,
  connection: 'listening', source: 'live', transient_until_ms: null, seq: 1,
};
const context: GrowthContext = { mood: 'low', level: 7, satiety: 29 };
const click = { type: 'click', zone: 'head' } as const;
const silent = { mode: 'silent', address: null } as const;
const lines: Dialogue['lines'] = {
  'click.head': [
    { text: 'Em chào anh.' },
    { text: '{ten}, em hơi buồn.', when: { night: false, mood: 'low', bond_min: 7, satiety_below: 30 } },
  ],
  'click.burst': [{ text: 'Bấm ba lần.' }],
  'growth.egg': [{ text: 'Trứng phục sinh!' }],
  'growth.levelup': [{ text: 'Lên cấp!' }],
  'growth.hungry': [{ text: 'Em đói.' }],
  'game.win': [{ text: 'Thắng rồi!', when: { mood: 'high' } }],
};

function speechHarness(dialogueLines = lines) {
  const director = new SpeechDirector(() => 0);
  const view: PackView = {
    ...base, dialogue: { schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] }, lines: dialogueLines },
  };
  director.setView(view);
  type Options = Partial<Parameters<SpeechDirector['pick']>[0]>;
  function lineAt(nowMs: number, options: Options = {}) {
    const line = director.pick({ snapshot, nowMs, localTime: noon, prefs: { mode: 'quiet', address: null }, ...options });
    if (line) expect(director.settle(line.offerId, nowMs)).toBe(true);
    return line;
  }
  return { director, view, lineAt };
}

it('prefers matching conditions, combines predicates and falls back to the address for blank names', () => {
  function lineAt(growth: GrowthContext | undefined) {
    const speech = speechHarness();
    speech.director.setGrowth(growth);
    return speech.lineAt(0, { event: click });
  }
  expect(lineAt({ mood: 'low', level: 7, satiety: 29, nickname: 'Anh An' })).toMatchObject({ text: 'Anh An, em hơi buồn.' });
  expect(lineAt({ mood: 'low', level: 6, satiety: 29 })?.text).toBe('Em chào anh.');
  expect(lineAt({ mood: 'low', level: 7, satiety: 30 })?.text).toBe('Em chào anh.');
  expect(lineAt({ ...context, mood: 'mid' })?.text).toBe('Em chào anh.');
  expect(lineAt(undefined)?.text).toBe('Em chào anh.');
  expect(lineAt({ ...context, nickname: '  ' })?.text).toBe('anh, em hơi buồn.');
});

it('filters before anti-repeat and keeps night and growth predicates conjunctive', () => {
  const speech = speechHarness({ ...lines, 'idle.night': [{ text: 'not at night', when: { mood: 'low', night: false } }] });
  speech.director.setGrowth(context);
  expect(speech.lineAt(0, { event: click })?.text).toBe('anh, em hơi buồn.');
  expect(speech.lineAt(2000, { event: click })?.text).toBe('Em chào anh.');
  expect(speech.lineAt(4000, { event: click })?.text).toBe('anh, em hơi buồn.');
  expect(speech.lineAt(6000, { event: click, localTime: night })).toBeNull();
});

it('holds a growth cue for a live snapshot without attention and uses the normal cooldown', () => {
  const speech = speechHarness();
  speech.lineAt(0, { event: click });
  speech.director.requestGrowth('growth.levelup');
  function requestedLinesDuring(states: ('waiting' | 'error' | 'disconnected' | 'preview')[]) {
    return states.map((state, i) => speech.lineAt(6000 + i, {
      snapshot: state === 'preview' ? { ...snapshot, source: state } : { ...snapshot, state },
    }));
  }
  expect(speech.lineAt(5999)).toBeNull();
  expect(requestedLinesDuring(['waiting', 'error', 'disconnected', 'preview'])).toEqual([null, null, null, null]);
  expect(speech.lineAt(6004, { localTime: night })).toBeNull();
  expect(speech.lineAt(6005, { prefs: silent, event: click })?.key).toBe('click.head');
  expect(speech.lineAt(12_005)?.key).toBe('growth.levelup');
  expect(speech.lineAt(18_005)).toBeNull();
});

it('holds an unmatched cue, replaces it with the next request and clears it on demand or a pack switch', () => {
  const speech = speechHarness();
  speech.director.setGrowth(context);
  speech.director.requestGrowth('game.win');
  expect(speech.lineAt(0)).toBeNull();
  speech.director.setGrowth({ ...context, mood: 'high' });
  expect(speech.lineAt(1)?.key).toBe('game.win');
  speech.director.requestGrowth('growth.levelup');
  speech.director.requestGrowth('game.win');
  expect(speech.lineAt(6001)?.key).toBe('game.win');
  speech.director.requestGrowth('growth.levelup');
  speech.director.clearGrowthRequest();
  expect(speech.lineAt(12_001)).toBeNull();
  speech.director.requestGrowth('growth.levelup');
  speech.director.setView({ ...speech.view });
  expect(speech.lineAt(12_002)).toBeNull();
});

it('uses the requested daily egg in place of one burst click response, even in silent mode', () => {
  const speech = speechHarness();
  speech.director.requestGrowth('growth.egg');
  expect(speech.lineAt(0)).toBeNull();
  const options = { event: click, prefs: silent };
  expect(speech.lineAt(1, options)?.key).toBe('click.head');
  expect(speech.lineAt(501, options)?.key).toBe('click.head');
  expect(speech.lineAt(1001, options)?.key).toBe('growth.egg');
  speech.lineAt(2000, options);
  speech.lineAt(2500, options);
  expect(speech.lineAt(3000, options)?.key).toBe('click.burst');
});

it.each(['idle', 'sleeping', 'greet'] as const)('only offers hungry cues proactively while %s and below 30, at most hourly', (state) => {
  const speech = speechHarness();
  const resting = { snapshot: { ...snapshot, state } };
  speech.director.setGrowth({ ...context, satiety: 30 });
  speech.director.requestGrowth('growth.hungry');
  expect(speech.lineAt(0, resting)).toBeNull();
  speech.director.setGrowth(context);
  expect(speech.lineAt(1, { snapshot: { ...snapshot, state: 'working' } })).toBeNull();
  expect(speech.lineAt(2, { ...resting, event: click })?.key).toBe('click.head');
  expect(speech.lineAt(6002, resting)?.key).toBe('growth.hungry');
  speech.director.requestGrowth('growth.hungry');
  expect(speech.lineAt(3_606_001, resting)).toBeNull();
  expect(speech.lineAt(3_606_002, resting)?.key).toBe('growth.hungry');
});

const poses = ['idle', 'bond-idle', 'egg', 'dock', 'drag', 'celebrate', 'burst', 'click', 'night', 'holiday'];
const poseView: PackView = {
  ...base,
  poses: Object.fromEntries(poses.map((id) => [id, { asset_url: id, animation: 'react-soft' }] as const)),
  interactions: {
    busy_click: [], burst: [], menu: [], variants: {}, night: ['night'], calendar: [{ date: '12-25', poses: ['holiday'] }],
    zones: [{ id: 'head', x0: 0, x1: 1, y0: 0, y1: 1, poses: ['click'] }],
    idle: [{ pose: 'idle', months: [] }], bond: { '3': { idle: ['bond-idle'] }, '7': { egg: 'egg' } },
    dock: { left: { pose: 'dock', inset: 0.25 } }, drag: 'drag',
  },
};

function poseHarness(rng = 0, interactions?: Partial<Interactions>) {
  const director = new PoseDirector(() => rng);
  director.setView({ ...poseView, interactions: { ...poseView.interactions, ...interactions } });
  director.setSnapshot(snapshot, at(0).getTime());
  return { director, pick: (ms: number) => director.pick(at(ms), false)!, clickAt: (ms: number) => director.click(0.5, 0.5, at(ms).getTime()) };
}

it('adds bond idle poses at Lv3 without replacing ordinary idle, dock, holiday or night', () => {
  const idlePoolAt = (level: number) => [0, 0.99].map((rng) => {
    const { director, pick } = poseHarness(rng);
    director.setBondLevel(level);
    return pick(60_000).asset;
  });
  expect(idlePoolAt(2)).not.toContain('bond-idle');
  expect(idlePoolAt(3)).toContain('bond-idle');
  expect(idlePoolAt(3)).toContain('idle');
  const { director, pick } = poseHarness(0.99);
  director.setBondLevel(3);
  expect(pick(60_000).asset).toBe('bond-idle');
  director.setBondLevel(2);
  expect(pick(60_001).asset).not.toBe('bond-idle');
  expect(director.pick(night, false)?.reason).toBe('night');
  expect(director.pick(new Date(2026, 11, 25, 23), false)?.reason).toBe('calendar');
  director.setDock('left');
  expect(director.pick(night, false)?.reason).toBe('dock');
});

it('reports bursts once without changing Reaction, including when only the Lv7 egg is available', () => {
  for (const [level, burst, recognized, kind] of [
    [6, [], false, 'zone'], [7, [], true, 'zone'], [1, ['burst'], true, 'burst'],
  ] as const) {
    const { director, clickAt } = poseHarness(0, { burst: [...burst] });
    director.setBondLevel(level);
    clickAt(0);
    clickAt(500);
    expect(director.takeBurst()).toBe(false);
    expect(clickAt(1199)).toEqual({ kind, effect: null });
    expect(director.takeBurst()).toBe(recognized);
    expect(director.takeBurst()).toBe(false);
    clickAt(2000);
    clickAt(2100);
    clickAt(2200);
    clickAt(2300);
    expect(director.takeBurst()).toBe(false);
    clickAt(2400);
    clickAt(2500);
    director.setView(poseView);
    expect(director.takeBurst()).toBe(false);
  }
});

it('shows a valid growth reaction for 2600 ms above dock but below drag and attention', () => {
  const { director, pick, clickAt } = poseHarness();
  director.setDock('left');
  director.growthReaction('missing', at(0).getTime());
  director.growthReaction('constructor', at(0).getTime());
  expect(pick(0).reason).toBe('dock');
  director.growthReaction('celebrate', at(0).getTime());
  const pickWhileDockedAndCelebrating = () => pick(2599);
  expect(pickWhileDockedAndCelebrating().reason).toBe('reaction');
  expect(pick(2600).reason).toBe('dock');
  clickAt(3000);
  director.growthReaction('celebrate', at(3000).getTime());
  director.setDragging(true);
  expect(pick(3001).reason).toBe('drag');
  director.setSnapshot({ ...snapshot, state: 'waiting' }, at(3002).getTime());
  director.growthReaction('celebrate', at(3002).getTime());
  const pickWhileWaitingAndCelebrating = () => pick(3002);
  expect(pickWhileWaitingAndCelebrating().reason).toBe('state');
  director.setDragging(false);
  director.setSnapshot(snapshot, at(3003).getTime());
  expect(pick(3003).asset).toBe('click');
  director.growthReaction('celebrate', at(3004).getTime());
  director.setView(poseView);
  expect(pick(3004).reason).toBe('dock');
});
