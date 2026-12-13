import { describe, expect, it } from 'vitest';
import { ProactiveDirector, type ProactiveInput, type UiSnapshot } from '../src';

const minute = 60_000;
const snapshot: UiSnapshot = {
  schema_version: '1.0', state: 'idle', active_sessions: 1, pending_approvals: 0,
  connection: 'listening', source: 'live', transient_until_ms: null, seq: 1,
};

function clock(level: ProactiveInput['level'], rng = () => 0.5) {
  const director = new ProactiveDirector(rng);
  return {
    director,
    tick: (nowMs: number, patch: Omit<Partial<ProactiveInput>, 'snapshot'> & { snapshot?: Partial<UiSnapshot> } = {}) => {
      const { snapshot: change, ...rest } = patch;
      return director.tick({ nowMs, level, reduced: false, docked: false, walking: false,
        speechSilent: false, ...rest, snapshot: { ...snapshot, ...change } })?.kind ?? null;
    },
  };
}

function seeded() {
  let seed = 123;
  return () => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32);
}

describe('ProactiveDirector', () => {
  it('emits nothing over two hours at off, including attention edges', () => {
    const { tick } = clock('off');
    for (let t = 0; t <= 120 * minute; t += 1_000) expect(tick(t)).toBeNull();
    expect(tick(120 * minute + 1, { snapshot: { state: 'waiting', pending_approvals: 1 } })).toBeNull();
    expect(tick(120 * minute + 2, { snapshot: { state: 'completed' } })).toBeNull();
  });

  it.each([['light', 5, 10], ['medium', 2, 4], ['strong', 1, 2]] as const)(
    '%s keeps wander cadence within %i–%i minutes and emits no catch-up burst', (level, min, max) => {
      const { tick } = clock(level, seeded());
      let lastWander = 0;
      let count = 0;
      for (let t = 0; t <= 120 * minute; t += 1_000) {
        const kind = tick(t);
        if (level === 'light') expect(['follow', 'invite']).not.toContain(kind);
        if (kind !== 'wander') continue;
        expect(t - lastWander).toBeGreaterThanOrEqual(min * minute);
        expect(t - lastWander).toBeLessThanOrEqual(max * minute);
        lastWander = t;
        count++;
      }
      expect(count).toBeGreaterThan(10);
      expect(tick(240 * minute)).toBe('wander');
      expect(tick(240 * minute)).toBeNull();
    },
  );

  it.each([[0, 8_000], [1, 15_000]] as const)('light waits for arrival, then returns home (%i)', (sample, delay) => {
    const { tick } = clock('light', () => sample);
    const wander = (5 + 5 * sample) * minute;
    expect(tick(0)).toBeNull();
    expect(tick(wander)).toBe('wander');
    expect(tick(wander + 20_000, { walking: true })).toBeNull();
    const arrival = wander + 21_000;
    expect(tick(arrival)).toBeNull();
    expect(tick(arrival + delay - 1)).toBeNull();
    expect(tick(arrival + delay)).toBe('home');
    expect(tick(arrival + delay)).toBeNull();
  });

  it.each([['medium', 0.2], ['strong', 0.5]] as const)('%s weights home and follow across 1000 moves', (level, follow) => {
    const { tick } = clock(level, seeded());
    const moves: string[] = [];
    for (let t = 0; t <= 4_000 * minute && moves.length < 1_000; t += 1_000) {
      const kind = tick(t);
      if (kind === 'home' || kind === 'follow' || kind === 'wander') moves.push(kind);
    }
    expect(moves).toHaveLength(1_000);
    expect(Math.abs(moves.filter(k => k === 'home').length / 1_000 - 0.3)).toBeLessThan(0.1);
    expect(Math.abs(moves.filter(k => k === 'follow').length / 1_000 - follow)).toBeLessThan(0.1);
  });

  it.each([['medium', 60, { reduced: true }], ['strong', 30, { docked: true }]] as const)(
    '%s can only invite without movement and enforces a %i-minute cooldown', (level, cooldown, patch) => {
      const { tick } = clock(level, seeded());
      let lastInvite = -Infinity;
      let invites = 0;
      for (let t = 0; t <= 240 * minute; t += 1_000) {
        const speechSilent = t < 60 * minute;
        const kind = tick(t, { ...patch, speechSilent });
        if (kind === null) continue;
        expect(speechSilent).toBe(false);
        expect(kind).toBe('invite');
        expect(t - lastInvite).toBeGreaterThanOrEqual(cooldown * minute);
        lastInvite = t;
        invites++;
      }
      expect(invites).toBeGreaterThan(1);
    },
  );

  it.each(['coding', 'processing', 'error', 'disconnected'] as const)('blocks intents during %s', state => {
    const { tick } = clock('strong', seeded());
    tick(0);
    for (let t = 1_000; t <= 120 * minute; t += 1_000) {
      expect(tick(t, { snapshot: { state, pending_approvals: 1 } })).toBeNull();
    }
  });

  it('suppresses both scheduled and reactive intents during touch cooldown', () => {
    const { director, tick } = clock('strong', () => 0);
    tick(0);
    director.touched(59_000);
    expect(tick(60_000)).toBeNull();
    expect(tick(62_000, { snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(178_999)).toBeNull();
    expect(tick(179_000)).toBeNull();
    expect(tick(180_000, { snapshot: { state: 'waiting' } })).toBe('approach');
  });

  it.each(['light', 'medium', 'strong'] as const)('%s approaches on each new attention edge, even while walking', level => {
    const { tick } = clock(level);
    expect(tick(0, { walking: true })).toBeNull();
    expect(tick(1, { walking: true, snapshot: { state: 'waiting', pending_approvals: 1 } })).toBe('approach');
    expect(tick(2, { walking: true, snapshot: { state: 'waiting', pending_approvals: 1 } })).toBeNull();
    expect(tick(3, { walking: true, snapshot: { state: 'waiting', pending_approvals: 2 } })).toBe('approach');
    expect(tick(4, { walking: true, snapshot: { state: 'waiting', pending_approvals: 1 } })).toBeNull();
    expect(tick(5, { walking: true, snapshot: { state: 'completed', pending_approvals: 0 } })).toBe('approach');
    expect(tick(6, { walking: true, snapshot: { state: 'completed' } })).toBeNull();
    expect(tick(7, { walking: true, snapshot: { pending_approvals: 1 } })).toBe('approach');
  });

  it.each(['waiting', 'completed'] as const)('uses initial %s as the attention baseline', state => {
    const { tick } = clock('medium');
    expect(tick(0, { snapshot: { state, pending_approvals: 1 } })).toBeNull();
    expect(tick(1, { snapshot: { state, pending_approvals: 1 } })).toBeNull();
    expect(tick(2, { snapshot: { state, pending_approvals: 2 } })).toBe('approach');
  });

  it('does not revive the old wander schedule after changing levels while walking', () => {
    const { tick } = clock('light', () => 0);
    expect(tick(0)).toBeNull();
    expect(tick(240_000, { level: 'medium', walking: true })).toBeNull();
    expect(tick(300_000)).toBeNull();
    expect(tick(600_000)).toBe('wander');
  });

  it('starts a fresh idle schedule when the clock resets', () => {
    const { tick } = clock('light', () => 0);
    expect(tick(600_000)).toBeNull();
    expect(tick(0)).toBeNull();
    expect(tick(299_999)).toBeNull();
    expect(tick(300_000)).toBe('wander');
  });

  it('restarts an active touch cooldown from the reset timestamp', () => {
    const { director, tick } = clock('light', () => 0);
    tick(600_000);
    director.touched(610_000);
    expect(tick(0)).toBeNull();
    expect(tick(119_999, { snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(120_000, { snapshot: { state: 'completed' } })).toBe('approach');
  });

  it('restarts the invite cooldown when touched first observes the clock reset', () => {
    const { director, tick } = clock('strong', () => 0.55);
    tick(600_000);
    expect(tick(611_000)).toBe('invite');
    director.touched(0);
    expect(tick(120_000)).toBeNull();
    expect(tick(131_000)).toBeNull();
    expect(tick(30 * minute - 11_000)).toBe('wander');
    expect(tick(30 * minute)).toBe('invite');
  });

  it('restarts a pending return-home deadline when the clock resets', () => {
    const { tick } = clock('light', () => 0);
    tick(600_000);
    expect(tick(900_000)).toBe('wander');
    expect(tick(901_000)).toBeNull();
    expect(tick(0)).toBeNull();
    expect(tick(7_999)).toBeNull();
    expect(tick(8_000)).toBe('home');
  });

  it('discards blocked attention edges instead of replaying them', () => {
    const { tick } = clock('medium');
    tick(0);
    expect(tick(1, { reduced: true, snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(2, { snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(3, { docked: true, snapshot: { state: 'completed' } })).toBeNull();
    expect(tick(4, { snapshot: { state: 'completed' } })).toBeNull();
    expect(tick(5, { level: 'off', snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(6, { snapshot: { state: 'waiting' } })).toBeNull();
  });

  it('after approach returns home once, following 60 seconds idle after walking and waiting', () => {
    const { tick } = clock('strong', () => 0);
    tick(0);
    expect(tick(1, { snapshot: { state: 'waiting' } })).toBe('approach');
    expect(tick(61_000, { walking: true, snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(62_000, { snapshot: { state: 'waiting' } })).toBeNull();
    expect(tick(122_000, { walking: true })).toBeNull();
    expect(tick(123_000)).toBeNull();
    expect(tick(182_999)).toBeNull();
    expect(tick(183_000)).toBe('home');
    expect(tick(183_000)).toBeNull();
  });

  it('does not emit scheduled intents while walking', () => {
    const { tick } = clock('strong', seeded());
    tick(0);
    for (let t = 1_000; t <= 120 * minute; t += 1_000) expect(tick(t, { walking: true })).toBeNull();
  });
});
