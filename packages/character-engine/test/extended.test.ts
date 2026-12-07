import { readFileSync } from 'node:fs';
import Ajv from 'ajv';
import { expect, it } from 'vitest';
import golden from '../../../fixtures/golden/pack-view.test-pack.json';
import * as engine from '../src';
import type { DialogueLine, KeywordCue, PackView, SpeechPrefs, UiSnapshot, WeatherKind } from '../src';

const { PoseDirector, SpeechDirector, ExtendedCues, weatherEffect } = engine;
const noon = new Date(2026, 5, 10, 12);
const at = (delta: number) => new Date(+noon + delta);
const snap = (patch: Partial<UiSnapshot> = {}): UiSnapshot => ({
  schema_version: '1.0', state: 'idle', active_sessions: 1, pending_approvals: 0,
  connection: 'listening', source: 'live', transient_until_ms: null, seq: 1, ...patch,
});
const terminal = snap({ state: 'terminal', tool_category: 'shell', context: { tool_kind: 'review', tool_category: 'shell' } });
const toolRunId = (id: number) => `40000000-0000-4000-8000-${String(id).padStart(12, '0')}`;
const attention = ['waiting', 'error', 'disconnected'] as const;

function speech(lines: Record<string, DialogueLine[]>, prefs: SpeechPrefs = { mode: 'chatty', address: null }) {
  const director = new SpeechDirector(() => 0);
  director.setView({ ...golden as unknown as PackView, dialogue: {
    schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị', 'bạn'] }, lines,
  } });
  const pick = (now: number, snapshot: UiSnapshot, localTime = at(now)) => {
    const offer = director.pick({ nowMs: now, localTime, prefs, snapshot });
    if (offer) expect(director.settle(offer.offerId, now)).toBe(true);
    return offer;
  };
  return { director, pick };
}

function poses(rng = () => 0) {
  const view = structuredClone(golden) as unknown as PackView;
  for (const id of ['review', 'weather-legacy', 'weather-rain', 'daily-melt', 'daily-generic', 'generic', 'dock', 'night', 'holiday', 'drag', 'click', 'thanks']) {
    view.poses[id] = { asset_url: id, animation: 'hop-soft' };
  }
  Object.assign(view.interactions, {
    keyword_poses: { thanks: 'thanks', help: 'missing' },
    tool_kind_poses: { review: 'review', deploy: 'missing' },
    weather_poses: { rain: ['weather-rain'], hot: ['daily-melt'] },
    idle: [{ pose: 'weather-legacy', months: [6] }, { pose: 'daily-melt', months: [6] },
      { pose: 'daily-generic', months: [6] }, { pose: 'generic', months: [] }],
    variants: { terminal: ['click'] },
    dock: { left: { pose: 'dock', inset: 0 } },
    night: ['night'], calendar: [{ date: '06-11', poses: ['holiday'] }],
    drag: 'drag', busy_click: ['click'],
  });
  const director = new PoseDirector(rng);
  director.setView(view);
  director.setSnapshot(snap(), +noon);
  return { director, view, pick: (ms: number) => director.pick(at(ms), false) };
}

it('topic_prefers_match_then_general', () => {
  for (const [key, snapshot] of [
    ['work.thinking', snap({ state: 'processing' })],
    ['work.tool.shell', snap({ state: 'terminal', tool_category: 'shell' })],
  ] as const) {
    for (const [topic, expected] of [['bug', 'matched'], [undefined, 'generic'], ['unknown', 'generic'], ['research', 'generic']] as const) {
      const { director, pick } = speech({ [key]: [
        { text: 'generic' }, { text: 'wrong topic', when: { topic: 'deploy' } },
        { text: 'wrong growth', when: { topic: 'bug', bond_min: 4 } },
        { text: 'matched', when: { topic: 'bug', mood: 'mid', satiety_below: 30, night: false } },
      ] });
      director.setGrowth({ level: 1, mood: 'mid', satiety: 20 });
      const input = { ...snapshot, context: topic ? { topic } as UiSnapshot['context'] : undefined };
      expect(pick(0, input)).toBeNull();
      expect(pick(15_000, input)).toMatchObject({ key, text: expected });
    }
  }
});

it('keeps the topic tier across work windows and avoids repeats within that tier', () => {
  for (const texts of [['one'], ['one', 'two']]) {
    const { pick } = speech({ 'work.thinking': [
      { text: 'generic' }, ...texts.map((text) => ({ text, when: { topic: 'bug' as const } })),
    ] });
    const input = snap({ state: 'processing', context: { topic: 'bug' } });
    expect(pick(0, input)).toBeNull();
    expect(pick(15_000, input)?.text).toBe('one');
    expect(pick(30_000, input)?.text).toBe(texts.at(-1));
    expect(pick(45_000, input)?.text).toBe('one');
  }
});

it('tries kind dialogue for each new run but not when a spent run returns', () => {
  const { director, pick } = speech({ 'work.kind.review': [{ text: 'review' }], 'work.tool.shell': [{ text: 'shell' }] });
  const input = (id: number, activity_seq: number): UiSnapshot => ({ ...terminal, activity_seq, context: {
    ...terminal.context, tool_run_id: toolRunId(id),
  } });
  expect(pick(0, input(1, 1))?.key).toBe('work.kind.review');
  expect(pick(15_000, input(1, 2))?.key).toBe('work.tool.shell');
  expect(pick(30_000, input(1, 2))?.key).toBe('work.tool.shell');
  expect(pick(31_000, input(2, 3))).toBeNull();
  expect(pick(36_000, input(2, 4))?.key).toBe('work.kind.review');
  expect(pick(60_000, input(2, 5))?.key).toBe('work.tool.shell');
  // B completes, exposing the same still-active A run.
  expect(pick(75_000, input(1, 6))?.key).toBe('work.tool.shell');
  director.pause();
  expect(pick(80_000, input(1, 6))).toBeNull();
  expect(pick(95_000, input(1, 6))?.key).toBe('work.tool.shell');
});

it('kind_lasts_for_tool_and_keeps_priority', () => {
  const { director, view, pick } = poses(() => 0.9);
  director.setSnapshot(terminal, +noon);
  expect(pick(0)).toMatchObject({ asset: 'review', reason: 'tool-kind' });
  expect(director.pick(noon, true)?.animation).toBe('none');
  director.click(0, 0, +noon + 1);
  expect(pick(1)).toMatchObject({ asset: 'click', reason: 'reaction' });
  director.setDragging(true);
  expect(pick(2)?.asset).toBe('drag');
  director.setSnapshot({ ...terminal, state: 'waiting' }, +noon + 3);
  expect(pick(3)?.asset).toBe(view.states.waiting.asset_url);
  director.setDragging(false);
  director.setSnapshot(terminal, +noon + 3000);
  expect(pick(3000)?.asset).toBe('review');
  director.setSnapshot({ ...terminal, context: { tool_kind: 'deploy' } }, +noon + 3001);
  expect(pick(3001)?.reason).toBe('variant');
  director.setSnapshot({ ...terminal, context: undefined }, +noon + 3002);
  expect(pick(3002)?.reason).toBe('variant');
  director.setSnapshot({ ...terminal, source: 'preview' }, +noon + 3003);
  expect(pick(3003)?.reason).toBe('state');

  for (const hasKind of [true, false]) {
    const { pick } = speech({ 'work.tool.shell': [{ text: 'shell' }],
      ...(hasKind && { 'work.kind.review': [{ text: 'review' }] }) });
    const withContextCategory = { ...terminal, tool_category: undefined };
    expect(pick(0, withContextCategory)?.key).toBe(hasKind ? 'work.kind.review' : 'work.tool.shell');
    expect(pick(14_999, withContextCategory)).toBeNull();
    expect(pick(15_000, withContextCategory)?.key).toBe('work.tool.shell');
    expect(pick(15_001, withContextCategory)).toBeNull();
    expect(pick(30_000, withContextCategory)?.key).toBe('work.tool.shell');
    expect(pick(31_000, snap({ state: 'processing' }))).toBeNull();
    expect(pick(32_000, withContextCategory)).toBeNull();
    expect(pick(36_000, withContextCategory)?.key).toBe(hasKind ? 'work.kind.review' : 'work.tool.shell');
  }
});

it('keyword_not_replayed_or_spammed', () => {
  const k = (event_id: string): KeywordCue => ({ event_id, ids: ['thanks'] });
  const cues = new ExtendedCues();
  expect(cues.keyword(k('k1'), true, 0)).toBe('thanks');
  expect(cues.keyword(k('k2'), true, 119999)).toBeNull();
  expect(cues.keyword(k('k1'), true, 120000)).toBeNull();
  expect(cues.keyword(k('k3'), true, 120000)).toBe('thanks');
  for (const id of ['attention', 'hidden']) {
    expect(cues.keyword(k(id), false, 240000)).toBeNull();
    expect(cues.keyword(k(id), true, 240001)).toBeNull();
  }
  expect(cues.keyword(k('k2'), true, 240001)).toBeNull();

  const { director, pick } = poses();
  const mapped = new ExtendedCues((id) => director.hasKeywordPose(id));
  expect(mapped.keyword({ event_id: 'multi', ids: ['help', 'thanks'] }, true, 0)).toBe('thanks');
  expect(mapped.keyword({ event_id: 'speech-only', ids: ['help'] }, true, 120000)).toBe('help');
  expect(director.showKeyword('help', +noon)).toBe(false);
  expect(director.showKeyword('thanks', +noon)).toBe(true);
  expect(pick(2599)).toMatchObject({ reason: 'reaction', asset: 'thanks' });
  expect(pick(2600)?.reason).toBe('state');
  expect(director.showKeyword('thanks', +at(3000))).toBe(true);
  director.clearKeyword();
  expect(pick(3001)?.reason).toBe('state');
  director.setSnapshot(terminal, +at(3002));
  director.click(0, 0, +at(3002));
  expect(director.showKeyword('thanks', +at(3003))).toBe(false);
  director.clearKeyword();
  expect(pick(3003)?.asset).toBe('click');
  director.setSnapshot(snap({ state: 'waiting' }), +at(6000));
  expect(director.showKeyword('thanks', +at(6000))).toBe(false);
});

it('weather_respects_timing_and_priority', () => {
  const cues = new ExtendedCues();
  expect(cues.weather('sunny', true, 0)).toBe('sunny');
  expect(cues.weather('rain', true, 7199999)).toBeNull();
  expect(cues.weather('rain', true, 7200000)).toBeNull();
  expect(cues.weather('cold', true, 7200000)).toBe('cold');
  expect(cues.weather('cold', true, 14400000)).toBeNull();
  expect(cues.weather('wind', false, 14400000)).toBeNull();
  expect(cues.weather('wind', true, 14400001)).toBeNull();

  const { director, pick } = poses(() => 0.99);
  director.setWeather(true, 'rain');
  expect(pick(60_000)).toMatchObject({ asset: 'weather-rain', reason: 'idle' });
  director.setWeather(true, 'hot');
  expect(pick(60_001)?.asset).toBe('daily-melt');
  director.setWeather(true, null);
  expect(pick(60_002)?.asset).toBe('generic');
  director.setDock('left');
  expect(pick(60_002)?.asset).toBe('dock');
  director.setDock(null);
  expect(director.pick(new Date(2026, 5, 11, 23), false)?.asset).toBe('holiday');
  expect(director.pick(new Date(2026, 5, 12, 23), false)?.asset).toBe('night');
  for (const [enabled, kind, expected] of [
    [true, 'snow', 'daily-generic'], [true, 'rain', 'daily-generic'],
    [true, null, 'weather-legacy'], [false, 'rain', 'weather-legacy'],
  ] as const) {
    const { director, pick } = poses();
    director.setWeather(enabled, kind);
    expect(pick(60_000)?.asset).toBe(expected);
  }
});

it('fx_density_and_audio_selection', () => {
  const table: [WeatherKind | null, number, number, number, number][] = [
    [null, 0, 0, 0, 0], ['sunny', 0, 0, 0, 0], ['cloudy', 0, 0, 0, 0],
    ['rain', 40, 20, 0, 0], ['snow', 32, 16, 0, 0], ['thunder', 36, 18, 0, 0],
    ['fog', 8, 4, 0, 0], ['hot', 12, 6, 0, 0], ['wind', 24, 12, 0, 0], ['cold', 0, 0, 0.18, 0.09],
  ];
  const zero = { particles: 0, frostOpacity: 0 };
  for (const [kind, idle, busy, frostIdle, frostBusy] of table) {
    expect(weatherEffect(kind, 'idle', false, true)).toEqual({ particles: idle, frostOpacity: frostIdle });
    expect(weatherEffect(kind, 'terminal', false, true)).toEqual({ particles: busy, frostOpacity: frostBusy });
    expect(weatherEffect(kind, 'idle', true, true)).toEqual(zero);
    expect(weatherEffect(kind, 'idle', false, false)).toEqual(zero);
    for (const state of attention) expect(weatherEffect(kind, state, false, true)).toEqual(zero);
  }
  const audio = { anh: 'asset://voice/anh/rose.mp3', 'chị': 'asset://voice/chi/rose.mp3' };
  for (const address of ['anh', 'chị', 'invalid', 'bạn'] as const) {
    const { director, pick } = speech({ 'keyword.thanks': [
      { text: 'Cảm ơn {goi}!', audio }, { text: 'Cảm ơn!' },
    ] }, { mode: 'quiet', address });
    expect(director.extended('keyword.thanks', snap(), 0)).toBeNull(); // prefs not observed
    expect(pick(0, snap())).toBeNull();
    const chosen = address === 'invalid' ? 'anh' : address;
    const offer = director.extended('keyword.thanks', snap(), 0);
    const text = `Cảm ơn ${chosen}!`;
    const url = chosen === 'bạn' ? undefined : audio[chosen];
    expect(offer).toMatchObject({ key: 'keyword.thanks', text, durationMs: Math.max(3000, 2500 + 60 * Array.from(text).length) });
    expect(offer?.audioUrl).toBe(url);
    expect(director.extended('keyword.thanks', snap(), 0)).toBeNull();
    expect(director.settle(offer!.offerId, 0)).toBe(true);
    expect(director.extended('keyword.thanks', snap(), 5999)).toBeNull();
    expect(director.extended('keyword.thanks', snap(), 6000)).toMatchObject({ text: 'Cảm ơn!', durationMs: 3000 });
  }
  const ordinary = speech({ 'work.tool.shell': [{ text: 'Chạy thử, {goi}!', audio }] }, { mode: 'chatty', address: 'chị' });
  const unclassified = { ...terminal, context: undefined };
  ordinary.pick(0, unclassified);
  expect(ordinary.pick(15_000, unclassified)).toMatchObject({ text: 'Chạy thử, chị!', audioUrl: audio['chị'] });
  const lines = { 'weather.rain': [{ text: 'Mưa' }], 'work.kind.review': [{ text: 'Review' }] };
  const quiet = speech(lines, { mode: 'quiet', address: null });
  expect(quiet.pick(0, terminal)?.key).toBe('work.kind.review');
  expect(quiet.pick(90_000, terminal)).toBeNull();
  const silent = speech(lines, { mode: 'silent', address: null });
  silent.pick(0, snap());
  expect(silent.director.extended('weather.rain', snap(), 0)).toBeNull();
  const daytime = speech(lines);
  daytime.pick(0, snap());
  for (const state of attention) expect(daytime.director.extended('weather.rain', snap({ state }), 0)).toBeNull();
  expect(daytime.director.extended('weather.rain', snap({ source: 'demo' }), 0)).toBeNull();
  expect(daytime.director.extended('weather.rain', snap(), 11 * 3600_000)).toBeNull();
});

it('validates optional typed snapshot context with Ajv', () => {
  const schema = JSON.parse(readFileSync(new URL('../../../schemas/ui-snapshot.v1.schema.json', import.meta.url), 'utf8'));
  const validate = new Ajv().compile(schema);
  expect(validate(snap())).toBe(true);
  expect(validate(snap({ context: { topic: 'bug', tool_kind: 'review', tool_run_id: toolRunId(1), tool_category: 'shell', keyword_cue: {
    event_id: '04000000-0000-4000-8000-000000000001', ids: ['thanks'],
  } } }))).toBe(true);
  expect(validate({ ...snap(), context: { topic: 'unknown' } })).toBe(false);
  expect(validate({ ...snap(), context: { tool_kind: 'review', tool_run_id: 'raw-tool-id' } })).toBe(false);
  expect(validate({ ...snap(), context: { tool_run_id: toolRunId(1) } })).toBe(false);
});

it.each([true, false])('offers a kind or generic line before a short tool ends (kind exists: %s)', (hasKind) => {
  const { pick } = speech({
    'work.start': [{ text: 'start' }],
    'work.tool.shell': [{ text: 'shell' }],
    ...(hasKind && { 'work.kind.review': [{ text: 'review' }] }),
  }, { mode: 'quiet', address: null });
  const input = { ...terminal, context: { ...terminal.context, tool_run_id: toolRunId(1) } };
  expect(pick(0, snap())).toBeNull();
  expect(pick(10, input)?.key).toBe(hasKind ? 'work.kind.review' : 'work.tool.shell');
  expect(pick(250, snap({ state: 'completed' }))).toBeNull();
  expect(pick(300, input)).toBeNull();
  expect(pick(6009, input)).toBeNull();
});
