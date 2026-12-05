import { describe, expect, it } from 'vitest';
import viewJson from '../../../fixtures/golden/pack-view.test-pack.json';
import { resolvePose, SnapshotGate, CORE_STATES, type PackView, type UiSnapshot, type PresentationState } from '../src/index';

const view = viewJson as PackView;
const snapshot: UiSnapshot = { schema_version: '1.0', state: 'working', active_sessions: 2, pending_approvals: 0, connection: 'listening', source: 'live', transient_until_ms: null, seq: 1 };
const multi: PackView = { ...view, states: { ...view.states, multi_agent: { ...view.states.multi_agent, from_state: 'multi_agent', asset_url: 'multi.png' } } };
const pose = (state: PresentationState, pack = multi, active_sessions = 2) => resolvePose({ ...snapshot, state, active_sessions }, pack, { reducedMotion: false });
describe('presentation', () => {
  it('uses multi-agent only for the working family, with enough sessions and an explicit pose', () => {
    for (const state of ['working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'processing'] as const) {
      expect(pose(state).state).toBe('multi_agent');
      expect(pose(state, multi, 1).state).toBe(state);
      expect(pose(state, view).state).toBe(state);
    }
    for (const state of ['waiting', 'error', 'disconnected', 'idle', 'planning', 'completed'] as const) expect(pose(state).state).toBe(state);
  });
  it.each(['preview', 'demo'] as const)('keeps requested %s poses with two live sessions', (source) => {
    expect(resolvePose({ ...snapshot, source, state: 'coding' }, multi, { reducedMotion: false }).state).toBe('coding');
    expect(resolvePose({ ...snapshot, source, state: 'multi_agent' }, multi, { reducedMotion: false }).state).toBe('multi_agent');
  });
  it('badges only fallback poses for attention states', () => {
    for (const state of ['waiting', 'error', 'disconnected'] as const) {
      expect(pose(state).badge).toBe(state);
      const direct = { ...multi, states: { ...multi.states, [state]: { ...multi.states[state], from_state: state } } };
      expect(pose(state, direct).badge).toBeNull();
    }
  });
  it('honors reduced motion and source labels', () => {
    expect(resolvePose({ ...snapshot, source: 'preview' }, view, { reducedMotion: true })).toMatchObject({ animation: 'none', label: 'preview' });
    expect(resolvePose({ ...snapshot, source: 'demo' }, view, { reducedMotion: false }).label).toBe('demo');
    expect(pose('working').label).toBeNull();
  });
  it('exports the core preload states', () => expect(CORE_STATES).toEqual(['idle', 'processing', 'working', 'waiting', 'completed', 'error']));
  it('rejects equal and older snapshots without changing the accepted sequence', () => {
    const gate = new SnapshotGate();
    expect(gate.accept({ ...snapshot, seq: 0 })).toBe(true);
    expect(gate.accept({ ...snapshot, seq: 2 })).toBe(true);
    expect(gate.accept({ ...snapshot, seq: 2 })).toBe(false);
    expect(gate.accept({ ...snapshot, seq: 1 })).toBe(false);
    expect(gate.accept({ ...snapshot, seq: 3 })).toBe(true);
  });
});

describe('idle cost', () => {
  it('settles only resting poses', () => {
    for (const state of ['idle', 'sleeping', 'unknown', 'disconnected'] as const) expect(pose(state).settle).toBe(true);
    for (const state of ['working', 'coding', 'waiting', 'error', 'completed', 'processing', 'planning'] as const) expect(pose(state).settle).toBe(false);
  });
  it('loops repaint in steps and resting loops are finite', async () => {
    const { readFileSync } = await import('node:fs');
    const css = readFileSync(new URL('../src/animations.css', import.meta.url), 'utf8');
    const loops = [...css.matchAll(/animation:[^;]*infinite[^;]*;/g)].map((m) => m[0]);
    expect(loops.length).toBeGreaterThan(0);
    for (const loop of loops) expect(loop).toMatch(/steps\(\d+/);
    expect(css).toMatch(/\.anim-settle\.anim-breathe-soft, \.anim-settle\.anim-sway-soft \{ animation-iteration-count: 2; \}/);
  });
});
