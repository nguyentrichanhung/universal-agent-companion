import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import Ajv2020 from 'ajv/dist/2020';
import { expect, it } from 'vitest';
const root = resolve(import.meta.dirname, '../../..');
const json = (path: string) => JSON.parse(readFileSync(resolve(root, path), 'utf8'));
const manifest = json('characters/test-pack/manifest.json');
const view = json('fixtures/golden/pack-view.test-pack.json');
const validateManifest = new Ajv2020().compile(json('schemas/character-pack.v1.schema.json'));
const validateView = new Ajv2020().compile(json('schemas/pack-view.v1.schema.json'));
it('accepts optional growth metadata and preserves legacy labels', () => {
  const m = structuredClone(manifest); m.poses = {happy: {asset:'poses/idle.png', animation:'none'}}; m.display_name = 'Rose'; m.interactions = { menu: [{id:'feed',label:'Feed',poses:['happy'],growth:'feed'}], bond: {'7':{egg:'happy'}}, games:{memory_faces:['happy']} };
  expect(validateManifest(m)).toBe(true);
  const v = structuredClone(view); v.interactions.games = {memory_faces: Array.from({length:7}, (_, i) => `face${i}`)};
  expect(validateView(v)).toBe(true);
  v.interactions.games.memory_faces.push('face0'); expect(validateView(v)).toBe(false);
  delete v.interactions.games; v.interactions.menu = [{id:'feed',label:'Feed',poses:[],growth:'offer'}]; expect(validateView(v)).toBe(false);
  expect(validateView(view)).toBe(true);
  for (const label of ['A\u001bB', 'A\u202eB']) {
    m.interactions.menu[0].label = label; expect(validateManifest(m)).toBe(true);
    v.interactions.menu[0] = {id:'feed',label,poses:[]}; expect(validateView(v)).toBe(true);
  }
});

it('rejects null for present optional growth fields in both schemas', () => {
  for (const [source, validate] of [[manifest, validateManifest], [view, validateView]] as const) {
    for (const path of ['display_name', 'growth', '3', '5', '7', 'levelup', 'achievement', 'hungry', 'game_win', 'game_lose']) {
      const v = structuredClone(source);
      if (path === 'display_name') v.display_name = null;
      else if (path === 'growth') v.interactions = { ...v.interactions, menu: [{id:'feed', label:'Feed', poses:[], growth:null}] };
      else if (['3', '5', '7'].includes(path)) v.interactions = { ...v.interactions, bond: {[path]:null} };
      else v.interactions = { ...v.interactions, growth_poses: {[path]:null} };
      expect(validate(v), path).toBe(false);
    }
  }
});
