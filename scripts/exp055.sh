#!/bin/bash
# EXP-055 (docs/validation/near-moon-protocol.md), part by part:
#   bash scripts/exp055.sh PART...
# fine, outside and check use the processor; card, amd, exact, large, long and
# time use the graphics card and wait for its turn. Git Bash on Windows.
# OUT: results. OLD: the released v0.2.0 program. BASE: the viewer built from
# bfacfe3. PY: a Python 3.12 with rebound 5.2.5. SIZES: other rings than the
# protocol's for exact and large, to try them out. exact, large and time open
# windows, one after the other, and so wait until nobody uses the computer.
set -u
cd "$(dirname "$0")/.."
OUT=${OUT:-target/exp055}
TURN=${TURN:-target/gpu-turn}
OLD=${OLD:-target/package/cosmos-engine-0.2.0-windows-x64/cosmos-engine.exe}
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
# play VIEWER ARGUMENTS...: what matters of what a viewer says at its end. Its
# window takes the keyboard, so it waits until nobody has used that for QUIET
# seconds, and says if somebody did meanwhile.
play() {
    local log="$OUT/logs/viewer.log" begin
    until [ "$(idle)" -ge "${QUIET:-120}" ]; do sleep 20; done
    begin=$SECONDS
    "$@" >"$log" 2>&1 </dev/null; local code=$?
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

for part in "$@"; do
    log="$OUT/logs/$part.log"
    {
        date; git rev-parse HEAD; git status --porcelain | head -5
        case $part in
        fine) "$E" fine "$OUT" 25; "$E" fine "$OUT" 12 cases=$HALVED ;;
        outside) "$E" export "$OUT"; "$PY" research/notes/exp055-rebound.py "$OUT" ;;
        card) turn "$E" card "$OUT" ;;
        amd) VK_LOADER_DRIVERS_SELECT='*amd*' turn "$E" card "$OUT" folder=amd ;;
        exact) turn exact ;;
        large) turn large ;;
        long)
            turn "$E" long 1000000,50000000,100000000
            VK_LOADER_DRIVERS_SELECT='*amd*' turn "$E" long 1000000,5000000 ;;
        time) turn times ;;
        check)
            "$E" check "$OUT"
            "$E" check "$OUT" folder=amd ;;
        *) echo "no part $part" ;;
        esac
        date
    } 2>&1 | tee "$log"
done
