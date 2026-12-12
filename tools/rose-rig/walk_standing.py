#!/usr/bin/env python3
"""Build Rose's standing walk from the same body and rounded limbs as her dance."""
import sys
from pathlib import Path

import numpy as np
from build import PACK, SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, warp
from drawing import paint
from limbs import arm, leg, relaxed_hand, sandal, sleeve, yoke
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
    # Sink into contact, rise as the free foot passes, twist against the hips.
    bob = 4*np.cos(2*phase-.55)
    pelvis = affine(PELVIS, .042*sway, (3+14*sway, bob))
    chest = pelvis @ affine(CHEST, -.073*sway, (3-6*sway, 0))
    head = chest @ affine(NECK, .038*np.sin(phase-.6), (5, 4))
    return pelvis, chest, head


def foot_roll(phase, sign):
    # In screen space the toe points right. Rotate off the heel onto the toe.
    reach = sign*np.cos(phase)
    return -.31*reach**3


def gait(i):
    phase = i*np.pi/8
    pelvis, chest, _ = transforms(phase)
    joints = {}
    for side, sign in enumerate((-1, 1)):
        reach = sign*np.cos(phase)
        passing = max(0., -sign*np.sin(phase))
        hip = point(pelvis, HIP_TARGETS[side])
        roll = foot_roll(phase, sign)
        ankle = np.array([256 + sign*48 + 18*reach, 475 - 23*passing**2 - 5*abs(roll) + 2*max(0., reach)**3])
        knee = (hip+ankle)*.5 + [sign*3+8*passing, -3*passing]
        shoulder = point(chest, SHOULDERS[side]) + [0, -3*sign]
        # The far hand recedes outside the skirt as the near hand reaches forward.
        angle = sign*.19 - .34*reach - .24
        lower = sign*.13 - .53*reach + .36
        elbow = shoulder + 41*np.array([np.sin(angle), np.cos(angle)])
        axis = np.array([np.sin(lower), np.cos(lower)])
        wrist = elbow + 33*axis
        grip = wrist + 15*axis
        for name, xy in zip(('hip', 'knee', 'ankle', 'shoulder', 'elbow', 'wrist', 'grip'),
                            (hip, knee, ankle, shoulder, elbow, wrist, grip), strict=True):
            joints[f'{name} {side}'] = xy
    return joints


def draw_frames():
    body = Dancer(walking=True)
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
            roll = foot_roll(phase, sign)
            paint(canvas, sandal(), affine((0, 0), roll, ankle) @ np.array([[-.94*sign, .19, 0], [0, 1, 0], [0, 0, 1]]))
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
            paint(canvas, sleeve(), affine((0, 0), -.2*direction[0]/45, shoulder) @ np.diag([1-2*side, 1, 1]))
            curl = np.arctan2(wrist[0]-grip[0], grip[1]-wrist[1])
            paint(canvas, relaxed_hand(), affine((0, 0), curl, grip) @ np.diag([-sign, 1, 1]))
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
