"""EXP-050 corrective addendum 1 (docs/validation/phase-wrap-guard-addendum-1.md).

    python -I scripts/exp050_addendum1.py carry --out FILE
    python -I scripts/exp050_addendum1.py scan --release EXE --validation EXE --out FILE
    python -I scripts/exp050_addendum1.py visible --dir DIR --out FILE
    python -I scripts/exp050_addendum1.py check --run DIR

carry: the gate for run 1's K2, G1, B1-B4 and P1 (section 3).
scan: the new validation-only flag is absent from the release viewer.
visible: V1, the automated pixel check, with its negative controls.
check: every rerun criterion, V2's inspection record and the decision. It
cannot report a pass until every capture has an inspection entry with a
matching SHA-256. G2, P2 and B3's replays use exp050_check.py unchanged.
"""

import argparse
import hashlib
import importlib.util
import json
import os
import re
import subprocess
import sys
import zlib
from concurrent.futures import ProcessPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
RUN1 = os.path.join(ROOT, "research", "archive", "EXP-050", "run1")
RUN1_COMMIT = "f246f06"
ALLOWED = re.compile(r"^crates/(cosmos-viewer/src/|cosmos-gpu/tests/limit_skip_draw\.rs$)")
FROZEN = ["scripts/exp050-run.ps1", "scripts/exp050_check.py", "scripts/exp050_kernels.py",
          "scripts/exp047-native.psm1", "scripts/qualify.ps1"]
FLAG = b"--validation-hide-limit-notice"
SIZES = [(1600, 960), (1280, 720)]


def load(p):
    with open(p, encoding="utf-8-sig") as f:
        return json.load(f)


def dump(p, v):
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        json.dump(v, f, indent=1)


def sha(p):
    with open(p, "rb") as f:
        return hashlib.sha256(f.read()).hexdigest()


def cmd(*a):
    r = subprocess.run(a, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True)
    return r.stdout


# ---------------------------------------------------------------- carry gate

def carry(a):
    changed = cmd("git", "diff", "--name-only", RUN1_COMMIT, "HEAD").split()
    bad = [f for f in changed
           if (f.startswith("crates/") and not ALLOWED.match(f)) or f in FROZEN
           or os.path.basename(f) in ("Cargo.toml", "Cargo.lock") or f.startswith((".cargo/", "rust-toolchain"))]
    bins = {k.split("\\cosmos-engine\\", 1)[1]: v for k, v in load(os.path.join(RUN1, "binaries.json")).items()}
    bench = os.path.join("target", "release", "cosmos-bench.exe")
    cmpv = os.path.join("target", "exp-050", "comparator", "target", "release", "cosmos-viewer.exe")
    meta = load(os.path.join(RUN1, "k", "k2_candidate.json"))
    smi = cmd("nvidia-smi", "--query-gpu=name,driver_version", "--format=csv,noheader").strip()
    checks = {
        "no_forbidden_change": not bad,
        "bench_does_not_depend_on_viewer": "cosmos-viewer" not in cmd("cargo", "tree", "--locked", "-p", "cosmos-bench"),
        "bench_binary_is_run1s": sha(os.path.join(ROOT, bench)) == bins["target\\release\\cosmos-bench.exe"],
        "comparator_viewer_is_run1s": sha(os.path.join(ROOT, cmpv)) ==
        bins["target\\exp-050\\comparator\\target\\release\\cosmos-viewer.exe"],
        "same_rustc": cmd("rustc", "--version").strip() == meta["metadata"]["rustc"],
        "same_gpu_and_driver": all(x in meta["adapter"] for x in (p.strip() for p in smi.split(","))),
        "worktree_clean": not cmd("git", "status", "--porcelain", "--untracked-files=no").strip(),
    }
    out = {"base": cmd("git", "rev-parse", RUN1_COMMIT).strip(), "head": cmd("git", "rev-parse", "HEAD").strip(),
           "changed": [f for f in changed if not f.startswith("research/archive/")], "forbidden": bad,
           "gpu": smi, "checks": checks, "pass": all(checks.values())}
    dump(a.out, out)
    print("carry gate: %s %s" % ("holds" if out["pass"] else "FAILS", [k for k, v in checks.items() if not v]))
    return 0 if out["pass"] else 1


def scan(a):
    # Deviation A1: the compiler stores a compared-only flag in 16-byte
    # pieces, so look for its first and last 16 bytes, and ask the viewers.
    pieces = [FLAG[:16], FLAG[-16:]]
    has = lambda p: [x in open(p, "rb").read() for x in pieces]

    def unknown(exe):
        r = subprocess.run([exe, FLAG.decode(), "--bogus"], capture_output=True, text=True, timeout=30)
        return re.findall(r"unknown argument (\S+)", r.stderr)
    out = {"marker": FLAG.decode(), "pieces": [x.decode() for x in pieces],
           "release_has": has(a.release), "validation_has": has(a.validation),
           "release_refuses": unknown(a.release), "validation_refuses": unknown(a.validation)}
    out["pass"] = not any(out["release_has"]) and out["release_refuses"] == [FLAG.decode()]
    out["control_fires"] = all(out["validation_has"]) and out["validation_refuses"] == ["--bogus"]
    dump(a.out, out)
    print("scan:", out)
    return 0


# ------------------------------------------------------------ V1 pixel check

FILL = (64, 46, 12)  # hud.rs NOTICE_FILL
TOL = 4


def png_rows(path):
    """(width, height, [RGBA bytearray per row]) of an 8-bit RGBA PNG."""
    b = open(path, "rb").read()
    if b[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    pos, idat, w, h = 8, [], 0, 0
    while pos < len(b):
        n = int.from_bytes(b[pos:pos + 4], "big")
        kind, data = b[pos + 4:pos + 8], b[pos + 8:pos + 8 + n]
        if kind == b"IHDR":
            w, h = int.from_bytes(data[:4], "big"), int.from_bytes(data[4:8], "big")
            if tuple(data[8:13]) != (8, 6, 0, 0, 0):
                raise ValueError("expected 8-bit RGBA, not interlaced")
        elif kind == b"IDAT":
            idat.append(data)
        pos += 12 + n
    raw, stride, rows = zlib.decompress(b"".join(idat)), w * 4, []
    prev = bytearray(stride)
    for y in range(h):
        o = y * (stride + 1)
        f, cur = raw[o], bytearray(raw[o + 1:o + 1 + stride])
        if f == 1:
            for i in range(4, stride):
                cur[i] = (cur[i] + cur[i - 4]) & 255
        elif f == 2:
            for i in range(stride):
                cur[i] = (cur[i] + prev[i]) & 255
        elif f == 3:
            for i in range(stride):
                cur[i] = (cur[i] + (((cur[i - 4] if i >= 4 else 0) + prev[i]) >> 1)) & 255
        elif f == 4:
            for i in range(stride):
                l, u, c = (cur[i - 4], prev[i], prev[i - 4]) if i >= 4 else (0, prev[i], 0)
                p = l + u - c
                pl, pu, pc = abs(p - l), abs(p - u), abs(p - c)
                cur[i] = (cur[i] + (l if pl <= pu and pl <= pc else u if pu <= pc else c)) & 255
        rows.append(cur)
        prev = cur
    return w, h, rows


def notice(path, size):
    """V1 on one capture: the notice's fill box and its rows of light text."""
    w, h, rows = png_rows(path)
    out = {"file": os.path.basename(path), "sha256": sha(path), "size": [w, h]}
    x0, y0, x1, y1, n = w, h, -1, -1, 0
    for y, r in enumerate(rows):
        for x in range(w):
            i = 4 * x
            if (abs(r[i] - FILL[0]) <= TOL and abs(r[i + 1] - FILL[1]) <= TOL and abs(r[i + 2] - FILL[2]) <= TOL):
                n += 1
                x0, x1, y0, y1 = min(x0, x), max(x1, x), min(y0, y), max(y1, y)
    out["fill_pixels"] = n
    bands = 0
    if n:
        inside = False
        for y in range(y0 + 6, y1 - 5):
            r = rows[y]
            light = sum(1 for x in range(x0 + 6, x1 - 5)
                        if 299 * r[4 * x] + 587 * r[4 * x + 1] + 114 * r[4 * x + 2] >= 140000)
            if light >= 3 and not inside:
                bands += 1
            inside = light >= 3
        out["box"] = [x0, y0, x1, y1]
        out["fill_fraction"] = round(n / ((x1 - x0 + 1) * (y1 - y0 + 1)), 3)
    out["text_rows"] = bands
    out["checks"] = {
        "requested_size": size is None or (w, h) == tuple(size),
        "large_enough": x1 - x0 + 1 >= 400 and y1 - y0 + 1 >= 60,
        "inside_window": n > 0 and x0 >= 4 and y0 >= 4 and x1 <= w - 5 and y1 <= h - 5,
        "mostly_fill": out.get("fill_fraction", 0) >= 0.5,
        "three_text_rows": bands >= 3}
    out["visible"] = all(out["checks"].values())
    return out


def captures():
    """(name, size, expect visible) of the 12 registered captures."""
    out = []
    for s in SIZES:
        for n in ("10000", "1000000"):
            for kind in ("recorded", "unrecorded"):
                out.append(("v-%s-%s-%dx%d.png" % (n, kind, *s), s, True))
        out.append(("v-10000-inspect-%dx%d.png" % s, s, True))
        out.append(("v-10000-hidden-%dx%d.png" % s, s, False))
    return out


def visible(a):
    jobs = [(os.path.join(a.dir, n), s, e, "capture") for n, s, e in captures()]
    # Complete G2's own two screenshots, and run 1's two failed ones.
    jobs += [(os.path.join(a.dir, "limit-%s.png" % n), SIZES[0], True, "G2 item 1") for n in ("10000", "1000000")]
    jobs += [(os.path.join(RUN1, "g2", "limit-%s.png" % n), SIZES[0], False, "run 1 (failed)") for n in ("10000", "1000000")]
    missing = [p for p, *_ in jobs if not os.path.exists(p)]
    jobs = [j for j in jobs if j[0] not in missing]
    with ProcessPoolExecutor(max_workers=6) as ex:
        res = list(ex.map(notice, [j[0] for j in jobs], [j[1] for j in jobs]))
    for r, (_, _, expect, role) in zip(res, jobs):
        r.update(role=role, expect_visible=expect, as_expected=r["visible"] == expect)
    out = {"missing": missing, "images": res,
           "controls_rejected": sum(not r["expect_visible"] for r in res) == 4
           and all(r["as_expected"] for r in res if not r["expect_visible"]),
           "notices_accepted": not missing and all(r["as_expected"] for r in res if r["expect_visible"])}
    dump(a.out, out)
    for r in res:
        print("%-34s %-14s visible %-5s rows %d box %s" % (r["file"], r["role"], r["visible"], r["text_rows"], r.get("box")))
    print("V1: notices accepted %s; controls rejected %s; missing %s"
          % (out["notices_accepted"], out["controls_rejected"], missing))
    return 0


# -------------------------------------------------------------------- check

def check(a):
    spec = importlib.util.spec_from_file_location("c", os.path.join(HERE, "exp050_check.py"))
    c = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(c)
    run = a.run
    at = lambda *r: os.path.join(run, *r)
    steps, one, harness = load(at("steps.json")), load(os.path.join(RUN1, "check.json")), []
    for k, v in steps.items():
        if isinstance(v, int) and v != 0 and k.startswith(("build_", "kn_", "k1", "scan", "v1", "p2_", "binary_scan", "carry")):
            harness.append("step %s exited %s" % (k, v))
    gate = load(at("carry.json"))
    sc, sc2, k1, kn = load(at("binary-scan.json")), load(at("flag-scan.json")), load(at("k", "k1.json")), load(at("k", "k1-kn.json"))
    if steps.get("feature_probe_control") != 0 or not sc["control_fires"] or not sc2["control_fires"]:
        harness.append("production-exclusion control did not fire")
    if kn["identical"] or not any(d.endswith("::wh_polar") for d in kn["differing_items"]):
        harness.append("KN did not fire in K1")
    v1 = load(at("g2", "visible.json"))
    if not v1["controls_rejected"]:
        harness.append("V1 accepted a hidden control or a failed run 1 screenshot")

    g2 = c.check_g2(steps, at, at("logs"))
    rows = c.p2_eval(at("p2"))
    replays = []
    for sub in sorted(os.listdir(at("p2", "fixed"))):
        rj = at("p2", "fixed", sub, "results.json")
        if os.path.exists(rj):
            replays += [t.get("replay_digest_match") for t in load(rj)["trials"] if str(t.get("workload", "")).startswith("stress")]

    # V2: every capture (and G2's own two screenshots) inspected by eye.
    ins_path = at("g2", "visual-inspection.json")
    ins = {e["file"]: e for e in load(ins_path)["images"]} if os.path.exists(ins_path) else {}
    v2, pending = [], []
    for im in v1["images"]:
        if im["role"].startswith("run 1"):
            continue
        e = ins.get(im["file"])
        if e is None or e.get("sha256") != sha(at("g2", im["file"])) or e.get("verdict") not in ("pass", "fail"):
            pending.append(im["file"])
        else:
            v2.append({"file": im["file"], "verdict": e["verdict"], "agrees_with_V1": (e["verdict"] == "pass") == im["as_expected"]})
    v_pass = (v1["notices_accepted"] and not pending and len(v2) == 14 and all(x["verdict"] == "pass" for x in v2))
    carried = {"K2": one["K2"]["pass"], "K2_refusal": one["K2_refusal"]["pass"], "G1": one["G1"]["pass"],
               "B1": one["B1"]["pass"], "B2": one["B2"]["pass"], "B3_records": one["B1_records"]["B3_pass"],
               "B4": one["B4"]["pass"], "P1": one["P1"]["pass"]}
    res = {
        "exclusion": steps.get("feature_exclusion") == 0 and sc["release_clean"] and sc2["pass"],
        "K1": k1["identical"] and k1["production_limit_is_constant"],
        "G2": all(x["pass"] for x in g2.values()),
        "V": v_pass,
        "V3 unit tests": steps.get("v3_viewer_tests") == 0,
        "standalone D (supplementary)": steps.get("s_standalone_d") == 0,
        "B3 (P2 replays)": len(replays) >= 3 and all(x is True for x in replays),
        "P2": not any(r["escalate"] for r in rows),
        "carry gate": gate["pass"]}
    if harness:
        d = "No result for the affected stage(s): harness failure."
    elif pending:
        d = "Pending visual inspection of %d image(s); no verdict." % len(pending)
    elif all(res.values()) and all(carried.values()):
        d = "The corrected guard meets every criterion. ADR-035 is drafted as proposed; adoption needs review. Run 1's failed verdict stands."
    else:
        d = "Not adopted: " + ", ".join([k for k, v in res.items() if not v] + [k for k, v in carried.items() if not v]) + " failed."
    out = {"schema": "exp050-addendum1-check/v1", "run": run, "decision": d, "rerun": res,
           "carried_from_run1": carried, "run1_check_sha256": sha(os.path.join(RUN1, "check.json")),
           "carry_gate": gate, "K1": k1, "KN_k1": kn, "flag_scan": sc2, "binary_scan": sc, "G2_items": g2,
           "V1": v1, "V2": v2, "V2_pending": pending, "P2_cells": rows, "P2_replays": replays,
           "harness_failures": harness, "steps": steps}
    dump(at("check.json"), out)
    lines = ["# EXP-050 addendum 1 check", "", "**Decision:** " + d, "", "| Rerun | Pass |", "|---|---|"]
    lines += ["| %s | %s |" % (k, "pass" if v else ("pending" if k == "V" and pending else "FAIL")) for k, v in res.items()]
    lines += ["", "| Carried from run 1 | Pass |", "|---|---|"] + ["| %s | %s |" % (k, "pass" if v else "FAIL") for k, v in carried.items()]
    lines += ["", "G2 items: " + ", ".join("%s %s" % (k, "pass" if x["pass"] else "FAIL") for k, x in g2.items()),
              "", "V1 controls rejected: %s" % v1["controls_rejected"], "", "Harness failures: %s" % (harness or "none")]
    with open(at("check.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines) + "\n")
    print("\n".join(lines))
    return 0


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name, args in (("carry", ["--out"]), ("scan", ["--release", "--validation", "--out"]),
                       ("visible", ["--dir", "--out"]), ("check", ["--run"])):
        p = sub.add_parser(name)
        for x in args:
            p.add_argument(x, required=True)
    a = ap.parse_args()
    return {"carry": carry, "scan": scan, "visible": visible, "check": check}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
