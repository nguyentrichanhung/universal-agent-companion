import { expect, it, vi } from 'vitest';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { watchPack } from '../src/ipc';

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
