#!/usr/bin/env bash
# Sealed suite for the periodic-orbit study. Each case once, in the frozen
# order, with the frozen flags (PROTOCOL.md). Usage: bash run_sealed.sh
set -u
cd "$(dirname "$0")"
BIN=./proto/target/release/po-recon.exe
C="model=po1 grid=1025x64 trig=0.2 c1=0.005 c2=0.001 nu=1e9 tol=2.5e-4 ppc=4 steps=128 pin=1 rem=elem ups=8 tda=1e-4 threads=8"
run() { local name=$1; shift; echo "$(date +%H:%M:%S) start $name" >> runs/sealed.log; "$BIN" case "$@" > "runs/$name.tsv" 2> "runs/$name.err"; echo "$(date +%H:%M:%S) done  $name (exit $?)" >> runs/sealed.log; [ -s "runs/$name.err" ] || rm -f "runs/$name.err"; }
run P1   label=P1  seed=888001 pseed=889001 T=2000 audit=16384 $C
run P2   label=P2  seed=888002 pseed=889002 mu=3e-5 T=1000 audit=16384 $C
run P8   label=P8  seed=888008 pseed=889008 edits=120.37:3e-5,350.61:1.2e-5 T=700 audit=16384 $C
run P10  label=P10 seed=888010 pseed=889010 sigma_e=1e-4 T=1000 audit=16384 $C
run P11  label=P11 seed=888011 pseed=889011 sigma_e=3e-4 T=1000 audit=16384 $C
run P4   label=P4  seed=888004 pseed=889004 sigma_e=1e-3 T=1000 audit=16384 $C
run P5   label=P5  seed=888005 pseed=889005 sigma_e=3e-3 T=400 audit=16384 $C
run P6   label=P6  seed=888006 pseed=889006 sigma_e=1e-2 T=400 audit=16384 $C
run P7   label=P7  seed=888007 pseed=889007 sigma_e=3e-2 T=400 audit=16384 $C
run P3   label=P3  seed=888003 pseed=889003 mu=1e-4 T=600 audit=16384 $C
run P1v2e label=P1v2e seed=888001 pseed=889001 T=2000 audit=16384 model=lin grid=513x64 trig=0.2 c1=0.0125 c2=0.0025 nu=0.1 threads=8
run P9   label=P9  seed=888009 pseed=889009 T=2000 audit=200000 dens=1 $C
run P1L  label=P1L seed=888001 pseed=889001 T=8000.29 audit=4096 $C
echo "$(date +%H:%M:%S) ALL DONE" >> runs/sealed.log
