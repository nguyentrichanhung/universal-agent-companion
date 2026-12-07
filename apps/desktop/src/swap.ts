type Timers = { set: typeof setTimeout; clear: typeof clearTimeout };

export function createSwapper(opts: { squashMs: number; popMs: number; safetyMs: number; reduced: () => boolean; timers?: Timers }) {
  const timers = opts.timers ?? { set: setTimeout.bind(globalThis), clear: clearTimeout.bind(globalThis) };
  let squash: ReturnType<typeof setTimeout> | undefined;
  let safety: ReturnType<typeof setTimeout> | undefined;
  let pop: ReturnType<typeof setTimeout> | undefined;
  let pending: { next: () => void; onPop: () => void } | undefined;

  function cancel() {
    timers.clear(squash); timers.clear(safety); timers.clear(pop);
    squash = safety = pop = undefined;
    pending = undefined;
  }
  function land() {
    if (!pending) return;
    const current = pending;
    pending = undefined;
    timers.clear(squash); timers.clear(safety);
    squash = safety = undefined;
    current.next();
    current.onPop();
    pop = timers.set(() => { pop = undefined; }, opts.popMs);
  }
  function request(next: () => void, onSquash: () => void, onPop: () => void) {
    if (opts.reduced()) { cancel(); next(); return; }
    if (pending) { pending = { next, onPop }; return; }
    timers.clear(pop); pop = undefined;
    pending = { next, onPop };
    onSquash();
    squash = timers.set(land, opts.squashMs);
    safety = timers.set(land, opts.safetyMs);
  }
  return { request, cancel };
}
