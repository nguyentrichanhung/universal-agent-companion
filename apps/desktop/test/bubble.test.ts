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
