import type { ClipView, RigLayerView } from './types';

export interface LayerPose { id: string; url: string; z: number; pivot: [number, number]; rotateDeg: number; dx: number; dy: number; sx: number; sy: number; hidden: boolean; matrix: [number, number, number, number, number, number] }
export interface RigInputs { mood: 'calm' | 'happy'; lookX: number | null; reduced: boolean }

export class MotionClock {
  private last: number;
  private total = 0;
  constructor(private now: () => number) { this.last = now(); }
  elapsed(maxStepMs = 250): number {
    const current = this.now();
    this.total += Math.min(maxStepMs, Math.max(0, current - this.last));
    this.last = current;
    return this.total;
  }
  reset(): void { this.total = 0; this.last = this.now(); }
}

export function clipFrameAt(clip: ClipView, elapsedMs: number): { index: number; done: boolean } {
  const duration = clip.durations_ms.reduce((a, b) => a + b, 0);
  if (clip.loop_mode === 'once' && elapsedMs >= duration) return { index: clip.frames - 1, done: true };
  let time = Math.max(0, elapsedMs) % duration;
  for (let index = 0; index < clip.frames; index++) {
    if (time < clip.durations_ms[index]) return { index, done: false };
    time -= clip.durations_ms[index];
  }
  return { index: clip.frames - 1, done: false };
}

const BLINK_MS = 120;
interface BlinkSchedule { starts: number[]; next: number; phase: number; retainedFrom: number }
const schedules = new WeakMap<RigLayerView[], BlinkSchedule>();
const headStates = new WeakMap<RigLayerView[], { angle: number; lastT: number }>();

export function testOnlyBlinkScheduleSize(rig: RigLayerView[]): number { return schedules.get(rig)?.starts.length ?? 0; }

// Inspect the existing schedule after evaluateRig has advanced it through tMs.
export function nextBlinkEdge(rig: RigLayerView[], tMs: number): number | null {
  const schedule = schedules.get(rig);
  if (!schedule || !rig.some(layer => layer.role === 'eyes' && layer.variants.open !== layer.variants.closed)) return null;
  for (const start of schedule.starts) {
    if (start > tMs) return start;
    if (start + BLINK_MS > tMs) return start + BLINK_MS;
  }
  return schedule.next > tMs ? schedule.next : null;
}

export function evaluateRig(rig: RigLayerView[], tMs: number, inputs: RigInputs, rng: () => number, locked?: ReadonlySet<string>, canvasSide = 512): LayerPose[] {
  let schedule = schedules.get(rig);
  if (!schedule) {
    schedule = { starts: [], next: 3000 + rng() * 3000, phase: rng() * 2 * Math.PI, retainedFrom: 0 };
    schedules.set(rig, schedule);
  }
  if (tMs < schedule.retainedFrom) {
    schedule.starts = [];
    schedule.next = tMs + 3000 + rng() * 3000;
    schedule.retainedFrom = tMs;
  }
  schedule.retainedFrom = Math.max(schedule.retainedFrom, tMs - 1000);
  schedule.starts = schedule.starts.filter((start) => start + BLINK_MS >= schedule.retainedFrom);
  while (schedule.next <= tMs) {
    let start = schedule.next;
    if (start + BLINK_MS >= schedule.retainedFrom) schedule.starts.push(start);
    if (rng() < 0.15) {
      start += 220;
      if (start + BLINK_MS >= schedule.retainedFrom) schedule.starts.push(start);
    }
    schedule.next = start + 3000 + rng() * 3000;
  }
  let low = 0, high = schedule.starts.length;
  while (low < high) {
    const mid = Math.floor((low + high) / 2);
    if (schedule.starts[mid] <= tMs) low = mid + 1;
    else high = mid;
  }
  const blinking = low > 0 && tMs < schedule.starts[low - 1] + BLINK_MS;
  const target = inputs.lookX === null ? 3 * Math.sin(2 * Math.PI * tMs / 8000 + schedule.phase) : 6 * inputs.lookX;
  let head = headStates.get(rig);
  if (!head) {
    head = { angle: 0, lastT: tMs };
    headStates.set(rig, head);
  }
  if (tMs < head.lastT) head.angle = target;
  else head.angle += (target - head.angle) * (1 - Math.exp(-Math.min(tMs - head.lastT, 250) / 300));
  head.lastT = tMs;
  const poses = rig.map((layer): LayerPose => {
    const pose: LayerPose = { id: layer.id, url: layer.role === 'eyes' ? layer.variants[blinking ? 'closed' : 'open'] : layer.asset, z: layer.z, pivot: layer.pivot, rotateDeg: 0, dx: 0, dy: 0, sx: 1, sy: 1, hidden: locked?.has(layer.id) ?? false, matrix: [1, 0, 0, 1, 0, 0] };
    if (!inputs.reduced) {
      if (layer.role === 'body') pose.sy = 1 + 0.015 * Math.sin(2 * Math.PI * tMs / 4000);
      if (layer.role === 'head') pose.rotateDeg = head.angle;
      if (layer.role === 'tail') {
        const phase = (Math.max(0, tMs) % 2000) / 2000;
        pose.rotateDeg = (inputs.mood === 'happy' ? 14 : 8) * Math.exp(-phase) * Math.sin(2 * Math.PI * phase);
      }
    }
    return pose;
  });
  const byId = new Map(poses.map(p => [p.id, p]));
  const parents = new Map(rig.map(layer => [layer.id, layer.parent]));
  const composed = new Set<string>();
  for (const pose of poses) {
    const chain: LayerPose[] = [];
    let current: LayerPose | undefined = pose;
    while (current && !composed.has(current.id)) {
      chain.push(current);
      current = byId.get(parents.get(current.id) ?? '');
    }
    while (chain.length) {
      const p = chain.pop()!;
      const parent = byId.get(parents.get(p.id) ?? '');
      const angle = p.rotateDeg * Math.PI / 180;
      const a = Math.cos(angle) * p.sx, b = Math.sin(angle) * p.sx;
      const c = angle === 0 ? 0 : -Math.sin(angle) * p.sy, d = Math.cos(angle) * p.sy;
      const [x, y] = p.pivot;
      const e = x + p.dx / canvasSide - a * x - c * y;
      const f = y + p.dy / canvasSide - b * x - d * y;
      if (parent) {
        const [A, B, C, D, E, F] = parent.matrix;
        p.matrix = [A*a + C*b, B*a + D*b, A*c + C*d, B*c + D*d, A*e + C*f + E, B*e + D*f + F];
      } else p.matrix = [a, b, c, d, e, f];
      composed.add(p.id);
    }
  }
  return poses.sort((a, b) => a.z - b.z);
}
