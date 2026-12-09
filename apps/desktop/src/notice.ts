import { followTheme } from './theme';
import type { Notice, NoticeList } from '@u2ac/character-engine';
import { watchNotices } from './ipc';

function noticeParts(notice: Notice) {
  const provider = notice.provider === 'claude' ? 'Claude' : 'Codex';
  const label = notice.label ?? '(không rõ thư mục)';
  const ordinal = notice.ordinal >= 2 ? ` (${notice.ordinal})` : '';
  const status = notice.kind === 'approval' ? 'cần duyệt' : 'xong';
  return { prefix: `${provider} · `, label, suffix: `${ordinal} — ${status}` };
}

export function noticeText(notice: Notice): string {
  const { prefix, label, suffix } = noticeParts(notice);
  return prefix + label + suffix;
}

export function renderNotices(root: HTMLElement, list: NoticeList): void {
  const doc = root.ownerDocument;
  const rows = list.items.map(notice => {
    const row = doc.createElement('li');
    const { prefix, label, suffix } = noticeParts(notice);
    row.textContent = prefix + label + suffix;
    const labelSpan = doc.createElement('span');
    labelSpan.textContent = label;
    row.firstChild?.replaceWith(prefix, labelSpan, suffix);
    return row;
  });
  if (list.more > 0) {
    const row = doc.createElement('li');
    row.textContent = `+${list.more} phiên khác`;
    rows.push(row);
  }
  root.replaceChildren(...rows);
}

if (globalThis.document) void followTheme();

const root = globalThis.document?.getElementById('notices');
if (root) {
  void watchNotices(list => renderNotices(root, list))
    .catch(() => console.error('Không tải được dòng tin'));
}
