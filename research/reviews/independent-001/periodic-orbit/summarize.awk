# Per-case summary of a region-split run file against the frozen criteria.
# usage: awk -f summarize.awk runs/V1.tsv
BEGIN { FS="\t"; tol=2.5e-4 }
/^# .*: t=/ { if (match($0, /direct0 [0-9.]+/)) d0=substr($0,RSTART+8,RLENGTH-8); if (match($0, /promoted [0-9.]+/)) pr=substr($0,RSTART+9,RLENGTH-9) }
$3=="bulk" { nb=$4; if ($18+0>0) { c1bad+=$18; c1when=c1when" t="$2":"$18 } if ($7+0>bmax) bmax=$7+0; if ($10+0>bvmax) bvmax=$10+0;
  if ($12+0>a99) a99=$12+0; if ($13+0>amax) amax=$13+0; if ($14+0>e99) e99=$14+0; if ($16+0>t99) t99=$16+0; if ($17+0>tmax) tmax=$17+0;
  if ($2==10) { c2p=$8; c2v=$11 } }
$3=="promoted" { np=$4; pp99=$6; pover=$18 }
$3=="all" { na=$4; if ($6+0>all99) all99=$6+0; if ($7+0>allmax) allmax=$7+0; lastt=$2; if ($18+0>0) allover=allover" t="$2":"$18 }
$3 ~ /^R1_/ && $3 ~ /_all$/ { if ($6+0>1e-3 && !(($3) in rfail)) rfail[$3]=$2 }
END {
  printf "case %s  final t=%s  audit=%d\n", $1, lastt, na
  printf "  direct from start %.4f  promoted %.4f  total %.4f\n", d0, np/na, d0+np/na
  printf "  C1 bulk over tolerance: %s\n", (c1bad>0 ? c1bad" tracer-checkpoints ("c1when" )" : "none")
  printf "     bulk max pos %.2e  max vel %.2e  phase p99 %.2e max %.2e\n", bmax, bvmax, t99, tmax
  printf "  C2 at 10 periods: pos rms/signal %.2e  vel rms/signal %.2e\n", c2p, c2v
  printf "  C3 bulk da p99 %.2e max %.2e   C4 bulk de p99 %.2e\n", a99, amax, e99
  printf "  C5 promoted: %.4f of all, final p99 %.2e, over tolerance %d of %d\n", np/na, pp99, pover, np
  printf "  C6 all: p99 max %.2e  max %.2e  over tolerance:%s\n", all99, allmax, (allover==""?" none":allover)
  for (k in rfail) printf "  comparator %s first exceeds p99 1e-3 at t=%s\n", k, rfail[k]
}
