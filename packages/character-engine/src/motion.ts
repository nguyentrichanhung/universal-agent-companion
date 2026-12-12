import type { ClipView, RigLayerView } from './types';

export interface LayerPose { id: string; url: string; z: number; pivot: [number, number]; rotateDeg: number; dx: number; dy: number; sx: number; sy: number; hidden: boolean }
export interface RigInputs { mood: 'calm' | 'happy'; lookX: number | null; reduced: boolean }

export class MotionClock {
  private last: number;
  private total = 0;
  constructor(private now: () => number) { this.last = now(); }
  elapsed(): number {
    const current = this.now();
    this.total += Math.min(250, Math.max(0, current - this.last));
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

interface BlinkSchedule { starts: number[]; next: number; phase: number }
const schedules = new WeakMap<RigLayerView[], BlinkSchedule>();

export function evaluateRig(rig: RigLayerView[], tMs: number, inputs: RigInputs, rng: () => number, locked?: ReadonlySet<string>): LayerPose[] {
  let schedule = schedules.get(rig);
  if (!schedule) {
    schedule = { starts: [], next: 3000 + rng() * 3000, phase: rng() * 2 * Math.PI };
    schedules.set(rig, schedule);
  }
  while (schedule.next <= tMs) {
    let start = schedule.next;
    schedule.starts.push(start);
    if (rng() < 0.15) { start += 220; schedule.starts.push(start); }
    schedule.next = start + 3000 + rng() * 3000;
  }
  let low = 0, high = schedule.starts.length;
  while (low < high) {
    const mid = Math.floor((low + high) / 2);
    if (schedule.starts[mid] <= tMs) low = mid + 1;
    else high = mid;
  }
  const blinking = low > 0 && tMs < schedule.starts[low - 1] + 120;
  return rig.map((layer): LayerPose => {
    const pose: LayerPose = { id: layer.id, url: layer.role === 'eyes' ? layer.variants[blinking ? 'closed' : 'open'] : layer.asset, z: layer.z, pivot: layer.pivot, rotateDeg: 0, dx: 0, dy: 0, sx: 1, sy: 1, hidden: locked?.has(layer.id) ?? false };
    if (!inputs.reduced) {
      if (layer.role === 'body') pose.sy = 1 + 0.015 * Math.sin(2 * Math.PI * tMs / 4000);
      if (layer.role === 'head') pose.rotateDeg = inputs.lookX === null ? 3 * Math.sin(2 * Math.PI * tMs / 8000 + schedule.phase) : 6 * inputs.lookX * (1 - Math.exp(-Math.max(0, tMs) / 1000));
      if (layer.role === 'tail') {
        const phase = (Math.max(0, tMs) % 2000) / 2000;
        pose.rotateDeg = (inputs.mood === 'happy' ? 14 : 8) * Math.exp(-phase) * Math.sin(2 * Math.PI * phase);
      }
    }
    return pose;
  }).sort((a, b) => a.z - b.z);
}
