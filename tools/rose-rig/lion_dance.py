#!/usr/bin/env python3
"""Stage Rose's gentle lion dance on a textured 2D skeleton."""
import argparse
import json
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, halo_pixels, premultiplied, render, warp
from drawing import Drawing, paint
from limbs import arm, hand, leg, sandal, sleeve, yoke
from lion_head import GRIPS, cloth, lion
from mesh_rig import Mesh, affine, joint_weights, point, segment, smooth, spring
from PIL import Image, ImageDraw
from scipy.interpolate import PchipInterpolator
from walk_arms import clean_cheeks, upper_body
from walk_standing import SKIRT, STRETCH, cut, load, over, rgba

FRAME = 256
FPS = 12
COLUMNS = 8
FRAMES = 60
# 1000/12 ms; rounded at each GIF boundary to preserve the total runtime.
DURATIONS = np.diff(np.rint(np.arange(FRAMES + 1) * (1000 / FPS))).astype(int).tolist()
BASELINE = 253
INK = '#693d38'
GOLD = '#f7bd6b'


@lru_cache(maxsize=1)
def neck_fill():
    d = Drawing((-23, -9, 23, 35))
    d.ellipse((-19, -6, 20, 30), '#f2c5af')
    d.ellipse((-17, -5, 14, 26), '#fad7c5')
    return d.texture()


def idle_frame():
    layers = json.loads((PACK / 'manifest.json').read_text())['motion']['rig']['layers']
    images = {layer['id'] if layer['id'] != 'eyes' else 'eyes-open': load(PACK / layer['asset']) for layer in layers}
    return Image.fromarray(render(layers, images)[0]).resize((FRAME, FRAME), Image.Resampling.LANCZOS)


# Rig coordinates at 2× output resolution. The donor arm is initially hanging.
PELVIS = (255, 345)
CHEST = (258, 289)
NECK = (268, 265)
SHOULDERS = np.array([(209, 286), (309, 286)])
HIP_TARGETS = np.array([(225, 395), (280, 395)])
BACK = np.array([[.86, .012, 33], [0, .86, 4]])
DRESS = np.array([[.91, .016, 13], [0, .93, 20]])


def solid(vertices):
    return np.ones((len(vertices), 1))


def root_and_chains(vertices, centers, cutoff, halfband, spread):
    """Blend a pinned root into neighboring trailing chains, not cut strips."""
    x, y = vertices.T
    chains = np.maximum(0., 1 - np.abs(x[:, None] - centers) / spread)
    total = chains.sum(axis=1, keepdims=True)
    chains /= np.maximum(total, 1e-9)
    amount = smooth((y - cutoff) / halfband)[:, None] * (total > 0)
    return np.column_stack((1 - amount, chains * amount))


class Dancer:
    def __init__(self):
        stretch = load(STRETCH)
        head, face_edge = clean_cheeks(load(PACK / 'assets/rig/head.webp'))
        head = over(head, premultiplied(load(PACK / 'assets/rig/eyes-open.webp')))
        # Clear the hidden old hand underpaint between the hair locks.
        yy, xx = np.indices(SIZE)
        throat = (yy > 309) & (xx >= 220 + .16 * (yy - 309)) & (xx <= 315 - .08 * (yy - 309))
        head[throat] = 0
        self.hair = Mesh(warp(head, BACK), lambda xy: root_and_chains(xy, [111, 178, 345, 408], 242, 92, 73))
        self.face_edge = warp(face_edge, BACK)
        torso, _ = upper_body(stretch)
        self.torso = Mesh(warp(torso, BACK), lambda xy: joint_weights(xy[:, 1], [307], 22)[:, ::-1])
        skirt = cut(stretch, SKIRT)
        skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
        self.skirt = Mesh(warp(skirt, DRESS), lambda xy: root_and_chains(xy, [157, 219, 281, 343], 325, 57, 68))


# Frame, crouch, prop centre, scale and tilt; hand and elbow arcs in stage space.
# The right fist retrieves the folded lion at the hip; the left catches the free rail.
PULL = np.array([
    (3, 1., 310, 342, 0., 1.3, 222, 298, 194, 359, 323, 296, 343, 358),
    (5, .83, 317, 346, 0., 1.3, 182, 307, 172, 359, 322, 327, 359, 354),
    (7, .59, 350, 329, .15, 1.1, 145, 337, 181, 357, 342, 369, 375, 335),
    (9, .32, 385, 289, .30, .79, 139, 374, 179, 330, 387, 360, 368, 310),
    (11, .15, 369, 251, .405, .5, 173, 337, 145, 314, 405, 342, 348, 313),
    (13, .19, 314, 216, .51, .26, 189, 296, 154, 330, 385, 313, 347, 319),
    (15, .31, 265, 192, .565, .08, 155, 270, 144, 316, 365, 285, 337, 323),
    (17, .20, 247, 150, .575, -.05, 141, 230, 154, 271, 354, 230, 371, 271),
    (20, 0., 251, 97, .56, -.065, 149, 189, 156, 242, 360, 176, 363, 242),
    (22, .065, 256, 105, .56, 0., 152, 191, 156, 244, 360, 191, 371, 249),
])
PULL_PATH = PchipInterpolator(PULL[:, 0], PULL[:, 1:])


@dataclass
class Pose:
    centre: np.ndarray
    size: float
    tilt: float
    left: np.ndarray
    right: np.ndarray
    elbows: tuple
    crouch: float
    sway: float
    hop: float
    mouth: float
    blink: float

    def prop(self):
        return affine((0, 0), self.tilt, self.centre) @ np.diag([self.size, self.size, 1])


def smoothstep(time, a, b):
    return float(smooth((time - a) / (b - a)))


def hop_height(time):
    return max(0., *(1 - ((time - peak) / .14)**2 for peak in (2.42, 3.42)))


def stage(time):
    frame = time * FPS
    t = np.clip(min(frame, FRAMES-1-frame), 3, 22)
    crouch, px, py, size, tilt, lx, ly, ex, ey, rx, ry, fx, fy = PULL_PATH(t)
    phase = (frame-21) * np.pi / 10
    envelope = smoothstep(frame, 19, 23) * (1 - smoothstep(frame, 39, 42))
    sway = np.sin(phase)*envelope
    hop = hop_height(time)
    shake = smoothstep(frame, 40, 42)*(1-smoothstep(frame, 43, 46))*np.sin((frame-41)*1.47)
    px += 17*sway + 10*shake
    py += 7*np.sin(2*phase)*envelope + 6*smoothstep(frame, 36, 38)*(1-smoothstep(frame, 39, 41)) - 3*hop
    tilt += -.155*sway + .065*np.sin(2*phase)*envelope + .13*shake
    mouth = .4 + .38*np.sin(phase+.9)*envelope + .18*hop + .18*shake
    blink = 1-smoothstep(abs(frame-35), 0, 2.3)
    pose = Pose(np.array([px, py]), size, tilt, np.array([lx, ly]), np.array([rx, ry]),
                (np.array([ex, ey]), np.array([fx, fy])), crouch, sway, hop, mouth, blink)
    for i, (grip, start) in enumerate(((pose.left, 11), (pose.right, 5))):
        grip += (point(pose.prop(), GRIPS[i]) - grip) * smoothstep(t, start, start+3)
        pose.elbows[i][:] += [20*sway, (grip[1]-191)*.35*envelope-6*hop]
    return pose


PUFF_SCALE = {2: .37, 3: 1., 4: .50, 56: .46, 57: 1., 58: .30}
TRANSITION_HOP = {4: 3, 56: 2}


@lru_cache(maxsize=6)
def poof(index):
    canvas = np.zeros((FRAME, FRAME, 4), dtype=np.float32)
    scale = PUFF_SCALE.get(index)
    if scale is None:
        return canvas
    d = Drawing((57, 167, 200, 254))
    # Five overlapping cel shapes, with flatter undersides so the feet stay grounded.
    for x, y, rx, ry in ((89, 221, 23, 19), (164, 221, 24, 20),
                         (109, 210, 26, 23), (147, 207, 26, 24)):
        d.ellipse((x - rx, y - ry, x + rx, y + ry), '#f1cabb', INK, 1.35)
        d.ellipse((x - rx + 2, y - ry + 1.5, x + rx - 2, y + ry - 5), '#fff5de')
    d.path((82, 224), [((82, 214), (91, 207), (104, 209)),
                       ((110, 197), (135, 196), (143, 207)),
                       ((161, 203), (176, 214), (175, 229)),
                       ((174, 249), (154, 252), (130, 253)),
                       ((108, 253), (79, 246), (82, 224))], '#f1cabb', INK, 1.35)
    d.path((84, 223), [((87, 214), (95, 209), (105, 211)),
                       ((112, 199), (134, 199), (142, 209)),
                       ((158, 205), (172, 215), (172, 228)),
                       ((170, 242), (153, 247), (128, 248)),
                       ((107, 248), (83, 240), (84, 223))], '#fff5de')
    for x, y, size, color in ((74, 192, 7, GOLD), (96, 181, 5, '#f6a4ab'),
                              (160, 180, 6, GOLD), (185, 194, 8, '#f6a4ab')):
        d.path((x - size, y), [((x - 2, y - 1), (x - 1, y - 2), (x, y - size)),
                              ((x + 1, y - 2), (x + 2, y - 1), (x + size, y)),
                              ((x + 2, y + 1), (x + 1, y + 2), (x, y + size)),
                              ((x - 1, y + 2), (x - 2, y + 1), (x - size, y))], color, INK, 1)
    pivot = np.array([128., 238.])
    dimensions = (round(d.image.width * scale / 4), round(d.image.height * scale / 4))
    ink = d.image.resize(dimensions, Image.Resampling.LANCZOS)
    origin = np.rint(pivot + (d.origin - pivot) * scale - [0, TRANSITION_HOP.get(index, 0)]).astype(int)
    paint(canvas, (premultiplied(np.asarray(ink)), origin), np.eye(3))
    return canvas


def finish_frame(frame, index):
    if index in PUFF_SCALE:
        frame = rgba(over(premultiplied(np.asarray(frame)), poof(index)))
    return clean_fringe(frame)


def bridge_vertices(vertices, rise, body=False):
    """Drive the approved seated layers toward the standing rig's first crouch."""
    x, y = vertices.T
    xx = x.astype(float)
    yy = y + rise * 3.2 * np.sin(np.pi * np.clip(y / 176, 0, 1))
    if body:
        legs = smooth((y - 178) / 45)
        center = np.exp(-((x - 128) / 43)**4)
        xx += rise * legs * center * 12 * np.tanh((x - 128) / 11)
        # Pin the sandal sole and leave the toes rigid while the knee shortens.
        yy += rise * 12 * center * smooth((y - 167) / 30) * (1 - smooth((y - 201) / 29))
        for side, hx, hy in ((-1, 110, 146), (1, 156, 150)):
            hand = np.exp(-((x - hx) / 14)**4 - ((y - hy) / 22)**4)
            yy += rise * 16 * hand
            xx += rise * 5 * side * hand
    return np.column_stack((xx, yy))


def seated_meshes():
    head, _ = clean_cheeks(load(PACK / 'assets/rig/head.webp'))
    head = over(head, premultiplied(load(PACK / 'assets/rig/eyes-open.webp')))
    body = load(PACK / 'assets/rig/body.webp')
    return tuple(Mesh(premultiplied(np.asarray(image.resize((FRAME, FRAME), Image.Resampling.LANCZOS))), solid, pitch=4)
                 for image in (rgba(head), Image.fromarray(body)))


def clean_fringe(frame):
    # Repair pale donor fringe RGB without changing coverage.
    pixels = np.array(frame)
    rgb = pixels[..., :3]
    foreground = pixels[..., 3] >= 200
    for y, x in zip(*np.nonzero(halo_pixels(pixels)), strict=True):
        patch = rgb[y - 1:y + 2, x - 1:x + 2][foreground[y - 1:y + 2, x - 1:x + 2]]
        rgb[y, x] = patch[np.argmin(patch.min(axis=1))]
    return Image.fromarray(pixels)


def arm_face_overlap(arm, face):
    return int(np.count_nonzero((arm >= .50) & (face != 0)))


def pose_frames():
    dancer = Dancer()
    idle = idle_frame()
    seated_head, seated_body = seated_meshes()
    values = np.zeros(6)
    speeds = np.zeros(6)
    poses = []
    for tick in range(FRAMES * 2 - 1):
        pose = stage(tick / (2 * FPS))
        sway, hop, crouch = pose.sway, pose.hop, pose.crouch
        x = 24*sway + 6*crouch
        goals = np.array([-.013*x, -.020*x, -.012*x, -.95*pose.tilt+.19*hop,
                          -.89*pose.tilt, -.66*pose.tilt])
        for i, frequency in enumerate((17, 12, 12, 19, 13, 11)):
            values[i], speeds[i] = spring(values[i], speeds[i], goals[i], frequency, .64, 1 / (2 * FPS))
        if tick % 2:
            continue
        index = tick // 2
        if index in (0, FRAMES - 1):
            poses.append((idle, {}, None))
            continue
        if index in (1, 2, FRAMES - 3, FRAMES - 2):
            rise = {1: .38, 2: 1., FRAMES - 3: 1., FRAMES - 2: .45}[index]
            canvas = np.zeros((FRAME, FRAME, 4), dtype=np.float32)
            seated_head.draw_vertices(canvas, bridge_vertices(seated_head.vertices, rise))
            seated_body.draw_vertices(canvas, bridge_vertices(seated_body.vertices, rise, body=True))
            cores = {'bodice': (130, 176), 'skirt': (86, 215), 'knee 0': (115, 211),
                     'knee 1': (144, 210), 'grip 0': (110, 147), 'grip 1': (155, 151)}
            xy = bridge_vertices(np.array(list(cores.values())), rise, body=True)
            joints = dict(zip(cores, xy, strict=True))
            joints['cheek'] = bridge_vertices(np.array([[133, 126]]), rise)[0]
            poses.append((finish_frame(rgba(canvas), index), joints, None))
            continue
        pelvis = affine(PELVIS, -.105*sway, (x, 38*crouch - 10*hop + 7*sway**2))
        chest = pelvis @ affine(CHEST, .065*sway, (-6*sway, 13*crouch - 4*sway**2))
        head = chest @ affine(NECK, .089*sway, (7*crouch, 6-24*crouch))
        head = head @ affine((0, 0), offset=NECK) @ np.diag([1+.13*crouch, 1+.13*crouch, 1]) @ affine(NECK, offset=-np.array(NECK))
        transition_hop = TRANSITION_HOP.get(index, 0)
        chest[1, 2] -= transition_hop
        head[1, 2] -= 1.5*transition_hop
        joints = {}
        canvas = np.zeros((*SIZE, 4), dtype=np.float32)
        prop = pose.prop()
        if pose.size:
            unfurl = smoothstep(pose.size, .32, .57)
            train = affine((120, 17), values[5]*unfurl) @ np.diag([.4+.54*unfurl, .28+.72*unfurl, 1])
            paint(canvas, cloth(), prop @ train)
        curls = [head @ affine((hx, hy), values[i % 2] * (1. if i < 2 else .84))
                 for i, (hx, hy) in enumerate(((136, 248), (176, 254), (345, 252), (381, 242)))]
        dancer.hair.draw(canvas, [head, *curls])
        for side, sign in enumerate((-1, 1)):
            hip = point(pelvis, HIP_TARGETS[side])
            lift = max(0., -sway*sign)
            ankle = np.array([253 + sign*(50-21*crouch), 476-10*hop-8*lift])
            knee = (hip+ankle)*.5 + [sign*(7 + 10*crouch + 5*lift), 0]
            canvas = over(canvas, leg(hip, knee, ankle))
            paint(canvas, sandal(), affine((0, 0), sign*(.13*hop+.12*lift), ankle) @ np.diag([-sign, 1, 1]))
            joints[f'hip {side}'] = hip
            joints[f'knee {side}'] = knee
            joints[f'ankle {side}'] = ankle
        skirt = [pelvis @ affine((x0, 337), values[2] * a + .04 * hop * (i - 1.5),
                                   ((x0 - 250) * .20 * crouch, (8 if i in (0, 3) else -4) * crouch))
                 for i, (x0, a) in enumerate(zip((157, 219, 281, 343), (.33, .29, .25, .38), strict=True))]
        dancer.skirt.draw(canvas, [pelvis, *skirt])
        chin = point(head, (267, 253))
        collar = point(chest, (260, 283))
        paint(canvas, neck_fill(), np.vstack((segment((0, 0), (0, 24), chin, collar), [0, 0, 1])))
        paint(canvas, yoke(), chest)
        dancer.torso.draw(canvas, [pelvis, chest])
        canvas = over(canvas, warp(dancer.face_edge, head))
        joints['cheek'] = point(head, (260, 229))
        joints['bodice'] = point(chest, (263, 295))
        joints['skirt'] = point(pelvis, (252, 365))
        arm_layer = np.zeros_like(canvas)
        for side, grip in enumerate((pose.left, pose.right)):
            shoulder = point(chest, SHOULDERS[side])
            elbow = pose.elbows[side]
            toward = elbow-grip
            wrist = grip+toward*(14/max(14., np.linalg.norm(toward)))
            arm_layer = over(arm_layer, arm(shoulder, elbow, wrist, grip))
            direction = elbow-shoulder
            paint(arm_layer, sleeve(), affine((0, 0), np.arctan2(-direction[0], direction[1]), shoulder))
            joints[f'shoulder {side}'] = shoulder
            joints[f'elbow {side}'] = elbow
            joints[f'wrist {side}'] = wrist
            joints[f'grip {side}'] = grip
        canvas = over(canvas, arm_layer)
        if pose.size:
            lion(canvas, prop, pose.mouth, pose.blink, values[3], values[4])
            if pose.size > .24:
                for name, xy in [('forehead', (0, -57)), ('face', (0, 20)), ('eye L', (-92, -5)), ('eye R', (92, -5))]:
                    joints['lion '+name] = point(prop, xy)
        for side, grip in enumerate((pose.left, pose.right)):
            angle = pose.tilt*smoothstep(pose.size, .08, .34) + (.3 if not side else -.3)*(1-smoothstep(pose.size, .34, .56))
            transform = affine((0, 0), angle, grip) @ np.diag([1-2*side, 1, 1])
            paint(canvas, hand(), transform)
            paint(arm_layer, hand(), transform)
        face_mask = None
        if 19 <= index <= 46:
            cheek_core = np.array([(201, 190), (223, 159), (293, 155), (325, 181), (327, 215),
                                   (309, 246), (277, 256), (233, 249), (208, 225)])
            polygon = np.rint(cheek_core @ head[:2, :2].T + head[:2, 2]).astype(np.int32)
            face_mask = np.zeros(SIZE, dtype=np.uint8)
            cv2.fillConvexPoly(face_mask, polygon, 1)
        frame = rgba(canvas).resize((FRAME, FRAME), Image.Resampling.LANCZOS)
        box = frame.getchannel('A').getbbox()
        assert box is not None
        dy = BASELINE - box[3] + 1 - round(hop * 5) - transition_hop
        planted = Image.new('RGBA', frame.size)
        planted.paste(frame, (0, dy))
        poses.append((finish_frame(planted, index), {name: xy * .5 + [0, dy] for name, xy in joints.items()},
                      arm_face_overlap(arm_layer[..., 3], face_mask) if face_mask is not None else None))
    return poses


def previews(output, frames, joints, sheet):
    light, dark = '#f4e7e4', '#39323b'
    plate = Image.new('RGBA', sheet.size, light)
    plate.alpha_composite(sheet)
    plate.save(output / 'task-17-lion-frames.png')
    ticks = np.rint(np.arange(FRAMES + 1) * (100 / FPS)).astype(int) * 10
    for name, background in [('light', light), ('dark', dark)]:
        images = [Image.alpha_composite(Image.new('RGBA', frame.size, background), frame).convert('RGB') for frame in frames]
        images[0].save(output / f'task-17-lion-{name}.gif', save_all=True, append_images=images[1:],
                       duration=np.diff(ticks).tolist(), loop=0, disposal=2)
    sample = (8, 11, 16, 26, 32, 50)
    atlas = Image.new('RGBA', (192 * len(sample), 142 * 6), dark)
    for col, index in enumerate(sample):
        for row, name in enumerate(('shoulder 1', 'elbow 1', 'wrist 1', 'hip 0', 'knee 1', 'ankle 0')):
            x, y = np.rint(joints[index][name]).astype(int)
            crop = frames[index].crop((x - 32, y - 21, x + 32, y + 21)).resize((192, 126), Image.Resampling.NEAREST)
            atlas.alpha_composite(crop, (192 * col, 142 * row))
            ImageDraw.Draw(atlas).text((192 * col + 4, 142 * row + 126), f'{name}, frame {index}', fill=light)
    atlas.save(output / 'task-17-joints-3x.png')
    faces = Image.new('RGBA', (3*512, 360), light)
    for i, (mouth, blink) in enumerate(((0., 0.), (1., 0.), (.4, 1.))):
        layer = np.zeros((*SIZE, 4), dtype=np.float32)
        lion(layer, affine((0, 0), offset=(256, 163)), mouth, blink, 0., 0.)
        faces.alpha_composite(rgba(layer), (512*i, 0))
    faces.save(output / 'task-17-lion-head.png')


def main(output, destination):
    poses = pose_frames()
    frames, joints, _ = zip(*poses, strict=True)
    sheet = Image.new('RGBA', (COLUMNS * FRAME, COLUMNS * FRAME))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % COLUMNS * FRAME, i // COLUMNS * FRAME))
    output.mkdir(parents=True, exist_ok=True)
    previews(output, frames, joints, sheet)
    sheet.save(destination, lossless=True, method=6)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=CAPTURES)
    parser.add_argument('--sheet', type=Path, default=PACK / 'assets/clips/lion-dance.webp')
    args = parser.parse_args()
    main(args.output, args.sheet)
