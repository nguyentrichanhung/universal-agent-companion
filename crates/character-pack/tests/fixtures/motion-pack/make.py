from pathlib import Path

from PIL import Image, ImageDraw

root = Path(__file__).resolve().parent
for name, box in {
    "idle": (12, 12, 51, 63),
    "body": (20, 34, 46, 63),
    "head": (18, 12, 48, 39),
    "eyes": (24, 23, 40, 28),
    "eyes-half": (24, 25, 40, 28),
    "eyes-closed": (24, 27, 40, 28),
    "tail": (4, 40, 23, 49),
}.items():
    image = Image.new("RGBA", (64, 64))
    ImageDraw.Draw(image).rectangle(box, fill="#c55077")
    image.save(root / f"{name}.png")

sheet = Image.new("RGBA", (128, 128))
for frame in range(3):
    x, y = frame % 2 * 64 + 12 + frame, frame // 2 * 64 + 12
    ImageDraw.Draw(sheet).rectangle((x, y, x + 39, y + 51), fill="#c55077")
sheet.save(root / "walk.webp", lossless=True)
