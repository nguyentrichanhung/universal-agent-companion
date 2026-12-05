import { expect, it, vi } from 'vitest';
import { renderNotices } from './notice';

vi.mock('./ipc', () => ({ watchNotices: vi.fn() }));

// Model the text node created by textContent and its replacement with mixed DOM children.
class Element {
  children: (Element | string)[] = [];
  constructor(readonly tag: string) {}
  ownerDocument = { createElement: (tag: string) => new Element(tag) };
  set textContent(text: string) { this.children = [text]; }
  get firstChild() {
    if (this.children.length === 0) return null;
    return { replaceWith: (...children: (Element | string)[]) => this.children.splice(0, 1, ...children) };
  }
  replaceChildren(...children: Element[]) { this.children = children; }
}

it('puts only the long label in the truncating span, not the ordinal or status', () => {
  const root = new Element('ul');
  const label = 'é'.repeat(48);
  renderNotices(root as unknown as HTMLElement, {
    schema_version: '1.0',
    items: [
      { provider: 'claude', label, ordinal: 2, kind: 'approval' },
      { provider: 'codex', label, ordinal: 3, kind: 'done' },
    ],
    more: 0,
  });
  const labelSpan = expect.objectContaining({ tag: 'span', children: [label] });
  expect(root.children).toEqual([
    expect.objectContaining({ tag: 'li', children: ['Claude · ', labelSpan, ' (2) — cần duyệt'] }),
    expect.objectContaining({ tag: 'li', children: ['Codex · ', labelSpan, ' (3) — xong'] }),
  ]);
});
