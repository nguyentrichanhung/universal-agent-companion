import { afterEach, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { watchGrowth, type GrowthSummary } from '../src/growth-ipc';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
afterEach(() => vi.unstubAllGlobals());

const live: GrowthSummary = {
  seq: 3, epoch: 2, pack_generation: 0, mood: 50, mood_tier: 'mid', affinity: 0, satiety: 100,
  level: 2, nickname: 'Rose', newly_unlocked: ['first'], cues: ['achievement'],
};
const baseline: GrowthSummary = { ...live, cues: [], newly_unlocked: [] };

function setup() {
  const doc = new EventTarget();
  vi.stubGlobal('document', doc);
  const emit = (value: GrowthSummary) => doc.dispatchEvent(new CustomEvent('u2ac://growth', { detail: value }));
  const fetch = Promise.withResolvers<GrowthSummary>();
  vi.mocked(invoke).mockReturnValueOnce(fetch.promise);
  const apply = vi.fn();
  const listening = watchGrowth(apply);
  return { emit, fetch, apply, listening };
}

it('delivers live cues once even when the matching baseline settles first', async () => {
  const { emit, fetch, apply, listening } = setup();
  fetch.resolve(baseline);
  const stop = await listening;
  emit(live);
  emit(live);
  emit({ ...live, epoch: 1, seq: 99 });
  stop();
  emit({ ...live, seq: 4 });
  expect(apply.mock.calls).toEqual([[baseline, true], [live, false]]);
});

it('does not replay or overwrite live delivery when the same baseline settles later', async () => {
  const { emit, fetch, apply, listening } = setup();
  emit(live);
  fetch.resolve(baseline);
  await listening;
  emit(live);
  expect(apply.mock.calls).toEqual([[live, false]]);
});

it('retains newer data while delivering a queued live cue in the same epoch', async () => {
  const { emit, fetch, apply, listening } = setup();
  const newer = { ...baseline, seq: 4, nickname: 'Mây' };
  fetch.resolve(newer);
  await listening;
  emit(live);
  expect(apply.mock.calls).toEqual([[newer, true], [{ ...live, seq: 4, nickname: 'Mây' }, false]]);
});


it('rejects old-pack cues after fetching a replacement pack summary', async () => {
  const { emit, fetch, apply, listening } = setup();
  const replacement = { ...baseline, pack_generation: 1 };
  fetch.resolve(replacement);
  await listening;
  emit(live);
  const replacementCue = { ...live, pack_generation: 1, seq: 4 };
  emit(replacementCue);
  expect(apply.mock.calls).toEqual([[replacement, true], [replacementCue, false]]);
});
