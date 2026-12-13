"""Negative checks against both shipped Rose sheets."""
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check
import import_sheets
import numpy as np
from PIL import Image


class ClipDefectsTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.clips = json.loads((check.PACK / "manifest.json").read_text())["motion"]["clips"]
        cls.idle = np.asarray(import_sheets.idle_frame())

    def test_fidget_rejects_planted_defects(self):
        clip = self.clips["fidget"]
        halo = (255, 255, 255, 190)
        defects = ((143, 247, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                   (111, 221, "legs/sandals: transparent hole", (0, 0, 0, 0)),
                   (139, 251, "legs/sandals: light halo", halo),
                   (100, 239, "legs/sandals: light halo", halo),
                   (116, 140, "hands/cheeks: transparent hole", (0, 0, 0, 0)),
                   (116, 140, "hands/cheeks: light halo", halo))
        with Image.open(check.PACK / clip["sheet"]) as original:
            for x, y, error, pixel in defects:
                with self.subTest(x=x, y=y), tempfile.TemporaryDirectory() as tmp:
                    sheet = original.copy()
                    sheet.putpixel((x, y + 512), pixel)
                    sheet.save(Path(tmp) / "defect.webp", lossless=True)
                    with patch.object(check, "PACK", Path(tmp)), self.assertRaisesRegex(AssertionError, error):
                        check.check_fidget({**clip, "sheet": "defect.webp"}, 253)

    def test_imports_reject_wrong_grid_timing_or_format(self):
        for name in ("walk", "stand", "typing", "lion-dance"):
            clip = self.clips[name]
            for override, error in (({"columns": 9}, "grid"), ({"frames": 65}, "grid"),
                                    ({"durations_ms": [20]*clip["frames"]}, "playback timing")):
                with self.subTest(name=name, override=override), self.assertRaisesRegex(AssertionError, error):
                    check.check_import(name, {**clip, **override}, self.idle)
            with tempfile.TemporaryDirectory() as tmp:
                Image.new("RGBA", (1536, 1536)).save(Path(tmp) / "wrong.webp", lossless=True)
                with patch.object(check, "PACK", Path(tmp)), self.assertRaisesRegex(AssertionError, "wrong sheet format"):
                    check.check_import(name, {**clip, "sheet": "wrong.webp"}, self.idle)

    def test_imports_reject_damaged_frames(self):
        for name in ("walk", "stand", "typing", "lion-dance"):
            with Image.open(check.PACK / self.clips[name]["sheet"]) as sheet:
                original = np.array(sheet.crop((256, 0, 512, 256)))
            for x, y, pixel, error in ((128, 130, (0, 0, 0, 0), "transparent hole"),
                                       (128, 130, (20, 20, 20, 249), "semi-transparent core"),
                                       (0, 120, (1, 1, 1, 255), "clipped side"),
                                       (128, 1, (1, 1, 1, 255), "top clearance")):
                with self.subTest(name=name, error=error), self.assertRaisesRegex(AssertionError, error):
                    damaged = original.copy()
                    damaged[y, x] = pixel
                    check.check_import_frame(name, 1, damaged, None, damaged[..., 3])
            damaged = original.copy()
            damaged[100, 128] = (255, 255, 255, 190)
            damaged[100, 129] = (12, 13, 14, 255)
            with self.assertRaisesRegex(AssertionError, "light halo"):
                check.check_import_frame(name, 1, damaged, None, original[..., 3])
            damaged = original.copy()
            damaged[253] = 0
            with self.assertRaisesRegex(AssertionError, "baseline"):
                check.check_import_frame(name, 1, damaged, None, original[..., 3])
            damaged = original.copy()
            damaged[245] = 0
            with self.assertRaisesRegex(AssertionError, "transparent hole"):
                check.check_import_frame(name, 1, damaged, None, original[..., 3])

    def test_matching_regeneration_cannot_hide_damaged_sandal(self):
        normalize = import_sheets.normalize

        def damaged_import(*args, **kwargs):
            frames = normalize(*args, **kwargs)
            frames[1].putpixel((130, 240), (0, 0, 0, 0))
            return frames

        with tempfile.TemporaryDirectory() as tmp, patch.object(import_sheets, 'normalize', damaged_import):
            path = Path(tmp) / 'walk.webp'
            name = import_sheets.DEFAULT_WALK
            import_sheets.save_sheet(damaged_import(import_sheets.read(name), name), path)
            with self.assertRaisesRegex(AssertionError, 'transparent hole'):
                check.check_import('walk', {**self.clips['walk'], 'sheet': str(path)}, self.idle)

    def test_lion_requires_exact_idle_and_hop(self):
        damaged = self.idle.copy()
        damaged[100, 128, 0] ^= 1
        for i in (0, 62, 63):
            with self.assertRaisesRegex(AssertionError, "idle handoff mismatch"):
                check.check_import_frame("lion-dance", i, damaged, self.idle, self.idle[..., 3])
        with self.assertRaisesRegex(AssertionError, "baseline"):
            check.check_import_frame("lion-dance", 30, self.idle, None, self.idle[..., 3])

    def test_stand_rejects_handoff_mismatches(self):
        clip = self.clips["stand"]
        with Image.open(check.PACK / clip["sheet"]) as original, tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "stand.webp"
            for x, y, target in ((128, 100, "idle"), (896, 868, "walk")):
                sheet = original.copy()
                sheet.putpixel((x, y), (10, 20, 30, 255))
                sheet.save(path, lossless=True)
                with self.subTest(target=target), self.assertRaisesRegex(AssertionError, f"{target} handoff mismatch"):
                    check.check_import("stand", {**clip, "sheet": str(path)}, self.idle)

    def test_regeneration_detects_a_replaced_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "walk.webp"
            path.write_bytes((check.PACK / self.clips["walk"]["sheet"]).read_bytes() + b"extra")
            with self.assertRaisesRegex(AssertionError, "regeneration"):
                check.check_import("walk", {**self.clips["walk"], "sheet": str(path)}, self.idle)

    def test_typing_rejects_speckles_and_loop_jump(self):
        with Image.open(check.PACK / self.clips['typing']['sheet']) as sheet:
            first = np.array(sheet.crop((0, 0, 256, 256)))
        check.check_typing_seam(first, first)
        with self.assertRaisesRegex(AssertionError, 'loop seam'):
            check.check_typing_seam(first, np.roll(first, 20, axis=1))
        first[28, 8] = (255, 185, 0, 58)
        with self.assertRaisesRegex(AssertionError, 'speckle'):
            check.check_import_frame('typing', 0, first, None, first[..., 3])

    def test_lion_memory_is_separate_and_bounded(self):
        mib = 1024 ** 2
        check.check_decoded_budget(24 * mib, 16 * mib)
        for steady, transient, label in ((24 * mib + 1, 0, "steady"), (0, 16 * mib + 1, "transient")):
            with self.subTest(label=label), self.assertRaisesRegex(AssertionError, label):
                check.check_decoded_budget(steady, transient)
