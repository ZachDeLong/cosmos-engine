# Tolerance edge per resonance from "# TR" lines (bulk audit tracers at the
# final checkpoint). Field 2 = initial radius, field 11 = hybrid error norm.
# Edge = largest relative distance from the resonance, within `lim`, at which
# a reconstructed tracer exceeds thr (default half the tolerance).
# Repair after the positive control (see DESIGN.md, F1): a first-order edge
# ignores tracers within 0.004 of a second-order resonance, which have their
# own edge; otherwise 9:7 at +0.0245 from 4:3 is counted as 4:3's edge.
BEGIN { FS="\t"; if (thr=="") thr=1.25e-4
  for (j=2;j<=5;j++) { nm[++n]=j ":" (j-1); ar[n]=((j-1)/j)^(2/3); lim[n]=0.03; ord[n]=1 }
  for (p=5;p<=11;p+=2) { nm[++n]=p ":" (p-2); ar[n]=((p-2)/p)^(2/3); lim[n]=0.004; ord[n]=2 } }
$1=="# TR" { a=$2; e=$11; bad=(e!=e || e=="NaN" || e=="inf" || e+0>thr); tot++; if (bad) nbad++
  near2=0; for (i=1;i<=n;i++) if (ord[i]==2) { x=a/ar[i]-1; if (x<0) x=-x; if (x<=lim[i]) near2=1 }
  claimed=0
  for (i=1;i<=n;i++) { x=a/ar[i]-1; if (x<0) x=-x; if (x>lim[i]) continue; if (ord[i]==1 && near2) continue
    cnt[i]++; claimed=1; if (bad) { nb[i]++; if (x>edge[i]) edge[i]=x } }
  if (bad && !claimed) { nfar++; farlist=farlist " " a } }
END { printf "bulk tracers %d, over threshold %d, of which outside every window %d%s\n", tot, nbad, nfar, (nfar>0 && nfar<12 ? " (" farlist " )" : "")
  for (i=1;i<=n;i++) if (cnt[i]>0) printf "  %s\tedge %.4f\t%d over of %d within %.3f\n", nm[i], edge[i], nb[i], cnt[i], lim[i] }
