import { expect, it, vi } from 'vitest';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

it('rebuilds the grid for a new pack', async () => {
  class ElementStub {
    children: (ElementStub | string)[] = [];
    textContent = '';
    hidden = false;
    src = '';
    append(...children: (ElementStub | string)[]) { this.children.push(...children); }
    replaceChildren(...children: (ElementStub | string)[]) { this.children = children; }
    addEventListener() {}
  }
  const elements: Record<string, ElementStub> = {};
  for (const id of ['poses', 'pack', 'warnings', 'motion', 'preview-status', 'demo']) elements[`#${id}`] = new ElementStub();
  vi.stubGlobal('document', { querySelector: (id: string) => elements[id], createElement: () => new ElementStub() });
  let switchPack!: (event: { payload: unknown }) => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://pack') switchPack = handler as typeof switchPack;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => cmd === 'get_prefs' ? { reduced_motion: false } : view);
  try {
    await import('../src/preview');
    await vi.waitFor(() => expect(elements['#poses'].children).toHaveLength(18));
    switchPack?.({ payload: { ...view, name: 'Gói B', warnings: ['Cảnh báo mới'], states: { ...view.states, idle: { ...view.states.idle, asset_url: 'new-idle.png' } } } });
    await vi.waitFor(() => expect(elements['#pack'].textContent).toContain('Gói B'));
    expect(elements['#poses'].children).toHaveLength(18);
    expect(((elements['#poses'].children[0] as ElementStub).children[0] as ElementStub).src).toBe('new-idle.png');
    expect(elements['#warnings'].children).toHaveLength(1);
  } finally { vi.unstubAllGlobals(); }
});
