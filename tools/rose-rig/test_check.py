"""Negative checks against both shipped Rose sheets."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check
from PIL import Image


class ClipDefectsTest(unittest.TestCase):
    def test_rejects_planted_defects(self):
        clips = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]
        for name, sandal_x, rim_x in (("walk", 147, 144), ("fidget", 143, 139)):
            clip = clips[name]
            # Frame 8: the leg edge and hand/cheek seam have both pale and dark neighbours.
            leg_x, leg_y = (123, 237) if name == "walk" else (100, 239)
            halo = (255, 255, 255, 190)
            defects = ((sandal_x, 247, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (111, 221, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                       (116, 140, "hands/cheeks: transparent hole", (0, 0, 0, 0)),
                       (rim_x, 251, "legs/sandals: light halo", halo),
                       (leg_x, leg_y, "legs/sandals: light halo", halo),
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


if __name__ == "__main__":
    unittest.main()
