"""One picture of all clips: python overview.py OUT.jpg [CLIP.mp4:SECOND ...]"""

import io
import subprocess
import sys

from PIL import Image, ImageDraw, ImageFont

out, *clips = sys.argv[1:]
wide, high, gap, columns = 640, 360, 8, 3
rows = -(-len(clips) // columns)
sheet = Image.new("RGB", (columns * (wide + gap) - gap, rows * (high + 34)), (18, 18, 18))
draw = ImageDraw.Draw(sheet)
font = ImageFont.load_default(18)
for k, clip in enumerate(clips):
    path, second = clip.rsplit(":", 1)
    picture = subprocess.run(
        ["ffmpeg", "-v", "error", "-ss", second, "-i", path, "-frames:v", "1"]
        + ["-vf", f"scale={wide}:{high}:flags=lanczos", "-f", "image2pipe", "-c:v", "png", "-"],
        check=True,
        capture_output=True,
    ).stdout
    x, y = k % columns * (wide + gap), k // columns * (high + 34)
    sheet.paste(Image.open(io.BytesIO(picture)), (x, y))
    draw.text((x + 4, y + high + 5), path.replace("\\", "/").rsplit("/", 1)[-1], (200, 200, 200), font)
sheet.save(out, quality=92)
