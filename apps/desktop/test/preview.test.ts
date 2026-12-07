import { afterEach, expect, it, vi } from 'vitest';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

async function setupPreview(pack: unknown = view, tryResult = true) {
  vi.resetModules();
  vi.mocked(invoke).mockReset();
  class ElementStub {
    children: (ElementStub | string)[] = [];
    textContent = '';
    hidden = false;
    src = '';
    append(...children: (ElementStub | string)[]) { this.children.push(...children); }
    replaceChildren(...children: (ElementStub | string)[]) { this.children = children; }
    value = '';
    disabled = false;
    handlers: Record<string, () => void> = {};
    addEventListener(name: string, handler: () => void) { this.handlers[name] = handler; }
    click() { this.handlers.click?.(); }
  }
  const elements: Record<string, ElementStub> = {};
  for (const id of ['poses', 'pack', 'warnings', 'motion', 'preview-status', 'demo', 'dialogue-preview', 'dialogue-key', 'try-dialogue']) elements[`#${id}`] = new ElementStub();
  vi.stubGlobal('document', { querySelector: (id: string) => elements[id], createElement: () => new ElementStub() });
  let switchPack!: (event: { payload: unknown }) => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    if (name === 'u2ac://pack') switchPack = handler as typeof switchPack;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(async (cmd) => {
    if (cmd === 'get_prefs') return { reduced_motion: false };
    if (cmd === 'get_pack_view') return pack;
    if (cmd === 'try_dialogue') return tryResult;
  });
  await import('../src/preview');
  await vi.waitFor(() => expect(elements['#poses'].children).toHaveLength(18));
  return { elements, switchPack: (payload: unknown) => switchPack({ payload }) };
}

afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); });

it('rebuilds the grid for a new pack', async () => {
  const { elements, switchPack } = await setupPreview();
  switchPack({ ...view, name: 'Gói B', warnings: ['Cảnh báo mới'], states: { ...view.states, idle: { ...view.states.idle, asset_url: 'new-idle.png' } } });
  await vi.waitFor(() => expect(elements['#pack'].textContent).toContain('Gói B'));
  expect(elements['#poses'].children).toHaveLength(18);
  expect(((elements['#poses'].children[0] as ElementStub).children[0] as ElementStub).src).toBe('new-idle.png');
  expect(elements['#warnings'].children).toHaveLength(1);
});

const dialogue = {
  schema_version: '1.0', address: { default: 'chị', choices: ['chị'] },
  lines: { 'menu.feed': [{ text: 'Em cảm ơn!' }], 'greet.morning': [], 'click.head': [{ text: 'Em đây, chị!' }] },
};

it('preview_has_no_auto_speech', async () => {
  vi.spyOn(Math, 'random').mockReturnValue(0.25);
  const { elements, switchPack } = await setupPreview({ ...view, dialogue }, false);
  elements['#demo'].click();
  (elements['#poses'].children[0] as typeof elements[string]).click();
  switchPack({ ...view, dialogue });
  expect(invoke).toHaveBeenCalledWith('play_demo', undefined);
  expect(invoke).toHaveBeenCalledWith('preview_pose', { state: 'idle', ms: 5000 });
  expect(invoke).not.toHaveBeenCalledWith('show_bubble', expect.anything());
  expect(invoke).not.toHaveBeenCalledWith('try_dialogue', expect.anything());
  elements['#dialogue-key'].value = 'click.head';
  elements['#try-dialogue'].click();
  expect(invoke).toHaveBeenCalledWith('try_dialogue', { key: 'click.head', roll: 0.25 });
  await vi.waitFor(() => expect(elements['#preview-status']).toMatchObject({ hidden: false, textContent: 'Không hiển thị được câu thoại' }));
});

it('preview_updates_keys_and_hides_without_dialogue', async () => {
  const { elements, switchPack } = await setupPreview({ ...view, dialogue });
  const select = elements['#dialogue-key'];
  const button = elements['#try-dialogue'];
  expect(select.children.map((option) => (option as typeof select).value)).toEqual(['click.head', 'menu.feed']);
  select.value = 'menu.feed';
  switchPack({ ...view, dialogue });
  expect(select.value).toBe('menu.feed');
  switchPack({ ...view, dialogue: { ...dialogue, lines: { 'click.head': dialogue.lines['click.head'] } } });
  expect(select.children.map((option) => (option as typeof select).value)).toEqual(['click.head']);
  select.value = 'menu.feed';
  button.click();
  expect(invoke).not.toHaveBeenCalledWith('try_dialogue', expect.anything());
  switchPack(view);
  expect(elements['#dialogue-preview'].hidden).toBe(true);
  expect(button.disabled).toBe(true);
  expect(select.disabled).toBe(true);
});
