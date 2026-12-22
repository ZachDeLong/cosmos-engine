#!/bin/bash
# EXP-055 (docs/validation/near-moon-protocol.md), part by part:
#   bash scripts/exp055.sh PART...
# fine, outside and check use the processor; card, amd, exact, large, long, time
# and top use the graphics card and wait for its turn. Git Bash on Windows.
# exact, large, time and top open windows, one after the other, and so wait until
# nobody has used the computer for QUIET seconds.
# OUT: results. OLD and BASE: the viewers of v0.2.0 and of bfacfe3, built with
# `cargo build --release -p cosmos-viewer` after adding
# `.with_active(self.args.frames.is_none())` to the window's attributes, so that
# they do not take the keyboard. Built that way they show no message boxes.
# PY: a Python 3.12 with rebound 5.2.5. SIZES: other rings than the protocol's
# for exact and large, to try them out.
set -u
cd "$(dirname "$0")/.."
OUT=${OUT:-target/exp055}
TURN=${TURN:-target/gpu-turn}
OLD=${OLD:-target/v020-viewer.exe}
BASE=${BASE:-target/base-viewer.exe}
PY=${PY:-python}
E=target/release/examples/exp055.exe
NEW=${NEW:-target/release/cosmos-viewer.exe}
HALVED=parked-0.62-3e-4,throw-0.66-3e-4,steep-0.61-3e-4,steep-0.61-2e-4,throw-0.75-2e-4
HALVED=$HALVED,edge-0.90-2e-4,seven-mixed,crossing-two,heavy-apart,session
mkdir -p "$OUT/logs" "$OUT/runs"

turn() {
    until mkdir "$TURN" 2>/dev/null; do sleep 10; done
    "$@"; local code=$?
    rmdir "$TURN"
    return $code
}
idle() { powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/idle-seconds.ps1 </dev/null | tr -d '\r'; }
# play VIEWER ARGUMENTS...: what matters of what a viewer says at its end. It
# waits for a quiet computer and then for the card, never keeps the card while it
# waits, and says if somebody touched the computer meanwhile.
play() {
    local log="$OUT/logs/viewer.log" begin code
    while :; do
        until [ "$(idle)" -ge "${QUIET:-120}" ]; do sleep 20; done
        if mkdir "$TURN" 2>/dev/null; then
            [ "$(idle)" -lt "${QUIET:-120}" ] || break
            rmdir "$TURN"
        fi
        sleep 10
    done
    begin=$SECONDS
    timeout 900 "$@" >"$log" 2>&1 </dev/null; code=$?
    rmdir "$TURN"
    [ "$(idle)" -ge $((SECONDS - begin)) ] || echo "TOUCHED"
    grep -E "digest|lost|after the first|moons \(|saved|error|cannot|panic" "$log"
    [ $code = 0 ] || echo "EXIT $code"
}
digest() { grep -o "digest 0x[0-9a-f]* at tick [0-9]*" "$OUT/logs/viewer.log" | head -1; }
same() { [ -n "$2" ] && [ "$2" = "$3" ] && echo "SAME $1" || echo "DIFFERENT $1: $2 / $3"; }
again="--speed 40 --until-finished --frames 1000000"

# Files from the released program, and runs that do not move a moon.
exact() {
    local n name args a b
    for n in ${SIZES:-10000 1000000 2500000}; do
        while read -r name args; do
            local file="$OUT/runs/old-$name-$n.cosmosrp"
            play "$OLD" --tracers $n --frames 400 --speed 12 $args --save-on-exit "$file"; a=$(digest)
            play "$NEW" --replay "$file" $again; b=$(digest)
            same "v0.2.0 file, $name, $n" "$a" "$b"
        done <<'RUNS'
untouched
mass --script-edit 90:0.00007 --script-edit 210:0.0
thrown --script-move 60:0.71,0.12,0.1,0.28 --script-edit 200:0.0002 --script-move 300:-0.62,0.1
several --script-move 40:0.66,0.1 --script-moon 100:add,0.00003,-0.75,0.22 --script-moon 200:mass,0,0.0001 --script-moon 300:remove,1
RUNS
        while read -r name args; do
            local file="$OUT/runs/new-$name-$n.cosmosrp"
            play "$NEW" --tracers $n --frames 400 --speed 12 $args --save-on-exit "$file"; a=$(digest)
            play "$OLD" --replay "$file" $again; b=$(digest)
            same "new file in v0.2.0, $name, $n" "$a" "$b"
        done <<'RUNS'
untouched
mass --script-edit 90:0.00007 --script-edit 210:0.0
RUNS
    done
}

# New runs that move moons: live, looked back at, replayed.
large() {
    local n name args a b
    for n in ${SIZES:-10000 1000000 50000000}; do
        while read -r name args; do
            local file="$OUT/runs/moved-$name-$n.cosmosrp"
            play "$NEW" --tracers $n --frames 500 --speed 12 $args --save-on-exit "$file"; a=$(digest)
            play "$NEW" --replay "$file" $again; b=$(digest)
            same "new run, $name, $n" "$a" "$b"
        done <<'RUNS'
thrown --script-move 60:0.71,0.12,0.1,0.28 --script-edit 200:0.0002 --script-move 300:-0.62,0.1
several --script-move 40:0.66,0.1 --script-moon 100:add,0.00003,-0.75,0.22 --script-moon 200:mass,0,0.0001 --script-moon 300:remove,1
merger --script-moon 40:throw,0,0.7,0 --script-moon 160:add,0.00001,0.5,0.4 --script-moon 280:add,0.0001,0.5,0.41
back --script-move 60:0.71,0.12,0.1,0.28 --script-seek 200:250 --script-move 330:0.6,0.3,0.0,0.2 --script-pause 340
RUNS
    done
    [ -z "${SIZES:-}" ] || return
    # A large ring made beside the running one, and a moon thrown into it.
    local file="$OUT/runs/beside.cosmosrp"
    play "$NEW" --tracers 1000000 --frames 1500 --speed 1 --script-count 60:50000000 \
        --script-move 1000:0.7,0.1,0.1,0.2 --save-on-exit "$file"; a=$(digest)
    play "$NEW" --replay "$file" $again; b=$(digest)
    same "loaded beside another, 50000000" "$a" "$b"
}

# Three trials of 3,000 frames, today's method and the new one in turn.
times() {
    local k speed mass viewer
    for k in 1 2 3; do for speed in 1 5; do for mass in 0.00001 0.0003; do
        for viewer in "$BASE" "$NEW"; do
            echo "== trial $k, $speed periods/s, moon $mass, $(basename "$viewer")"
            local edit=""; [ $mass = 0.00001 ] || edit="--script-edit 100:$mass"
            play "$viewer" --tracers 50000000 --frames 3000 --speed $speed $edit \
                --script-move 100:0.7,0
        done
    done; done; done
}

# The fastest a ring goes when it is asked for 300 periods a second, the most on
# offer: 3,000 frames with a million tracers, 1,000 with 50 million.
top() {
    local n frames mass viewer
    for n in 1000000 50000000; do for mass in 0.00001 0.0003; do
        frames=3000; [ $n = 1000000 ] || frames=1000
        for viewer in "$BASE" "$NEW"; do
            echo "== $n, moon $mass, $(basename "$viewer")"
            local edit=""; [ $mass = 0.00001 ] || edit="--script-edit 100:$mass"
            play "$viewer" --tracers $n --frames $frames --speed 300 $edit --script-move 100:0.7,0
        done
    done; done
}

for part in "$@"; do
    log="$OUT/logs/$part.log"
    {
        date; git rev-parse HEAD; git status --porcelain | head -5
        case $part in
        fine) "$E" fine "$OUT" 25; "$E" fine "$OUT" 12 cases=$HALVED ;;
        outside) "$E" export "$OUT"; "$PY" research/notes/exp055-rebound.py "$OUT" ;;
        # Ten cases at a time, so that others get the card in between.
        card) for some in $("$E" names); do turn "$E" card "$OUT" cases=$some; done ;;
        amd)
            for some in $("$E" names); do
                VK_LOADER_DRIVERS_SELECT='*amd*' turn "$E" card "$OUT" folder=amd cases=$some
            done ;;
        exact) exact ;;
        large) large ;;
        long)
            for n in 1000000 50000000 100000000; do turn "$E" long $n; done
            for n in 1000000 5000000; do
                VK_LOADER_DRIVERS_SELECT='*amd*' turn "$E" long $n
            done ;;
        time) times ;;
        top) top ;;
        check)
            "$E" check "$OUT"
            "$E" check "$OUT" folder=amd ;;
        *) echo "no part $part" ;;
        esac
        date
    } 2>&1 | tee "$log"
done
