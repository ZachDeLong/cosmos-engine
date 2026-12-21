"""EXP-050 K2 post-hoc analysis (exploratory, not a registered criterion).

CubeCL names a kernel's WGSL entry point `<name>_<8 hex>`, where the suffix
hashes the kernel's Rust TypeId and so depends on the crate's build, not on
the kernel. KN's tree was built without the viewer, so every kernel's text
differs from the comparator's by that suffix alone. This compares the
captured sources again with the suffix masked.

    python -I scripts/exp050_k2_posthoc.py --k DIR --out FILE
"""

import argparse
import difflib
import importlib.util
import json
import os
import re
import sys

SUFFIX = re.compile(r"\b(fn [a-z_0-9]+?)_[0-9a-f]{8}\(")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--k", required=True)
    ap.add_argument("--out", required=True)
    a = ap.parse_args()
    here = os.path.dirname(os.path.abspath(__file__))
    spec = importlib.util.spec_from_file_location("k", os.path.join(here, "exp050_kernels.py"))
    kern = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(kern)
    logs = {n: kern.parse_log(os.path.join(a.k, n + ".cubecl.log"))[0]
            for n in ("k2_candidate", "k2_comparator", "k2_kn")}
    masked = {n: {v["name"]: SUFFIX.sub(r"\1_#(", v["source"]) for v in ks.values()} for n, ks in logs.items()}
    out = {"note": "Post hoc, exploratory: K2 comparison with the build-dependent entry-point suffix masked."}
    for a_, b_ in (("k2_candidate", "k2_comparator"), ("k2_kn", "k2_comparator")):
        A, B = masked[a_], masked[b_]
        diff = sorted(n for n in set(A) | set(B) if A.get(n) != B.get(n))
        detail = {}
        for n in diff:
            detail[n] = [l for l in difflib.unified_diff(B.get(n, "").splitlines(), A.get(n, "").splitlines(), lineterm="", n=0)
                         if l[:1] in "+-" and l[:3] not in ("+++", "---")]
        out["%s vs %s" % (a_, b_)] = {"kernels": len(A), "differing_after_masking": diff, "lines": detail}
    json.dump(out, open(a.out, "w", encoding="utf-8"), indent=1)
    for k, v in out.items():
        if isinstance(v, dict):
            print(k, "-> differing:", v["differing_after_masking"], [l for ls in v["lines"].values() for l in ls][:6])
    return 0


if __name__ == "__main__":
    sys.exit(main())
