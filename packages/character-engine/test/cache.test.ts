import { expect, it } from 'vitest';
import { LruCache } from '../src/index';
it('evicts least recently used entries at capacity 24, including after updates', () => {
  const cache = new LruCache<number>(24);
  for (let i = 0; i < 24; i++) cache.set(String(i), i);
  expect(cache.get('0')).toBe(0);
  cache.set('1', 100);
  cache.set('24', 24);
  expect(cache.size).toBe(24);
  expect(cache.get('2')).toBeUndefined();
  expect(cache.get('0')).toBe(0);
  expect(cache.get('1')).toBe(100);
});
it('keeps no entries at zero capacity', () => {
  const cache = new LruCache<number>(0); cache.set('x', 1);
  expect(cache.size).toBe(0);
});
