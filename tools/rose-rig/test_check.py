"""Negative checks against both shipped Rose sheets."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check
import numpy as np
from limbs import arm, hand, relaxed_hand
from lion_dance import BASELINE, COLUMNS, FRAMES, idle_frame
from PIL import Image
from walk_standing import foot_roll, gait


class ClipDefectsTest(unittest.TestCase):
    def test_rejects_planted_defects(self):
        clips = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]
        for name, sandal_x in (("walk", 147), ("fidget", 143)):
            clip = clips[name]
            # Frame 8: the leg edge and hand/cheek seam have both pale and dark neighbours.
            rim = (145, 250) if name == "walk" else (139, 251)
            leg = (104, 223) if name == "walk" else (100, 239)
            halo = (255, 255, 255, 190)
            defects = ((sandal_x, 247, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (111, 221, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (*rim, "legs/sandals: light halo", halo),
                       (*leg, "legs/sandals: light halo", halo))
            if name == "walk":
                defects += ((118, 129, "cheeks/jaw: transparent hole", (0, 0, 0, 0)),
                            (116, 130, "cheeks/jaw: light halo", halo),
                            (110, 145, "left shoulder/arm: transparent hole", (0, 0, 0, 0)),
                            (103, 142, "left shoulder/arm: light halo", halo),
                            (156, 157, "right shoulder/arm: transparent hole", (0, 0, 0, 0)),
                            (159, 151, "right shoulder/arm: light halo", halo))
            else:
                defects += ((116, 140, "hands/cheeks: transparent hole", (0, 0, 0, 0)),
                            (116, 140, "hands/cheeks: light halo", halo))
            with Image.open(check.PACK / clip["sheet"]) as original:
                for x, y, error, pixel in defects:
                    with self.subTest(clip=name, x=x, y=y), tempfile.TemporaryDirectory() as tmp:
                        sheet = original.copy()
                        sheet.putpixel((x, y + 512), pixel)
                        sheet.save(Path(tmp) / "defect.webp", lossless=True)
                        expected = f"{name} frame 8 {error}"
                        with patch.object(check, "PACK", Path(tmp)), self.assertRaisesRegex(AssertionError, expected):
                            check.check_clip(name, {**clip, "sheet": "defect.webp"}, 253)

    def test_continuous_lion_pull_and_return(self):
        from lion_dance import FPS, stage

        for i in range(4, 57):
            before, after = [stage(j / FPS) for j in (i - 1, i)]
            for key in ('right', 'left', 'centre'):
                delta = np.linalg.norm(getattr(after, key) - getattr(before, key))
                self.assertLess(delta, 43, (i, key))  # 21.5 px in a 256 px cell
            self.assertLess(np.linalg.norm(after.elbows - before.elbows, axis=1).max(), 43, i)
            self.assertLess(abs(after.yaw - before.yaw), .32, i)

    def test_lion_rejects_wrong_grid_or_timing(self):
        idle = np.asarray(idle_frame())
        clip = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]["lion-dance"]
        for override, error in (({"columns": 9}, "grid"), ({"frames": 65}, "grid"),
                                ({"durations_ms": [20] * FRAMES}, "playback timing")):
            with self.subTest(override=override), self.assertRaisesRegex(AssertionError, error):
                check.check_lion({**clip, **override}, idle)
        with tempfile.TemporaryDirectory() as tmp:
            Image.new("RGBA", (1536, 1536)).save(Path(tmp) / "wrong.webp", lossless=True)
            with patch.object(check, "PACK", Path(tmp)), self.assertRaisesRegex(AssertionError, "wrong sheet format"):
                check.check_lion({**clip, "sheet": "wrong.webp"}, idle)

    def test_lion_rejects_art_and_motion_regressions(self):
        idle = np.asarray(idle_frame())
        reviews = check.lion_review_frames()
        clip = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]["lion-dance"]
        with Image.open(check.PACK / clip["sheet"]) as sheet:
            def frame(index):
                x, y = index % COLUMNS * 256, index // COLUMNS * 256
                return np.array(sheet.crop((x, y, x + 256, y + 256)))

            contact = frame(9)
            assert contact[BASELINE, :, 3].any()
            contact[BASELINE, :, 3] = 0
            with self.assertRaisesRegex(AssertionError, "planted baseline shifted"):
                check.check_lion_frame(contact, 9, idle, reviews[9])
            offscreen = frame(29)
            offscreen[0, 128] = (100, 50, 25, 255)
            with self.assertRaisesRegex(AssertionError, "horn lacks top clearance"):
                check.check_lion_frame(offscreen, 29, idle, reviews[29])
            offside = frame(29)
            offside[98, 0] = (100, 50, 25, 255)
            with self.assertRaisesRegex(AssertionError, "clipped side"):
                check.check_lion_frame(offside, 29, idle, reviews[29])
            landed = frame(29)
            landed[BASELINE, 110] = (100, 50, 25, 255)
            with self.assertRaisesRegex(AssertionError, "incorrect hop"):
                check.check_lion_frame(landed, 29, idle, reviews[29])
            endpoint = frame(0)
            endpoint[118, 135] = (100, 50, 25, 255)
            with self.assertRaisesRegex(AssertionError, "idle handoff mismatch"):
                check.check_lion_frame(endpoint, 0, idle, reviews[0])

            for label in ("lion face", "grip 1", "shoulder 1", "elbow 1", "wrist 1", "hip 0", "knee 1", "ankle 1"):
                with self.subTest(label=label):
                    broken = frame(21)
                    joints, _ = reviews[21]
                    x, y = np.rint(joints[label]).astype(int)
                    broken[y, x] = (0, 0, 0, 0)
                    with self.assertRaisesRegex(AssertionError, "transparent hole"):
                        check.check_lion_frame(broken, 21, idle, reviews[21])
            faded = frame(21)
            joints, _ = reviews[21]
            x, y = np.rint(joints["lion forehead"]).astype(int)
            faded[y, x] = (255, 255, 255, 190)
            with self.assertRaisesRegex(AssertionError, "light halo"):
                check.check_lion_frame(faded, 21, idle, reviews[21])
            knee = frame(9)
            x, y = np.rint(reviews[9][0]["knee 0"]).astype(int)
            knee[y, x - 2:x + 3] = (103, 61, 56, 255)
            with self.assertRaisesRegex(AssertionError, "joint seam"):
                check.check_lion_frame(knee, 9, idle, reviews[9])

    def test_lion_rejects_off_anchor_core_damage_even_in_reference(self):
        idle = np.asarray(idle_frame())
        joints, _ = check.lion_review_frames()[21]
        with Image.open(check.PACK / "assets/clips/lion-dance.webp") as sheet:
            x, y = 21 % COLUMNS * 256, 21 // COLUMNS * 256
            original = sheet.crop((x, y, x + 256, y + 256))
        for core, alpha, error in (("elbow 0", 0, "transparent hole"),
                                   ("bodice", 224, "semi-transparent core"),
                                   ("lion face", 224, "semi-transparent core")):
            with self.subTest(core=core):
                damaged = np.array(original)
                x, y = np.rint(joints[core]).astype(int)
                damaged[y, x + 1, 3] = alpha
                with patch("lion_dance.pose_frames", return_value=[(Image.fromarray(damaged), joints, None)]):
                    check.lion_review_frames.cache_clear()
                    try:
                        with self.assertRaisesRegex(AssertionError, error):
                            check.check_lion_frame(damaged, 21, idle, check.lion_review_frames()[0])
                    finally:
                        check.lion_review_frames.cache_clear()

    def test_lion_bridge_uses_distinct_opaque_poses(self):
        idle = np.asarray(idle_frame())
        previous = idle
        with Image.open(check.PACK / "assets/clips/lion-dance.webp") as sheet:
            for index in (1, 2, FRAMES - 3, FRAMES - 2):
                with self.subTest(index=index):
                    x, y = index % COLUMNS * 256, index // COLUMNS * 256
                    frame = np.array(sheet.crop((x, y, x + 256, y + 256)))
                    self.assertFalse(np.array_equal(frame, idle))
                    self.assertFalse(np.array_equal(frame, previous))
                    previous = frame.copy()
                    review = check.lion_review_frames()[index]
                    check.check_lion_frame(frame, index, idle, review)
                    cx, cy = np.rint(review[0]["cheek"]).astype(int)
                    frame[cy, cx, 3] = 224
                    with self.assertRaisesRegex(AssertionError, "semi-transparent core"):
                        check.check_lion_frame(frame, index, idle, review)

    def test_poof_only_exempts_its_antialiased_edge(self):
        cloud = np.array([[0, 120, 255]], dtype=np.uint8)
        alpha = np.array([[255, 224, 255]], dtype=np.uint8)
        core = np.ones_like(cloud, dtype=bool)
        check.check_lion_opacity(alpha, cloud, core, "test")
        for col, error in ((0, "semi-transparent core"), (2, "semi-transparent poof")):
            bad = alpha.copy()
            bad[0, col] = 224
            with self.subTest(col=col), self.assertRaisesRegex(AssertionError, error):
                check.check_lion_opacity(bad, cloud, core, "test")
        bad = alpha.copy()
        bad[0, 1] = 0
        with self.assertRaisesRegex(AssertionError, "transparent hole"):
            check.check_lion_opacity(bad, cloud, core, "test")

    def test_poof_peaks_at_each_donor_switch(self):
        from lion_dance import PUFF_SCALE, poof

        self.assertEqual(set(PUFF_SCALE), {2, 3, 4, 56, 57, 58})
        for before, peak, after in ((2, 3, 4), (56, 57, 58)):
            with self.subTest(peak=peak):
                sizes = [np.count_nonzero(poof(i)[..., 3] >= .98) for i in (before, peak, after)]
                self.assertGreater(sizes[1], 2 * max(sizes[0], sizes[2]))
                self.assertTrue(np.all(poof(peak)[224:248, 105:151, 3] >= .98))

    def test_lion_rejects_forearm_over_cheek(self):
        from lion_dance import arm_face_overlap

        face = np.zeros((64, 64), dtype=np.uint8)
        face[16:52, 21:44] = 1
        arm = np.zeros((64, 64), dtype=np.float32)
        arm[23:41, 44:48] = 1
        check.check_arm_clearance(arm_face_overlap(arm, face), "test")
        arm[32:36, 40:44] = 1
        with self.assertRaisesRegex(AssertionError, "arm overlaps face"):
            check.check_arm_clearance(arm_face_overlap(arm, face), "test")

    def test_lion_memory_is_separate_and_bounded(self):
        mib = 1024 ** 2
        check.check_decoded_budget(24 * mib, 16 * mib)
        for steady, transient, label in ((24 * mib + 1, 0, "steady"), (0, 16 * mib + 1, "transient")):
            with self.subTest(label=label), self.assertRaisesRegex(AssertionError, label):
                check.check_decoded_budget(steady, transient)

    def test_walk_keeps_legs_apart_and_swings_opposite_the_steps(self):
        poses = [gait(i) for i in range(16)]
        for i, joints in enumerate(poses):
            for name, width in [('hip', 40), ('knee', 36), ('ankle', 46)]:
                self.assertGreater(joints[f'{name} 1'][0] - joints[f'{name} 0'][0], width)
            for side in range(2):
                chain = [joints[f'{name} {side}'] for name in ('shoulder', 'elbow', 'wrist', 'grip')]
                np.testing.assert_allclose(np.linalg.norm(np.diff(chain, axis=0), axis=1), [41, 33, 15], rtol=.03)
            for name, xy in joints.items():
                self.assertLess(np.linalg.norm(xy - poses[i-1][name]), 22, (i, name))
        for i, side in ((0, 0), (8, 1)):
            push, passing, contact = poses[i], poses[i+4], poses[(i+8)%16]
            foot, hand = f'ankle {side}', f'grip {side}'
            self.assertGreater(foot_roll(i*np.pi/8, 2*side-1), .2)
            self.assertLess(foot_roll((i+8)*np.pi/8, 2*side-1), -.2)
            self.assertGreater(contact[foot][0] - push[foot][0], 32)
            self.assertGreater(push[hand][0] - contact[hand][0], 40)
            self.assertLess(push[foot][0], passing[foot][0])
            self.assertLess(passing[foot][0], contact[foot][0])
            self.assertGreater(push[hand][0], passing[hand][0])
            self.assertGreater(passing[hand][0], contact[hand][0])
            self.assertLess(passing[foot][1], contact[foot][1]-15)
            centre = np.mean([passing[f'hip {j}'][0] for j in range(2)])
            self.assertLess(abs(centre - passing[f'ankle {1-side}'][0]), 40)

    def test_lion_rigid_arms_grip_and_constant_prop_height(self):
        from lion_dance import FPS, stage
        from lion_head import GRIPS
        from mesh_rig import point

        reference = None
        for i in range(3, FRAMES-3):
            pose = stage(i / FPS)
            self.assertAlmostEqual(np.linalg.norm(pose.prop()[:2, 1]), .56)
            for side, grip in enumerate((pose.left, pose.right)):
                chain = [pose.shoulders[side], pose.elbows[side], pose.wrists[side], grip]
                lengths = np.linalg.norm(np.diff(chain, axis=0), axis=1)
                if reference is None:
                    reference = lengths
                np.testing.assert_allclose(lengths, reference, rtol=.03, err_msg=f'{i} arm {side}')
                if min(i, FRAMES-1-i) >= (16, 6)[side]:
                    np.testing.assert_allclose(grip, point(pose.prop(), GRIPS[side]), atol=.01)

    def test_detects_shaved_edges_even_if_flattened_joint_centre_survives(self):
        for name, index, joints in [('walk', 0, {key: xy*.5 for key, xy in gait(0).items()}),
                                    ('lion-dance', 21, check.lion_review_frames()[21][0])]:
            with self.subTest(name=name), Image.open(check.PACK / f'assets/clips/{name}.webp') as sheet:
                columns = sheet.width // 256
                x, y = index % columns * 256, index // columns * 256
                alpha = np.array(sheet.crop((x, y, x+256, y+256)).getchannel('A'))
                check.check_shipped_joints(alpha, joints)
                cx, cy = np.rint(joints['knee 0']).astype(int)
                alpha[cy-1:cy+2, cx+5:cx+10] = 0
                with self.assertRaisesRegex(AssertionError, 'thin joint'):
                    check.check_shipped_joints(alpha, joints)

    def test_grip_is_small_and_walk_uses_a_relaxed_hand(self):
        fist, _ = hand()
        width = int((fist[..., 3] >= .65).sum(axis=1).max())
        self.assertGreaterEqual(width, 25)
        self.assertLessEqual(width, 31)
        relaxed, _ = relaxed_hand()
        self.assertFalse(np.array_equal(relaxed, fist))
        for side in (0, 1):
            shoulder, elbow, wrist = (gait(0)[f'{name} {side}'] for name in ('shoulder', 'elbow', 'wrist'))
            length = np.linalg.norm(shoulder-elbow) + np.linalg.norm(wrist-elbow)
            self.assertTrue(70 <= length <= 80)

    def test_arm_rejects_visible_translucent_skin(self):
        path = [gait(0)[f'{name} 0'] for name in ('shoulder', 'elbow', 'wrist', 'grip')]
        faded = arm(*path)
        # An opaque backdrop would hide the bad alpha in the flattened sprite.
        x, y = np.rint((path[0] + path[1]) * .5).astype(int)
        faded[y, x] *= .94
        with patch('limbs.stroke', return_value=faded), self.assertRaisesRegex(AssertionError, 'translucent arm'):
            arm(*path)

    def test_standing_walk_alternates_passing_feet(self):
        with Image.open(check.PACK / "assets/clips/walk.webp") as sheet:
            for index in range(16):
                x, y = index % 4 * 256, index // 4 * 256
                alpha = sheet.crop((x, y, x + 256, y + 256)).getchannel("A")
                for side in (0, 1):
                    foot = alpha.crop((side * 128, 215, (side + 1) * 128, 256)).getbbox()
                    assert foot is not None
                    baseline = foot[3] + 214
                    with self.subTest(frame=index, side=side):
                        if side != index // 8 or index % 8 == 0:
                            self.assertEqual(baseline, 253)
                        elif index % 8 == 4:
                            self.assertLessEqual(baseline, 246)


if __name__ == "__main__":
    unittest.main()
