import type { GameResult, Rng } from './rules';
export const MEMORY = Object.freeze({ PAIRS: 8, GRID: 4, DURATION_MS: 60000, FLIP_BACK_MS: 900, MATCH_SCORE: 100, MISMATCH_PENALTY: 10, COMBO_BONUS: 20, COMBO_CAP: 4, WIN_PAIRS: 8, DRAW_PAIRS: 5, TIME_BONUS_PER_SECOND: 5 });
export type MemoryResult = Extract<GameResult, { game: 'memory' }>;
export type MemoryCard = { face: string; matched: boolean; flipped: boolean };
export type MemoryState = { cards: MemoryCard[]; first: number; second: number; matched: number; moves: number; score: number; combo: number; comboMax: number; remainingMs: number; pendingHideAt: number; lastAt: number; status: 'playing' | 'ended' };
function shuffle<T>(input: readonly T[], rng: Rng): T[] { const list = [...input]; for (let i = list.length - 1; i > 0; i--) { const j = Math.floor(rng() * (i + 1)); [list[i], list[j]] = [list[j], list[i]]; } return list; }
export function memoryNew(now: number, rng: Rng, faces: readonly string[]): MemoryState | null {
  const distinct = [...new Set(faces)]; if (distinct.length < MEMORY.PAIRS) return null;
  const picked = shuffle(distinct, rng).slice(0, MEMORY.PAIRS);
  return { cards: shuffle([...picked, ...picked], rng).map(face => ({ face, matched: false, flipped: false })), first: -1, second: -1, matched: 0, moves: 0, score: 0, combo: 0, comboMax: 0, remainingMs: MEMORY.DURATION_MS, pendingHideAt: 0, lastAt: now, status: 'playing' };
}
export function memoryTick(s: MemoryState, now: number): MemoryState {
  if (s.status === 'ended') return s;
  const remainingMs = Math.max(0, s.remainingMs - Math.max(0, now - s.lastAt));
  const hide = s.pendingHideAt > 0 && now >= s.pendingHideAt;
  return { ...s, ...(hide ? { cards: s.cards.map(c => ({ ...c, flipped: false })), first: -1, second: -1, pendingHideAt: 0 } : {}), remainingMs, lastAt: now, status: remainingMs === 0 ? 'ended' : 'playing' };
}
export function memoryFlip(s: MemoryState, index: number, now: number): MemoryState {
  if (s.status === 'ended') return s;
  const remainingMs = Math.max(0, s.remainingMs - Math.max(0, now - s.lastAt));
  if (!remainingMs) return { ...s, remainingMs, lastAt: now, status: 'ended' };
  if (!Number.isInteger(index) || index < 0 || index >= s.cards.length || s.pendingHideAt > 0 || s.cards[index].matched || s.cards[index].flipped) return s;
  const cards = s.cards.map(c => ({ ...c })); cards[index].flipped = true;
  if (s.first < 0) return { ...s, cards, first: index, remainingMs, lastAt: now };
  const moves = s.moves + 1;
  if (cards[s.first].face !== cards[index].face) return { ...s, cards, second: index, moves, score: Math.max(0, s.score - MEMORY.MISMATCH_PENALTY), combo: 0, pendingHideAt: now + MEMORY.FLIP_BACK_MS, remainingMs, lastAt: now };
  cards[s.first].matched = true; cards[index].matched = true;
  const combo = s.combo + 1, matched = s.matched + 1;
  return { ...s, cards, first: -1, second: -1, moves, matched, combo, comboMax: Math.max(s.comboMax, combo), score: s.score + MEMORY.MATCH_SCORE + MEMORY.COMBO_BONUS * Math.min(combo, MEMORY.COMBO_CAP), remainingMs, lastAt: now, status: matched >= MEMORY.PAIRS ? 'ended' : 'playing' };
}
export function memoryResult(s: MemoryState): MemoryResult | null { const remainingMs = Math.floor(s.remainingMs); return s.status === 'ended' ? { game: 'memory', score: s.score + (s.matched >= MEMORY.WIN_PAIRS ? Math.ceil(remainingMs / 1000) * MEMORY.TIME_BONUS_PER_SECOND : 0), combo_max: s.comboMax, matched: s.matched, moves: s.moves, remaining_ms: remainingMs } : null; }
export function memoryAccuracy(s: MemoryState): number { return s.moves ? Math.round(s.matched / s.moves * 100) : 0; }
