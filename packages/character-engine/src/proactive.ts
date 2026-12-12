import { busyStates, needsAttention } from './extended';
import type { ProactiveLevel, UiSnapshot } from './types';

export type ProactiveIntent = { kind: 'wander' | 'follow' | 'approach' | 'home' } | { kind: 'invite' };

export interface ProactiveInput {
  snapshot: UiSnapshot;
  nowMs: number;
  level: ProactiveLevel;
  reduced: boolean;
  docked: boolean;
  walking: boolean;
  speechSilent: boolean;
}

const minute = 60_000;
// Each cycle ends in one wander. Optional slots supply the remaining movement weights.
const levels = {
  light: { min: 5, max: 10, slots: 0, home: 0, move: 0, inviteMinutes: 0 },
  medium: { min: 2, max: 4, slots: 2, home: 0.3, move: 0.5, inviteMinutes: 60 },
  strong: { min: 1, max: 2, slots: 8, home: 0.1875, move: 0.5, inviteMinutes: 30 },
} as const;

export class ProactiveDirector {
  private previous?: Pick<UiSnapshot, 'state' | 'pending_approvals'>;
  private cycle?: { level: Exclude<ProactiveLevel, 'off'>; start: number; duration: number; slot: number };
  private returnHome?: { delay: number; due?: number };
  private quietUntil = -Infinity;
  private lastInvite = -Infinity;

  constructor(private readonly rng: () => number) {}

  touched(nowMs: number): void {
    this.quietUntil = nowMs + 2 * minute;
    this.cycle = this.returnHome = undefined;
  }

  tick({ snapshot: { state, pending_approvals }, nowMs, level, reduced, docked, walking, speechSilent }: ProactiveInput): ProactiveIntent | null {
    const edge = this.previous !== undefined && (
      (state !== this.previous.state && (state === 'waiting' || state === 'completed')) ||
      pending_approvals > this.previous.pending_approvals
    );
    this.previous = { state, pending_approvals };

    const canMove = !reduced && !docked;
    if (!canMove || level === 'off') this.returnHome = undefined;
    if (level === 'off' || nowMs < this.quietUntil) {
      this.cycle = undefined;
      return null;
    }

    if (edge && canMove && !busyStates.has(state) && (!needsAttention(state) || state === 'waiting')) {
      this.cycle = undefined;
      this.returnHome = { delay: minute };
      return { kind: 'approach' };
    }

    if (state !== 'idle' || walking) {
      if (state !== 'idle') this.cycle = undefined;
      if (this.returnHome) this.returnHome.due = undefined;
      return null;
    }

    if (this.returnHome) {
      this.returnHome.due ??= nowMs + this.returnHome.delay;
      if (nowMs < this.returnHome.due) return null;
      this.returnHome = undefined;
      return { kind: 'home' };
    }

    const { min, max, slots, home, move, inviteMinutes } = levels[level];
    if (this.cycle?.level !== level) {
      this.cycle = { level, start: nowMs, duration: (min + (max - min) * this.rng()) * minute, slot: 0 };
    }

    const { start, duration } = this.cycle;
    if (nowMs >= start + duration) {
      this.cycle = { level, start: nowMs, duration: (min + (max - min) * this.rng()) * minute, slot: 0 };
      if (!canMove) return null;
      if (level === 'light') this.returnHome = { delay: 8_000 + 7_000 * this.rng() };
      return { kind: 'wander' };
    }

    const slot = Math.floor((nowMs - start) * (slots + 1) / duration);
    if (!slots || slot <= this.cycle.slot) return null;
    this.cycle.slot = slot;
    const choice = this.rng();
    if (canMove && choice < move) return { kind: choice < home ? 'home' : 'follow' };
    if (choice >= move && choice < move + 0.1 && !speechSilent && nowMs - this.lastInvite >= inviteMinutes * minute) {
      this.lastInvite = nowMs;
      return { kind: 'invite' };
    }
    return null;
  }
}
