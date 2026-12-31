import { describe, expect, it } from 'vitest';
import { loadLips } from '../src/rose3d/lips';
import dialogue from '../../../characters/rose-chibi/dialogue.vi.json';

const samples = dialogue.lines['growth.levelup'].slice(0, 3);
describe('Rose speech timing', () => {
  const recordings = samples.flatMap((line, i) => Object.values(line.audio).map(path => ({
    path, pause: [1.9, 1.3, 1.46][i], duration: [3.528, 2.904, 3.264][i],
  })));
  it.each(recordings)('follows speech and pauses in $path', async ({ path, pause, duration }) => {
    const url = path.startsWith('voice/anh/')
      ? 'asset://localhost/' + encodeURIComponent('/snapshot/' + path)
      : 'http://asset.localhost/' + encodeURIComponent('C:\\snapshot\\' + path.replaceAll('/', '\\'));
    const lips = await loadLips(url);
    for (const time of [-1, 0, .12, pause, duration - .1, duration, 4, Infinity, NaN]) expect(lips(time)).toEqual({});
    const active = Array.from({ length: 200 }, (_, i) => lips(i / 50));
    const shapes = new Set(active.flatMap(frame => Object.keys(frame)));
    expect(shapes.size).toBeGreaterThanOrEqual(3);
    for (const shape of shapes) expect(['aa', 'ih', 'ou', 'ee', 'oh']).toContain(shape);
    for (const frame of active) {
      const sum = Object.values(frame).reduce((a, b) => a + b, 0);
      expect(sum).toBeGreaterThanOrEqual(0);
      expect(sum).toBeLessThanOrEqual(1);
    }
    expect(lips(.4)).not.toEqual({});
  });

  it('covers both addresses of every recorded line', async () => {
    const paths = Object.values(dialogue.lines).flatMap(lines => lines)
      .flatMap(line => 'audio' in line && line.audio ? Object.values(line.audio) : []);
    expect(new Set(paths).size).toBe(1272);
    for (const path of paths) {
      const lips = await loadLips(path);
      expect(Array.from({ length: 100 }, (_, i) => i * .04).some(t => Object.keys(lips(t)).length), path).toBe(true);
    }
  });

  it('rests on malformed URLs, unknown recordings and missing audio', async () => {
    for (const url of ['', '%ZZ', 'voice/anh/' + '0'.repeat(64) + '.mp3', samples[0].audio.anh + '.bad']) {
      expect((await loadLips(url))(.4)).toEqual({});
    }
  });
});
