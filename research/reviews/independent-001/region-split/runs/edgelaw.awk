# max |along-track error| of bulk audit tracers by distance to the nearest
# first-order resonance. Input: "# TR" lines.
BEGIN { FS="\t"; for (j=2;j<=9;j++) res[j]=((j-1)/j)^(2/3);
  nb=split("0.002 0.003 0.004 0.006 0.008 0.012 0.016 0.024 0.032 0.048 1", edge, " ") }
{ a=$2; d=1; for (j in res) { x=a-res[j]; if (x<0) x=-x; if (x<d) d=x }
  v=$5; if (v<0) v=-v; r=$4; if (r<0) r=-r; if (r>v) v=r;
  for (b=1;b<=nb;b++) if (d<edge[b]) { n[b]++; if (v>m[b]) m[b]=v; s[b]+=v; break } }
END { for (b=1;b<=nb;b++) if (n[b]>0) printf "  d<%s\tn=%d\tmax=%.2e\tmean=%.2e\n", edge[b], n[b], m[b], s[b]/n[b] }
