"""The picture of research/notes/orbit-kernel.md, from the counters that
`belt_card picture FOLDER N` leaves. Run: python orbit-kernel-picture.py FOLDER OUT.png
Light is what the card counted; only colours, the Sun's glow and labels are added."""
import sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont

FOLDER, OUT = sys.argv[1], sys.argv[2]
W, H = 1280, 840
font = lambda n: ImageFont.truetype('C:/Windows/Fonts/segoeui.ttf', n)
BIG, SMALL = font(30), font(24)
BELT, AWAY = np.array([1.0, .80, .56]), np.array([.50, .72, 1.0])
LABEL = {0: 'The start', 3.4: 'Year 3: the star comes in', 5: 'Year 5: closest to the Sun',
         6.2: 'Year 6', 8: 'Year 8', 13: 'Year 13'}


def place(q, dist, pitch=0.72, yaw=-1.57):
    d = np.array([np.cos(pitch) * np.cos(yaw), np.cos(pitch) * np.sin(yaw), np.sin(pitch)])
    r = np.array([-np.sin(yaw), np.cos(yaw), 0]); f = -d; u = np.cross(r, f)
    s = H / 2 / np.tan(np.radians(19)); q = np.array(q) - d * dist; w = q @ f
    return W / 2 + q @ r / w * s, H / 2 - q @ u / w * s


def panel(line):
    p = line.split(); year, dist, n = float(p[0]), float(p[1]), float(p[2])
    name = f'{year:g}'
    a = np.fromfile(f'{FOLDER}/{name}.u32', '<u4').reshape(2, H, W).astype(float) / 16
    # The same brightness for the same share of all asteroids on a piece of sky.
    gain = 0.36 * 300000 / n * (dist / 19) ** 2 * (1280 / 640) ** 2 * .16
    img = (a[0][..., None] * BELT + a[1][..., None] * AWAY) * gain
    yy, xx = np.mgrid[0:H, 0:W]
    x, y = place((0, 0, 0), dist)
    img += (6 / (1 + ((xx - x) ** 2 + (yy - y) ** 2) / 5 ** 2) ** 1.6)[..., None] * np.array([1, .86, .62])
    img = 1 - np.exp(-img)
    im = Image.fromarray((np.clip(img, 0, 1) ** (1 / 1.9) * 255).astype('u1')); d = ImageDraw.Draw(im)
    for q, t in zip(p[3:], ('the star', 'Jupiter', 'Saturn')):
        x, y = place([float(v) for v in q.split(',')], dist)
        if 0 < x < W and 0 < y < H:
            c = (255, 170, 120) if t == 'the star' else (255, 225, 180)
            d.ellipse((x - 6, y - 6, x + 6, y + 6), fill=c)
            d.text((x + 13, y - 17), t, font=SMALL, fill=(0, 0, 0)); d.text((x + 12, y - 18), t, font=SMALL, fill=(255, 245, 225))
    d.rectangle((0, H - 48, W, H), fill=(12, 12, 15)); d.text((16, H - 44), LABEL[year], font=BIG, fill=(235, 225, 205))
    return im


all_ = [panel(l) for l in open(f'{FOLDER}/about.txt')]
out = Image.new('RGB', (W * 3 + 12, H * 2 + 6), (40, 40, 44))
for i, im in enumerate(all_):
    out.paste(im, ((i % 3) * (W + 6), (i // 3) * (H + 6)))
out.resize((out.width // 2, out.height // 2), Image.LANCZOS).save(OUT)
