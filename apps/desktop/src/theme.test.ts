import { afterEach, expect, it, vi } from 'vitest';
import { applyTheme, followTheme } from './theme';

const native = vi.hoisted(() => ({ theme: vi.fn(), onThemeChanged: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: () => native }));
afterEach(() => { vi.resetAllMocks(); vi.unstubAllGlobals(); });

it.each([['dark', 'dark'], ['light', 'light'], [null, 'light']] as const)(
  'maps %s to %s', (input, expected) => {
    const root: { dataset: Record<string, string | undefined> } = { dataset: {} };
    applyTheme(root, input);
    expect(root.dataset.theme).toBe(expected);
  },
);

it('reads the native theme and follows later changes', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  native.theme.mockResolvedValue('dark');
  await followTheme();
  expect(root.dataset.theme).toBe('dark');
  native.onThemeChanged.mock.calls[0][0]({ payload: 'light' });
  expect(root.dataset.theme).toBe('light');
});

it('falls back to light on a native error', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  native.theme.mockRejectedValue(new Error('unavailable'));
  await followTheme();
  expect(root.dataset.theme).toBe('light');
});
