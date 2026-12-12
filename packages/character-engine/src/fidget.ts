import type { ProactiveLevel, UiSnapshot } from './types';

export function fidgetEligible(input: {
  state: UiSnapshot['state'] | undefined; level: ProactiveLevel | undefined;
  clip: boolean; visible: boolean; reduced: boolean; docked: boolean;
  walking: boolean; interacting: boolean;
}): boolean {
  return input.state === 'idle' && input.level !== undefined && input.level !== 'off' &&
    input.clip && input.visible && !input.reduced && !input.docked && !input.walking && !input.interacting;
}

export class FidgetScheduler {
  private due: number | undefined;
  private last = -Infinity;

  constructor(private readonly rng: () => number) {}

  cancel(): void { this.due = undefined; }

  schedule(nowMs: number, eligible: boolean): number | null {
    if (!eligible || nowMs < this.last) this.cancel();
    this.last = nowMs;
    if (!eligible) return null;
    this.due ??= nowMs + 40_000 + 50_000 * this.rng();
    return this.due;
  }
}
