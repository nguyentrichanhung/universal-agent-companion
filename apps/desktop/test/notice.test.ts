import { expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Notice, NoticeList } from '@u2ac/character-engine';
import { noticeText, renderNotices } from '../src/notice';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

const approval: Notice = { provider: 'claude', label: 'demo', ordinal: 1, kind: 'approval' };

it('formats the provider, label, ordinal and status in Vietnamese', () => {
  expect(noticeText(approval)).toBe('Claude · demo — cần duyệt');
  expect(noticeText({ provider: 'codex', label: null, ordinal: 2, kind: 'done' }))
    .toBe('Codex · (không rõ thư mục) (2) — xong');
});

// Vitest runs in Node; this minimal DOM double rejects HTML sinks outright.
function noticeRoot() {
  class Element {
    children: Element[] = [];
    constructor(readonly tag: string, public textContent = '') {}
    ownerDocument = { createElement: (tag: string) => new Element(tag) };
    replaceChildren(...children: Element[]) { this.children = children; }
    querySelector(tag: string): Element | null {
      return this.children.find(child => child.tag === tag) ?? null;
    }
    set innerHTML(_: string) { throw new Error('Notice renderer must not parse HTML'); }
  }
  const root = new Element('ul');
  return {
    root,
    render: (items: Notice[], more = 0) => {
      const list: NoticeList = { schema_version: '1.0', items, more };
      renderNotices(root as unknown as HTMLElement, list);
    },
  };
}

it('shows the overflow count after the notices and clears stale rows', () => {
  const { root, render } = noticeRoot();
  render([approval], 4);
  expect(root.children.map(child => child.textContent)).toEqual(['Claude · demo — cần duyệt', '+4 phiên khác']);
  render([]);
  expect(root.children).toEqual([]);
});

it('notice_text_is_not_html', () => {
  const { root, render } = noticeRoot();
  const label = '<img src=x onerror=alert(1)>';
  render([{ ...approval, label }]);
  expect(root.querySelector('img')).toBeNull();
  expect(root.children[0].textContent).toContain(label);
});

it('notice_page_requests_current_list_on_load', async () => {
  const { root } = noticeRoot();
  const list: NoticeList = { schema_version: '1.0', items: [approval], more: 0 };
  vi.mocked(invoke).mockResolvedValue(list);
  vi.mocked(listen).mockResolvedValue(() => {}); // No change event after the reload.
  vi.stubGlobal('document', { getElementById: (id: string) => id === 'notices' ? root : null });
  try {
    vi.resetModules();
    await import('../src/notice');
    await vi.waitFor(() => {
      expect(root.children.map(child => child.textContent)).toEqual(['Claude · demo — cần duyệt']);
    });
    expect(invoke).toHaveBeenCalledExactlyOnceWith('get_notices');
  } finally {
    vi.unstubAllGlobals();
  }
});
