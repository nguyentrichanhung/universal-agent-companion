import { describe, expect, it } from 'vitest';
import { MotionClock, clipFrameAt, evaluateRig, nextBlinkEdge } from '../src';
import type { ClipView, RigInputs, RigLayerView } from '../src';
import { testOnlyBlinkScheduleSize } from '../src/motion';

const clip: ClipView = { sheet: 'sheet', columns: 2, frames: 3, durations_ms: [100, 200, 100], loop_mode: 'loop', anchor: [0, 0], locks: [] };
const inputs: RigInputs = { mood: 'calm', lookX: null, reduced: false };
function rig(): RigLayerView[] {
  return (['tail', 'eyes', 'head', 'body', 'arm', 'other'] as const).map((role, z): RigLayerView => ({
    id: role, role, z, asset: `${role}.png`, parent: null, pivot: [0.5, 0.5],
    variants: role === 'eyes' ? { open: 'open.png', half: 'half.png', closed: 'closed.png' } : {},
  }));
}
const rng = () => 0.5;

describe('motion', () => {
  it('composes parent transforms around canvas pivots', () => {
    const layers = rig();
    const eyes = layers.find(l => l.id === 'eyes')!;
    const head = layers.find(l => l.id === 'head')!;
    const body = layers.find(l => l.id === 'body')!;
    eyes.parent = 'head'; head.pivot = [0.5, 0.6];
    const look = { ...inputs, lookX: 1 };
    evaluateRig(layers, 1, look, rng);
    let poses = evaluateRig(layers, 0, look, rng);
    const point = (id: string, x: number, y: number) => {
      const [a, b, c, d, e, f] = poses.find(p => p.id === id)!.matrix;
      return [a*x + c*y + e, b*x + d*y + f];
    };
    expect(poses.find(p => p.id === 'head')!.rotateDeg).toBe(6);
    expect(point('eyes', 0.5, 0.45)).toEqual(point('head', 0.5, 0.45));
    expect(point('eyes', 0.5, 0.45)[0]).not.toBeCloseTo(0.5, 9);
    head.parent = 'body'; body.pivot = [0.5, 0.98];
    // Neutralise the head's local rotation by using a fresh rig with a zero target.
    const fresh = layers.map(l => ({ ...l }));
    poses = evaluateRig(fresh, 1000, { ...inputs, lookX: 0 }, rng);
    expect(poses.find(p => p.id === 'body')!.sy).toBe(1.015);
    const h = point('head', 0.5, 0.3), b = point('body', 0.5, 0.3);
    expect(h[0]).toBeCloseTo(b[0], 9); expect(h[1]).toBeCloseTo(b[1], 9);
    expect(poses.find(p => p.id === 'other')!.matrix).toEqual([1, 0, 0, 1, 0, 0]);
    fresh.find(l => l.id === 'other')!.parent = 'missing';
    expect(evaluateRig(fresh, 1000, inputs, rng).find(p => p.id === 'other')!.matrix).toEqual([1, 0, 0, 1, 0, 0]);
    poses = evaluateRig(fresh, 1250, { ...inputs, reduced: true }, rng);
    for (const p of poses) expect(p.matrix).toEqual([1, 0, 0, 1, 0, 0]);
  });

  it('composes a 10000-deep chain listed leaf first without recursion', () => {
    const layers: RigLayerView[] = Array.from({ length: 10000 }, (_, i) => ({
      id: String(i), parent: i === 9999 ? null : String(i + 1), role: 'other',
      z: i, asset: 'shared.png', pivot: [0.5, 0.5], variants: {},
    }));
    const poses = evaluateRig(layers, 0, inputs, rng);
    expect(poses.find(p => p.id === '0')!.matrix).toEqual([1, 0, 0, 1, 0, 0]);
  });

  it('applies head rotation before body scaling for eyes listed first', () => {
    const layers = rig().filter(l => ['eyes', 'head', 'body'].includes(l.id));
    const [eyes, head, body] = layers;
    eyes.parent = 'head'; head.parent = 'body';
    head.pivot = [0.5, 0.6]; body.pivot = [0.5, 0.98];
    evaluateRig(layers, 1001, { ...inputs, lookX: 1 }, rng);
    const poses = evaluateRig(layers, 1000, { ...inputs, lookX: 1 }, rng);
    const [a, b, c, d, e, f] = poses.find(p => p.id === 'eyes')!.matrix;
    const x = 0.5, y = 0.45, angle = 6 * Math.PI / 180;
    const rotatedX = 0.5 + Math.cos(angle) * (x - 0.5) - Math.sin(angle) * (y - 0.6);
    const rotatedY = 0.6 + Math.sin(angle) * (x - 0.5) + Math.cos(angle) * (y - 0.6);
    expect(a*x + c*y + e).toBeCloseTo(rotatedX, 12);
    expect(b*x + d*y + f).toBeCloseTo(0.98 + 1.015 * (rotatedY - 0.98), 12);
  });

  it('selects clip frames at boundaries and clamps once clips', () => {
    for (const [time, index] of [[0, 0], [99, 0], [100, 1], [299, 1], [300, 2], [400, 0]]) {
      expect(clipFrameAt(clip, time)).toEqual({ index, done: false });
    }
    expect(clipFrameAt({ ...clip, loop_mode: 'once' }, 400)).toEqual({ index: 2, done: true });
  });

  it('caps each clock step and resets without catching up', () => {
    let now = 0;
    const clock = new MotionClock(() => now);
    now = 600_000;
    expect(clock.elapsed()).toBe(250);
    expect(clock.elapsed()).toBe(250);
    now += 20;
    expect(clock.elapsed()).toBe(270);
    clock.reset();
    expect(clock.elapsed()).toBe(0);
  });

  it('breathes periodically without translation and keeps neutral roles neutral', () => {
    const layers = rig();
    for (let t = 0; t < 4000; t += 100) {
      const poses = evaluateRig(layers, t, inputs, rng);
      const body = poses.find((p) => p.id === 'body')!;
      expect(body.sy).toBeGreaterThanOrEqual(0.985);
      expect(body.sy).toBeLessThanOrEqual(1.015);
      expect(body.sy).toBeCloseTo(evaluateRig(layers, t + 4000, inputs, rng).find((p) => p.id === 'body')!.sy);
      expect([body.dx, body.dy]).toEqual([0, 0]);
      for (const p of poses.filter((p) => p.id === 'arm' || p.id === 'other')) expect([p.rotateDeg, p.sx, p.sy, p.dx, p.dy]).toEqual([0, 1, 1, 0, 0]);
    }
  });

  it('blinks at natural intervals and remains deterministic when sampled out of order', () => {
    const layers = rig();
    const starts: number[] = [];
    let start: number | null = null;
    for (let t = 0; t < 60_000; t += 16) {
      const closed = evaluateRig(layers, t, inputs, rng).find((p) => p.id === 'eyes')!.url === 'closed.png';
      if (closed && start === null) { start = t; starts.push(t); }
      if (!closed && start !== null) { expect(t - start).toBeLessThanOrEqual(150); start = null; }
    }
    expect(starts.length).toBeGreaterThanOrEqual(10);
    expect(starts.length).toBeLessThanOrEqual(20);
    for (let i = 1; i < starts.length; i++) expect(starts[i] - starts[i - 1] >= 3000 || starts[i] - starts[i - 1] <= 300).toBe(true);
    expect(evaluateRig(layers, starts[0], inputs, () => 0)).toEqual(evaluateRig(layers, starts[0], inputs, () => 1));
  });

  it('reads upcoming blink edges without extending the schedule', () => {
    const layers = rig();
    expect(nextBlinkEdge(layers, 0)).toBeNull();
    evaluateRig(layers, 0, inputs, () => 0);
    expect(nextBlinkEdge(layers, 0)).toBe(3000);
    expect(testOnlyBlinkScheduleSize(layers)).toBe(0);
    evaluateRig(layers, 3000, inputs, () => 0);
    expect(nextBlinkEdge(layers, 3000)).toBe(3120);
    expect(nextBlinkEdge(layers, 3120)).toBe(3220);
    expect(nextBlinkEdge(layers, 3220)).toBe(3340);
    expect(nextBlinkEdge(layers, 3340)).toBe(6220);
    expect(testOnlyBlinkScheduleSize(layers)).toBe(2);
    const withoutEyes = rig().filter(layer => layer.role !== 'eyes');
    evaluateRig(withoutEyes, 0, inputs, () => 0);
    expect(nextBlinkEdge(withoutEyes, 0)).toBeNull();
  });

  it('allows a double blink without shortening the next normal interval', () => {
    const layers = rig();
    const eye = (time: number) => evaluateRig(layers, time, inputs, () => 0).find((p) => p.id === 'eyes')!.url;
    expect([eye(3000), eye(3120), eye(3220), eye(3340), eye(6219), eye(6220)]).toEqual(['closed.png', 'open.png', 'closed.png', 'open.png', 'open.png', 'closed.png']);
  });

  it('bounds head and tail motion and preserves blinking under reduced motion', () => {
    const layers = rig();
    let blinked = false;
    for (let t = 0; t < 8000; t += 16) {
      const normal = evaluateRig(layers, t, inputs, rng);
      expect(Math.abs(normal.find((p) => p.id === 'head')!.rotateDeg)).toBeLessThanOrEqual(3);
      expect(Math.abs(normal.find((p) => p.id === 'tail')!.rotateDeg)).toBeLessThanOrEqual(8);
      const happy = evaluateRig(layers, t, { ...inputs, mood: 'happy', lookX: 1 }, rng);
      expect(happy.find((p) => p.id === 'head')!.rotateDeg).toBeLessThanOrEqual(6);
      expect(Math.abs(happy.find((p) => p.id === 'tail')!.rotateDeg)).toBeLessThanOrEqual(14);
      const reduced = evaluateRig(layers, t, { ...inputs, reduced: true }, rng);
      for (const p of reduced) expect([p.rotateDeg, p.sx, p.sy]).toEqual([0, 1, 1]);
      blinked ||= reduced.find((p) => p.id === 'eyes')!.url === 'closed.png';
    }
    expect(blinked).toBe(true);
    let angle = 0;
    for (let t = 8000; t <= 10_000; t += 16) {
      angle = evaluateRig(layers, t, { ...inputs, lookX: 1 }, rng).find((p) => p.id === 'head')!.rotateDeg;
      expect(angle).toBeLessThanOrEqual(6);
    }
    expect(angle).toBeGreaterThan(5);
  });

  it('smooths a head direction change after a long run and snaps on reset', () => {
    const layers = rig();
    const head = (t: number, lookX: number) => evaluateRig(layers, t, { ...inputs, lookX }, rng).find((p) => p.id === 'head')!.rotateDeg;
    for (let t = 0; t <= 60_000; t += 16) head(t, -1);
    expect(head(60_016, 1)).toBeLessThan(0);
    let angle = 0;
    for (let t = 60_032; t <= 62_016; t += 16) {
      angle = head(t, 1);
      expect(Math.abs(angle)).toBeLessThanOrEqual(6);
    }
    expect(angle).toBeGreaterThan(5);
    expect(head(0, -1)).toBe(-6);
    expect(head(10_000, 1)).toBeCloseTo(-6 + 12 * (1 - Math.exp(-250 / 300)));
  });

  it('keeps the blink schedule bounded over 24 hours and still blinks', () => {
    const layers = rig().filter((layer) => layer.role === 'eyes');
    let maxSize = 0, finalBlinks = 0;
    for (let t = 0; t <= 86_400_000; t += 100) {
      const eye = evaluateRig(layers, t, inputs, () => 0)[0];
      maxSize = Math.max(maxSize, testOnlyBlinkScheduleSize(layers));
      if (t >= 86_340_000 && eye.url === 'closed.png') finalBlinks++;
    }
    expect(maxSize).toBeLessThanOrEqual(3);
    expect(finalBlinks).toBeGreaterThan(0);
    expect(evaluateRig(layers, 0, inputs, rng)[0].url).toBe('open.png');
    expect(testOnlyBlinkScheduleSize(layers)).toBe(0);
    expect(evaluateRig(layers, 4500, inputs, rng)[0].url).toBe('closed.png');
  });

  it('sorts each layer once and hides only locked layers', () => {
    const layers = rig().reverse();
    const plain = evaluateRig(layers, 10, inputs, rng);
    const locked = evaluateRig(layers, 10, inputs, rng, new Set(['body']));
    expect(plain.map((p) => p.id)).toEqual(['tail', 'eyes', 'head', 'body', 'arm', 'other']);
    expect(new Set(plain.map((p) => p.id)).size).toBe(layers.length);
    expect(locked).toEqual(plain.map((p) => p.id === 'body' ? { ...p, hidden: true } : p));
  });
});
