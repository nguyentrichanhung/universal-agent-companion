import { expect, test } from 'vitest';
import golden from '../../../fixtures/golden/pack-view.test-pack.json';
import { SpeechDirector } from '../src';
import type { PackView, SpeechMode, UiSnapshot } from '../src';

function invite(mode: SpeechMode, state: UiSnapshot['state'] = 'idle') {
  const director = new SpeechDirector(() => 0);
  director.setView({ ...golden as unknown as PackView, dialogue: {
    schema_version: '1.0', address: { default: 'anh', choices: ['anh', 'chị'] },
    lines: { 'invite.game': [{ text: '{Goi} chơi với em một ván không?' }] },
  } });
  return director.pick({
    snapshot: { schema_version: '1.0', state, active_sessions: 1, pending_approvals: 0,
      connection: 'listening', source: 'live', transient_until_ms: null, seq: 1 },
    prefs: { mode, address: 'chị' }, nowMs: 0, localTime: new Date(2026, 5, 10, 12),
    event: { type: 'invite.game' },
  });
}

test.each(['chatty', 'quiet'] as const)('offers an addressed invite in %s mode', (mode) => {
  expect(invite(mode)).toMatchObject({ key: 'invite.game', text: 'Chị chơi với em một ván không?' });
});

test('does not invite in silent mode', () => {
  expect(invite('silent')).toBeNull();
});

test.each(['waiting', 'error', 'disconnected', 'processing'] as const)('does not invite during %s', (state) => {
  expect(invite('chatty', state)).toBeNull();
});
