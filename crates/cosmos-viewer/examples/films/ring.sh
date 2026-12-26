# ring.sh VIEWER.exe OUT.mp4 [WIDTHxHEIGHT] [pictures a frame] [sunlight, degrees]
# A moon of 4e-5 planet masses ploughs through 50 million particles in slow motion.
# The program is built with --features validation; its window is never shown. The
# first two and a half seconds run fast, to get to the moment, and are cut off.
# The brightness is for 4K: light a pixel gets goes with its area (0.33 at 1080p).
v=$1; o=$2; w=${3:-3840x2160}; n=${4:-4}; s=${5:-205}
"$v" --tracers 50000000 --solid --no-slow --validation-hide-limit-notice \
  --speed 0.02 --script-moon 40:mass,0,4e-5 --script-moon 50:throw,0,0.6274,-0.6093,-0.3489,0.0 \
  --record-look orbit=0 --record-look shock=0 --record-look exposure=1.5 --record-look brightness=1.3 --record-look sun=$s \
  --record-speed 0:0.05 --record-speed 1.5:0.03 --record-speed 2.6:0.012 --record-speed 10:0.012 \
  --record-view 0:0.7,0.05,0.36,1,0.13,0.03 --record-view 2.5:0.5,0.035,0.31,1,0.15,0.04 \
  --record-view 6:0.22,0.06,0.25,1,0.12,0.03 --record-view 9.6:-0.12,0.2,0.36,0.98,0.03,0.0 \
  --record "$o" --record-hidden --record-shutter $n --record-master --record-seconds 10 --window $w
