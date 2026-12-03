import type { UiSnapshot } from './types';
export class SnapshotGate {
  private last = -1;
  accept(s: UiSnapshot): boolean {
    if (s.seq <= this.last) return false;
    this.last = s.seq;
    return true;
  }
}
