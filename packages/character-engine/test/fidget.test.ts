import { describe, expect, it } from 'vitest';
import { FidgetScheduler, fidgetEligible } from '../src/fidget';

describe('FidgetScheduler', () => {
  it('requires idle, visible and uninterrupted non-reduced motion', () => {
    const eligible = { state: 'idle', level: 'light', clip: true, visible: true, reduced: false,
      docked: false, walking: false, interacting: false } as const;
    expect(fidgetEligible(eligible)).toBe(true);
    for (const state of ['working', 'waiting', 'completed', 'error', 'disconnected'] as const) {
      expect(fidgetEligible({ ...eligible, state })).toBe(false);
    }
    for (const change of [{ level: 'off' as const }, { clip: false }, { visible: false }, { reduced: true },
      { docked: true }, { walking: true }, { interacting: true }]) {
      expect(fidgetEligible({ ...eligible, ...change })).toBe(false);
    }
  });
  it('schedules between 40 and 90 seconds', () => {
    expect(new FidgetScheduler(() => 0).schedule(100, true)).toBe(40100);
    expect(new FidgetScheduler(() => 1).schedule(100, true)).toBe(90100);
  });
  it('cancels on ineligibility and interruption, and rebases backwards time', () => {
    const scheduler = new FidgetScheduler(() => 0);
    expect(scheduler.schedule(0, false)).toBeNull();
    expect(scheduler.schedule(0, true)).toBe(40000);
    expect(scheduler.schedule(1, false)).toBeNull();
    expect(scheduler.schedule(10, true)).toBe(40010);
    scheduler.cancel();
    expect(scheduler.schedule(20, true)).toBe(40020);
    expect(scheduler.schedule(5, true)).toBe(40005);
  });
});
