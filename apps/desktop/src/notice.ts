import type { Notice, NoticeList } from '@u2ac/character-engine';
import { watchValue } from './ipc';

export function noticeText(notice: Notice): string {
  const provider = notice.provider === 'claude' ? 'Claude' : 'Codex';
  const label = notice.label ?? '(không rõ thư mục)';
  const ordinal = notice.ordinal >= 2 ? ` (${notice.ordinal})` : '';
  const status = notice.kind === 'approval' ? 'cần duyệt' : 'xong';
  return `${provider} · ${label}${ordinal} — ${status}`;
}

export function renderNotices(root: HTMLElement, list: NoticeList): void {
  const lines = list.items.map(noticeText);
  if (list.more > 0) lines.push(`+${list.more} phiên khác`);
  root.replaceChildren(...lines.map(text => {
    const row = root.ownerDocument.createElement('li');
    row.textContent = text;
    return row;
  }));
}

const root = globalThis.document?.getElementById('notices');
if (root) {
  void watchValue<NoticeList>('u2ac://notices', 'get_notices', list => renderNotices(root, list))
    .catch(() => console.error('Không tải được dòng tin'));
}
