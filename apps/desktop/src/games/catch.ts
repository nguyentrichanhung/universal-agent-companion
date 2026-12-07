import type { GameResult, Rng } from './rules';
export const CATCH = Object.freeze({ DURATION_MS: 30000, SPAWN_INTERVAL_MS: 900, BASKET_W: .18, BASKET_Y: .92, CATCH_BAND: .05, FALL_BASE: .16, FALL_MAX: .42, CAKE_P: .75, STAR_P: .15, BOMB_P: .10, CAKE_SCORE: 10, STAR_SCORE: 30, BOMB_SCORE: -20, COMBO_WINDOW_MS: 1500 });
export type CatchResult = Extract<GameResult, { game: 'catch' }>;
export type CatchItem = { x: number; y: number; kind: 'cake' | 'star' | 'bomb'; resolved: boolean };
export type CatchState = { items: CatchItem[]; basketX: number; score: number; combo: number; comboAt: number; comboMax: number; caught: number; missed: number; remainingMs: number; nextSpawnAt: number; lastAt: number; status: 'playing' | 'ended' };
export function catchNew(now: number): CatchState { return { items: [], basketX: .5, score: 0, combo: 0, comboAt: 0, comboMax: 0, caught: 0, missed: 0, remainingMs: CATCH.DURATION_MS, nextSpawnAt: now + CATCH.SPAWN_INTERVAL_MS, lastAt: now, status: 'playing' }; }
export function catchTick(s: CatchState, now: number, rng: Rng): CatchState {
  if (s.status === 'ended') return s;
  const dt = Math.min(s.remainingMs, Math.max(0, now - s.lastAt));
  const atDeadline = now - s.lastAt >= s.remainingMs;
  const items = s.items.map(item => ({ ...item }));
  let nextSpawnAt = s.nextSpawnAt;
  let { score, combo, comboAt, comboMax, caught, missed } = s;
  const speed = CATCH.FALL_BASE + (1 - s.remainingMs / CATCH.DURATION_MS) * (CATCH.FALL_MAX - CATCH.FALL_BASE);
  const crossings = items.flatMap(item => {
    const crossingMs = Math.max(0, (CATCH.BASKET_Y - CATCH.CATCH_BAND - item.y) / speed * 1000);
    item.y += speed * dt / 1000;
    return !item.resolved && crossingMs <= dt && (!atDeadline || crossingMs < dt) ? [{ item, crossingMs }] : [];
  });
  crossings.sort((a, b) => a.crossingMs - b.crossingMs);
  for (const { item, crossingMs } of crossings) {
    item.resolved = true;
    if (Math.abs(item.x - s.basketX) <= CATCH.BASKET_W / 2 + .03) {
      caught++;
      if (item.kind === 'bomb') { combo = 0; comboAt = 0; score = Math.max(0, score + CATCH.BOMB_SCORE); }
      else { const collisionAt = s.lastAt + crossingMs; combo = combo > 0 && collisionAt - comboAt <= CATCH.COMBO_WINDOW_MS ? combo + 1 : 1; comboAt = collisionAt; comboMax = Math.max(comboMax, combo); score += (item.kind === 'star' ? CATCH.STAR_SCORE : CATCH.CAKE_SCORE) + 2 * Math.min(combo, 10); }
    } else { missed++; if (item.kind !== 'bomb') { combo = 0; comboAt = 0; } }
  }
  const nextItems = items.filter(item => !item.resolved && item.y < 1.05);
  if (!atDeadline && now >= nextSpawnAt) {
    const roll = rng();
    nextItems.push({ kind: roll < CATCH.BOMB_P ? 'bomb' : roll < CATCH.BOMB_P + CATCH.STAR_P ? 'star' : 'cake', x: .08 + .84 * rng(), y: -.06, resolved: false });
    nextSpawnAt = now + CATCH.SPAWN_INTERVAL_MS;
  }
  const remainingMs = Math.max(0, s.remainingMs - dt);
  return { ...s, items: nextItems, score, combo, comboAt, comboMax, caught, missed, nextSpawnAt, remainingMs, lastAt: now, status: remainingMs === 0 ? 'ended' : 'playing' };
}
export function catchMove(s: CatchState, basketX: number): CatchState { return s.status === 'ended' ? s : { ...s, basketX: Math.max(.02, Math.min(.98, Number.isFinite(basketX) ? basketX : .5)) }; }
export function catchFinishAtDeadline(s: CatchState): CatchState { return s.status === 'ended' ? s : { ...s, status: 'ended', remainingMs: 0 }; }
export function catchResult(s: CatchState): CatchResult | null { return s.status === 'ended' ? { game: 'catch', score: s.score, combo_max: s.comboMax, caught: s.caught, missed: s.missed } : null; }
