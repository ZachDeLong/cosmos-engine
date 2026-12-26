"""Cuts the trailer: python trailer.py FOLDER OUT.mp4 [NAME=FILE.mp4 ...] [--crf N] [--lines 1080]

FOLDER is target/video/twitter. NAME=FILE takes another file for a shot, with the same
seconds, such as saturn=new/saturn-low-2-4k.mp4 (from FOLDER, or a whole path).

Each shot: name, file, from and to in its own seconds, and how many times faster it
runs. Of a faster one so many frames are put together into one, as an open shutter
would. No sound, no fades: cuts, on movement."""

import pathlib
import subprocess
import sys

SHOTS = [
    ("sun", "7-sun-eruption-4k.mp4", 3.0, 10.5, 2.5),
    ("saturn", "new/saturn-low-4k.mp4", 2.4, 7.6, 1),
    ("ring", "new/ring-breaks-4k.mp4", 3.4, 7.2, 1),
    ("belt", "4-star-through-the-asteroid-belt.mp4", 2.0, 9.0, 2),
    ("ice", "new/ice-level-4k.mp4", 0.5, 4.3, 1),
    ("earth", "new/earth-sunrise-4k.mp4", 2.9, 6.1, 1),
    # The black hole's place: the last image, down to black.
    ("hole", "new/hole-fall-movie-4k.mp4", 1.8, 8.0, 1),
]


def main():
    words = sys.argv[1:]
    options = {}
    for name in ("--crf", "--lines"):
        if name in words:
            k = words.index(name)
            options[name] = words[k + 1]
            del words[k : k + 2]
    folder, out, *swaps = words
    swaps = dict(s.split("=", 1) for s in swaps)
    unknown = set(swaps) - {s[0] for s in SHOTS}
    if unknown:
        sys.exit(f"no shot is called {', '.join(sorted(unknown))}")
    lines = int(options.get("--lines", 1080))
    size = f"{lines * 16 // 9}:{lines}"

    call, chain, at = ["ffmpeg", "-v", "error", "-y"], [], 0.0
    for k, (name, file, start, end, faster) in enumerate(SHOTS):
        path = pathlib.Path(folder) / swaps.get(name, file)
        if not path.exists():
            sys.exit(f"{name}: {path} is not there")
        call += ["-ss", str(start), "-t", str(end - start), "-i", str(path)]
        mix = f"tmix=frames={round(faster)}," if faster > 1 else ""
        chain.append(
            f"[{k}:v]{mix}setpts=(PTS-STARTPTS)/{faster},fps=60,"
            f"scale={size}:flags=lanczos+accurate_rnd+full_chroma_int:sws_dither=ed,"
            f"setsar=1,format=yuv420p,"
            f"setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv[v{k}]"
        )
        long = (end - start) / faster
        print(f"{at:6.2f} s  {name:7} {long:5.2f} s  {path.name}, from {start} s, {faster}x")
        at += long
    print(f"{at:6.2f} s  end")
    chain.append("".join(f"[v{k}]" for k in range(len(SHOTS))) + f"concat=n={len(SHOTS)}:v=1[v]")
    call += ["-filter_complex", ";".join(chain), "-map", "[v]", "-an"]
    call += ["-c:v", "libx264", "-profile:v", "high", "-preset", "slow", "-crf", options.get("--crf", "23")]
    call += ["-maxrate", "23M", "-bufsize", "46M", "-aq-mode", "3", "-g", "120", "-flags", "+cgop"]
    for tag in ("-colorspace", "-color_primaries", "-color_trc"):
        call += [tag, "bt709"]
    call += ["-color_range", "tv", "-movflags", "+faststart", out]
    subprocess.run(call, check=True)


main()
