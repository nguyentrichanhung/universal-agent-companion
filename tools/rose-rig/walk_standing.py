#!/usr/bin/env python3
"""Build Rose's standing walk from the same body and rounded limbs as her dance."""
import sys
from pathlib import Path

import numpy as np
from build import PACK, SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, warp
from drawing import paint
from limbs import arm, hand, leg, sandal, sleeve, yoke
from mesh_rig import affine, point
from PIL import Image, ImageOps
from standing import (
    CHEST,
    HIP_TARGETS,
    NECK,
    PELVIS,
    SHOULDERS,
    Dancer,
    clean_fringe,
    joint_preview,
    neck_fill,
    over,
    rgba,
)


def transforms(phase):
    sway = np.sin(phase)
    bob = 3*np.sin(2*phase + .5)
    pelvis = affine(PELVIS, .038*sway, (6*sway, bob))
    chest = pelvis @ affine(CHEST, -.065*sway, (-3*sway, 0))
    head = chest @ affine(NECK, .037*np.sin(phase-.6), (0, 4))
    return pelvis, chest, head


def gait(i):
    phase = i*np.pi/8
    pelvis, chest, _ = transforms(phase)
    joints = {}
    for side, sign in enumerate((-1, 1)):
        swing = sign*np.sin(phase)
        passing = max(0., -swing)
        hip = point(pelvis, HIP_TARGETS[side])
        # The load-bearing sandal is fixed; only the free toe describes an arc.
        ankle = np.array([255 + sign*41 - 18*passing*np.cos(phase)*(-sign), 475 - 23*passing**2])
        knee = (hip+ankle)*.5 + [sign*(3+8*passing)+2*passing, -2*passing]
        shoulder = point(chest, SHOULDERS[side])
        angle = .46-.36*swing
        lower = .24-.64*swing
        elbow = shoulder + [sign*41*np.sin(angle), 41*np.cos(angle)]
        axis = np.array([sign*np.sin(lower), np.cos(lower)])
        wrist = elbow + 33*axis
        grip = wrist + 16*axis
        for name, xy in zip(('hip', 'knee', 'ankle', 'shoulder', 'elbow', 'wrist', 'grip'),
                            (hip, knee, ankle, shoulder, elbow, wrist, grip), strict=True):
            joints[f'{name} {side}'] = xy
    return joints


def draw_frames():
    body = Dancer()
    frames = []
    for i in range(16):
        phase = i*np.pi/8
        pelvis, chest, head = transforms(phase)
        joints = gait(i)
        canvas = np.zeros((*SIZE, 4), dtype=np.float32)
        trail = np.sin(phase-.7)
        curls = [head @ affine((x, 250), -.069*trail) for x in (136, 176, 345, 381)]
        body.hair.draw(canvas, [head, *curls])
        for side, sign in enumerate((-1, 1)):
            hip, knee, ankle = (joints[f'{name} {side}'] for name in ('hip', 'knee', 'ankle'))
            canvas = over(canvas, leg(hip, knee, ankle))
            roll = -.33*sign*max(0., -sign*np.sin(phase))*np.cos(phase+.42)
            paint(canvas, sandal(), affine((0, 0), roll, ankle) @ np.diag([-sign, 1, 1]))
        skirt = [pelvis @ affine((x, 337), -.055*trail) for x in (157, 219, 281, 343)]
        body.skirt.draw(canvas, [pelvis, *skirt])
        paint(canvas, neck_fill(), head @ affine((0, 0), offset=(267, 253)))
        paint(canvas, yoke(), chest)
        body.torso.draw(canvas, [pelvis, chest])
        canvas = over(canvas, warp(body.face_edge, head))
        for side, sign in enumerate((-1, 1)):
            shoulder, elbow, wrist, grip = (joints[f'{name} {side}'] for name in ('shoulder', 'elbow', 'wrist', 'grip'))
            layer = arm(shoulder, elbow, wrist, grip)
            canvas = over(canvas, layer)
            direction = elbow-shoulder
            paint(canvas, sleeve(), affine((0, 0), np.arctan2(-direction[0], direction[1]), shoulder))
            curl = np.arctan2(wrist[0]-grip[0], grip[1]-wrist[1])
            paint(canvas, hand(), affine((0, 0), curl, grip) @ np.diag([sign, -1, 1]))
        frame = rgba(canvas).resize((256, 256), Image.Resampling.LANCZOS)
        box = frame.getchannel('A').getbbox()
        assert box is not None
        planted = Image.new('RGBA', frame.size)
        dy = 254-box[3]
        planted.paste(frame, (0, dy))
        frames.append((clean_fringe(planted), {name: xy*.5+[0, dy] for name, xy in joints.items()}))
    return frames


def previews(sheet, frames, joints, output):
    output.mkdir(parents=True, exist_ok=True)
    light, dark = '#f4e7e4', '#39323b'
    plate = Image.new('RGBA', sheet.size, light)
    plate.alpha_composite(sheet)
    plate.save(output / 'task-17-walk-frames.png')
    for name, background in (('light', light), ('dark', dark)):
        pairs = []
        for frame in frames:
            pair = Image.new('RGBA', (512, 256), background)
            pair.alpha_composite(frame)
            pair.alpha_composite(ImageOps.mirror(frame), (256, 0))
            pairs.append(pair.convert('RGB'))
        pairs[0].save(output / f'task-17-walk-{name}.gif', save_all=True, append_images=pairs[1:], duration=60, loop=0)
    joint_preview(frames, joints, (0, 2, 4, 8, 12, 14), output / 'task-17-walk-joints-3x.png')


def main(output):
    frames, joints = zip(*draw_frames(), strict=True)
    sheet = Image.new('RGBA', (1024, 1024))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % 4 * 256, i // 4 * 256))
    sheet.save(PACK / 'assets/clips/walk.webp', lossless=True, method=6)
    previews(sheet, frames, joints, output)


if __name__ == '__main__':
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
