import type { GameResult, Rng } from './rules';
export const GAME = Object.freeze({ DURATION_MS: 30000, GRID: 4, SPAWN_INTERVAL_MS: 500, BUBBLE_LIFE_MS: 1600, STAR_LIFE_MS: 1200, STAR_P: .15, BOMB_P: .10, COMBO_WINDOW_MS: 1200, WIN_SCORE: 300, DRAW_SCORE: 150, BASE: 10, STAR_SCORE: 30, BOMB_SCORE: -20, COMBO_CAP: 10, REWARDS_PER_DAY: 3 });
export type BubbleResult = Extract<GameResult, { game: 'bubble' }>;
export type Bubble = { kind: 'bubble' | 'star' | 'bomb'; bornAt: number };
export type BubbleState = { board: (Bubble | null)[]; score: number; combo: number; comboAt: number; comboMax: number; remainingMs: number; nextSpawnAt: number; lastAt: number; status: 'playing' | 'ended' };
export function bubbleNew(now: number): BubbleState {
  return { board: Array(GAME.GRID ** 2).fill(null), score: 0, combo: 0, comboAt: 0, comboMax: 0, remainingMs: GAME.DURATION_MS, nextSpawnAt: now + GAME.SPAWN_INTERVAL_MS, lastAt: now, status: 'playing' };
}
export function bubbleTick(s: BubbleState, now: number, rng: Rng): BubbleState {
  if (s.status === 'ended') return s;
  const elapsed = Math.max(0, now - s.lastAt);
  const atDeadline = elapsed >= s.remainingMs;
  const simulationTime = s.lastAt + Math.min(elapsed, s.remainingMs);
  const board = s.board.map(b => b && simulationTime - b.bornAt >= (b.kind === 'star' ? GAME.STAR_LIFE_MS : GAME.BUBBLE_LIFE_MS) ? null : b);
  let nextSpawnAt = s.nextSpawnAt;
  if (!atDeadline && now >= nextSpawnAt) {
    const empty = board.flatMap((b, i) => b === null ? [i] : []);
    if (empty.length) {
      const cell = empty[Math.floor(rng() * empty.length)];
      const roll = rng();
      board[cell] = { kind: roll < GAME.BOMB_P ? 'bomb' : roll < GAME.BOMB_P + GAME.STAR_P ? 'star' : 'bubble', bornAt: now };
      nextSpawnAt = now + GAME.SPAWN_INTERVAL_MS;
    }
  }
  const remainingMs = Math.max(0, s.remainingMs - Math.max(0, now - s.lastAt));
  return { ...s, board, nextSpawnAt, remainingMs, lastAt: now, status: remainingMs === 0 ? 'ended' : 'playing' };
}
export function bubblePop(s: BubbleState, cell: number, now: number): BubbleState {
  if (s.status === 'ended') return s;
  const remainingMs = Math.max(0, s.remainingMs - Math.max(0, now - s.lastAt));
  if (!remainingMs) return { ...s, remainingMs, lastAt: now, status: 'ended' };
  if (!Number.isInteger(cell) || !s.board[cell]) return s;
  const bubble = s.board[cell]!;
  const board = s.board.slice(); board[cell] = null;
  if (now - bubble.bornAt >= (bubble.kind === 'star' ? GAME.STAR_LIFE_MS : GAME.BUBBLE_LIFE_MS)) return { ...s, board, remainingMs, lastAt: now };
  if (bubble.kind === 'bomb') return { ...s, board, remainingMs, lastAt: now, combo: 0, comboAt: 0 };
  const combo = s.combo > 0 && now - s.comboAt <= GAME.COMBO_WINDOW_MS ? s.combo + 1 : 1;
  return { ...s, board, remainingMs, lastAt: now, combo, comboAt: now, comboMax: Math.max(s.comboMax, combo), score: s.score + (bubble.kind === 'star' ? GAME.STAR_SCORE : GAME.BASE) + 2 * Math.min(combo, GAME.COMBO_CAP) };
}
export function bubbleFinishAtDeadline(s: BubbleState): BubbleState { return s.status === 'ended' ? s : { ...s, status: 'ended', remainingMs: 0 }; }
export function bubbleResult(s: BubbleState): BubbleResult | null { return s.status === 'ended' ? { game: 'bubble', score: s.score, combo_max: s.comboMax } : null; }
