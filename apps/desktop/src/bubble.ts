import { listen } from '@tauri-apps/api/event';

type BubblePayload = {
  text: string;
  tail: 'left' | 'right' | 'down';
  mini: boolean;
  reduced_motion: boolean;
  visible: boolean;
};

export async function bindBubble(node: HTMLElement): Promise<void> {
  const text = node.querySelector<HTMLElement>('.bubble-text');
  if (!text) throw new Error('Missing bubble text');
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  let generation = 0;

  await listen<BubblePayload>('u2ac://bubble', ({ payload }) => {
    generation += 1;
    const current = generation;
    clearTimeout(clearTimer);
    node.dataset.tail = payload.tail;
    node.dataset.mini = String(payload.mini);
    node.dataset.reducedMotion = String(payload.reduced_motion);
    if (payload.visible) {
      text.textContent = payload.text;
      if (payload.reduced_motion || globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
        node.dataset.visible = 'true';
      } else if (node.dataset.visible !== 'true') {
        // Give the initial transparent state a paint before starting the transition.
        requestAnimationFrame(() => requestAnimationFrame(() => {
          if (generation === current) node.dataset.visible = 'true';
        }));
      }
    } else {
      node.dataset.visible = 'false';
      if (payload.reduced_motion || globalThis.matchMedia?.('(prefers-reduced-motion: reduce)').matches) {
        text.textContent = '';
      } else {
        clearTimer = setTimeout(() => { text.textContent = ''; }, 120);
      }
    }
  });
  document.title = 'u2ac-bubble-ready';
}

const root = globalThis.document?.getElementById('bubble');
if (root) void bindBubble(root).catch(() => console.error('Không tải được bong bóng'));
