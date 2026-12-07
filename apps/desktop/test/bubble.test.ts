import { afterEach, expect, it, vi } from 'vitest';
import { listen } from '@tauri-apps/api/event';
import { bindBubble } from '../src/bubble';

vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); vi.clearAllMocks(); });

it('bubble_only_renders_text_and_latest_payload', async () => {
  vi.useFakeTimers();
  const text = {
    textContent: '',
    querySelector: (_tag: string) => null,
    set innerHTML(_: string) { throw new Error('HTML is forbidden'); },
  };
  const pane = { dataset: {} as Record<string, string>, querySelector: () => text };
  const document = { title: '', getElementById: () => null };
  vi.stubGlobal('document', document);
  vi.stubGlobal('matchMedia', () => ({ matches: false }));
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => setTimeout(callback, 0));
  let receive!: (event: { payload: { text: string; tail: 'left' | 'right' | 'down'; mini: boolean; reduced_motion: boolean; visible: boolean } }) => void;
  let finishRegistration!: (unlisten: () => void) => void;
  vi.mocked(listen).mockImplementation((name, handler) => {
    expect(name).toBe('u2ac://bubble');
    receive = handler as typeof receive;
    return new Promise(resolve => { finishRegistration = resolve; });
  });
  const binding = bindBubble(pane as unknown as HTMLElement);
  expect(document.title).toBe('');
  finishRegistration(() => {});
  await binding;
  const titleWhenListenResolved = document.title;
  const show = { text: '<img src=x> Em đây!', tail: 'left' as const, mini: true, reduced_motion: true, visible: true };
  receive({ payload: show });
  expect(text.textContent).toBe('<img src=x> Em đây!');
  expect(text.querySelector('img')).toBeNull();
  expect(pane.dataset.tail).toBe('left');
  expect(pane.dataset.mini).toBe('true');
  expect(pane.dataset.reducedMotion).toBe('true');
  expect(pane.dataset.visible).toBe('true');
  expect(titleWhenListenResolved).toBe('u2ac-bubble-ready');
  receive({ payload: { ...show, reduced_motion: false, visible: false } });
  receive({ payload: { ...show, text: 'Câu mới', reduced_motion: false } });
  vi.advanceTimersByTime(120);
  expect(text.textContent).toBe('Câu mới');
  receive({ payload: { ...show, visible: false } });
  expect(text.textContent).toBe('');
  receive({ payload: { ...show, reduced_motion: false } });
  receive({ payload: { ...show, reduced_motion: false, visible: false } });
  expect(text.textContent).toBe(show.text);
  vi.advanceTimersByTime(120);
  expect(text.textContent).toBe('');
});
