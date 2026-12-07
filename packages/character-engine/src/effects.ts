import type { Reaction } from './types';

export type Shape = 'heart' | 'star' | 'note' | 'sparkle' | 'anger';
export interface Particle { shape: Shape; dx: number; dy: number; delayMs: number; scale: number }
export const MAX_PARTICLES = 30;

const playful: readonly Shape[] = ['heart', 'star', 'note'];
const menuShapes = { hearts: 'heart', anger: 'anger', sparkle: 'sparkle' } as const;

export function particleBurst(r: Reaction, rng: () => number): Particle[] {
  const burst = r.kind === 'burst';
  const count = burst ? 12 : r.kind === 'menu' ? 4 : r.kind === 'zone' ? 3 + Math.floor(rng() * 3) : 3;
  const phase = burst ? rng() : 0;
  return Array.from({ length: count }, (_, index) => {
    const shape = r.kind === 'busy' ? 'sparkle' : r.kind === 'menu' ? menuShapes[r.effect ?? 'sparkle'] : playful[Math.floor(rng() * playful.length)];
    const angle = (phase + index / count) * 2 * Math.PI;
    const distance = 0.13 + rng() * 0.17;
    return {
      shape,
      dx: burst ? Math.cos(angle) * distance : (rng() - 0.5) * 0.26,
      dy: burst ? Math.sin(angle) * distance : -distance,
      delayMs: index * (burst ? 6 : 24),
      scale: (r.kind === 'busy' ? 0.55 : 0.85) + rng() * 0.4,
    };
  });
}

export function tiltFor(vxPxPerS: number): number {
  return vxPxPerS === 0 ? 0 : Math.max(-8, Math.min(8, -vxPxPerS * 0.02));
}
