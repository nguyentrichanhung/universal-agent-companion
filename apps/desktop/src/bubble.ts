import { followTheme } from './theme';
type BubblePayload = {
  text: string;
  tail: 'left' | 'right' | 'down';
  mini: boolean;
  reduced_motion: boolean;
  visible: boolean;
};

export function bindBubble(node: HTMLElement): void {
  const text = node.querySelector<HTMLElement>('.bubble-text');
  if (!text) throw new Error('Missing bubble text');
  let clearTimer: ReturnType<typeof setTimeout> | undefined;
  let generation = 0;

  document.addEventListener('u2ac://bubble', (event) => {
    const payload = (event as CustomEvent<BubblePayload>).detail;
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

if (globalThis.document) void followTheme();

const root = globalThis.document?.getElementById('bubble');
if (root) bindBubble(root);
