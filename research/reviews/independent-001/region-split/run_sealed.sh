#!/usr/bin/env bash
# Sealed confirmatory suite, exactly as frozen in PROTOCOL.md. Run once.
cd "$(dirname "$0")"
B=proto/target/release/region-split.exe
C="grid=513x64 trig=0.2 c1=0.0125 c2=0.0025 tol=2.5e-4 nu=0.1 ppc=4 steps=128 pin=1 rem=elem ups=8 threads=8"
run() { local name=$1; shift; echo "$(date +%H:%M:%S) start $name"; $B case "$@" > runs/$name.tsv 2> runs/$name.err; echo "$(date +%H:%M:%S) end $name exit $?"; }
run V1  $C label=V1  seed=777001 pseed=778001 T=2000 audit=16384 strides=4x1
run V2  $C label=V2  seed=777002 pseed=778002 mu=3e-5 T=1000 audit=16384 strides=4x1
run V3  $C label=V3  seed=777003 pseed=778003 mu=3e-4 T=300 audit=16384
run V4  $C label=V4  seed=777004 pseed=778004 ring=0.60,0.90 T=1000 audit=16384 strides=4x1
run V5  $C label=V5  seed=777005 pseed=778005 edits=150.37:4e-5,420.61:1.5e-5 T=800 audit=16384 demote=1
run V7  $C label=V7  seed=777007 pseed=778007 sigma_e=1e-3 T=400 audit=16384
run N2  $C label=N2  seed=777001 pseed=778001 T=400.61 audit=16384 pin=0
run G2  $C label=G2  seed=777001 pseed=778001 T=400.61 audit=16384 order=2 steps=40 nodesteps=40
run VD  ${C/grid=513x64/grid=1025x128} label=VD seed=777001 pseed=778001 T=400.61 audit=16384 strides=1x1,8x2
run V1L $C label=V1L seed=777001 pseed=778001 T=8000.29 audit=4096
run V6  $C label=V6  seed=777006 pseed=778006 T=2000 audit=200000 dens=1
echo "$(date +%H:%M:%S) ALL DONE"
