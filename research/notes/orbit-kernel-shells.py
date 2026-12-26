"""Are the shells around a star that passed the belt real (orbit-kernel.md)?
From what `belt_shells OUT ... > LIST` leaves:
    python orbit-kernel-shells.py OUT.png LIST:NAME:AU [LIST:NAME:AU ...]
NAME: the end of the .bin to draw, one row each, AU: how wide the picture is.
Left the kernel's method, right the reference, seen as the window shows them, and
how far the star's own asteroids are from it. Dashed: where an asteroid turns
round after 1 1/2, 2 1/2 and 3 1/2 rounds since the pass, by Kepler's third law."""
import sys
import numpy as np
import matplotlib; matplotlib.use('Agg')
import matplotlib.pyplot as plt

AU, GM, YEAR = 5.2044, 0.5, 11.862 / (2 * np.pi)
METHODS = 'kernel, f32', 'f64', 'reference'


def moments(path):
    for line in open(path):
        p = line.split()
        if p and p[0].endswith('.bin'):
            yield p[0], [float(x) for x in p[1:]]


def read(name, p):
    """For each method: place and speed from the star, distance from it, whether it
    holds the asteroid, distance from the Sun, and whether the Sun does."""
    a = np.fromfile(name, '<f4').reshape(-1, 19).astype(float)
    r, v = np.array(p[1:4]), np.array(p[4:7]); out = []
    for j in range(3):
        x, y = a[:, j * 6:j * 6 + 3], a[:, j * 6 + 3:j * 6 + 6]
        d, w = x - r, y - v; far, sun = np.linalg.norm(d, axis=1), np.linalg.norm(x, axis=1)
        own = .5 * (w ** 2).sum(1) < GM / (far / AU)
        out.append((d, w, far, own, sun, ~own & (.5 * (y ** 2).sum(1) < 1 / (sun / AU))))
    return out, a[:, 18].astype(int)


def edge(far, lo, hi, wide=.05):
    """Where the density falls most steeply between lo and hi au, and by what factor within half an au."""
    h, b = np.histogram(far, np.arange(lo, hi, wide)); c = np.cumsum(np.concatenate([[0], h])); k = int(.5 / wide)
    inside, outside = c[k:-k] - c[:-2 * k], c[2 * k:] - c[k:-k]
    i = np.argmax(inside - outside)
    return b[k + i], inside[i] / max(outside[i], 1)


def turns(p, ref):
    """Rounds since the pass of the star's own, and where those turn that have done 1.5, 2.5, 3.5."""
    d, w = ref[0][ref[3]] / AU, ref[1][ref[3]]
    a = 1 / (2 / np.linalg.norm(d, axis=1) - (w ** 2).sum(1) / GM)
    e = np.sqrt(np.clip(1 - (np.cross(d, w) ** 2).sum(1) / (GM * a), 0, None))
    since = (p[0] - p[8]) / YEAR
    rounds = since / (2 * np.pi * np.sqrt(a ** 3 / GM)); far = []
    for n in 1.5, 2.5, 3.5:
        size = (GM * (since / n / (2 * np.pi)) ** 2) ** (1 / 3)
        far.append(size * (1 + np.median(e[np.abs(rounds - n) < .1])) * AU)
    return rounds, far


def differ(x, y, bins, what):
    h, g = np.histogram(x, bins)[0], np.histogram(y, bins)[0]; use = g > min(50, g.max() / 4)
    z = (h - g)[use] / np.sqrt(2 * g[use])
    print(f'    {what}, {use.sum()} rings: differ by {z.std():.2f} of what chance gives two samples, no ring by more than {np.abs(z).max():.1f}')


def window(d, wide, W, H, pitch=.72, yaw=-1.57):
    to = np.array([np.cos(pitch) * np.cos(yaw), np.cos(pitch) * np.sin(yaw), np.sin(pitch)])
    right = np.array([-np.sin(yaw), np.cos(yaw), 0]); up = np.cross(to, right); s = W / wide
    x, y = W / 2 + d @ right * s, H / 2 - d @ up * s
    return np.histogram2d(y, x, [np.arange(H + 1), np.arange(W + 1)])[0]


def report(name, p, three, form):
    ref = three[2]; own = ref[3]; rounds, far = turns(p, ref)
    print(f'{name}: year {p[0]:.1f}, {p[0] - p[8]:.1f} after the pass; the star holds {own.sum()} asteroids; its Hill radius {p[7]:.1f} au; '
          f'of those within 14 au {100 * (form[own & (ref[2] < 14)] == 2).mean():.1f} % are stored about it')
    print(f'  turning after 1.5, 2.5, 3.5 rounds: at {far[0]:.1f}, {far[1]:.1f} and {far[2]:.1f} au')
    lo, hi = far[0] - 1, far[0] + 1.2
    at, _ = edge(ref[2][own], lo, hi); d = ref[2][own]
    print(f'  last 0.4 au inside the outer edge: rounds since the pass {np.percentile(rounds[(d < at) & (d > at - .4)], [10, 50, 90]).round(2)} (10, 50, 90 %)')
    for x, n in zip(three, METHODS):
        at, by = edge(x[2][x[3]], lo, hi); sun, less = edge(x[4][x[5]], 6, 16)
        print(f'  {n:12} held {100 * x[3].mean():.2f} %; outer edge at {at:.2f} au, {by:.1f} times fewer beyond; about the Sun an edge at {sun:.2f} au, {less:.2f} times')
    for x, n in zip(three[:2], METHODS):
        off = np.linalg.norm(x[0][own] - ref[0][own], axis=1)
        print(f'  {n:12} from the reference: half within {np.median(off):.2f} au, 90 % within {np.percentile(off, 90):.2f}')
        differ(x[2][x[3]], ref[2][own], np.arange(0, 14, .1), 'from the star to 14 au')
        differ(x[4][x[5]], ref[4][ref[5]], np.arange(0, 20, .1), 'from the Sun to 20 au')


if __name__ == '__main__':
    rows = [a.rsplit(':', 2) for a in sys.argv[2:]]
    back, ink = '#0b0c10', '#e8e0d0'
    fig = plt.figure(figsize=(16, 4.1 * len(rows)), facecolor=back); tall = 1 / len(rows)
    for i, (path, wanted, wide) in enumerate(rows):
        wide = float(wide)
        for name, p in moments(path):
            three, form = read(name, p)
            if name.endswith(wanted):
                report(name, p, three, form)
                one, ref = three[0], three[2]; base = 1 - (i + 1) * tall
                # Pixels of a tenth of an au, and the same brightness for both.
                W = int(wide * 10); H = int(W * .8)
                bright = 1.2 / np.percentile(window(ref[0], wide, W, H), 97)
                for k, (x, n) in enumerate(((one, "the kernel's method"), (ref, 'the reference'))):
                    ax = fig.add_axes([.005 + k * .235, base + .02 * tall, .23, .88 * tall]); ax.set_axis_off()
                    img = window(x[0], wide, W, H)
                    ax.imshow((1 - np.exp(-img * bright)) ** .6, cmap='bone', vmin=0, vmax=1, interpolation='bilinear', aspect='auto')
                    ax.plot(W / 2, H / 2, 'o', color='#ffaa78', ms=4); ax.set_title(n, color=ink, fontsize=11)
                    ax.plot([W * .04, W * .04 + 50], [H * .95] * 2, color=ink); ax.text(W * .04, H * .93, '5 au', color=ink)
                ax = fig.add_axes([.52, base + .14 * tall, .47, .74 * tall], facecolor=back)
                bins = np.arange(0, 12.05, .1); m = (bins[1:] + bins[:-1]) / 2
                ax.fill_between(m, np.histogram(ref[2][ref[3]], bins)[0], step='mid', color='#5f7fa8', alpha=.75, label='the reference')
                ax.step(m, np.histogram(one[2][one[3]], bins)[0], where='mid', color='#ffcf8a', lw=1.2, label="the kernel's method, f32")
                ax.set_ylim(0, 1.3 * ax.get_ylim()[1])
                for far, n in zip(turns(p, ref)[1], ('1½', '2½', '3½')):
                    ax.axvline(far, color='#c98a6a', ls='--', lw=1); ax.text(far + .06, ax.get_ylim()[1] * .97, n, color='#d9a283', fontsize=9, va='top')
                ax.set_xlabel('distance from the star, au', color='#c8c4ba', fontsize=9); ax.set_ylabel('its asteroids in 0.1 au', color='#c8c4ba', fontsize=9)
                ax.set_title(f'{p[0] - p[8]:.0f} years after the pass', color=ink, fontsize=11)
                ax.tick_params(colors='#9a978f', labelsize=8); ax.set_xlim(0, 12)
                ax.plot([], [], color='#c98a6a', ls='--', lw=1, label='turning round after so many rounds, by Kepler')
                if i == len(rows) - 1: ax.legend(facecolor='#15161c', labelcolor=ink, edgecolor='#333', fontsize=9, loc='upper right')
                for s in ax.spines.values(): s.set_color('#444')
    fig.savefig(sys.argv[1], dpi=100, facecolor=back)
