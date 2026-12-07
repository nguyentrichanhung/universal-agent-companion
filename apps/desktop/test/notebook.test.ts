import { describe, expect, it } from 'vitest';
import { notebookApi } from '../src/notebook';
import { watchGrowth } from '../src/growth-ipc';

describe('notebook contract', () => {
  it('exposes notebook commands and growth watcher', () => {
    expect(notebookApi.claimQuest).toBeTypeOf('function');
    expect(notebookApi.previewImport).toBeTypeOf('function');
    expect(watchGrowth).toBeTypeOf('function');
  });
});

import { vi } from 'vitest';
import { listen } from '@tauri-apps/api/event';
import { mountNotebook, type NotebookView } from '../src/notebook';
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

class ElementStub {
  children: ElementStub[] = []; textContent = ''; attributes: Record<string, string> = {}; value = ''; disabled = false;
  handlers: Record<string, (event: { preventDefault(): void }) => void> = {};
  ownerDocument = documentStub;
  constructor(public tag: string) {}
  setAttribute(key: string, value: string) { this.attributes[key] = value; }
  append(...nodes: ElementStub[]) { this.children.push(...nodes); }
  replaceChildren(...nodes: ElementStub[]) { this.children = nodes; }
  addEventListener(name: string, cb: (event: { preventDefault(): void }) => void) { this.handlers[name] = cb; }
  click() { if (!this.disabled) this.handlers.click?.({ preventDefault() {} }); }
  contains() { return false; }
  set innerHTML(_: string) { throw new Error('HTML sink'); }
}
const documentStub = { createElement: (tag: string) => new ElementStub(tag), createElementNS: (_ns: string, tag: string) => new ElementStub(tag), activeElement: null };
const fixture: NotebookView = {
  growth: { seq: 1, epoch: 1, mood: 39, mood_tier: 'low', affinity: 2000, satiety: 29.85, level: 5, nickname: '<b>tên</b>', newly_unlocked: [], cues: [] },
  display_name: 'Rose', title: 'Người giữ hoa hồng', portrait_url: null, companion_ms: 0,
  week: { week: '2026-12-07', days: [], rewarded1: false, rewarded3: false, rewarded7: false },
  quests: { day: '2026-12-07', slots: [{ id: 'signin-1', label: 'Điểm danh', target: 1, progress: 1, claimed: false }, { id: 'prompt', label: 'Prompt', target: 5, progress: 2, claimed: false }, { id: 'feed', label: 'Ăn', target: 1, progress: 0, claimed: false }] },
  achievements: Array.from({ length: 43 }, (_, i) => ({ id: `${i}`, title: `Thành tựu ${i}`, description: 'Mô tả', unlocked_at_ms: null })),
  journal: Array.from({ length: 12 }, (_, i) => ({ at_ms: i, text: `Dòng ${i}` })), recovered: false, rewarded_rounds_left: 3, memory_faces: [], reduced_motion: false,
};
function descendants(node: ElementStub): ElementStub[] { return [node, ...node.children.flatMap(descendants)]; }
it('renders the projection safely and forwards quest claims', async () => {
  vi.mocked(listen).mockResolvedValue(() => {});
  const claimQuest = vi.fn().mockResolvedValue(undefined);
  const api = { ...notebookApi, get: vi.fn().mockResolvedValue(fixture), claimQuest };
  const root = new ElementStub('main'); const dispose = mountNotebook(root as unknown as HTMLElement, api);
  await vi.waitFor(() => expect(descendants(root).some(x => x.textContent === '<b>tên</b>')).toBe(true));
  expect(descendants(root).filter(x => x.attributes.role === 'tab').map(x => x.textContent)).toEqual(['Tổng quan','Nhiệm vụ','Thành tựu','Nhật ký','Trò chơi','Cài đặt']);
  expect(descendants(root).some(x => x.textContent === 'Độ no: 29.85 / 100 ')).toBe(true);
  descendants(root).find(x => x.textContent === 'Nhiệm vụ' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => /^\d+\/\d+$/.test(x.textContent)).map(x => x.textContent)).toEqual(['1/1','2/5','0/1']);
  descendants(root).find(x => x.textContent === 'Nhận thưởng' && !x.disabled)!.click();
  await vi.waitFor(() => expect(claimQuest).toHaveBeenCalledWith({ day: '2026-12-07', id: 'signin-1' }));
  descendants(root).find(x => x.textContent === 'Thành tựu' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => x.attributes.role === 'gridcell')).toHaveLength(43);
  descendants(root).find(x => x.textContent === 'Nhật ký' && x.tag === 'button')!.click();
  expect(descendants(root).filter(x => x.tag === 'li')).toHaveLength(12);
  dispose();
});
