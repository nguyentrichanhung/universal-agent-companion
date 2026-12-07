type KeyAction = { type: 'pat' } | { type: 'nudge'; dx: number; dy: number } | { type: 'menu' } | { type: 'release' };

export function keyAction({ key, shiftKey }: { key: string; shiftKey: boolean }): KeyAction | null {
  const step = shiftKey ? 40 : 8;
  switch (key) {
    case 'Enter':
    case ' ': return { type: 'pat' };
    case 'ArrowLeft': return { type: 'nudge', dx: -step, dy: 0 };
    case 'ArrowRight': return { type: 'nudge', dx: step, dy: 0 };
    case 'ArrowUp': return { type: 'nudge', dx: 0, dy: -step };
    case 'ArrowDown': return { type: 'nudge', dx: 0, dy: step };
    case 'ContextMenu': return { type: 'menu' };
    case 'F10': return shiftKey ? { type: 'menu' } : null;
    case 'Escape': return { type: 'release' };
    default: return null;
  }
}
