import { expect, it, vi } from 'vitest';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { watchNotices, watchPack } from '../src/ipc';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));

it('does not overwrite an event with a stale initial pack', async () => {
  let send!: (event: { payload: unknown }) => void;
  let resolveInitial!: (value: typeof view) => void;
  vi.mocked(listen).mockImplementation(async (_name, handler) => {
    send = handler as typeof send;
    return () => {};
  });
  vi.mocked(invoke).mockImplementation(() => new Promise((resolve) => { resolveInitial = resolve as typeof resolveInitial; }));
  const applied: unknown[] = [];
  const watching = watchPack((pack) => applied.push(pack));
  await vi.waitFor(() => expect(resolveInitial).toBeDefined());
  const newer = { ...view, name: 'Gói mới' };
  send({ payload: newer });
  resolveInitial(view);
  await watching;
  expect(applied).toEqual([newer]);
});

it('fetches notices after payload-free changes without applying stale replies', async () => {
  let signal!: () => void;
  vi.mocked(listen).mockImplementation(async (name, handler) => {
    expect(name).toBe('u2ac://notices');
    signal = () => handler({ event: name, id: 1, payload: null });
    return () => {};
  });
  const replies: ((value: unknown) => void)[] = [];
  vi.mocked(invoke).mockImplementation(command => {
    expect(command).toBe('get_notices');
    return new Promise(resolve => replies.push(resolve));
  });
  const initial = { schema_version: '1.0', items: [], more: 0 };
  const latest = {
    ...initial,
    items: [{ provider: 'claude', label: 'demo', ordinal: 1, kind: 'approval' }],
  };
  const apply = vi.fn();
  const watching = watchNotices(apply);
  await vi.waitFor(() => expect(replies).toHaveLength(1));
  signal();
  signal();
  expect(replies).toHaveLength(3);
  replies[2](latest);
  replies[1](initial);
  replies[0](initial);
  await watching;
  expect(apply.mock.calls).toEqual([[latest]]);
});
