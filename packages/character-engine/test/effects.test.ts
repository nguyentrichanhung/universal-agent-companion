import { expect, it } from 'vitest';
import { particleBurst, tiltFor } from '../src';

it('zone_burst_has_3_to_5_rising_particles', () => {
  for (const [random, count] of [[0, 3], [0.5, 4], [0.999, 5]]) {
    const particles = particleBurst({ kind: 'zone', effect: null }, () => random);
    expect(particles).toHaveLength(count);
    for (const { shape, dy } of particles) {
      expect(['heart', 'star', 'note']).toContain(shape);
      expect(dy).toBeLessThan(0);
    }
  }
});

it('burst_has_12', () => {
  const particles = particleBurst({ kind: 'burst', effect: null }, () => 0.5);
  expect(particles).toHaveLength(12);
  for (const [x, y] of [[1, 1], [1, -1], [-1, 1], [-1, -1]]) {
    expect(particles.some(({ dx, dy }) => dx * x > 0 && dy * y > 0)).toBe(true);
  }
});

it('menu_effect_maps_to_shape', () => {
  for (const [effect, shape] of [['hearts', 'heart'], ['anger', 'anger'], ['sparkle', 'sparkle']] as const) {
    const particles = particleBurst({ kind: 'menu', effect }, () => 0.5);
    expect(particles.map((p) => p.shape)).toEqual(Array(4).fill(shape));
  }
});

it('busy_has_3_sparkles', () => {
  const particles = particleBurst({ kind: 'busy', effect: null }, () => 0.5);
  expect(particles.map((p) => p.shape)).toEqual(['sparkle', 'sparkle', 'sparkle']);
});

it('tilt_is_clamped_to_8_degrees', () => {
  expect(tiltFor(10_000)).toBe(-8);
  expect(tiltFor(-10_000)).toBe(8);
  expect(tiltFor(0)).toBe(0);
});

it('tilt_leans_against_motion', () => {
  expect(tiltFor(100)).toBe(-2);
  expect(tiltFor(-100)).toBe(2);
});
