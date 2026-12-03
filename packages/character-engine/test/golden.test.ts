import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import Ajv from 'ajv';
import Ajv2020 from 'ajv/dist/2020';
import { describe, expect, it } from 'vitest';
import { resolvePose, type PackView, type UiSnapshot } from '../src/index';

const root = resolve(import.meta.dirname, '../../..');
const json = (path: string) => JSON.parse(readFileSync(resolve(root, path), 'utf8'));
const view: PackView = json('fixtures/golden/pack-view.test-pack.json');
const validateSnapshot = new Ajv().compile(json('schemas/ui-snapshot.v1.schema.json'));
const validateView = new Ajv2020().compile(json('schemas/pack-view.v1.schema.json'));

describe('shared golden contract', () => {
  it('validates the pack view', () => {
    expect(validateView(view), JSON.stringify(validateView.errors)).toBe(true);
  });
  for (const file of readdirSync(resolve(root, 'fixtures/golden')).filter(f => f.endsWith('.jsonl'))) {
    it(file, () => {
      const lines = readFileSync(resolve(root, 'fixtures/golden', file), 'utf8').trim().split('\n');
      expect(lines.length).toBeGreaterThan(0);
      for (const line of lines) {
        const row = JSON.parse(line) as { at_ms: number; expect: UiSnapshot; event?: unknown; control?: { connection: string } };
        expect(typeof row.at_ms).toBe('number');
        expect(Number('event' in row) + Number('control' in row)).toBe(1);
        if ('control' in row) {
          expect(file).toBe('disconnect.jsonl');
          expect(['disconnected', 'listening']).toContain(row.control?.connection);
        }
        expect(validateSnapshot(row.expect), JSON.stringify(validateSnapshot.errors)).toBe(true);
        const pose = resolvePose(row.expect, view, { reducedMotion: false });
        expect(Object.values(view.states).map(s => s.asset_url)).toContain(pose.asset);
        expect(pose.badge !== null).toBe(['waiting', 'error', 'disconnected'].includes(row.expect.state));
      }
    });
  }
});
