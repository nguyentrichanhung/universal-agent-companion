export class LruCache<T> {
  private readonly entries = new Map<string, T>();
  constructor(private readonly capacity: number) {
    if (!Number.isInteger(capacity) || capacity < 0) throw new RangeError('Invalid cache capacity');
  }
  get size(): number { return this.entries.size; }
  get(k: string): T | undefined {
    if (!this.entries.has(k)) return undefined;
    const value = this.entries.get(k)!;
    this.entries.delete(k);
    this.entries.set(k, value);
    return value;
  }
  set(k: string, v: T): void {
    this.entries.delete(k);
    if (this.capacity === 0) return;
    this.entries.set(k, v);
    if (this.entries.size > this.capacity) this.entries.delete(this.entries.keys().next().value!);
  }
}
