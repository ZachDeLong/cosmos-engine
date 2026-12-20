"""EXP-047 Amendment 2 decision (protocol "Amendment 2 · F with B").

    python scripts/exp047_amend2_select.py [TIMING_ROOT] [VERIFY_DIR] > out.json

Configurations: CTRL = A2+A+B+D (the original combination, matched control),
BF = B+F, EXT = A2+A+B+D+F; the incumbent baseline is the Stage 1 run in
research/archive/EXP-047/stage1/timing/none (re-read from TIMING_ROOT/none
if present). Applies the amendment's fixed rule and prints one JSON
document. Development data: exploratory.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(__file__))
import exp047_stage1_select as s1  # noqa: E402

ROOT = sys.argv[1] if len(sys.argv) > 1 else "target/exp-047/stage1/timing"
VERIFY = sys.argv[2] if len(sys.argv) > 2 else "target/exp-047/stage1/verify"
s1.ROOT = ROOT
s1.VERIFY = VERIFY
CTRL, BF, EXT = "A2+A+B+D", "B+F", "A2+A+B+D+F"
MIB = 1 << 20


def k_losses(new, base):
    losses = []
    for key, row in base["workloads"].items():
        if "k_checks" not in row:
            continue
        got = new["workloads"].get(key, {}).get("k_checks", {})
        for k, ok in row["k_checks"].items():
            if ok and not got.get(k, False):
                losses.append(f"{key} {k}")
    return losses


def smoke_rise(new, base):
    out = {}
    for w in ("playback", "compare2"):
        a = new["workloads"].get(f"1000000/{w}", {}).get("worst_p95")
        b = base["workloads"].get(f"1000000/{w}", {}).get("worst_p95")
        out[w] = None if a is None or b is None else a - b
    return out


def memory(summary, with_b):
    snap = max([r.get("snapshot_keyframe_bytes_max", 0) for r in summary["workloads"].values()] or [0])
    # B: 84 B per tracer per ring (three rings at most); all else ≤ 1 MiB.
    limit = (84 * 1_000_000 * 3 if with_b else 0) + MIB
    return {"bytes": snap, "limit": limit, "met": snap <= limit}


def pooled_cold_rate(summary):
    vals = [summary["workloads"].get(f"1000000/{w}", {}).get("seek_cold_rate_median") for w in s1.SEEK_WL]
    vals = [v for v in vals if v is not None]
    return s1.med(vals)


def main():
    inc = s1.summary("none")
    out = {"configs": {}}
    sums = {}
    for name in (CTRL, BF, EXT):
        sm = s1.summary(name)
        v = s1.verify(name)
        sums[name] = sm
        losses = k_losses(sm, inc)
        rise = smoke_rise(sm, inc)
        out["configs"][name] = {
            "summary": sm,
            "verify": v,
            "k_losses_vs_incumbent": losses,
            "smoke_rise_vs_incumbent_ms": rise,
            "rule2_vs_incumbent": not losses and all(x is not None and x < 1.0 for x in rise.values()),
            "memory": memory(sm, True),
            "pooled_1m_cold_rate": pooled_cold_rate(sm),
        }
    c, b, e = (out["configs"][x] for x in (CTRL, BF, EXT))
    # BF: does B remove F's aligned K1 failure?
    bf_k1 = []
    for key, row in inc["workloads"].items():
        if "k_checks" not in row:
            continue
        if row["k_checks"].get("K1 seek-frame p95 <= 33.3 ms"):
            got = sums[BF]["workloads"].get(key, {}).get("k_checks", {})
            bf_k1.append({
                "workload": key,
                "K1_H": got.get("K1 seek-frame p95 <= 33.3 ms"),
                "K1_G": got.get("K1g aligned seek-frame p95 <= 33.3 ms"),
            })
    b["establishes_b_removes_f_k1g_failure"] = all(x["K1_H"] and x["K1_G"] for x in bf_k1)
    b["k1_where_incumbent_passed"] = bf_k1
    c["qualifies"] = bool(c["verify"] and c["verify"]["pass"] and c["rule2_vs_incumbent"] and c["memory"]["met"])
    ext_vs_ctrl = k_losses(sums[EXT], sums[CTRL])
    thr = s1.improve(e["pooled_1m_cold_rate"], c["pooled_1m_cold_rate"], 0.25, False)
    e["k_losses_vs_ctrl"] = ext_vs_ctrl
    e["f_throughput_vs_ctrl"] = thr
    e["qualifies"] = bool(
        e["verify"] and e["verify"]["pass"]
        and e["rule2_vs_incumbent"]
        and not ext_vs_ctrl
        and e["memory"]["met"]
        and thr and thr["met"]
    )
    out["decision"] = EXT if e["qualifies"] else (CTRL if c["qualifies"] else "original fallback on CTRL")
    out["note"] = ("A's dispatch cap is inactive whenever F is on (F's step budget governs the frame); "
                   "EXT therefore runs A′+B+D+F with A switched on but without effect.")
    print(json.dumps(out, indent=2))


if __name__ == "__main__":
    main()
