const shapes = ['aa', 'ih', 'ou', 'ee', 'oh'];
const alphabet = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz';
const rest = () => ({});

export async function loadLips(url: string): Promise<(seconds: number) => Record<string, number>> {
  try {
    // Tauri escapes the whole snapshot path, including Windows separators.
    const path = decodeURIComponent(url).replaceAll('\\', '/');
    const match = /(?:^|\/)voice\/(anh|chi)\/([0-9a-f]{64})\.mp3$/.exec(path);
    if (!match) return rest;
    const [, address, id] = match;
    const shard = address + id[0];
    const frames: string | undefined = (await import(`./lips/${shard}.json`)).default[id];
    if (!frames) return rest;

    return seconds => {
      const face: Record<string, number> = {};
      if (!Number.isFinite(seconds) || seconds < 0 || seconds >= frames.length * .04) return face;
      // Interpolate between the centers of two 40 ms audio windows.
      const position = seconds * 25 - .5;
      const first = Math.floor(position);
      for (let i = first; i <= first + 1; i++) {
        const code = alphabet.indexOf(frames[i]) - 1;
        const mix = 1 - Math.abs(position - i);
        if (code < 0 || mix <= 0) continue;
        const shape = shapes[Math.floor(code / 12)];
        face[shape] = (face[shape] ?? 0) + mix * (code % 12 + 1) / 12;
      }
      return face;
    };
  } catch {
    // Missing local timing data must never prevent playback.
    return rest;
  }
}
