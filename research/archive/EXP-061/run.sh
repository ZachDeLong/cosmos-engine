#!/bin/sh
# Every run of EXP-061. From the repository root:
#   PYTHON=/path/to/python-with-rebound sh research/archive/EXP-061/run.sh reference
#   sh research/archive/EXP-061/run.sh ours          (needs the graphics card)
# NAME SEEDS RATIO TAU N STEPS SETTLE ORBITS HILL
set -e
here=research/archive/EXP-061
runs() {
  cat <<L
c05r5 $1 5 0.5 6000 500 15 30 0
c15r5 $1 5 1.5 6000 500 15 30 0
c05r10 $1 10 0.5 6000 500 15 30 0
c15r10 $1 10 1.5 6000 500 15 30 0
k05r1 $1 1 0.5 6000 500 15 30 0
g05r5 $2 5 0.5 7500 500 10 20 0.81
kg05r1 1,2 1 0.5 7500 500 10 20 0.81
g05r10 1,2 10 0.5 13400 500 10 20 0.81
L
}
each() {
  while read -r name seeds rest; do
    for s in $(echo "$seeds" | tr , ' '); do echo "$name $s $rest"; done
  done
}
case "$1" in
reference)
  { runs 1,2,3 1,2,3,4; echo "h05r10 1 10 0.5 6000 1000 15 30 0"; } | each |
    while read -r name s ratio tau n steps settle orbits hill; do
      echo "run $here/$name-$s.npz $ratio $tau $n $s $steps $settle $orbits $hill"
    done | xargs -P "${JOBS:-6}" -L 1 nice -n 19 "$PYTHON" research/notes/ring-sizes.py
  ;;
ours)
  runs 1,2,3 1,2,3,4,5,6,7,8 | each |
    while read -r name s ratio tau n steps settle orbits hill; do
      "${EXE:-target/release/examples/ring_sizes.exe}" run "$here/$name-$s.csv" \
        "$ratio" "$tau" "$n" "$s" "$steps" "$settle" "$orbits" "$hill" 10 </dev/null
    done
  ;;
esac
