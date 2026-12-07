import { describe, expect, it } from 'vitest';
import golden from '../../../fixtures/golden/pack-view.test-pack.json';
import { PoseDirector, SpeechDirector, speechBlocked } from '../src';
import type { DialogueLine, PackView, SpeechEvent, SpeechPrefs, UiSnapshot } from '../src';

const base = golden as unknown as PackView;
const click: SpeechEvent = { type: 'click', zone: 'head' };
const date = (hour = 12, minute = 0, day = 10) => new Date(2026, 5, day, hour, minute);
const prefs: SpeechPrefs = { mode: 'chatty', address: null };
const min = 60_000;
type Input = Parameters<SpeechDirector['pick']>[0];
type Options = Partial<Omit<Input, 'nowMs' | 'snapshot'>> & { snapshot?: Partial<UiSnapshot> };

function view(lines: Record<string, DialogueLine[]>): PackView {
  return { ...base, dialogue: { schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] }, lines } };
}

function harness(lines: Record<string, DialogueLine[]>, rng = () => 0) {
  const director = new SpeechDirector(rng);
  director.setView(view(lines));
  const offer = (nowMs: number, { snapshot, ...options }: Options = {}) => director.pick({
    nowMs, localTime: date(), prefs,
    snapshot: { ...baseSnapshot(), ...snapshot },
    ...options,
  });
  const pick = (nowMs: number, options?: Options) => {
    const result = offer(nowMs, options);
    if (result) expect(director.settle(result.offerId, nowMs)).toBe(true);
    return result;
  };
  return { director, offer, pick };
}

const pool = (...keys: string[]) => Object.fromEntries(keys.map((key) => [key, [{ text: key }]]));
const thinking = { snapshot: { state: 'processing' } } as const;
const working = { snapshot: { state: 'working' } } as const;
const completed = { snapshot: { state: 'completed' } } as const;
const interrupted = { snapshot: { state: 'interrupted' } } as const;

describe('SpeechDirector', () => {
  it('gates an already open work window at exactly 6 s, but clicks can replace a line immediately', () => {
    const { pick } = harness(pool('click.head', 'work.thinking'));
    expect(pick(0, thinking)).toBeNull();
    expect(pick(15_000, { ...thinking, event: click })?.key).toBe('click.head');
    expect(pick(15_001, { ...thinking, event: click })?.key).toBe('click.head');
    expect(pick(21_000, thinking)).toBeNull();
    expect(pick(21_001, thinking)?.key).toBe('work.thinking');
  });

  it('renders Vietnamese addresses in one pass and counts Unicode scalars for clamped durations', () => {
    const { pick } = harness({ 'click.head': [{ text: '{Goi} ơi, em thấy {ten} và {goi}!', pose: 'pat' }] });
    expect(pick(0, { event: click, prefs: { ...prefs, address: 'chị' } })).toMatchObject({ text: 'Chị ơi, em thấy chị và chị!', pose: 'pat' });
    expect(pick(1, { event: click, prefs: { ...prefs, address: 'unsupported' } })?.text).toBe('Anh ơi, em thấy anh và anh!');
    for (const [count, duration] of [[1, 3000], [40, 4900], [100, 8000]]) {
      const { pick } = harness({ 'click.head': [{ text: '🌹'.repeat(count) }] });
      expect(pick(0, { event: click })?.durationMs).toBe(duration);
    }
    const once = harness({ 'click.head': [{ text: '{ten}' }] });
    const custom = view({ 'click.head': [{ text: '{ten}' }] });
    custom.dialogue!.address.default = '{goi}';
    once.director.setView(custom);
    expect(once.pick(0, { event: click })?.text).toBe('{goi}');
  });

  it('night_condition_truth_table', () => {
    for (const [night, condition, expected] of [
      [true, undefined, 'eligible'], [true, true, 'eligible'], [true, false, null],
      [false, undefined, 'eligible'], [false, true, null], [false, false, 'eligible'],
    ] as const) {
      const { pick } = harness({ [night ? 'idle.night' : 'click.head']: [
        { text: 'eligible', when: condition === undefined ? undefined : { night: condition } },
      ] });
      expect(pick(0, { event: click, localTime: date(night ? 23 : 6) })?.text ?? null).toBe(expected);
    }
    const { pick } = harness(pool('greet.morning', 'greet.evening', 'idle.night', 'idle.chat'));
    expect(pick(0, { localTime: date(23) })).toBeNull();
    expect(pick(10 * min, { localTime: date(5, 59, 11), event: click })?.key).toBe('idle.night');
    expect(pick(11 * min, { localTime: date(6, 0, 11) })?.key).toBe('greet.morning');
  });

  it('offer_rejection_does_not_spend_eligibility', () => {
    for (const [key, start, options, later, laterKey] of [
      ['greet.noon', 0, {}, 15 * min, null],
      ['care.stuck', 8 * min, working, 23 * min + 2, null],
      ['work.thinking', 15_000, thinking, 30_002, 'work.thinking'],
    ] as const) {
      const { director, offer, pick } = harness(pool(key));
      if (start) expect(pick(0, options)).toBeNull();
      const first = offer(start, options)!;
      expect(first.key).toBe(key);
      expect(director.settle(first.offerId, null)).toBe(false);
      const retry = offer(start + 1, options)!;
      expect(retry).toMatchObject({ key, text: first.text });
      expect(retry.offerId).toBeGreaterThan(first.offerId);
      expect(director.settle(retry.offerId, start + 2)).toBe(true);
      expect(pick(start + 2, options)).toBeNull();
      expect(pick(later - 1, options)).toBeNull();
      expect(pick(later, options)?.key ?? null).toBe(laterKey);
    }
    const { director, offer, pick } = harness({ 'click.head': [{ text: 'one' }, { text: 'two' }] });
    const first = offer(0, { event: click })!;
    expect(first.text).toBe('one');
    expect(director.settle(first.offerId, null)).toBe(false);
    expect(pick(1)).toBeNull();
    expect(pick(2, { event: click })?.text).toBe('one');
    expect(pick(3, { event: click })?.text).toBe('two');
  });

  it('stale_offer_cannot_commit_or_clear_new_offer', () => {
    const lines = { 'click.head': [{ text: 'one' }, { text: 'two' }], ...pool('care.late-night', 'work.thinking', 'idle.night') };
    for (const invalidate of ['pause', 'pack', 'mode', 'address', 'attention', 'nonlive']) {
      const { director, offer, pick } = harness(lines);
      const first = offer(0, { event: click })!;
      const options: Options = { event: click };
      if (invalidate === 'pause') director.pause();
      if (invalidate === 'pack') director.setView({ ...view(lines), id: 'replacement' });
      if (invalidate === 'mode') options.prefs = { ...prefs, mode: 'quiet' };
      if (invalidate === 'address') options.prefs = { ...prefs, address: 'chị' };
      if (invalidate === 'attention') expect(pick(1, { snapshot: { state: 'waiting' } })).toBeNull();
      if (invalidate === 'nonlive') expect(pick(1, { snapshot: { source: 'preview' } })).toBeNull();
      const second = offer(2, options)!;
      expect(second.text).toBe('one');
      expect(second.offerId).toBeGreaterThan(first.offerId);
      expect(director.settle(first.offerId, 2)).toBe(false);
      expect(director.settle(second.offerId, 2)).toBe(true);
      expect(director.settle(second.offerId, 3)).toBe(false);
      expect(pick(3, options)?.text).toBe('two');
    }
    const paused = harness(lines);
    const care = paused.offer(0, { event: click, localTime: date(23) })!;
    expect(care.key).toBe('care.late-night');
    paused.director.pause();
    const next = paused.offer(1, { event: click, localTime: date(23) })!;
    expect(paused.director.settle(care.offerId, 1)).toBe(false);
    expect(next.key).toBe('care.late-night');
    expect(paused.director.settle(next.offerId, 1)).toBe(true);
    paused.director.pause();
    expect(paused.pick(16 * min, { event: click, localTime: date(5, 59, 11) })?.key).toBe('idle.night');

    const work = harness(pool('work.thinking'));
    expect(work.pick(0, thinking)).toBeNull();
    const old = work.offer(15_000, thinking)!;
    work.director.pause();
    expect(work.pick(16_000, thinking)).toBeNull();
    expect(work.director.settle(old.offerId, 20_000)).toBe(false);
    expect(work.pick(30_999, thinking)).toBeNull();
    expect(work.pick(31_000, thinking)?.key).toBe('work.thinking');
  });

  it('settling an observed old scope never consumes a newer window or sitting interval', () => {
    const work = harness(pool('work.thinking'));
    expect(work.pick(0, thinking)).toBeNull();
    const first = work.offer(15_000, thinking)!;
    expect(work.pick(16_000)).toBeNull();
    expect(work.pick(17_000, thinking)).toBeNull();
    expect(work.pick(32_000, { ...thinking, event: click })).toBeNull();
    expect(work.director.settle(first.offerId, 32_000)).toBe(true);
    expect(work.pick(37_999, thinking)).toBeNull();
    expect(work.pick(38_000, thinking)?.key).toBe('work.thinking');

    const sit = harness(pool('care.sit'));
    expect(sit.pick(0, { idleSampleMs: 0 })).toBeNull();
    const oldSit = sit.offer(60 * min, { idleSampleMs: 0 })!;
    expect(oldSit.key).toBe('care.sit');
    expect(sit.pick(61 * min, { idleSampleMs: null })).toBeNull();
    expect(sit.pick(62 * min, { idleSampleMs: 0 })).toBeNull();
    expect(sit.director.settle(oldSit.offerId, 62 * min)).toBe(true);
    expect(sit.pick(122 * min, { idleSampleMs: 0 })?.key).toBe('care.sit');
  });

  it('recent_ten_and_small_pools', () => {
    const lines = Array.from({ length: 11 }, (_, n) => ({ text: `day ${n}`, when: { night: false } }));
    const large = harness({ 'click.head': lines, 'idle.night': [{ text: 'night', when: { night: true } }] });
    const selected = Array.from({ length: 12 }, (_, n) => large.pick(2_000 * n, { event: click })?.text);
    expect(new Set(selected.slice(0, 11)).size).toBe(11);
    expect(selected[11]).toBe(selected[0]);
    const small = harness({ 'click.head': [{ text: 'night', when: { night: true } }, ...lines.slice(0, 2)] });
    expect([0, 2000, 4000].map((n) => small.pick(n, { event: click })?.text)).toEqual(['day 0', 'day 1', 'day 0']);
    const one = harness({ 'click.head': [{ text: 'night', when: { night: true } }, lines[0]] });
    expect([0, 2000].map((n) => one.pick(n, { event: click })?.text)).toEqual(['day 0', 'day 0']);
    const normalized = harness({ 'click.head': [{ text: 'café' }, { text: ' cafe\u0301 ' }, { text: 'other' }] });
    expect(normalized.pick(0, { event: click })?.text).toBe('café');
    expect(normalized.pick(1, { event: click, prefs: { ...prefs, mode: 'silent' } })?.text).toBe('other');
  });

  it.each([
    ['chatty', 0, 5 * min, 15_000], ['chatty', 0.99999999, 8 * min, 40_000],
    ['quiet', 0, 12 * min, 90_000], ['quiet', 0.99999999, 20 * min, 240_000],
  ] as const)('idle_and_work_windows: %s, rng %s', (mode, rng, idleAt, workAt) => {
    const lines = pool('idle.chat', 'work.thinking', 'work.tool.mcp', 'work.multi', 'work.success', 'work.failure');
    const options = { prefs: { ...prefs, mode } };
    const idle = harness(lines, () => rng);
    expect(idle.pick(0, options)).toBeNull();
    expect(idle.pick(idleAt - 1, options)).toBeNull();
    expect(idle.pick(idleAt, options)?.key).toBe('idle.chat');
    expect(idle.pick(2 * idleAt - 1, options)).toBeNull();
    expect(idle.pick(2 * idleAt, options)?.key).toBe('idle.chat');
    const work = harness(lines, () => rng);
    expect(work.pick(0, { ...options, ...thinking })).toBeNull();
    expect(work.pick(workAt - 1, { ...options, ...thinking })).toBeNull();
    expect(work.pick(workAt, { ...options, ...thinking })?.key).toBe('work.thinking');
    expect(work.pick(workAt + 6000, { ...options, snapshot: { state: 'working', tool_category: 'mcp' } })).toBeNull();
    expect(work.pick(workAt + 6001, { ...options, snapshot: { state: 'multi_agent' } })).toBeNull();
    expect(work.pick(workAt + 6002, { ...options, ...completed })).toBeNull();
    expect(work.pick(workAt + 6003, { ...options, ...interrupted })).toBeNull();
  });

  it('re-arms the scheduled deadline on mode change and pause without forgetting a greeting', () => {
    const { director, pick } = harness(pool('greet.noon', 'idle.chat'));
    expect(pick(0)?.key).toBe('greet.noon');
    const quiet = { prefs: { ...prefs, mode: 'quiet' } as const };
    expect(pick(min, quiet)).toBeNull();
    expect(pick(13 * min - 1, quiet)).toBeNull();
    expect(pick(13 * min, quiet)?.key).toBe('idle.chat');
    director.pause();
    expect(pick(30 * min, quiet)).toBeNull();
    expect(pick(42 * min - 1, quiet)).toBeNull();
    expect(pick(42 * min, quiet)?.key).toBe('idle.chat');
  });

  it('silent_and_nonlive', () => {
    const lines = pool('click.head', 'menu.feed', 'drag.start', 'drag.drop', 'dock.enter', 'greet.noon', 'idle.chat', 'work.start', 'work.thinking', 'care.sit');
    const { director, pick } = harness(lines);
    const silent = { prefs: { ...prefs, mode: 'silent' } as const };
    expect(pick(0, { ...silent, idleSampleMs: 0 })).toBeNull();
    expect(pick(1, { ...silent, event: click })?.key).toBe('click.head');
    expect(pick(2, { ...silent, event: { type: 'menu', id: 'feed' } })?.key).toBe('menu.feed');
    for (const type of ['drag.start', 'drag.drop', 'dock.enter'] as const) {
      expect(pick(60 * min, { ...silent, event: { type }, idleSampleMs: 0 })).toBeNull();
    }
    expect(pick(61 * min, { ...silent, ...thinking })).toBeNull();
    expect(pick(62 * min, { ...silent, ...thinking })).toBeNull();
    for (const state of ['waiting', 'error', 'disconnected'] as const) {
      expect(speechBlocked({ ...baseSnapshot(), state })).toBe(true);
      expect(pick(63 * min, { event: click, snapshot: { state } })).toBeNull();
    }
    expect(speechBlocked(baseSnapshot())).toBe(false);
    for (const source of ['demo', 'preview'] as const) {
      expect(pick(64 * min, { event: click, snapshot: { source } })).toBeNull();
    }
    const { dialogue: _, ...legacy } = base;
    director.setView(legacy);
    expect(pick(65 * min, { event: click })).toBeNull();
    director.setView(undefined);
    expect(pick(66 * min, { event: click })).toBeNull();
  });

  it('interaction_calendar_and_work_keys: honors zone/menu and burst independently of poses, plus drag/dock', () => {
    const { pick } = harness(pool('click.tail', 'click.busy', 'click.burst', 'menu.feed', 'drag.start', 'drag.drop', 'dock.enter'));
    const tail = { type: 'click', zone: 'tail' } as const;
    expect(pick(0, { event: tail })?.key).toBe('click.tail');
    expect(pick(500, { event: tail })?.key).toBe('click.tail');
    expect(pick(1199, { event: tail })?.key).toBe('click.burst');
    expect(pick(1200, { event: { ...tail, reaction: { kind: 'busy', effect: null } } })?.key).toBe('click.busy');
    expect(pick(1201, { event: { type: 'menu', id: 'feed' } })?.key).toBe('menu.feed');
    expect(pick(7200, { event: { type: 'drag.start' } })).toBeNull();
    expect(pick(7201, { event: { type: 'drag.start' } })?.key).toBe('drag.start');
    expect(pick(13201, { event: { type: 'drag.drop' } })?.key).toBe('drag.drop');
    expect(pick(19201, { event: { type: 'dock.enter' } })?.key).toBe('dock.enter');
    const sparse = harness(pool('click.head'));
    expect(sparse.pick(0, { event: { ...click, reaction: { kind: 'burst', effect: null } } })?.key).toBe('click.head');
  });

  it.each([
    ['idle', 'zone', 'click.head'], ['working', 'busy', 'click.busy'],
  ] as const)('uses burst speech from %s despite having only ordinary reaction poses', (state, kind, ordinaryKey) => {
    const lines = pool(ordinaryKey, 'click.burst');
    const pack = view(lines);
    pack.poses = { pat: { asset_url: 'pat.png', animation: 'none' } };
    pack.interactions = {
      ...pack.interactions, burst: [], busy_click: ['pat'],
      zones: [{ id: 'head', x0: 0, y0: 0, x1: 1, y1: 1, poses: ['pat'] }],
    };
    const poses = new PoseDirector(() => 0);
    poses.setView(pack);
    const snapshot = { ...baseSnapshot(), state };
    poses.setSnapshot(snapshot, 0);
    const { director, pick } = harness(lines);
    director.setView(pack);
    for (const [now, key] of [[0, ordinaryKey], [500, ordinaryKey], [1199, 'click.burst']] as const) {
      const reaction = poses.click(0.5, 0.5, now);
      expect(reaction?.kind).toBe(kind);
      expect(pick(now, { snapshot, event: { ...click, reaction } })?.key).toBe(key);
    }
  });

  it('interaction_calendar_and_work_keys: observes only real work edges and the active category', () => {
    const lines = pool('work.start', 'work.tool.mcp', 'work.tool.other', 'work.tool.subagent', 'work.multi', 'work.success', 'work.failure');
    const { pick } = harness(lines);
    expect(pick(0, working)).toBeNull();
    expect(pick(1)).toBeNull();
    expect(pick(2, working)?.key).toBe('work.start');
    expect(pick(15_002, { snapshot: { state: 'working', tool_category: 'mcp' } })?.key).toBe('work.tool.mcp');
    expect(pick(30_002, { snapshot: { state: 'working', tool_category: 'other' } })?.key).toBe('work.tool.other');
    expect(pick(45_002, { snapshot: { state: 'multi_agent', tool_category: 'subagent' } })?.key).toBe('work.tool.subagent');
    expect(pick(60_002, { snapshot: { state: 'multi_agent' } })?.key).toBe('work.multi');
    expect(pick(75_002, completed)?.key).toBe('work.success');
    expect(pick(90_002, completed)).toBeNull();
    expect(pick(90_003, working)).toBeNull();
    expect(pick(105_003, interrupted)?.key).toBe('work.failure');
    expect(pick(120_003, { snapshot: { state: 'error' } })).toBeNull();
    const early = harness(lines);
    expect(early.pick(0, working)).toBeNull();
    expect(early.pick(14_999, completed)).toBeNull();
    expect(early.pick(15_000)).toBeNull();
    expect(early.pick(15_001, completed)).toBeNull();
  });

  it('does not replay a work start first observed during a night or silent interval', () => {
    for (const suppressed of [{ localTime: date(23) }, { prefs: { ...prefs, mode: 'silent' } as const }]) {
      const { pick } = harness(pool('work.start'));
      expect(pick(0)).toBeNull();
      expect(pick(1, { ...suppressed, ...working })).toBeNull();
      expect(pick(10_000, working)).toBeNull();
    }
  });

  it('interaction_calendar_and_work_keys: calendar dates precede greetings; each segment starts at its boundary', () => {
    const lines = pool('greet.morning', 'greet.forenoon', 'greet.noon', 'greet.afternoon', 'greet.evening', 'festival.annual', 'festival.once');
    const { director, pick } = harness(lines);
    const calendar = [{ date: '06-10', poses: ['missing', 'annual'] }, { date: '2026-06-12', poses: ['once'] }];
    director.setView({ ...view(lines), interactions: { ...base.interactions, calendar } });
    expect(pick(0)?.key).toBe('festival.annual');
    expect(pick(6000)?.key).toBe('greet.noon');
    expect(pick(12000)).toBeNull();
    expect(pick(18000, { localTime: date(12, 0, 12) })?.key).toBe('festival.once');
    expect(pick(24000, { localTime: new Date(2027, 5, 12, 12) })?.key).toBe('greet.noon');
    const greet = harness(lines);
    expect(greet.pick(0, { localTime: date(5, 59) })).toBeNull();
    for (const [start, end, segment] of [[6, 9, 'morning'], [9, 11, 'forenoon'], [11, 13, 'noon'], [13, 18, 'afternoon'], [18, 23, 'evening']] as const) {
      expect(greet.pick(start * min, { localTime: date(start) })?.key).toBe(`greet.${segment}`);
      expect(greet.pick(start * min + 6000, { localTime: date(end - 1, 59) })).toBeNull();
    }
    expect(greet.pick(23 * min, { localTime: date(23) })).toBeNull();
    expect(greet.pick(24 * min, { localTime: date(6, 0, 11), idleSampleMs: 180_000 })).toBeNull();
    expect(greet.pick(25 * min, { localTime: date(6, 0, 11), idleSampleMs: 0 })?.key).toBe('greet.morning');
  });

  it('care_guards: continuous busy streak and shared 15 min gap', () => {
    const { pick } = harness(pool('work.long', 'care.stuck', 'care.sit'));
    expect(pick(0, { ...working, idleSampleMs: 0 })).toBeNull();
    expect(pick(7 * min, thinking)).toBeNull();
    expect(pick(14 * min, working)).toBeNull();
    expect(pick(21 * min, thinking)).toBeNull();
    expect(pick(25 * min - 1, thinking)).toBeNull();
    expect(pick(25 * min, thinking)?.key).toBe('work.long');
    expect(pick(40 * min - 1, thinking)).toBeNull();
    expect(pick(40 * min, thinking)?.key).toBe('care.stuck');
    expect(pick(59 * min, thinking)).toBeNull();
    expect(pick(60 * min - 1, { ...thinking, idleSampleMs: 0 })).toBeNull();
    expect(pick(60 * min, { ...thinking, idleSampleMs: 0 })?.key).toBe('care.sit');
    expect(pick(80 * min, { ...thinking, idleSampleMs: 0 })).toBeNull();
  });

  it('care_guards: completion at 23:00 and night clicks share one overnight reminder', () => {
    const lines = pool('care.late-night', 'idle.night', 'work.success', 'work.failure');
    for (const start of ['completion', 'click']) {
      const { pick } = harness(lines);
      expect(pick(0, { ...working, localTime: date(22, 59) })).toBeNull();
      expect(pick(15_000, { ...(start === 'completion' ? completed : { event: click }), localTime: date(23) })?.key).toBe('care.late-night');
      expect(pick(7 * 60 * min, { event: click, localTime: date(5, 59, 11) })?.key).toBe('idle.night');
      expect(pick(24 * 60 * min, { event: click, localTime: date(23, 0, 11) })?.key).toBe('care.late-night');
    }
    const { pick } = harness(lines);
    expect(pick(0, { ...completed, localTime: date(23) })).toBeNull();
    expect(pick(1, { ...working, localTime: date(23) })).toBeNull();
    expect(pick(40_001, { ...interrupted, localTime: date(23, 1) })).toBeNull();
    expect(pick(40_002, { event: click, localTime: date(23, 1), prefs: { ...prefs, mode: 'silent' } })?.key).toBe('idle.night');
  });

  it('care_guards: comeback requires adjacent threshold samples and expires after 10 seconds', () => {
    for (const [start, end, delay, key] of [
      [180_000, 10_000, 9999, 'greet.comeback'], [180_000, 10_000, 10_000, null],
      [179_999, 0, 9999, null], [180_000, 10_001, 9999, null],
    ] as const) {
      const { pick } = harness(pool('click.head', 'greet.comeback'));
      expect(pick(0, { idleSampleMs: start })).toBeNull();
      expect(pick(10_000, { idleSampleMs: end, event: click })?.key).toBe('click.head');
      expect(pick(15_999)).toBeNull();
      expect(pick(10_000 + delay)?.key ?? null).toBe(key);
      expect(pick(30_000)).toBeNull();
    }
  });

  it('unknown_idle_breaks_continuity', () => {
    const { pick } = harness(pool('greet.comeback', 'care.sit'));
    expect(pick(0, { idleSampleMs: 0 })).toBeNull();
    expect(pick(59 * min, { idleSampleMs: 180_000 })).toBeNull();
    expect(pick(60 * min, { idleSampleMs: null })).toBeNull();
    expect(pick(61 * min, { idleSampleMs: 0 })).toBeNull();
    expect(pick(120 * min, { idleSampleMs: 0 })).toBeNull();
    expect(pick(121 * min, { idleSampleMs: 0 })?.key).toBe('care.sit');

    const sit = harness(pool('care.sit'));
    expect(sit.pick(0, { idleSampleMs: 0 })).toBeNull();
    expect(sit.pick(30 * min, { idleSampleMs: null })).toBeNull();
    expect(sit.pick(31 * min, { idleSampleMs: 0 })).toBeNull();
    expect(sit.pick(60 * min, { idleSampleMs: 0 })).toBeNull();
    expect(sit.pick(91 * min, { idleSampleMs: 0 })?.key).toBe('care.sit');
  });

  it('same_state_activity_delays_stuck', () => {
    const { pick } = harness(pool('care.stuck'));
    expect(pick(0, { snapshot: { state: 'working', activity_seq: 10 } })).toBeNull();
    expect(pick(7 * min, { snapshot: { state: 'working', activity_seq: 11 } })).toBeNull();
    expect(pick(8 * min, { snapshot: { state: 'working', activity_seq: 11 } })).toBeNull();
    expect(pick(15 * min, { snapshot: { state: 'working', activity_seq: 11 } })?.key).toBe('care.stuck');
    expect(pick(30 * min, { snapshot: { state: 'working', activity_seq: 11, seq: 999 } })).toBeNull();
  });
});

function baseSnapshot(): UiSnapshot {
  return { schema_version: '1.0', state: 'idle', active_sessions: 1, pending_approvals: 0,
    connection: 'listening', source: 'live', transient_until_ms: null, seq: 1 };
}
