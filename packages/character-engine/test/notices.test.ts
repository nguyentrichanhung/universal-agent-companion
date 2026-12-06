import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import Ajv2020 from 'ajv/dist/2020';
import { expect, it } from 'vitest';
import type { NoticeList } from '../src/index';

const root = resolve(import.meta.dirname, '../../..');
const fixtureDir = resolve(root, 'fixtures/notices');
const schemaPath = resolve(root, 'schemas/notice-list.v1.schema.json');
const validate = new Ajv2020().compile<NoticeList>(JSON.parse(readFileSync(schemaPath, 'utf8')));

for (const file of readdirSync(fixtureDir).filter(file => file.endsWith('.jsonl'))) {
  it(`validates all notice lists in ${file}`, () => {
    const lines = readFileSync(resolve(fixtureDir, file), 'utf8').trim().split('\n');
    for (const [index, line] of lines.entries()) {
      const row = JSON.parse(line) as { expect: unknown };
      expect(validate(row.expect), `${file}:${index + 1} ${JSON.stringify(validate.errors)}`).toBe(true);
    }
  });
}

it('rejects extra fields, unsafe labels, and lists larger than three items', () => {
  const notice = { provider: 'claude', label: 'demo-project', ordinal: 1, kind: 'approval' };
  const list = { schema_version: '1.0', items: [notice], more: 0 };
  expect(validate(list)).toBe(true);
  expect(validate({ ...list, session_id: 'demo' })).toBe(false);
  expect(validate({ ...list, items: [notice, notice, notice, notice] })).toBe(false);
  expect(validate({ ...list, items: [{ ...notice, session_id: 'demo' }] })).toBe(false);
  expect(validate({ ...list, items: [{ ...notice, ordinal: 0 }] })).toBe(false);
  for (const label of ['a/b', 'a\\b', 'a\u202Eb', 'a\n', 'é'.repeat(49)]) {
    expect(validate({ ...list, items: [{ ...notice, label }] }), JSON.stringify(label)).toBe(false);
  }
});
