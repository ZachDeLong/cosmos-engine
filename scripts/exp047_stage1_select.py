"""EXP-047 Stage 1 selection (protocol "Selection rules (fixed now)").

    python scripts/exp047_stage1_select.py [TIMING_ROOT] [VERIFY_DIR] > out.json

Reads scripts/exp047-stage1.ps1 output (TIMING_ROOT/<config>/{seek,smoke}/)
and the seek-verify reports (VERIFY_DIR/<config>.json), applies the fixed
selection rules to each candidate against the incumbent ("none"), and
prints one JSON document. Development data only: exploratory.
"""

import glob
import json
import os
import statistics
import sys

ROOT = sys.argv[1] if len(sys.argv) > 1 else "target/exp-047/stage1/timing"
VERIFY = sys.argv[2] if len(sys.argv) > 2 else "target/exp-047/stage1/verify"
SCALES = [10000, 100000, 1000000]
SEEK_WL = ["seek", "seek-long", "seek-cold"]
CANDS = ["A2", "A", "B", "D", "F", "C"]


def load(cfg, part):
    p = os.path.join(ROOT, cfg, part, "results.json")
    return json.load(open(p, encoding="utf-8")) if os.path.exists(p) else None


def trials(res, n, w):
    return [t for t in res["trials"] if t["tracers"] == n and t["workload"] == w]


def raw_trials(cfg, n, w):
    out = []
    for f in sorted(glob.glob(os.path.join(ROOT, cfg, "seek", "trials", str(n), w, "trial-*.json"))):
        if f.endswith((".gpu.json",)):
            continue
        try:
            out.append(json.load(open(f, encoding="utf-8")))
        except Exception:
            pass
    return out


def med(v):
    return statistics.median(v) if v else None


def k_pass(t):
    return {k: v for k, v in t["checks"].items() if k.startswith("K")}


def summary(cfg):
    res = load(cfg, "seek")
    smoke = load(cfg, "smoke")
    s = {"config": cfg, "workloads": {}}
    if not res:
        return s
    for n in SCALES:
        for w in SEEK_WL:
            ts = trials(res, n, w)
            if not ts:
                continue
            a = [t["seek_attribution"] for t in ts]
            row = {
                "trials": len(ts),
                "pass_all": all(t["pass"] for t in ts),
                "k_checks": {
                    **{k: all(k_pass(t).get(k, False) for t in ts) for k in k_pass(ts[0])},
                    # K1 must also hold under the aligned estimator G.
                    "K1g aligned seek-frame p95 <= 33.3 ms": all(t["seek_attribution"]["k1_g_pass"] for t in ts),
                },
                "h_p95_median": med([x["h"]["p95"] for x in a if x["h"]["p95"] is not None]),
                "g_p95_median": med([x["g"]["p95"] for x in a if x["g"]["p95"] is not None]),
                "g_p99_median": med([x["g"]["p99"] for x in a if x["g"]["p99"] is not None]),
                "g_max": max([x["g"]["max"] or 0 for x in a]),
                "g_over_100": sum(x["g"]["over_100ms"] for x in a),
                "h_over_100": sum(x["h"]["over_100ms"] for x in a),
                "rebuild_g_max": max([x["rebuild_g"]["max"] or 0 for x in a]),
                "rebuild_op_ms_median": med([x["rebuild_op_ms"]["p50"] for x in a if x["rebuild_op_ms"]["p50"] is not None]),
                "seek_rate_median": med([t["seek_rate_median"] for t in ts if t["seek_rate_median"] is not None]),
                "seek_cold_rate_median": med([t.get("seek_cold_rate_median") for t in ts if t.get("seek_cold_rate_median") is not None]),
                "short_seek_ms_max": max([t["short_seek_ms_max"] or 0 for t in ts]),
                "seeks_cold": sum(t.get("seeks_cold", 0) for t in ts),
                "seeks_warm": sum(t.get("seeks_warm", 0) for t in ts),
                "landing_mismatches": sum(t["landing_mismatches"] for t in ts),
                "steps_after_cancel": sum(t["steps_after_cancel"] for t in ts),
                "gpu_proc_dedicated_mib_max": max([t.get("gpu_proc_dedicated_mib_max") or 0 for t in ts]),
            }
            # Backward seeks (restarted, completed) wall time, and warm ones.
            back, warm_back = [], []
            back_by_target = {}
            warm_targets = []
            kf = None
            snap = 0
            for r in raw_trials(cfg, n, w):
                kf = r.get("keyframes") or kf
                snap = max(snap, r.get("snapshot_keyframe_bytes") or 0)
                for sk in r["seeks"]:
                    if not sk["in_window"] or sk["cancelled"]:
                        continue
                    backward = sk["expected_landing"] < sk["from_tick"]
                    if backward:
                        back.append(sk["wall_ms"])
                        back_by_target.setdefault(sk["requested"], []).append(sk["wall_ms"])
                        if sk.get("cold") is False:
                            warm_back.append(sk["wall_ms"])
                            warm_targets.append(sk["requested"])
            row["backward_seek_ms_median"] = med(back)
            row["backward_seek_ms_by_target"] = {str(k): v for k, v in back_by_target.items()}
            row["warm_backward_targets"] = warm_targets
            row["warm_backward_seek_ms_median"] = med(warm_back)
            row["warm_backward_seeks"] = len(warm_back)
            row["keyframes_last_trial"] = kf
            row["snapshot_keyframe_bytes_max"] = snap
            s["workloads"][f"{n}/{w}"] = row
    if smoke:
        for w in ["playback", "compare2"]:
            ts = trials(smoke, 1000000, w)
            if ts:
                s["workloads"][f"1000000/{w}"] = {
                    "trials": len(ts),
                    "pass_all": all(t["pass"] for t in ts),
                    "worst_p95": max(t["frame_ms_p95"] for t in ts),
                }
    return s


def verify(cfg):
    p = os.path.join(VERIFY, f"{cfg}.json")
    if not os.path.exists(p):
        return None
    v = json.load(open(p, encoding="utf-8"))
    out = {"pass": v["pass"], "runs": len(v["runs"]),
           "mismatched_runs": [f'{r["record"]}:{r["run"]}' for r in v["runs"] if r["mismatches"]],
           "captures": sum(r["candidate_captures"] for r in v["runs"]),
           "v2_cancels": sum(r["v2_cancels"] for r in v["runs"]),
           "v3_live": [r["v3_live_match"] for r in v["runs"] if r["v3_live_match"] is not None],
           "power": all(r["power_check_detected"] for r in v["runs"])}
    if cfg == "C":
        out["injected"] = sum(r["injected_corruptions"] for r in v["runs"])
        out["caught"] = sum((r["keyframes"] or {}).get("check_failures", 0) for r in v["runs"])
    return out


def improve(new, old, frac, lower_is_better=True):
    if new is None or old is None or old == 0:
        return None
    change = (old - new) / old if lower_is_better else (new - old) / old
    return {"incumbent": old, "candidate": new, "change": change, "required": frac, "met": change >= frac}


def main():
    inc = summary("none")
    out = {"incumbent": inc, "candidates": {}}
    W = lambda s, k, f: s["workloads"].get(k, {}).get(f)
    for c in CANDS:
        s = summary(c)
        v = verify(c)
        if c == "C":
            ev = verify("C-evict")
            if v is not None:
                v["evict"] = ev
        # Rule 1 metrics pool the seek, seek-long and seek-cold trials at the
        # scale (the protocol names no single workload), except C, whose rule
        # names the 10-minute record (seek-long).
        def pooled(cfg_sum, n, f, agg):
            vals = [cfg_sum["workloads"].get(f"{n}/{w}", {}).get(f) for w in SEEK_WL]
            vals = [x for x in vals if x is not None]
            return agg(vals) if vals else None
        rule1 = {}
        if c in ("A2", "A"):
            for f in ("h_p95_median", "g_p95_median"):
                rule1[f"10k {f}"] = improve(pooled(s, 10000, f, med), pooled(inc, 10000, f, med), 0.25)
        elif c == "B":
            rule1["1M worst backward-seek frame (G)"] = improve(pooled(s, 1000000, "rebuild_g_max", max), pooled(inc, 1000000, "rebuild_g_max", max), 0.5)
        elif c == "D":
            rule1["1M replay rate"] = improve(pooled(s, 1000000, "seek_rate_median", med), pooled(inc, 1000000, "seek_rate_median", med), 0.10, False)
        elif c == "F":
            rule1["1M cold replay rate"] = improve(pooled(s, 1000000, "seek_cold_rate_median", med), pooled(inc, 1000000, "seek_cold_rate_median", med), 0.25, False)
        elif c == "C":
            # Paired: the incumbent's backward seeks to the same requested
            # targets that C served from a keyframe (the seek cycle is the
            # same in every configuration).
            cw = s["workloads"].get("1000000/seek-long", {})
            iw = inc["workloads"].get("1000000/seek-long", {})
            ib = iw.get("backward_seek_ms_by_target", {})
            paired = [x for t in set(cw.get("warm_backward_targets", [])) for x in ib.get(str(t), [])]
            rule1["1M seek-long warm backward seek vs incumbent backward seeks to the same targets"] = improve(
                cw.get("warm_backward_seek_ms_median"), med(paired), 0.5)
            rule1["(unpaired, as first computed) vs all incumbent backward seeks"] = None
            unpaired = improve(cw.get("warm_backward_seek_ms_median"), iw.get("backward_seek_ms_median"), 0.5)
            out.setdefault("notes", {})["C_unpaired_rule1"] = unpaired
            del rule1["(unpaired, as first computed) vs all incumbent backward seeks"]
        met1 = bool(rule1) and all(r is not None and r["met"] for r in rule1.values())
        # Rule 2: no K criterion lost where the incumbent passed; 1M smoke p95 rise < 1 ms.
        losses = []
        for key, row in inc["workloads"].items():
            if "k_checks" not in row:
                continue
            new = s["workloads"].get(key, {}).get("k_checks", {})
            for k, ok in row["k_checks"].items():
                if ok and not new.get(k, False):
                    losses.append(f"{key} {k}")
        smoke = {}
        for w in ("playback", "compare2"):
            a, b = W(s, f"1000000/{w}", "worst_p95"), W(inc, f"1000000/{w}", "worst_p95")
            smoke[w] = {"incumbent": b, "candidate": a, "rise_ms": (a - b) if a is not None and b is not None else None}
        rule2 = not losses and all(x["rise_ms"] is not None and x["rise_ms"] < 1.0 for x in smoke.values())
        # Rule 3: memory.
        mib = 1 << 20
        snap = max([r.get("snapshot_keyframe_bytes_max", 0) for r in s["workloads"].values()] or [0])
        if c == "B":
            rule3 = {"bytes": snap, "limit": 84 * 1_000_000 * 3, "met": snap <= 84 * 1_000_000 * 3}
        elif c == "C":
            rule3 = {"bytes": snap, "limit": 512 * mib, "met": snap <= 512 * mib}
        else:
            rule3 = {"bytes": snap, "limit": mib, "met": snap <= mib}
        out["candidates"][c] = {
            "summary": s,
            "verify": v,
            "rule1_target": rule1,
            "rule1_met": met1,
            "rule2_no_regression": {"k_losses": losses, "smoke_1m": smoke, "met": rule2},
            "rule3_memory": rule3,
            "selected": bool(v and v["pass"] and met1 and rule2 and rule3["met"]),
        }
    print(json.dumps(out, indent=2))


if __name__ == "__main__":
    main()
