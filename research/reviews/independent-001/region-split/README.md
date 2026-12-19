# Region-split reconstruction

Continuation of [independent review 001](../README.md). Standalone CPU f64 research code. Nothing here is engine code, nothing outside this directory was changed in the repository, no GPU was used. Written uncommitted; committed later at Zach's instruction (4854041).

Read in this order:

1. [RESULTS.md](RESULTS.md) — the answer, the sealed-case scorecard, costs, limits and generalisation.
2. [PROTOCOL.md](PROTOCOL.md) — pre-registered method, criteria, predictions and exact commands. Frozen before any sealed case; hashes in [FREEZE.txt](FREEZE.txt).
3. [DESIGN.md](DESIGN.md) — method description and the full exploratory log, including every abandoned variant and why.

Reproduce:

```sh
cd proto && cargo build --release
./target/release/region-split.exe selftest
cd .. && bash run_sealed.sh          # the sealed suite, about 50 minutes on 8 threads
awk -f summarize.awk runs/V1.tsv     # scorecard for one case
```

Layout: `proto/` Rust crate (integrator, forced/free model, grid, region controller, metrics); `runs/` raw output (`x*`, `t*`, `s*`, `r-*` exploratory; `V*`, `VD`, `N2`, `G2` sealed); `run_sealed.sh`, `summarize.awk`, `runs/edgelaw.awk` analysis helpers.

The process sets itself to idle priority. `proto/target/` is ignored.
