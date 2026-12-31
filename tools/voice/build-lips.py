#!/usr/bin/env python3
"""Run with Python, NumPy and ffmpeg to rebuild the bundled Rose mouth tracks."""
import json
from pathlib import Path
import re
import subprocess
import tempfile
import unicodedata

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / 'characters/rose-chibi'
OUTPUT = ROOT / 'apps/desktop/src/rose3d/lips'
# One printable character per 40 ms. Zero is rest, then 12 strengths per vowel.
ALPHABET = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz'
VOWELS = ('aăâ', 'iy', 'uư', 'eê', 'oôơ')


def nuclei(text):
    # Keep vowel quality marks but strip the five Vietnamese tone marks.
    plain = ''.join(c for c in unicodedata.normalize('NFD', text.lower())
                    if c not in '\u0300\u0301\u0303\u0309\u0323')
    for word in re.findall(r'\w+', unicodedata.normalize('NFC', plain)):
        vowel = re.search('[aăâiyuưeêoôơ]+', word)
        if not vowel:
            continue
        group = vowel.group()
        if len(group) > 1 and (word.startswith(('qu', 'gi')) or group.startswith(('oa', 'oă', 'oe', 'uy'))):
            group = group[1:]
        yield [next(i for i, letters in enumerate(VOWELS) if c in letters) for c in group]


def decode(paths):
    # Decode independently, sharing ffmpeg startup across a small batch.
    with tempfile.TemporaryDirectory() as folder:
        args = ['ffmpeg', '-v', 'error', '-xerror']
        for path in paths:
            args += ['-i', str(PACK / path)]
        for i in range(len(paths)):
            args += ['-map', f'{i}:a:0', '-ar', '24000', '-ac', '1', '-f', 'f32le', f'{folder}/{i}']
        subprocess.run(args, check=True)
        for i, path in enumerate(paths):
            pcm = np.fromfile(f'{folder}/{i}', dtype='<f4')
            # render-dialogue.py writes 48 kbps CBR without metadata.
            if len(pcm) != (PACK / path).stat().st_size * 4 or not np.isfinite(pcm).all():
                raise ValueError(f'incomplete or invalid decode: {path}')
            yield pcm


def boundaries(level, count):
    # Fit one span per syllable. Prefer low-energy edges and avoid very uneven lengths.
    n = len(level)
    mean = n / count
    edge = np.r_[0, np.minimum(level[:-1], level[1:]), 0]
    ends = np.arange(n + 1)[:, None]
    lengths = np.arange(1, max(2, int(2.5 * mean) + 1))
    starts = ends - lengths
    penalty = ((lengths - mean) / mean) ** 2
    cost = np.full(n + 1, np.inf)
    cost[0] = 0
    choices = []
    for _ in range(count):
        costs = np.where(starts >= 0, cost[starts] + penalty, np.inf)
        best = costs.argmin(axis=1)
        choices.append(lengths[best])
        cost = costs[np.arange(n + 1), best] + 2 * edge
    points = [n]
    for step in reversed(choices):
        points.append(points[-1] - step[points[-1]])
    return points[::-1]


def track(pcm, text):
    # Use only complete 40 ms windows so the final marker never exceeds the MP3.
    rms = np.sqrt(np.mean(pcm[:len(pcm) // 960 * 960].reshape(-1, 960) ** 2, axis=1))
    level = np.clip(rms / np.percentile(rms, 95), 0, 1)
    active = np.flatnonzero(level > .055)
    syllables = list(nuclei(text))
    assert len(active) >= len(syllables) > 0
    # Preserve pauses in playback, excluding their duration from the syllable fit.
    voiced = level[active].copy()
    voiced[1:][np.diff(active) > 1] = 0
    points = boundaries(voiced, len(syllables))
    assert points[0] == 0 and points[-1] == len(active) and np.all(np.diff(points) > 0)
    frames = ['0'] * len(rms)
    for start, end, vowels in zip(points, points[1:], syllables):
        for j in range(start, end):
            i = active[j]
            vowel = vowels[(j - start) * len(vowels) // (end - start)]
            frames[i] = ALPHABET[12 * vowel + max(1, round(11 * np.sqrt(level[i])))]
    return ''.join(frames)


def main():
    dialogue = json.loads((PACK / 'dialogue.vi.json').read_text(encoding='utf-8'))
    clips = {}
    silent = 0
    for lines in dialogue['lines'].values():
        for line in lines:
            if 'audio' not in line:
                silent += 1
                continue
            for address, folder in [('anh', 'anh'), ('chị', 'chi')]:
                path = line['audio'][address]
                if not re.fullmatch(rf'voice/{folder}/[0-9a-f]{{64}}\.mp3', path) or path in clips:
                    raise ValueError(path)
                clips[path] = line['text'].replace('{goi}', address).replace('{Goi}', address.capitalize())
    paths = list(clips)
    files = {p.relative_to(PACK).as_posix() for p in (PACK / 'voice').rglob('*.mp3')}
    print(f'referenced={len(paths)} present={len(files)} no_audio={silent}', flush=True)
    if files != set(paths):
        raise ValueError(files.symmetric_difference(paths))
    shards = {}
    decoded = 0
    for i in range(0, len(paths), 24):
        batch = paths[i:i + 24]
        for path, pcm in zip(batch, decode(batch), strict=True):
            decoded += 1
            frames = track(pcm, clips[path])
            if decoded <= 6:
                print(path[10:18], len(pcm) / 24000, clips[path], frames, flush=True)
            shards.setdefault(path[6:9] + path[10], {})[Path(path).stem] = frames
    OUTPUT.mkdir(parents=True, exist_ok=True)
    for key, data in shards.items():
        (OUTPUT / f'{key}.json').write_text(json.dumps(data, sort_keys=True, indent=2) + '\n')
    print(f'decoded={decoded} generated={sum(map(len, shards.values()))}')


if __name__ == '__main__':
    main()
