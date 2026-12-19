# Modelled per-frame GPU cost and D2 thresholds. Not a measurement.
# Inputs: cs = project-measured GPU cost per tracer-step (ns), 40 steps per
# period, 60 frames per second, one reconstruction of every bulk tracer per
# frame unless fr (reconstructions per second) is given.
# usage: awk -f econ.awk
function row(name, N, f, np, k,    i, S, rec, stp, dir, hyb, par, thr) {
  printf "\n%s: N=%.0e, f=%.4f, nodes+probes=%d, reconstruction = %.1f step-equivalents (%.3f ns)\n", name, N, f, np, k, k*cs
  printf "  integrated trajectories %d (saving %.2fx; ceiling %.2fx)\n", N*f+np, N/(N*f+np), 1/f
  for (i=1;i<=4;i++) { S=rate[i]*40/fr
    dir=N*S*cs*1e-6; rec=N*(1-f)*k*cs*1e-6; stp=(N*f+np)*S*cs*1e-6; hyb=rec+stp
    par=S*(1-f-np/N)/(1-f); thr=S*(1/3-f-np/N)/(1-f)
    printf "  %6.1f periods/s  S=%7.3f  direct %8.4f ms  hybrid %8.4f ms (recon %.4f + steps %.4f)  ratio %8.3f | parity needs <= %7.3f steps (%.4f ns), one-third needs <= %s\n", rate[i], S, dir, hyb, rec, stp, hyb/dir, par, par*cs, (thr>0 ? sprintf("%.3f steps (%.4f ns)", thr, thr*cs) : "impossible at this N")
  }
}
BEGIN { cs=0.037; if (fr=="") fr=60; split("0.1 5 100 417", rate, " ")
  printf "c_s = %.3f ns per tracer-step, reconstructions per second = %g\n", cs, fr
  kpo=1.75/0.0564; kv=1.28/0.0564
  row("B1 (P1), measured CPU ratio", 1e6, 0.1226, 70720, kpo)
  row("B1 (P1), optimistic 3 steps", 1e6, 0.1226, 70720, 3)
  row("B1 (P1), measured CPU ratio", 1e7, 0.1226, 70720, kpo)
  row("B1 (P2, mu 3e-5), measured CPU ratio", 1e6, 0.2439, 70720, kpo)
  row("v2e (V1), measured CPU ratio", 1e6, 0.298, 35904, kv)
  row("v2e (V1), optimistic 3 steps", 1e6, 0.298, 35904, 3)
  row("v2e (V1), measured CPU ratio", 1e7, 0.298, 35904, kv)
}
