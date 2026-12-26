# ice.sh VIEWER.exe OUT.mp4 [WIDTHxHEIGHT] [pictures a frame] [balls]
# A boulder in 2 million balls of ice, seen from among them, in slow motion. The
# program is built with --features validation; its window is never shown. The first
# two seconds run fast, until the ice hangs above the boulder, and are cut off.
v=$1; o=$2; w=${3:-3840x2160}; n=${4:-4}; c=${5:-2000000}
"$v" --patch --patch-set particles=$c --patch-set warm=500 --validation-hide-limit-notice \
  --patch-set view=1.0,0.05,1.3 --patch-at 0:throw=30,300,20 \
  --record-speed 0:0.3 --record-speed 1.2:0.25 --record-speed 2.0:0.015 --record-speed 11:0.013 \
  --record-view 0:1.0,0.055,1.3,0 --record-view 2:0.98,0.06,1.25,0 --record-view 11:0.8,0.085,1.0,0 \
  --record "$o" --record-hidden --record-shutter $n --record-master --record-seconds 11 --window $w
