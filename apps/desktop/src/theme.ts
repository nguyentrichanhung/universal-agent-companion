import { getCurrentWindow } from '@tauri-apps/api/window';

export function applyTheme(root: { dataset: Record<string, string | undefined> }, theme: 'light' | 'dark' | null): void {
  root.dataset.theme = theme === 'dark' ? 'dark' : 'light';
}

export async function followTheme(): Promise<void> {
  const root = globalThis.document?.documentElement;
  if (!root) return;
  applyTheme(root, 'light');
  let window: ReturnType<typeof getCurrentWindow>;
  try {
    window = getCurrentWindow();
  } catch {
    return;
  }
  let changes = 0;
  for (let attempt = 0; attempt < 3; attempt++) {
    try {
      await window.onThemeChanged(({ payload }) => {
        changes++;
        applyTheme(root, payload);
      });
      break;
    } catch (error) {
      if (attempt === 2) console.error('Không theo dõi được chủ đề hệ thống', error);
    }
  }
  const beforeRead = changes;
  try {
    const theme = await window.theme();
    if (changes === beforeRead) applyTheme(root, theme);
  } catch {
    // Keep the fallback or the most recent event; the listener remains active.
  }
}
