"""Negative checks against both shipped Rose sheets."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check
import numpy as np
from lion_dance import idle_frame
from PIL import Image
from walk_arms import upper_body
from walk_standing import STRETCH, load, place_arm


class ClipDefectsTest(unittest.TestCase):
    def test_rejects_planted_defects(self):
        clips = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]
        for name, sandal_x in (("walk", 147), ("fidget", 143)):
            clip = clips[name]
            # Frame 8: the leg edge and hand/cheek seam have both pale and dark neighbours.
            rim = (145, 250) if name == "walk" else (139, 251)
            leg = (101, 220) if name == "walk" else (100, 239)
            halo = (255, 255, 255, 190)
            defects = ((sandal_x, 247, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (111, 221, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (*rim, "legs/sandals: light halo", halo),
                       (*leg, "legs/sandals: light halo", halo))
            if name == "walk":
                defects += ((118, 129, "cheeks/jaw: transparent hole", (0, 0, 0, 0)),
                            (116, 129, "cheeks/jaw: light halo", halo),
                            (110, 145, "left shoulder/arm: transparent hole", (0, 0, 0, 0)),
                            (104, 143, "left shoulder/arm: light halo", halo),
                            (156, 157, "right shoulder/arm: transparent hole", (0, 0, 0, 0)),
                            (162, 155, "right shoulder/arm: light halo", halo))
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

    def test_lion_rejects_holes_and_clipped_horn(self):
        clip = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]["lion-dance"]
        with Image.open(check.PACK / clip["sheet"]) as original, tempfile.TemporaryDirectory() as tmp:
            defects = ((8, 128, 25, "lion head: transparent hole"),
                       (3, 166, 136, "lion head: transparent hole"),
                       (6, 72, 117, "rail grip: transparent hole"),
                       (11, 128, 0, "horn lacks top clearance"))
            for index, x, y, error in defects:
                with self.subTest(frame=index):
                    sheet = original.copy()
                    pixel = (99, 51, 41, 255) if y == 0 else (0, 0, 0, 0)
                    sheet.putpixel((index % 6 * 256 + x, index // 6 * 256 + y), pixel)
                    sheet.save(Path(tmp) / "defect.webp", lossless=True)
                    with patch.object(check, "PACK", Path(tmp)), self.assertRaisesRegex(AssertionError, f"frame {index}.*{error}"):
                        check.check_lion({**clip, "sheet": "defect.webp"}, np.asarray(idle_frame()))

    def test_walk_fist_matches_donor_scale(self):
        _, arms = upper_body(load(STRETCH))
        # 512 px arm coordinates: wrist around row 382, shoulder pivot at row 315.
        for arm in arms:
            fist = arm[383:, :, 3] >= .65
            self.assertTrue(fist[400 - 383].any(), "fist ends at the upper skirt")
            width = int(fist.sum(axis=1).max())
            self.assertGreaterEqual(width, 34)
            self.assertLessEqual(width, 40)

    def test_place_arm_rejects_visible_translucent_skin(self):
        _, (arm, _) = upper_body(load(STRETCH))
        core = arm[..., 3] >= .99
        faded = arm.copy()
        faded[core] *= .94
        # An opaque backdrop would hide the bad alpha in the flattened sprite.
        backdrop = arm.copy()
        backdrop[..., 3] = 1
        place_arm(backdrop, arm, core)
        with self.assertRaisesRegex(AssertionError, "translucent arm"):
            place_arm(backdrop, faded, core)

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
