import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import Ajv2020 from 'ajv/dist/2020';
import { describe, expect, it } from 'vitest';

const root = resolve(import.meta.dirname, '../../..');
const json = (path: string) => JSON.parse(readFileSync(resolve(root, path), 'utf8'));
const manifest = structuredClone(json('schemas/examples/rose-chibi.manifest.v1.json'));
const view = structuredClone(json('fixtures/golden/pack-view.test-pack.json'));
delete manifest.dialogue;
delete view.dialogue;
const manifestOk = new Ajv2020().compile(json('schemas/character-pack.v1.schema.json'));
const viewOk = new Ajv2020().compile(json('schemas/pack-view.v1.schema.json'));
const parsed = {
  schema_version: '1.0',
  address: { default: 'anh', choices: ['anh', 'chị'] },
  lines: { 'click.head': [{ text: 'Em đây!', when: { night: false } }] },
};

describe('dialogue schemas', () => {
  it('legacy_omits_dialogue', () => {
    expect(manifestOk(manifest)).toBe(true);
    expect(viewOk(view)).toBe(true);
  });

  it('validates a safe manifest reference', () => {
    expect(manifestOk({ ...manifest, dialogue: { file: 'dialogue.vi.json', lang: 'vi' } })).toBe(true);
    expect(manifestOk({ ...manifest, dialogue: { file: '../a.json', lang: 'vi' } })).toBe(false);
  });

  it('accepts parsed dialogue and unknown line keys', () => {
    expect(viewOk({ ...view, dialogue: parsed })).toBe(true);
    expect(viewOk({ ...view, dialogue: { ...parsed, lines: { 'future.key': [{ text: 'Em đây!' }] } } })).toBe(true);
  });

  it('enforces language, address, and text property bounds', () => {
    for (const lang of ['', 'vi!']) {
      expect(manifestOk({ ...manifest, dialogue: { file: 'dialogue.vi.json', lang } })).toBe(false);
    }
    for (const value of ['', '😀'.repeat(49)]) {
      expect(viewOk({ ...view, dialogue: { ...parsed, address: { ...parsed.address, default: value } } })).toBe(false);
      expect(viewOk({ ...view, dialogue: { ...parsed, address: { ...parsed.address, choices: [value] } } })).toBe(false);
    }
    expect(viewOk({ ...view, dialogue: { ...parsed, lines: { key: [{ text: '' }] } } })).toBe(false);
    expect(viewOk({ ...view, dialogue: { ...parsed, address: { default: '😀'.repeat(48), choices: ['😀'.repeat(48)] }, lines: { key: [{ text: '😀'.repeat(140) }] } } })).toBe(true);
  });

  it('rejects blank, control, bidi, and path characters in address and text', () => {
    for (const value of ['   ', '\u00a0\u3000', 'a\n', 'a\u0085b', 'a\u202eb', 'a\u061cb', 'a\u2028b', 'a\u2029b', 'a\u200eb', 'a\u2069b', 'a/b', 'a\\b']) {
      expect(viewOk({ ...view, dialogue: { ...parsed, address: { ...parsed.address, default: value } } }), JSON.stringify(value)).toBe(false);
      expect(viewOk({ ...view, dialogue: { ...parsed, address: { ...parsed.address, choices: [value] } } }), JSON.stringify(value)).toBe(false);
      expect(viewOk({ ...view, dialogue: { ...parsed, lines: { key: [{ text: value }] } } }), JSON.stringify(value)).toBe(false);
    }
    expect(viewOk({ ...view, dialogue: { ...parsed, lines: { key: [{ text: ' Em đây! ' }] } } })).toBe(true);
  });

  it('parsed_shape_is_strict', () => {
    for (const dialogue of [
      { file: 'dialogue.vi.json', lang: 'vi' },
      { ...parsed, lines: { 'click.head': [{ text: '😀'.repeat(141) }] } },
      { ...parsed, lines: { 'click.head': [{ text: 'Em đây!', when: {} }] } },
      { ...parsed, lines: { 'click.head': [{ text: 'Em đây!', when: { night: true, other: true } }] } },
      { ...parsed, lines: { 'click.head': [{ text: 'Em đây!', when: { night: 'yes' } }] } },
      { ...parsed, schema_version: '2.0' },
    ]) expect(viewOk({ ...view, dialogue })).toBe(false);
  });
});

it('validates optional growth conditions on parsed lines', () => {
  const valid = (when: object) => viewOk({ ...view, dialogue: { ...parsed, lines: { 'game.win': [{ text: 'Em đây!', when }] } } });
  expect(valid({ mood: 'low', bond_min: 7, satiety_below: 30 })).toBe(true);
  expect(valid({ mood: 'high', bond_min: 21, satiety_below: 100, night: false })).toBe(true);
  for (const when of [{ mood: 'sad' }, { bond_min: 0 }, { bond_min: 22 }, { bond_min: 7.5 }, { satiety_below: -1 }, { satiety_below: 101 }]) {
    expect(valid(when)).toBe(false);
  }
});
