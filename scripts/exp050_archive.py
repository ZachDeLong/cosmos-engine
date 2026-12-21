"""Archive one EXP-050 run directory under research/archive/EXP-050/<name>/.

    python -I scripts/exp050_archive.py --run target/exp-049/run/<dir> --name run1

Copies every result, log and summary file as is. Raw state dumps (*.bin) and
recordings (*.cosmosrp) stay out of Git: their SHA-256 and size go to
`raw-sha256.txt`. Per-frame checksum streams go into `checksums.tar.xz`. The
qualify runner's trial directories and the run's logs go into
`p2-trials.tar.xz` and `logs.tar.xz`. Writes `SHA256SUMS.txt` over the
archive itself.
"""

import argparse
import hashlib
import io
import os
import shutil
import sys
import tarfile

RAW = (".bin", ".cosmosrp")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def rel(path, root):
    return os.path.relpath(path, root).replace(os.sep, "/")


def add_xz(tar_path, root, members):
    # Deterministic member order and metadata, so that the same run gives
    # the same archive bytes.
    with tarfile.open(tar_path, "w:xz", preset=9) as tar:
        for p in sorted(members, key=lambda x: rel(x, root)):
            info = tar.gettarinfo(p, arcname=rel(p, root))
            info.mtime, info.uid, info.gid, info.uname, info.gname = 0, 0, 0, "", ""
            with open(p, "rb") as f:
                tar.addfile(info, f)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--run", required=True)
    ap.add_argument("--name", required=True)
    a = ap.parse_args()
    run = os.path.abspath(a.run)
    dest = os.path.join("research", "archive", "EXP-050", a.name)
    if os.path.exists(dest):
        sys.exit("refusing to overwrite " + dest)
    os.makedirs(dest)

    raw, checksums, trials, logs, plain = [], [], [], [], []
    for d, _, files in os.walk(run):
        for fn in files:
            p = os.path.join(d, fn)
            r = rel(p, run)
            if fn.endswith(RAW) and not r.startswith("g2/"):  # G2's small saved records are evidence
                raw.append(p)
            elif fn.endswith(".checksums"):
                checksums.append(p)
            elif r.startswith("logs/"):
                logs.append(p)
            elif r.startswith("p2/") and ("/trials/" in r or "/prep/" in r):
                trials.append(p)
            else:
                plain.append(p)

    for p in plain:
        out = os.path.join(dest, rel(p, run))
        os.makedirs(os.path.dirname(out), exist_ok=True)
        shutil.copyfile(p, out)
    if checksums:
        add_xz(os.path.join(dest, "checksums.tar.xz"), run, checksums)
    if trials:
        add_xz(os.path.join(dest, "p2-trials.tar.xz"), run, trials)
    if logs:
        add_xz(os.path.join(dest, "logs.tar.xz"), run, logs)
    with open(os.path.join(dest, "raw-sha256.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("# sha256  bytes  path (relative to the run directory; not in Git)\n")
        for p in sorted(raw, key=lambda x: rel(x, run)):
            f.write("%s  %d  %s\n" % (sha256(p), os.path.getsize(p), rel(p, run)))

    sums = io.StringIO()
    for d, _, files in os.walk(dest):
        for fn in sorted(files):
            if fn == "SHA256SUMS.txt":
                continue
            p = os.path.join(d, fn)
            sums.write("%s  %s\n" % (sha256(p), rel(p, dest)))
    lines = sorted(sums.getvalue().splitlines(), key=lambda s: s.split("  ", 1)[1])
    with open(os.path.join(dest, "SHA256SUMS.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print("archived %d files, %d checksum streams, %d trial files, %d logs, %d raw hashed -> %s"
          % (len(plain), len(checksums), len(trials), len(logs), len(raw), dest))
    return 0


if __name__ == "__main__":
    sys.exit(main())
