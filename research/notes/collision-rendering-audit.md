# Collision rendering review · 31 December 2026

Tier 2, exploratory and post hoc. Local v0.5 at 4dc5b157 plus pending open_ring.rs, moon.rs and shard.rs. Historical recordings cover different builds. No new GPU runs, default changes or accuracy claims. Keep the promo on hold until both contacts work uninterrupted.

## 1. Correct the shadow input before judging the new lighting

In cosmos-viewer/src/broken_moons.rs (142–166, 804) parents retaining over 2% are packed together, then remnants follow. The pending cosmos-planet/src/shard.rs (516) still selects the opposite parent by original index. If only B survives, B's shards can select B and A's can miss B. Remnants can occupy either parent slot. Both intact works, so this cannot explain the early slice.

Reserve uniform slots 0 and 1 for A and B with zero radius when absent, 2 and 3 for remnants. Keep the compact whole/flows pair used by the ring. A scalar Rust extraction of the host packing and shader selection failed 11/24 combinations (four survival masks × zero to two remnants × two shard IDs), including 2/8 without remnants. The proposed upload helper failed 0/24. Synthetic combinations include states potentially unreachable in play. Before merging, add a viewer regression spanning the threshold in both orders, check remnant positions and compare rendered shadow masks.

## 2. Isolate the line and the cloud separately

At fixed course time show object ID and linear depth, direct sunlight, shard shadow, ring opacity and spray separately. Sweep the sun with camera fixed, then cross the ring plane with light fixed. A moving terminator implicates lighting. A line fixed to the plane implicates compositing. Inspect open_ring.rs (1312, 1545, 1656), shard.rs (819–868) and broken_moons.rs (878–906) for double attenuation. Keep legitimate long shadows and reflected light.

Compare solid ice alone, current powder and narrower powder with equal integrated optical depth. The circular kernel can grow to 13 particle spacings before the 1.7 width factor (shard.rs 190–199, 704–739). The opening is nearly head-on at 14.2 degrees and uses enlarged moons (ring-moons-break.md). Compare an oblique course at matched pixel size. Use directional spreading only if the velocity field supports it.

## 3. Check Earth against actual breakup

Surface.rs already deforms the body. Compare particle depth and the drawn limb at contact and +0.01, .035, .045, .050, .058 and .10 simulated hours. Inspect old surface coverage, steam and glare separately (surface.rs 919, 1072–84, 1519–94). Track excess limb area and visible old albedo over separated debris. If coverage lags, use local depth and material support to retire the old surface. If depth agrees, inspect heat and tone mapping first. Preserve the first-contact.md steam checks and timing budget.

## 4. Decide in motion

Offline 60 Hz review of 600 frames. Earth c4, 2–8 s, crop 780×700 at (150,670), peaked at 17.83% red ≥250 but only 0.0002% with all channels ≥250. Broad white clipping is a poor explanation. Saturn big and fix1, 3–5 s, 650×430 at (970,1230), peak mean absolute frame changes 4.74 and 4.37 on (R+2G+B)/4. Unmatched captures cannot establish improvement or exclude a thin seam.

Replay identical saved states with fixed exposure, seed, camera and shader build recorded. Alternate baseline and candidate three times, then check an unseen angle and moving camera at normal speed. Require correct parent identity, no plane seam or single-frame limb jump, visible solid breakup and no regression in depth agreement outside repeat variation. Retain docs/LOOK.md performance gates and run the viewer interruption tests before release.

Local evidence and proposed unapplied patch in ~/Documents/ChatGPT/PHYSICS ENGINE/Rendering-review-0.5/. References and diagnostic procedure in its README.

## First implementation pass · 31 December

The upload now preserves both original parent indices. The viewer test shard_shadows_preserve_parent_slots_and_remnants passed all 12 layouts. The isolated probe above describes the earlier code only.

Two additional CPU regressions failed before the fixes and passed afterward. At ±0.00001 moon radii a slope facing the ring normal changed reflected light by 0.12999344. The face weighting now varies continuously with height. The test checks both sun directions and three slopes to within 0.0001, plus direct visibility on both sides. At +0.035 hours the old surface support was 1 for dense material containing none of the smaller body. It now reaches 0 there while leaving fully supported pixels unchanged. These inputs test equations, not the incidence of those cases in footage.

Run cargo test --release --locked -p cosmos-viewer shard_shadows_preserve_parent_slots_and_remnants and cargo test --locked --lib --manifest-path shaders/<crate>/Cargo.toml for cosmos-planet and cosmos-crash. Rebuilt planet, draw and crash per docs/DEVELOPING.md including the existing uncommitted edits. Offline Naga 30.0.2 validated both sets with identical entry names and stages (25, 54, 40). GPU motion, timings, and the powder comparison remain open. Revisit decisions 439–441 if a paired replay shows leaks, loss of real terrain or a discontinuity.

## Local RTX 5060 Ti · 31 December, 8c159bee plus working tree

Exploratory. Raw logs and PNGs under target/codex-look/local. The viewer's nobody_sees_the_shards_take_over passed twice. 16,294 moon pixels, 14 edge differences, zero holes, light ratios 1.001–1.003. Across 47 ring samples shadow sums were both 1,488. This checks the initial handoff only.

The first pictures_of_a_break comparison (before/after, 5.53 km/s) and low/below runs are invalid for judging occlusion. The test never refreshed moon discs after set_broken. Corrected the test to upload discs and flows like main.rs. Now accepts ANGLE@KMS and optional yaw, pitch and sun turn. Directly run the release viewer test executable from the worktree root with COSMOS_REQUIRE_GPU=1, COSMOS_BREAK="target/codex-look/local 14.2@4.87 target/codex-look/local/repeat 0.155 0.80 -0.02,-0.006,0,0.006,0.012,0.025,0.04,0.08,0.15 -1.1 0.28 1.25" and arguments pictures_of_a_break --ignored --nocapture. Use pitch -0.32 for the underside. Both ran on the same 49 saved moments from torn (30,000 pieces, 6 ms allowance). See high/under. Foreground ring and powder still obscure contact. The production game already makes both uploads. No claim of fixing the game from these pictures.

Earth used how_long_pictures_of_moons_take, COSMOS_MOONS=45,1,100000,earth, COSMOS_EYE=5,35,15, COSMOS_HOURS=0,0.02,0.04,0.05,0.08, BARE enabled and COSMOS_KEEP pointing to actual. Baseline and candidate viewer binaries verified to embed the original and rebuilt shaders respectively. Both reloaded identical states. A thin detached rim persists at +0.04 and +0.05 h. Ignore the generic clip example's seed/earthA files as that case is a different mass ratio. These are stills, not a motion or performance sign-off.

The heat variant removes the existing hot coverage (landed) from the support term only. At +0.04 and +0.05 h the second orange band is reduced, though a fine arc remains. The sideA and sideB replays at 75 degrees show a stretched leading silhouette in both versions. The new regression checks partial and fully hot material. No thresholds or physical states changed. Check another course and the continuous camera before release.

## Combined v0.5 shadow regression · 31 December

The original a_moon_throws_its_shadow_on_another reproduced 0.093 center and 0.263 at the inner edge. Limit the penumbra half-width to 12% of the caster radius, scale terrain perturbation with the smaller radius and use the 0.045 ring light floor (decision 450). The unchanged test measured 0.071, 0.076, 1.000 beside and 1.000 behind twice on the local RTX 5060 Ti. With COSMOS_REQUIRE_GPU=1, release viewer filters planet_draw::tests::moons::, render::broken_tests:: and shard_shadows_preserve_parent_slots passed 14 tests with one ignored picture generator. The two planet shader host tests passed. This fixes the measured regression. The stretched Moon is in the particle distribution (collision-audit.md). Do not correct that shape in the shader.
