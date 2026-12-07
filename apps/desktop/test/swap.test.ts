import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { createSwapper } from '../src/swap';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());
const options = { squashMs: 90, popMs: 180, safetyMs: 1600, reduced: () => false };

it('swap_runs_next_after_squash', () => {
  const events: string[] = [];
  const swap = createSwapper(options);
  swap.request(() => events.push('next'), () => events.push('squash'), () => events.push('pop'));
  expect(events).toEqual(['squash']);
  vi.advanceTimersByTime(89);
  expect(events).toEqual(['squash']);
  vi.advanceTimersByTime(1);
  expect(events).toEqual(['squash', 'next', 'pop']);
});

it('swap_latest_request_wins', () => {
  const first = vi.fn(); const second = vi.fn();
  const swap = createSwapper(options);
  swap.request(first, vi.fn(), vi.fn());
  vi.advanceTimersByTime(50);
  swap.request(second, vi.fn(), vi.fn());
  vi.advanceTimersByTime(2000);
  expect(first).not.toHaveBeenCalled();
  expect(second).toHaveBeenCalledTimes(1);
});

it('swap_safety_net_lands_after_1600ms', () => {
  const next = vi.fn();
  const set = ((fn: TimerHandler, ms?: number) => ms === 90 ? 0 : setTimeout(fn, ms)) as typeof setTimeout;
  const swap = createSwapper({ ...options, timers: { set, clear: clearTimeout } });
  swap.request(next, vi.fn(), vi.fn());
  vi.advanceTimersByTime(1599); expect(next).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1); expect(next).toHaveBeenCalledTimes(1);
});

it('reduced_motion_swaps_synchronously', () => {
  const next = vi.fn(); const squash = vi.fn(); const pop = vi.fn();
  createSwapper({ ...options, reduced: () => true }).request(next, squash, pop);
  expect(next).toHaveBeenCalledOnce(); expect(squash).not.toHaveBeenCalled(); expect(pop).not.toHaveBeenCalled();
});

it('cancel_prevents_pending_swap', () => {
  const next = vi.fn(); const swap = createSwapper(options);
  swap.request(next, vi.fn(), vi.fn()); swap.cancel(); vi.advanceTimersByTime(2000);
  expect(next).not.toHaveBeenCalled();
});

it('default timers work with WebKit receiver checks', () => {
  const set = globalThis.setTimeout;
  const clear = globalThis.clearTimeout;
  vi.stubGlobal('setTimeout', function (this: unknown, ...args: Parameters<typeof setTimeout>) {
    if (this && this !== globalThis) throw new TypeError('invalid Window receiver');
    return set(...args);
  });
  vi.stubGlobal('clearTimeout', function (this: unknown, ...args: Parameters<typeof clearTimeout>) {
    if (this && this !== globalThis) throw new TypeError('invalid Window receiver');
    clear(...args);
  });
  try {
    const swap = createSwapper(options);
    const next = vi.fn();
    swap.cancel();
    swap.request(next, vi.fn(), vi.fn());
    vi.advanceTimersByTime(90);
    expect(next).toHaveBeenCalledOnce();
  } finally {
    vi.unstubAllGlobals();
  }
});
