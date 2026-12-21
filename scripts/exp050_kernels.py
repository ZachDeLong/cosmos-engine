"""EXP-050 kernel identity (docs/validation/phase-wrap-guard-protocol.md, K).

    python -I scripts/exp050_kernels.py k1 --tree DIR --base REV --out FILE
    python -I scripts/exp050_kernels.py k2 --a LOG --b LOG --out FILE
    python -I scripts/exp050_kernels.py scan --release EXE... --validation EXE... --out FILE

k1: every `#[cube]` / `#[cube(...)]` item in crates/cosmos-gpu/src of the
tree is compared, byte for byte, with the same item at REV (from git). The
other changes in those files (host code) are listed. The production branch
of `effective_last_tick()` must be the constant `LAST_SUPPORTED_TICK`.

k2: two CubeCL compilation logs (CUBECL_DEBUG_LOG, Full) are parsed into
kernel ID -> WGSL source. The sets must be identical, every expected kernel
present and every source nonempty.
"""

import argparse
import difflib
import json
import os
import re
import subprocess
import sys

CUBE_ATTR = re.compile(r"^\s*#\[cube(\(.*\))?\]\s*$")
FN_NAME = re.compile(r"\bfn\s+([A-Za-z_][A-Za-z0-9_]*)")
EXPECTED_KERNELS = [
    "cosmos_gpu::wh::wh_polar::WhPolar",
    "cosmos_gpu::replay_kernel::wh_polar_replay::WhPolarReplay",
    "cosmos_gpu::replay_kernel::copy_words::CopyWords",
    "cosmos_gpu::replay_kernel::checksum_words::ChecksumWords",
    "cosmos_gpu::profile::radial_hist::RadialHist",
]


def git_show(rev, path):
    r = subprocess.run(["git", "show", "%s:%s" % (rev, path)], capture_output=True)
    if r.returncode != 0:
        return None
    return r.stdout.decode("utf-8")


def brace_end(text, start):
    """Index just past the brace block opening at or after `start`."""
    i = text.index("{", start)
    depth, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            i = text.index("\n", i)
            continue
        if text.startswith("/*", i):
            i = text.index("*/", i) + 2
            continue
        if c == '"':
            i += 1
            while text[i] != '"':
                i += 2 if text[i] == "\\" else 1
        elif c == "'" and re.match(r"'(\\.|[^\\'])'", text[i:i + 4]):
            i = text.index("'", i + 1)
        elif c == "{":
            depth += 1
        elif c == "}":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    raise ValueError("unbalanced braces")


def cube_items(text):
    """(name, item text) for every #[cube] item, plus text with them removed."""
    items, rest, pos = {}, [], 0
    lines = text.splitlines(keepends=True)
    offs, o = [], 0
    for ln in lines:
        offs.append(o)
        o += len(ln)
    i = 0
    while i < len(lines):
        if CUBE_ATTR.match(lines[i]):
            start = offs[i]
            m = FN_NAME.search(text, start)
            end = brace_end(text, m.end())
            name = m.group(1)
            items[name] = text[start:end]
            rest.append(text[pos:start])
            pos = end
            while i < len(lines) and offs[i] < end:
                i += 1
            continue
        i += 1
    rest.append(text[pos:])
    return items, "".join(rest)


def k1(a):
    src_dir = os.path.join(a.tree, "crates", "cosmos-gpu", "src")
    files = sorted(f for f in os.listdir(src_dir) if f.endswith(".rs"))
    out = {"tree": os.path.abspath(a.tree), "base": a.base, "files": [], "differing_items": [],
           "missing_items": [], "added_items": [], "cube_items": 0}
    for f in files:
        rel = "crates/cosmos-gpu/src/" + f
        now = open(os.path.join(src_dir, f), encoding="utf-8").read().replace("\r\n", "\n")
        old = git_show(a.base, rel)
        if old is None:
            items, _ = cube_items(now)
            out["added_items"] += ["%s::%s" % (f, k) for k in items]
            continue
        old = old.replace("\r\n", "\n")
        ni, nrest = cube_items(now)
        oi, orest = cube_items(old)
        out["cube_items"] += len(oi)
        for k in sorted(set(ni) | set(oi)):
            if k not in ni:
                out["missing_items"].append("%s::%s" % (f, k))
            elif k not in oi:
                out["added_items"].append("%s::%s" % (f, k))
            elif ni[k] != oi[k]:
                out["differing_items"].append("%s::%s" % (f, k))
        host = [l for l in difflib.unified_diff(orest.splitlines(), nrest.splitlines(), lineterm="", n=0)
                if l.startswith(("+", "-")) and not l.startswith(("+++", "---"))]
        if host:
            out["files"].append({"file": rel, "host_lines_changed": len(host), "cube_items": len(oi)})
    replay = open(os.path.join(a.tree, "crates", "cosmos-core", "src", "replay.rs"), encoding="utf-8").read()
    prod = re.search(r'#\[cfg\(not\(feature = "validation"\)\)\]\s*#\[inline\]\s*'
                     r'pub const fn effective_last_tick\(\) -> u64 \{\s*LAST_SUPPORTED_TICK\s*\}', replay)
    out["production_limit_is_constant"] = bool(prod)
    out["identical"] = (not out["differing_items"] and not out["missing_items"]
                        and not out["added_items"] and out["cube_items"] > 0)
    json.dump(out, open(a.out, "w", encoding="utf-8"), indent=1)
    print("K1: %d cube items at base; identical %s; differing %s; constant limit %s"
          % (out["cube_items"], out["identical"], out["differing_items"], out["production_limit_is_constant"]))
    return 0


def parse_log(path):
    text = open(path, encoding="utf-8", errors="replace").read().replace("\r\n", "\n")
    blocks = re.findall(r"\[START_KERNEL_COMPILATION\]\n(.*?)\[END_KERNEL_COMPILATION\]", text, re.S)
    kernels = {}
    for b in blocks:
        name = re.search(r"^name: (.*)$", b, re.M).group(1).strip()
        kid = b.split("source:")[0].strip()
        src = re.search(r"```wgsl\n(.*?)```", b, re.S)
        kernels[kid] = {"name": name, "source": src.group(1) if src else ""}
    return kernels, len(blocks)


def k2(a):
    ka, na = parse_log(a.a)
    kb, nb = parse_log(a.b)
    names_a = sorted({v["name"] for v in ka.values()})
    out = {"a": a.a, "b": a.b, "entries": [na, nb], "kernels": [len(ka), len(kb)],
           "names": names_a,
           "missing_expected": [e for e in EXPECTED_KERNELS if e not in names_a],
           "empty_sources": [v["name"] for v in list(ka.values()) + list(kb.values()) if not v["source"].strip()],
           "only_in_a": sorted(ka[k]["name"] for k in set(ka) - set(kb)),
           "only_in_b": sorted(kb[k]["name"] for k in set(kb) - set(ka)),
           "differing_source": sorted(ka[k]["name"] for k in set(ka) & set(kb)
                                      if ka[k]["source"] != kb[k]["source"])}
    out["complete"] = (na > 0 and nb > 0 and not out["missing_expected"] and not out["empty_sources"])
    out["identical"] = (out["complete"] and not out["only_in_a"] and not out["only_in_b"]
                        and not out["differing_source"])
    json.dump(out, open(a.out, "w", encoding="utf-8"), indent=1)
    print("K2: %s vs %s: %d/%d kernels; complete %s; identical %s; differing %s"
          % (os.path.basename(a.a), os.path.basename(a.b), len(ka), len(kb), out["complete"],
             out["identical"], out["differing_source"]))
    return 0


# Literal markers that exist only in validation code (protocol 3.3; D3 in
# the deviation log: function names are not kept in release executables).
MARKERS = [b"--validation-limit", b"validation build: effective last tick",
           b"the validation limit only lowers L"]


def scan(a):
    def hits(path):
        data = open(path, "rb").read()
        return {m.decode(): (m in data) for m in MARKERS}
    out = {"markers": [m.decode() for m in MARKERS],
           "release": {p: hits(p) for p in a.release},
           "validation": {p: hits(p) for p in a.validation}}
    out["release_clean"] = all(not any(h.values()) for h in out["release"].values())
    out["control_fires"] = all(all(h.values()) for h in out["validation"].values())
    json.dump(out, open(a.out, "w", encoding="utf-8"), indent=1)
    print("scan: release clean %s; control fires %s" % (out["release_clean"], out["control_fires"]))
    return 0


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p1 = sub.add_parser("k1")
    p1.add_argument("--tree", default=".")
    p1.add_argument("--base", required=True)
    p1.add_argument("--out", required=True)
    p2 = sub.add_parser("k2")
    p2.add_argument("--a", required=True)
    p2.add_argument("--b", required=True)
    p2.add_argument("--out", required=True)
    p3 = sub.add_parser("scan")
    p3.add_argument("--release", nargs="+", required=True)
    p3.add_argument("--validation", nargs="+", required=True)
    p3.add_argument("--out", required=True)
    a = ap.parse_args()
    return {"k1": k1, "k2": k2, "scan": scan}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
