import { describe, expect, it } from 'vitest';
import { bubbleNew, bubbleTick, bubblePop, bubbleResult, bubbleFinishAtDeadline } from '../src/games/bubble';
import { catchNew, catchTick, catchMove, catchResult, catchFinishAtDeadline } from '../src/games/catch';
import { memoryNew, memoryTick, memoryFlip, memoryResult, memoryAccuracy } from '../src/games/memory';
import { memoryGrade, scoreGrade } from '../src/games/rules';

const rng = () => 0.2;
const faces = Array.from({ length: 8 }, (_, i) => String(i));
describe('game reducers', () => {
  it('spawns and scores bubbles, respecting combo and bombs', () => {
    let s = bubbleNew(0);
    expect(s.board).toHaveLength(16);
    expect(bubbleTick(s, 499, rng).board.every(x => x === null)).toBe(true);
    s = bubbleTick(s, 500, rng);
    const cell = s.board.findIndex(Boolean);
    s = bubblePop(s, cell, 500);
    expect(s.score).toBe(32);
    const star = { kind: 'star' as const, bornAt: 500 };
    const withStar = { ...s, board: s.board.map((x, i) => i === 0 ? star : x) };
    expect(bubblePop(withStar, 0, 1700).combo).toBe(2);
    expect(bubblePop(withStar, 0, 1701).combo).toBe(1);
    expect(bubblePop({ ...withStar, combo: 10 }, 0, 501).score - s.score).toBe(50);
    expect(bubblePop({ ...s, board: s.board.map((x, i) => i === 0 ? { kind: 'bomb', bornAt: 500 } : x) }, 0, 501)).toMatchObject({ score: 32, combo: 0 });
  });
  it('catches items and clamps movement', () => {
    let s = { ...catchNew(0), items: [{ x: 0.5, y: 0.87, kind: 'cake' as const, resolved: false }] };
    s = catchTick(s, 1, rng);
    expect(s).toMatchObject({ score: 12, caught: 1 });
    s = catchTick({ ...s, items: [{ x: 0.5, y: 0.87, kind: 'bomb', resolved: false }] }, 2, rng);
    expect(s).toMatchObject({ score: 0, combo: 0 });
    expect(catchMove(catchNew(0), 2).basketX).toBe(0.98);
  });
  it('shuffles distinct pairs and delays hiding mismatches', () => {
    expect(memoryNew(0, rng, faces.slice(0, 7))).toBeNull();
    let s = memoryNew(0, rng, faces)!;
    expect(faces.map(face => s.cards.filter(c => c.face === face).length)).toEqual(Array(8).fill(2));
    const other = s.cards.findIndex(c => c.face !== s.cards[0].face);
    s = memoryFlip(memoryFlip(s, 0, 0), other, 0);
    expect(memoryFlip(s, s.cards.findIndex(c => !c.flipped), 1)).toEqual(s);
    expect(memoryTick(s, 899).cards.filter(c => c.flipped)).toHaveLength(2);
    expect(memoryTick(s, 900).cards.filter(c => c.flipped)).toHaveLength(0);
  });
  it('scores a perfect memory game and grades results', () => {
    let s = memoryNew(0, rng, faces)!;
    for (const face of faces) {
      const indices = s.cards.flatMap((c, i) => c.face === face ? [i] : []);
      s = memoryFlip(memoryFlip(s, indices[0], 59999), indices[1], 59999);
    }
    expect(memoryResult(s)).toMatchObject({ score: 1325, matched: 8, moves: 8, combo_max: 8 });
    expect(memoryAccuracy(s)).toBe(100);
    expect(memoryAccuracy(memoryNew(0, rng, faces)!)).toBe(0);
    expect([4, 5, 8].map(memoryGrade)).toEqual(['lose', 'draw', 'win']);
    expect([149, 150, 299, 300].map(scoreGrade)).toEqual(['lose', 'draw', 'draw', 'win']);
  });
  it('finishes at deadlines without simulating and returns results only when ended', () => {
    for (const rate of [1, 0.7]) {
      const b = { ...bubbleTick(bubbleNew(0), 29999 * rate, rng), nextSpawnAt: 30000 * rate };
      const c = { ...catchTick(catchNew(0), 29999 * rate, rng), nextSpawnAt: 30000 * rate };
      expect(bubbleResult(b)).toBeNull(); expect(catchResult(c)).toBeNull();
      const fb = bubbleFinishAtDeadline(b), fc = catchFinishAtDeadline(c);
      expect(fb).toEqual({ ...b, status: 'ended', remainingMs: 0 });
      expect(fc).toEqual({ ...c, status: 'ended', remainingMs: 0 });
      expect(bubbleFinishAtDeadline(fb)).toBe(fb); expect(catchFinishAtDeadline(fc)).toBe(fc);
      expect(bubbleResult(fb)).toMatchObject({ game: 'bubble', score: b.score });
      expect(catchResult(fc)).toMatchObject({ game: 'catch', score: c.score });
    }
    expect(bubbleTick(bubbleNew(0), 30000, rng).remainingMs).toBe(0);
    expect(catchTick(catchNew(0), 30000, rng).remainingMs).toBe(0);
    expect(memoryTick(memoryNew(0, rng, faces)!, 60000).remainingMs).toBe(0);
  });
});
