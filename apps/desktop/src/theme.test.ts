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

it('does not overwrite a newer native event with an older pending read', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  let finishRead!: (theme: 'light' | 'dark') => void;
  native.theme.mockReturnValue(new Promise(resolve => { finishRead = resolve; }));
  const following = followTheme();
  await vi.waitFor(() => expect(native.theme).toHaveBeenCalled());
  native.onThemeChanged.mock.calls[0][0]({ payload: 'dark' });
  finishRead('light');
  await following;
  expect(root.dataset.theme).toBe('dark');
});

it('continues following events after the initial read fails', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  native.theme.mockRejectedValue(new Error('unavailable'));
  await followTheme();
  expect(root.dataset.theme).toBe('light');
  expect(native.onThemeChanged).toHaveBeenCalled();
  native.onThemeChanged.mock.calls[0][0]({ payload: 'dark' });
  expect(root.dataset.theme).toBe('dark');
});

it('retries a failed listener registration and reconciles after recovery', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  native.onThemeChanged.mockRejectedValueOnce(new Error('temporary')).mockResolvedValue(undefined);
  native.theme.mockResolvedValue('dark');
  await followTheme();
  expect(native.onThemeChanged).toHaveBeenCalledTimes(2);
  expect(root.dataset.theme).toBe('dark');
  native.onThemeChanged.mock.calls[1][0]({ payload: 'light' });
  expect(root.dataset.theme).toBe('light');
});

it('reports persistent listener registration failure and still reads the current theme', async () => {
  const root = { dataset: {} as Record<string, string | undefined> };
  vi.stubGlobal('document', { documentElement: root });
  const log = vi.spyOn(console, 'error').mockImplementation(() => {});
  native.onThemeChanged.mockRejectedValue(new Error('unavailable'));
  native.theme.mockResolvedValue('dark');
  await followTheme();
  expect(native.onThemeChanged).toHaveBeenCalledTimes(3);
  expect(log).toHaveBeenCalled();
  expect(root.dataset.theme).toBe('dark');
  log.mockRestore();
});
