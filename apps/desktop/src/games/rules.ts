export type Game = 'bubble' | 'catch' | 'memory';
export type Grade = 'win' | 'draw' | 'lose';
export type Rng = () => number;
export type GameResult =
  | { game: 'bubble'; score: number; combo_max: number }
  | { game: 'catch'; score: number; combo_max: number; caught: number; missed: number }
  | { game: 'memory'; score: number; combo_max: number; matched: number; moves: number; remaining_ms: number };
export const scoreGrade = (score: number): Grade => score >= 300 ? 'win' : score >= 150 ? 'draw' : 'lose';
export const memoryGrade = (matches: number): Grade => matches >= 8 ? 'win' : matches >= 5 ? 'draw' : 'lose';
