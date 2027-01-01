# Three collision views after candidate 2

Tier 2, exploratory, 31 December 2026. Baseline 71d69c01. No solver, material, stepping, particle count or initial condition changes. The new camera sets a viewing distance only. Decisions 459–462.

## What changed and what failed

- Ice. Filling the distance to the next parcel and stretching along the flight path smeared the curtain. Narrow the unresolved knots as speed relative to the first body, time loose and spacing grow. Apply the gap correction to light and shadow together. The first trial also thinned static fog and failed two existing GPU bounds (thin backlit fog and mixed rock brightness). The final pass restores static widths, keeps the old bounds and resolves finer outer folds. The existing automatic retreat now accounts for vertical field of view. The wheel still overrides it and the original threefold cap remains.
- Ring. The first pass left a round spray of bright flecks. Stretch the powder in projection along separation from the pair's centre, using reciprocal axes in both the view and the shadow map. Reduce glare from unresolved splinters. The footprint test checks the continuous area, not a guarantee of equal brightness after rasterisation. Direction is a rendering approximation, not a measurement of velocity.
- Moon. Use the mapped surface and add material-anchored illustrative relief to surviving crust. The first attempt made pits too deep. Reduced slope and rim contrast and softened coverage at the handover. The existing support test still rejects molten or missing material. These craters are not a height survey. The irregular outline of disintegrating rock remains.

## How to repeat

Use release viewer tests with COSMOS_REQUIRE_GPU=1 and maps from the packaged game. For how_long_pictures_of_moons_take (ignored), set COSMOS_BARE=1 and COSMOS_KEEP to one shared folder, a different COSMOS_NAME for each run, and reload both versions after the initial save. COSMOS_MOONS / COSMOS_EYE / COSMOS_HOURS:

- 45,1,100000,earth / 5,35,15 / 0,0.04,0.07,0.10
- 45,3,100000,solid / 6 / 0.10,0.20,0.52

For pictures_of_a_break use the 14.2@4.87 file from collision-rendering-audit.md with distance 0.32, until 0.80, times 0.006,0.025,0.04,0.08,0.15 and angles -1.1 0.28 1.25. Also run scripts/look-sheet.py with --only "our Moon hits the Earth,Dione hits Rhea,the same later,throw and hit". Recorder frame number is not simulation time. Use the saved states to compare details and live captures to judge composition. Local evidence in target/codex-look/v3. No claims about physical accuracy or gameplay timings from these pictures.

## Results and limits

On the RTX 5060 Ti, seven host shader tests, seven ice GPU tests, both camera checks and the check for the transition to shards passed. The late ice cloud still obscures a close fixed view. Automatic framing and light through gaps make the difference at game scale. The ring still contains visible shards. Lunar relief fades as material breaks up. The first motion pass found no isolated jumps across 240 direct, 300 grazing and 240 ice frames. Then the crater blend was moved from the moment of impact to the existing approach transition. Compare the Moon at -0.05 h as well as the times above.

The recorder reported 633 ms p99 on the ring with another GPU test active. Discard that for gameplay timing. The initial packaged launch also returned before a usable log appeared. Repeated with absolute paths, waiting on each process, without recording or concurrent GPU tests. COSMOS_HIDDEN=1, --opening 1 --solid --tracers 10000000 --window 2560x1440 --frames 900 --frame-log PATH. After 60 frames, 840 samples per run. Order new, packaged candidate 2, new, packaged candidate 2. Median / p99 in ms: 4.79 / 12.44, 4.63 / 7.23, 4.52 / 7.36, 5.16 / 8.05. None over 30 ms, all four final state digests 0x76ad5020a10b05a1 at tick 4. This short comparison has appreciable scatter. It does not rule out a performance regression or validate other collisions. Revisit the powder footprint if isolated repeats show a sustained cost. The release checklist, including the 420 s run and integrated graphics, still applies.

After the approach adjustment, the grazing motion test again found no isolated jump (largest frame difference 5.72/255). The separate the_look_holds test passed (correlation 0.978, handover maximum 1.64/255). Full release suites and cargo research validate gpu were not run in this rendering pass.
