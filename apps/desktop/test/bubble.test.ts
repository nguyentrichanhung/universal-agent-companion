import { afterEach, expect, it, vi } from 'vitest';
import { bindBubble } from '../src/bubble';

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); vi.clearAllMocks(); });

it('bubble_only_renders_text_and_latest_payload', async () => {
  vi.useFakeTimers();
  const text = {
    textContent: '',
    querySelector: (_tag: string) => null,
    set innerHTML(_: string) { throw new Error('HTML is forbidden'); },
  };
  const pane = { dataset: {} as Record<string, string>, querySelector: () => text };
  const document = Object.assign(new EventTarget(), { title: '', getElementById: () => null });
  vi.stubGlobal('document', document);
  vi.stubGlobal('matchMedia', () => ({ matches: false }));
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => setTimeout(callback, 0));
  await bindBubble(pane as unknown as HTMLElement);
  expect(document.title).toBe('u2ac-bubble-ready');
  const receive = (detail: unknown) => document.dispatchEvent(new CustomEvent('u2ac://bubble', { detail }));
  const show = { text: '<img src=x> Em đây!', tail: 'left' as const, mini: true, reduced_motion: true, visible: true };
  receive(show);
  expect(text.textContent).toBe('<img src=x> Em đây!');
  expect(text.querySelector('img')).toBeNull();
  expect(pane.dataset.tail).toBe('left');
  expect(pane.dataset.mini).toBe('true');
  expect(pane.dataset.reducedMotion).toBe('true');
  expect(pane.dataset.visible).toBe('true');
  receive({ ...show, reduced_motion: false, visible: false });
  receive({ ...show, text: 'Câu mới', reduced_motion: false });
  vi.advanceTimersByTime(120);
  expect(text.textContent).toBe('Câu mới');
  receive({ ...show, visible: false });
  expect(text.textContent).toBe('');
  receive({ ...show, reduced_motion: false });
  receive({ ...show, reduced_motion: false, visible: false });
  expect(text.textContent).toBe(show.text);
  vi.advanceTimersByTime(120);
  expect(text.textContent).toBe('');
});

it('keeps all dark bubble tails distinct from the window and text legible', async () => {
  const { readFileSync } = await import('node:fs');
  const css = readFileSync(new URL('../src/bubble.css', import.meta.url), 'utf8');
  const dark = css.match(/:root\[data-theme="dark"\]\s*\{([^}]*)\}/)?.[1] ?? '';
  const color = (name: string) => {
    const hex = dark.match(new RegExp(`--bubble-${name}:\\s*#([0-9a-f]{6})`, 'i'))?.[1];
    expect(hex).toBeDefined();
    return [0, 2, 4].map(i => {
      const c = parseInt(hex!.slice(i, i + 2), 16) / 255;
      return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
    }).reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
  };
  const contrast = (a: number, b: number) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
  expect(contrast(color('bg'), color('window-bg'))).toBeGreaterThanOrEqual(2);
  expect(contrast(color('text'), color('bg'))).toBeGreaterThanOrEqual(4.5);
  for (const [direction, edge] of [['down', 'top'], ['left', 'right'], ['right', 'left']]) {
    expect(css).toMatch(new RegExp(`#bubble\\[data-tail="${direction}"\\] \\.bubble-panel::after\\s*\\{[^}]*border-${edge}-color:\\s*var\\(--bubble-bg\\)`));
  }
});
