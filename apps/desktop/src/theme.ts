import { getCurrentWindow } from '@tauri-apps/api/window';

export function applyTheme(root: { dataset: Record<string, string | undefined> }, theme: 'light' | 'dark' | null): void {
  root.dataset.theme = theme === 'dark' ? 'dark' : 'light';
}

export async function followTheme(): Promise<void> {
  const root = globalThis.document?.documentElement;
  if (!root) return;
  try {
    const window = getCurrentWindow();
    applyTheme(root, await window.theme());
    await window.onThemeChanged(({ payload }) => applyTheme(root, payload));
  } catch {
    applyTheme(root, 'light');
  }
}
