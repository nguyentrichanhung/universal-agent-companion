import { GAME, bubbleFinishAtDeadline, bubbleNew, bubblePop, bubbleResult, bubbleTick, type BubbleState } from './bubble';
import { CATCH, catchFinishAtDeadline, catchMove, catchNew, catchResult, catchTick, type CatchState } from './catch';
import { MEMORY, memoryFlip, memoryNew, memoryResult, memoryTick, type MemoryState } from './memory';
import type { Game, GameResult, Grade, Rng } from './rules';
import './panel.css';

export interface GamePanelOptions {
  portraitUrl: string | null;
  memoryFaces: ReadonlyArray<{ id: string; url: string }>;
  reducedMotion: boolean;
  begin(game: Game): Promise<string>;
  finish(roundId: string, result: GameResult): Promise<{ grade: Grade; rewarded: boolean }>;
}

type RoundTime = { activeMs: number; simulationMs: number };

export function roundClock(startMs: number, rate: 0.7 | 1) {
  let elapsed = 0;
  let resumedAt: number | null = startMs;
  const activeAt = (nowMs: number) => elapsed + (resumedAt === null ? 0 : Math.max(0, nowMs - resumedAt));
  return {
    focus(focused: boolean, nowMs: number) {
      if (focused && resumedAt === null) resumedAt = nowMs;
      else if (!focused && resumedAt !== null) { elapsed = activeAt(nowMs); resumedAt = null; }
    },
    read(nowMs: number): RoundTime {
      const activeMs = activeAt(nowMs);
      return { activeMs, simulationMs: activeMs * rate };
    },
  };
}

type Play = { game: 'bubble'; state: BubbleState } | { game: 'catch'; state: CatchState } | { game: 'memory'; state: MemoryState };
type Input = { kind: 'tile'; index: number } | { kind: 'pointer' | 'step'; x: number };

function startPlay(game: Game, faces: readonly string[], rng: Rng): Play | null {
  if (game === 'bubble') return { game, state: bubbleNew(0) };
  if (game === 'catch') return { game, state: catchNew(0) };
  const state = memoryNew(0, rng, faces);
  return state && { game, state };
}

// Active time owns the deadline; simulation time is only for gameplay before it.
function advance(play: Play, time: RoundTime, rng: Rng, input?: Input): Play {
  const { activeMs, simulationMs: now } = time;
  switch (play.game) {
    case 'bubble': {
      const s = play.state;
      const state = activeMs >= GAME.DURATION_MS ? bubbleFinishAtDeadline(s)
        : !input ? bubbleTick(s, now, rng) : input.kind === 'tile' ? bubblePop(s, input.index, now) : s;
      return { game: play.game, state };
    }
    case 'catch': {
      const s = play.state;
      if (activeMs >= CATCH.DURATION_MS) return { game: play.game, state: catchFinishAtDeadline(s) };
      const state = catchTick(s, now, rng);
      return { game: play.game, state: !input || input.kind === 'tile' ? state
        : catchMove(state, input.kind === 'step' ? state.basketX + input.x : input.x) };
    }
    case 'memory': {
      const state = memoryTick(play.state, now);
      return { game: play.game, state: input?.kind === 'tile' ? memoryFlip(state, input.index, now) : state };
    }
  }
}

function readResult(play: Play): GameResult | null {
  switch (play.game) {
    case 'bubble': return bubbleResult(play.state);
    case 'catch': return catchResult(play.state);
    case 'memory': return memoryResult(play.state);
  }
}

type Round = { phase: 'idle' | 'starting' | 'disposed' }
  | { phase: 'playing'; id: string; play: Play }
  | { phase: 'submitting'; id: string; play: Play; result: GameResult };
type RoundEvent = { kind: 'start' | 'settled' | 'dispose' }
  | { kind: 'started'; id: string; play: Play }
  | { kind: 'advance'; time: RoundTime; rng: Rng; input?: Input };

function transition(round: Round, event: RoundEvent): Round {
  switch (event.kind) {
    case 'dispose': return { phase: 'disposed' };
    case 'start': return round.phase === 'idle' ? { phase: 'starting' } : round;
    case 'settled': return round.phase === 'starting' || round.phase === 'submitting' ? { phase: 'idle' } : round;
    case 'started': return round.phase === 'starting' ? { phase: 'playing', id: event.id, play: event.play } : round;
    case 'advance': {
      if (round.phase !== 'playing') return round;
      const play = advance(round.play, event.time, event.rng, event.input);
      const result = readResult(play);
      return result ? { phase: 'submitting', id: round.id, play, result } : { ...round, play };
    }
  }
}

const games = { bubble: 'Bong bóng', catch: 'Hứng bánh', memory: 'Lật hình' } as const;
const grades: Record<Grade, string> = { win: 'Thắng', draw: 'Hòa', lose: 'Thua' };
const shapes = {
  bubble: { label: 'Bong bóng', fill: '#a62d51', d: 'M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm-5 9a5 5 0 0 1 5-5v2a3 3 0 0 0-3 3z' },
  star: { label: 'Ngôi sao', fill: '#855400', d: 'm12 1 3.3 7 7.7 1-5.6 5.5 1.4 7.5-6.8-3.6-6.8 3.6 1.4-7.5L1 9l7.7-1z' },
  bomb: { label: 'Bom', fill: '#302323', d: 'M14 6l3-3 2 2-3 3a8 8 0 1 1-2-2zm5-5 1.5 1.5L22 1l1 1-1.5 1.5L23 5l-1 1-1.5-1.5L19 6l-1-1 1.5-1.5L18 2z' },
  cake: { label: 'Bánh', fill: '#923d18', d: 'M4 9h16l-2 11H6zM3 7h18v3H3zm4-2h10L14 2h-4z' },
} as const;
type Shape = keyof typeof shapes;
const svgNs = 'http://www.w3.org/2000/svg';

function icon(doc: Document, kind: Shape) {
  const svg = doc.createElementNS(svgNs, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('role', 'img');
  svg.setAttribute('aria-label', shapes[kind].label);
  const path = doc.createElementNS(svgNs, 'path');
  path.setAttribute('fill', shapes[kind].fill);
  path.setAttribute('fill-rule', 'evenodd');
  path.setAttribute('d', shapes[kind].d);
  svg.append(path);
  return svg;
}

function arrowTile(index: number, key: string, size: number) {
  const row = Math.floor(index / size), col = index % size;
  switch (key) {
    case 'ArrowLeft': return row * size + (col + size - 1) % size;
    case 'ArrowRight': return row * size + (col + 1) % size;
    case 'ArrowUp': return ((row + size - 1) % size) * size + col;
    case 'ArrowDown': return ((row + 1) % size) * size + col;
    default: return null;
  }
}

function tileBoard(doc: Document, game: 'bubble' | 'memory', faces: ReadonlyMap<string, { url: string; number: number }>,
  input: (input: Input) => void, canNavigate: () => boolean, signal: AbortSignal) {
  const board = doc.createElement('div');
  board.className = 'game-tiles';
  board.setAttribute('role', 'group');
  board.setAttribute('aria-label', games[game]);
  const size = game === 'bubble' ? GAME.GRID : MEMORY.GRID;
  let selected = 0;
  function select(index: number) {
    tiles[selected].tabIndex = -1;
    selected = index;
    tiles[selected].tabIndex = 0;
  }
  const tiles = Array.from({ length: size ** 2 }, (_, i) => {
    const tile = doc.createElement('button');
    tile.type = 'button';
    tile.tabIndex = i === 0 ? 0 : -1;
    tile.addEventListener('focus', () => select(i), { signal });
    // Native button activation gives pointer, Enter, Space and assistive tech the same click path.
    tile.addEventListener('click', () => input({ kind: 'tile', index: i }), { signal });
    tile.addEventListener('keydown', event => {
      const next = arrowTile(i, event.key, size);
      if (next === null || !canNavigate()) return;
      event.preventDefault();
      tiles[next].focus();
    }, { signal });
    board.append(tile);
    return tile;
  });
  const labels: string[] = [];
  return {
    board, focus: () => tiles[selected].focus(),
    render(play: Play) {
      if (play.game === 'catch') return;
      tiles.forEach((tile, i) => {
        const bubble = play.game === 'bubble' ? play.state.board[i] : null;
        const card = play.game === 'memory' ? play.state.cards[i] : null;
        const face = card && (card.flipped || card.matched) ? faces.get(card.face) : undefined;
        const detail = bubble ? shapes[bubble.kind].label : face ? `Hình ${face.number}${card?.matched ? ', đã ghép' : ''}` : card ? 'Úp' : 'Trống';
        if (labels[i] === detail) return;
        labels[i] = detail;
        tile.setAttribute('aria-label', `Ô ${i + 1}: ${detail}`);
        if (bubble) tile.replaceChildren(icon(doc, bubble.kind));
        else if (face) {
          const image = doc.createElement('img');
          image.src = face.url;
          image.alt = '';
          tile.replaceChildren(image);
        } else if (card) {
          const mark = doc.createElement('span');
          mark.setAttribute('aria-hidden', 'true');
          mark.textContent = '?';
          tile.replaceChildren(mark);
        } else tile.replaceChildren();
      });
    },
  };
}

function catchBoard(doc: Document, input: (input: Input) => void, canNavigate: () => boolean, signal: AbortSignal) {
  const board = doc.createElementNS(svgNs, 'svg');
  board.setAttribute('class', 'game-arena');
  board.setAttribute('viewBox', '0 0 100 100');
  board.setAttribute('preserveAspectRatio', 'none');
  board.setAttribute('role', 'group');
  board.setAttribute('aria-label', 'Sân hứng bánh');
  board.tabIndex = 0;
  const pointer = (event: PointerEvent) => {
    const rect = board.getBoundingClientRect();
    if (rect.width > 0) input({ kind: 'pointer', x: (event.clientX - rect.left) / rect.width });
  };
  board.addEventListener('pointerdown', pointer, { signal });
  board.addEventListener('pointermove', pointer, { signal });
  board.addEventListener('keydown', event => {
    if ((event.key !== 'ArrowLeft' && event.key !== 'ArrowRight') || !canNavigate()) return;
    event.preventDefault();
    input({ kind: 'step', x: event.key === 'ArrowLeft' ? -.07 : .07 });
  }, { signal });
  const objects = doc.createElementNS(svgNs, 'g');
  const basket = doc.createElementNS(svgNs, 'rect');
  basket.setAttribute('y', String(CATCH.BASKET_Y * 100));
  basket.setAttribute('width', String(CATCH.BASKET_W * 100));
  basket.setAttribute('height', '6');
  basket.setAttribute('rx', '2');
  basket.setAttribute('fill', '#693c36');
  basket.setAttribute('role', 'img');
  basket.setAttribute('aria-label', 'Rổ');
  board.append(objects, basket);
  let sprites: SVGSVGElement[] = [];
  let kinds: Shape[] = [];
  return {
    board, focus: () => board.focus(),
    render(play: Play) {
      if (play.game !== 'catch') return;
      const { items, basketX } = play.state;
      if (items.length !== kinds.length || items.some((item, i) => item.kind !== kinds[i])) {
        kinds = items.map(item => item.kind);
        sprites = kinds.map(kind => {
          const sprite = icon(doc, kind);
          sprite.setAttribute('width', '10');
          sprite.setAttribute('height', '10');
          return sprite;
        });
        objects.replaceChildren(...sprites);
      }
      items.forEach((item, i) => {
        sprites[i].setAttribute('x', String(item.x * 100 - 5));
        sprites[i].setAttribute('y', String(item.y * 100 - 5));
      });
      basket.setAttribute('x', String((basketX - CATCH.BASKET_W / 2) * 100));
    },
  };
}

export function mountGamePanel(root: HTMLElement, options: GamePanelOptions): () => void {
  const doc = root.ownerDocument;
  const listeners = new AbortController();
  let boardListeners: AbortController | undefined;
  const faces = new Map(options.memoryFaces.map(({ id, url }, index) => [id, { url, number: index + 1 }]));
  const panel = doc.createElement('section');
  panel.className = 'game-panel';
  panel.setAttribute('aria-label', 'Trò chơi');
  const choices = doc.createElement('div');
  choices.className = 'game-choices';
  const status = doc.createElement('p');
  status.className = 'game-status';
  status.setAttribute('role', 'status');
  const field = doc.createElement('div');
  const hud = doc.createElement('p');
  hud.className = 'game-hud';
  const score = doc.createElement('span');
  score.className = 'game-score';
  const timer = doc.createElement('span');
  const feedback = doc.createElement('span');
  feedback.setAttribute('aria-hidden', 'true');
  hud.append(score, timer, feedback);
  hud.hidden = true;
  panel.append(choices, status, hud, field);
  root.replaceChildren(panel);

  type Board = ReturnType<typeof tileBoard> | ReturnType<typeof catchBoard>;
  let round: Round = { phase: 'idle' };
  let current: { clock: ReturnType<typeof roundClock>; view: Board; replay: HTMLButtonElement } | undefined;
  let frame: number | undefined;
  let lastScore = 0;
  const focused = () => !doc.hidden && doc.hasFocus();
  const cancelFrame = () => {
    if (frame !== undefined) cancelAnimationFrame(frame);
    frame = undefined;
  };
  function scheduleFrame() {
    if (frame === undefined) frame = requestAnimationFrame(() => { frame = undefined; update(); });
  }
  function syncFocus(now = performance.now()) {
    if (round.phase !== 'playing' || !current) return false;
    const active = focused();
    current.clock.focus(active, now);
    const message = active ? '' : 'Đang tạm dừng';
    if (status.textContent !== message) {
      status.textContent = message;
      hud.setAttribute('data-paused', String(!active));
    }
    if (active) scheduleFrame();
    else cancelFrame();
    return active;
  }
  for (const event of ['focus', 'blur']) doc.defaultView?.addEventListener(event, () => syncFocus(), { signal: listeners.signal });
  doc.addEventListener('visibilitychange', () => syncFocus(), { signal: listeners.signal });

  function render(play: Play, time: RoundTime, result: GameResult | null) {
    const left = result ? 0 : play.game === 'memory' ? play.state.remainingMs
      : Math.max(0, (play.game === 'bubble' ? GAME.DURATION_MS : CATCH.DURATION_MS) - time.activeMs);
    const points = result?.score ?? play.state.score;
    if (!options.reducedMotion && play.game !== 'memory' && points > lastScore) {
      const burst = doc.createElement('span');
      burst.className = 'game-spark';
      feedback.replaceChildren(burst);
    }
    lastScore = points;
    const scoreText = `Điểm: ${points}`;
    const timeText = `Còn ${Math.ceil(left / 1000)} giây`;
    if (score.textContent !== scoreText) score.textContent = scoreText;
    if (timer.textContent !== timeText) timer.textContent = timeText;
  }

  function update(input?: Input) {
    if (!current) return;
    const now = performance.now();
    if (!syncFocus(now)) return;
    const time = current.clock.read(now);
    const next = transition(round, { kind: 'advance', time, rng: Math.random, input });
    round = next;
    if (next.phase === 'playing' || next.phase === 'submitting') {
      current.view.render(next.play);
      render(next.play, time, next.phase === 'submitting' ? next.result : null);
    }
    if (next.phase === 'submitting') void submit(next.id, next.result);
  }

  const buttons: HTMLButtonElement[] = [];
  function lockChoices(locked: boolean) {
    for (const button of buttons) button.setAttribute('aria-disabled', String(locked));
  }
  async function submit(id: string, result: GameResult) {
    cancelFrame();
    boardListeners?.abort();
    if (current) {
      const { view, replay } = current;
      if (view.board.contains(doc.activeElement)) replay.focus();
      view.board.setAttribute('inert', '');
      current = undefined;
    }
    status.textContent = 'Đang lưu kết quả…';
    try {
      const { grade, rewarded } = await options.finish(id, result);
      if (round.phase !== 'submitting') return;
      status.textContent = `${grades[grade]} · ${rewarded ? 'Đã nhận thưởng' : 'Không có thưởng'}`;
    } catch {
      if (round.phase !== 'submitting') return;
      status.textContent = 'Không thể lưu kết quả.';
    }
    round = transition(round, { kind: 'settled' });
    lockChoices(false);
  }

  async function begin(game: Game, replay: HTMLButtonElement) {
    if (round.phase !== 'idle' || !focused()) return;
    round = transition(round, { kind: 'start' });
    lockChoices(true);
    status.textContent = 'Đang chuẩn bị…';
    try {
      const id = await options.begin(game);
      if (round.phase !== 'starting') return;
      const play = startPlay(game, [...faces.keys()], Math.random);
      if (!play) throw new Error('Not enough memory faces');
      boardListeners = new AbortController();
      const signal = boardListeners.signal;
      const view = game === 'catch' ? catchBoard(doc, update, focused, signal) : tileBoard(doc, game, faces, update, focused, signal);
      const help = doc.createElement('p');
      help.className = 'game-help';
      help.textContent = game === 'catch' ? 'Di chuyển rổ bằng chuột hoặc phím ← →.'
        : 'Dùng phím mũi tên để chọn ô, Enter hoặc phím cách để mở.';
      field.replaceChildren(view.board, help);
      if (game === 'catch' && options.portraitUrl) {
        const portrait = doc.createElement('img');
        portrait.className = 'game-portrait';
        portrait.src = options.portraitUrl;
        portrait.alt = '';
        field.append(portrait);
      }
      const now = performance.now();
      const clock = roundClock(now, options.reducedMotion && game !== 'memory' ? .7 : 1);
      current = { clock, view, replay };
      round = transition(round, { kind: 'started', id, play });
      hud.hidden = false;
      feedback.replaceChildren();
      lastScore = 0;
      view.render(play);
      render(play, clock.read(now), null);
      if (syncFocus(now) && doc.activeElement === replay) view.focus();
    } catch {
      if (round.phase !== 'starting') return;
      round = transition(round, { kind: 'settled' });
      lockChoices(false);
      status.textContent = 'Không thể bắt đầu ván chơi.';
    }
  }

  for (const game of Object.keys(games) as Game[]) {
    if (game === 'memory' && faces.size < MEMORY.PAIRS) continue;
    const button = doc.createElement('button');
    button.type = 'button';
    button.textContent = games[game];
    button.addEventListener('click', () => { void begin(game, button); }, { signal: listeners.signal });
    buttons.push(button);
    choices.append(button);
  }
  return () => {
    if (round.phase === 'disposed') return;
    round = transition(round, { kind: 'dispose' });
    current = undefined;
    cancelFrame();
    listeners.abort();
    boardListeners?.abort();
    root.replaceChildren();
  };
}
