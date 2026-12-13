#!/usr/bin/env python3
"""Import the owner's four-by-four Rose sheets; never redraw a pose."""
import json
import logging
import sys
from pathlib import Path

import check
import cv2
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt

RAW = Path(__file__).parent / 'source/chatgpt'
DEFAULT_WALK = 'walk'
WALKS = ['walk', 'walk-1', 'walk-2', 'walk-3', 'walk-4']


def split(sheet):
    alpha = sheet[..., 3]
    count, labels, stats, centers = cv2.connectedComponentsWithStats((alpha >= 8).astype(np.uint8))
    peaks = np.zeros(count, np.uint8)
    np.maximum.at(peaks, labels, alpha)
    cells = [[] for _ in range(16)]
    h, w = alpha.shape
    for i in range(1, count):
        if peaks[i] < 24:  # Detached fog; real strands and sparks have a solid centre.
            continue
        x, y = centers[i] * [4/w, 4/h]
        if min(abs(x-round(x)), abs(y-round(y))) < .02:
            raise ValueError(f'ambiguous component at grid position {x:.2f},{y:.2f}')
        cells[int(y)*4+int(x)].append(i)
    frames = []
    for number, ids in enumerate(cells, 1):
        x, y, dx, dy, area = stats[ids].T
        if np.count_nonzero(area > w*h/160) != 1 or dx.max() > w*.30 or dy.max() > h*.30:
            raise ValueError(f'cell {number}: missing or ambiguous figure')
        box = np.s_[y.min():(y+dy).max(), x.min():(x+dx).max()]
        frame = sheet[box].copy()
        frame[~np.isin(labels[box], ids)] = 0
        frames.append(frame)
    return frames


def read(name):
    with Image.open(RAW / f'{name}.webp') as image:
        sheet = np.array(image)
    if name == 'walk-1':
        # A bridge of alpha 12 connects the sole in cell 4 to the glasses in 8.
        sheet[311, 941:] = 0
    return split(sheet)


def idle_frame():
    layers = json.loads((check.PACK / 'manifest.json').read_text())['motion']['rig']['layers']
    images = {}
    for layer in layers:
        name = layer['id']
        with Image.open(check.PACK / layer['asset']) as image:
            images['eyes-open' if name == 'eyes' else name] = np.array(image)
    return Image.fromarray(check.render(layers, images)[0]).resize((256, 256), Image.Resampling.LANCZOS)


def palette(frame):
    # Compare interior peach, ivory and brown, excluding the red/gold of the prop.
    rgb = frame[frame[..., 3] >= 245, :3].astype(int)
    r, g, b = rgb.T
    skin = (r > 230) & (g > 175) & (r-g >= 26) & (g-b < 24)
    dress = (r > 235) & (r-g < 21) & (g-b < 15)
    hair = (r > 45) & (r < 110) & (r-g > 10) & (r-g < 42) & (abs(g-b) < 12)
    return np.array([np.median(rgb[part], axis=0) for part in (skin, dress, hair)])


def clean(frame, target, label):
    drift = palette(frame) - target
    shift = np.clip(np.rint(np.median(drift, axis=0)), -6, 6).astype(int)
    logging.info(f'{label}: skin/dress/hair RGB deltas {drift.round(1).tolist()}, subtract {shift.tolist()}')
    frame[..., :3] = np.clip(frame[..., :3].astype(int)-shift, 0, 255)
    alpha = frame[..., 3]
    # Decontaminate the outer antialias band without replacing fine detached strands.
    indices = np.asarray(distance_transform_edt(alpha < 200, return_distances=False, return_indices=True))
    edge = (alpha > 0) & (alpha < 200) & (cv2.dilate(alpha, np.ones((3, 3), np.uint8)) >= 200)
    frame[edge, :3] = frame[tuple(indices[:, edge])][:, :3]


def lion_scale(number):
    # Lower the seated eye line as far as the 3% head-width tolerance allows.
    seated, dance = 1.229, 242 / 216
    # Lead by a quarter frame so rounding widths at 5→6 still keeps zoom below 2%.
    t = max(0, min(1, (number-1.75)/8.25, (62-number)/8))
    return seated + (dance-seated) * t*t*(3-2*t)


def normalize(frames, name, placements=None):
    walk = name != 'lion'
    source = check.SOURCE.with_name('dsh-whale-state-work-meeting.webp') if walk else check.SOURCE
    with Image.open(source) as image:
        target = palette(np.asarray(image))
    if walk:
        scale = min(242 / np.median([len(f) for f in frames]), 252 / max(map(len, frames)))
        scales = [scale] * len(frames)
    else:
        scales = [lion_scale(number) for number in range(2, 63)]
    output = []
    for number, (frame, scale) in enumerate(zip(frames, scales, strict=True), 1 if walk else 2):
        logging.info(f'{name} {number}: scale {scale:.5f}')
        clean(frame, target, f'{name} {number}')
        h, w = frame.shape[:2]
        # The upper head is insensitive to trailing hair. For the dance, lock the
        # sandals rather than the head so the painted sway survives registration.
        strip = frame[h//5:2*h//5] if walk else frame[-4:]
        xs = np.where(strip[..., 3] >= 128)[1]
        center = np.mean(np.percentile(xs, [5, 95]))
        size = round(w*scale), round(h*scale)
        resized = Image.fromarray(frame).resize(size, Image.Resampling.LANCZOS)
        rgba = np.array(resized)
        rgba[rgba[..., 3] < 8] = 0
        # Register the sole, not a stray resampling speck below it.
        alpha = rgba[..., 3]
        last = min(np.nonzero(alpha)[0].max(), np.nonzero(alpha >= 128)[0].max()+1)
        rgba = rgba[:last+1]
        # Resampling can reintroduce a white fringe where fur meets the outline.
        halo = check.halo_pixels(rgba)
        if halo.any():
            ink = cv2.erode(np.where(rgba[..., 3:] >= 200, rgba[..., :3], 255), np.ones((3, 3), np.uint8))
            rgba[halo, :3] = ink[halo]
        x = round(128-center*scale)
        y = 254-len(rgba) - (10 if not walk and number == 31 else 0)
        assert x >= 2 and x + size[0] <= 254 and y >= 2, (name, number, x, y, size)
        if placements is not None:
            placements[number] = (x, y, size)
        cell = Image.new('RGBA', (256, 256))
        cell.paste(Image.fromarray(rgba), (x, y))
        output.append(cell)
    return output


def lion_frames(idle, placements=None):
    frames = [f for i in range(1, 5) for f in read(f'lion-{i}')]
    # Frames 1, 63, 64 are the seated reference with a baked white sticker backing.
    return [idle, *normalize(frames[1:-2], 'lion', placements), idle, idle]


def save_sheet(frames, path):
    columns = 4 if len(frames) == 16 else 8
    side = 256 * columns
    sheet = Image.new('RGBA', (side, side))
    for index, frame in enumerate(frames):
        sheet.paste(frame, (256*(index % columns), 256*(index // columns)))
    sheet.save(path, lossless=True, method=6)
    return sheet


def backdrop(frame, color):
    image = Image.new('RGB', frame.size, color)
    image.paste(frame, mask=frame)
    return image


def gif(frames, color, duration, path):
    images = [backdrop(f, color) for f in frames]
    # GIF timestamps are in centiseconds. Round cumulative times, not each frame.
    times = np.rint(np.arange(len(frames)+1)*duration/10).astype(int)*10
    images[0].save(path, save_all=True, append_images=images[1:], duration=np.diff(times).tolist(), loop=0)


def walk_metrics(frames):
    mask = np.stack([np.asarray(f)[..., 3] >= 200 for f in frames])
    following = np.roll(mask, -1, axis=0)
    delta = 1 - (mask & following).sum((1, 2)) / (mask | following).sum((1, 2))
    contacts = np.array([np.nonzero(f[246:])[1].mean() for f in mask])
    travel = np.abs(contacts - np.roll(contacts, -1))
    return f'1-IoU mean/max/seam {delta.mean():.3f}/{delta.max():.3f}/{delta[-1]:.3f}; contact mean/seam {travel.mean():.1f}/{travel[-1]:.1f} px'


def main(output):
    output.mkdir(parents=True, exist_ok=True)
    dark, light = '#302933', '#f7f6f2'
    strips = Image.new('RGB', (100+16*128, 128*len(WALKS)), dark)
    walk = normalize(read(DEFAULT_WALK), DEFAULT_WALK)
    for row, name in enumerate(WALKS):
        frames = walk if name == DEFAULT_WALK else normalize(read(name), name)
        print(f'{name}: {walk_metrics(frames)}')
        gif(frames, dark, 60, output / f'task-18-walk-{name}.gif')
        ImageDraw.Draw(strips).text((12, 128*row+56), name, fill='white')
        for i, frame in enumerate(frames):
            strips.paste(backdrop(frame, dark).resize((128, 128)), (100+128*i, 128*row))
    strips.save(output / 'task-18-walk-candidates.png')
    lion = lion_frames(idle_frame())
    for label, clip, frames, ms in [('walk', 'walk', walk, 60), ('lion', 'lion-dance', lion, 83)]:
        sheet = save_sheet(frames, check.PACK / f'assets/clips/{clip}.webp')
        backdrop(sheet, dark).save(output / f'task-18-{label}-frames.png')
        for suffix, color in [('dark', dark), ('light', light)]:
            gif(frames, color, ms, output / f'task-18-{label}-{suffix}.gif')
    edges = Image.new('RGB', (4*128, 2*128))
    crops = [walk[0].crop((28, 72, 156, 200)), walk[8].crop((66, 128, 194, 256)),
             lion[16].crop((32, 0, 160, 128)), lion[46].crop((118, 92, 246, 220))]
    for i, crop in enumerate(crops):
        for j, color in enumerate((dark, light)):
            edges.paste(backdrop(crop, color), (128*i, 128*j))
    edges.resize((1536, 768), Image.Resampling.NEAREST).save(output / 'task-18-edges-3x.png')


if __name__ == '__main__':
    logging.basicConfig(level=logging.INFO, format='%(message)s')
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else check.CAPTURES)
