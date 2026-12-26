"""The trial's pictures of the Sun and those from the card side by side, for docs/images/sun-beside.jpg.

    python research/notes/sun-pictures.py FOLDER_WITH_STILLS OUT.jpg

The stills come from `sun_still` (crates/cosmos-viewer/examples): full, edge, grain, half and wind at 1600 x 900,
named SCENE.png. Needs Pillow.
"""
import sys
from pathlib import Path

from PIL import Image

root = Path(__file__).resolve().parents[2] / "docs" / "images"
trial = dict(full="flight-sun", edge="flight-sun-edge", grain="flight-sun-spot", half="flight-star-half", wind="flight-star-wind")
wide, gap = 800, 6
rows = []
for scene, name in trial.items():
    pair = [Image.open(root / f"{name}.jpg"), Image.open(Path(sys.argv[1]) / f"{scene}.png")]
    rows.append([p.convert("RGB").resize((wide, wide * p.height // p.width), Image.LANCZOS) for p in pair])
high = rows[0][0].height
sheet = Image.new("RGB", (2 * wide + gap, len(rows) * (high + gap) - gap))
for j, row in enumerate(rows):
    for i, p in enumerate(row):
        sheet.paste(p, (i * (wide + gap), j * (high + gap)))
sheet.save(sys.argv[2], quality=88)
