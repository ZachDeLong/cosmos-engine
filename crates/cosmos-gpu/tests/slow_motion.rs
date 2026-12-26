//! What is drawn within a step (`between.rs`, research/notes/slow-motion.md): it
//! leads from one step to the next without a jump, and a run has the same bits
//! however it is drawn.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, ENCOUNTER_HILL_FACTOR, Header, MoonMove};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::RingBackend;
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{TWO_WRITES_FROM, View};
use cosmos_gpu::ring_session::GpuRing;
use cosmos_reference::moons::Moon;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Mutex, MutexGuard, OnceLock};

/// Just before a step ends. Its last bit would be the next one.
const END: f64 = 1.0 - 1e-6;

fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => {
            panic!("COSMOS_REQUIRE_GPU set but no GPU: {e}")
        }
        Err(e) => {
            eprintln!("SKIP: no Vulkan GPU available ({e})");
            None
        }
    })
    .as_ref()
}

fn exclusive() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// On its way into the ring from outside, as when a player throws it.
fn thrown(id: u32, gm: f64, turn: f64) -> Moon {
    let (s, c) = (turn * std::f64::consts::TAU).sin_cos();
    let mut m = Moon::circular(id, gm, Vec3::new(0.95 * c, 0.95 * s, 0.0), 1.0);
    m.v += m.r * (-0.28 / 0.95);
    m
}

/// Untouched, one moon, a heavy one, two at once, and one as far out as a player
/// can push it (ADR-053), from 1.1 to 2.04.
fn cases() -> [(&'static str, Vec<Moon>); 5] {
    let far = Vec3::new(1.1 * 1.3 / 0.7, 0.0, 0.0);
    let mut far_out = Moon::circular(0, 3e-4, far, 1.0);
    far_out.v = far_out.v * f64::sqrt(0.7);
    [
        ("untouched", vec![]),
        ("one", vec![thrown(0, 1e-5, 0.0)]),
        ("heavy", vec![thrown(0, 3e-4, 0.0)]),
        ("two", vec![thrown(0, 1e-5, 0.0), thrown(1, 3e-5, 0.03)]),
        ("far out", vec![far_out]),
    ]
}

/// How particles are stepped, and the ring's density for what splashes.
const METHODS: [(TracerMethod, f64); 4] = [
    (TracerMethod::Solid, 0.0),
    (TracerMethod::Solid, 0.3),
    (TracerMethod::AboutMoons, 0.0),
    (TracerMethod::Kicks, 0.0),
];

/// A ring in chunks of `chunk`, or a plain one, whose moons go into it.
fn started(
    ctx: &GpuContext,
    sc: &Scenario,
    dt: f64,
    chunk: Option<usize>,
    moons: &[Moon],
    (method, density): (TracerMethod, f64),
) -> GpuRing {
    let factor = ENCOUNTER_HILL_FACTOR;
    let mut ring = match chunk {
        Some(c) => GpuRing::compact(ctx, sc, dt, factor, c).unwrap(),
        None => GpuRing::plain(ctx, sc, dt, factor, None).unwrap(),
    };
    ring.set_method(method).unwrap();
    match (moons, method) {
        ([], _) => {}
        // One moon that is moved stays on an orbit of its own.
        ([m], TracerMethod::AboutMoons) => {
            ring.set_moon_mass(m.gm).unwrap();
            let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
            let (tick, close) = (0, CloseRule::Mark);
            let moved = MoonMove {
                tick,
                pos,
                vel,
                close,
            };
            ring.move_moon(&moved).unwrap();
        }
        _ => {
            let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
            ring.start_moons(&states).unwrap();
        }
    }
    if density > 0.0 && !moons.is_empty() {
        ring.sim.set_density(density).unwrap();
    }
    ring
}

/// Places, and whether they are tinted, `parts` of a step on.
fn shown(r: &GpuRing, parts: f64) -> (Vec<Vec3>, Vec<bool>) {
    let tau = parts * r.sim.dt;
    r.sim.fly_to(r.client(), tau);
    let (p, v) = r.sim.read_shown(r.client(), tau).unwrap();
    let place = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
    let tinted = |v: &[f32; 4]| v[3] > 0.0;
    (
        p.iter().map(place).collect(),
        v.iter().map(tinted).collect(),
    )
}

/// Every word that a step changes.
fn words(r: &GpuRing) -> Vec<Vec<u32>> {
    let c = r.client();
    // Which NaN a kernel gives is not defined.
    let one = |x: &f32| if x.is_nan() { u32::MAX } else { x.to_bits() };
    // Who is still fresh is settled when a zone is loaded: before that the kernels may
    // differ by a particle at its edge.
    r.sim.fly_to(c, 1e-3 * r.sim.dt);
    let state = r.sim.read_state(c);
    vec![
        state.iter().flatten().map(one).collect(),
        r.sim.read_diag(c),
        r.sim.read_enc_min(c).iter().map(one).collect(),
        r.sim.read_tilts(c).unwrap_or_default(),
        r.sim.read_fresh(c).unwrap_or_default(),
    ]
}

fn view(tau: f64) -> View {
    let mut m = [0.0f32; 16];
    (m[0], m[5], m[9], m[15]) = (0.9, 0.7, 0.6, 1.0);
    View {
        view_proj: m,
        eye: [0.0, -40.0, 50.0],
        planet_radius: 0.3,
        moon_radius: 0.022,
        tau,
        size: (640, 480),
        radial: false,
        gain: 10.0,
    }
}

fn image(r: &GpuRing, v: View) -> Vec<u32> {
    let all = r.client().read_one(r.sim.image(r.client(), v).unwrap());
    let all = all.unwrap();
    let words = all.as_chunks::<4>().0[..2 * 640 * 480].iter();
    words.map(|w| u32::from_le_bytes(*w)).collect()
}

/// No particle jumps when a step ends, whether it splashes in that step or not, and
/// its speed there is that of the next step: it changes no more than by a splash at
/// the ring's own speed. The tint only comes, and is that of the step at its end.
#[test]
fn nothing_jumps_when_a_step_ends() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let n = 200_000;
    let (h, sc) = Header::ring_scenario(148, n).unwrap();
    for (name, moons) in &cases() {
        for method in METHODS {
            for chunk in [Some(90_000), None] {
                let mut ring = started(ctx, &sc, h.dt, chunk, moons, method);
                ring.sim.draw_finely(true);
                ring.advance(2).unwrap();
                let (mut far, mut turn, mut early) = ([0.0f64; 2], 0.0f64, 0);
                let mut hits = 0;
                for _ in 0..8 {
                    let was = ring.sim.read_tilts(ring.client());
                    let (a, some) = shown(&ring, 0.95);
                    let (b, tint) = shown(&ring, END);
                    ring.advance(1).unwrap();
                    let (c, after) = shown(&ring, 0.0);
                    let (d, _) = shown(&ring, 0.05);
                    let splashed = was.zip(ring.sim.read_tilts(ring.client()));
                    for i in 0..n as usize {
                        assert!(!some[i] || after[i], "{name}: {i} loses its tint");
                        early += (tint[i] != after[i]) as usize;
                        let hit = splashed.as_ref().is_some_and(|(a, b)| a[i] != b[i]);
                        if c[i].norm() > 100.0 {
                            continue;
                        }
                        hits += hit as usize;
                        far[hit as usize] = far[hit as usize].max((c[i] - b[i]).norm());
                        // Its change of speed, over the time in between.
                        let change = (d[i] - c[i]) - (b[i] - a[i]);
                        turn = turn.max(change.norm() / (0.05 * h.dt).powi(2));
                    }
                }
                println!(
                    "{name}, {method:?}, {chunk:?}: {:.1e}, pull {turn:.0}, {early}, {hits} hit {:.1e}",
                    far[0], far[1]
                );
                let near = moons.iter().any(|m| m.r.norm() < 1.0);
                let solid = method.0 == TracerMethod::Solid && near;
                assert_eq!(hits > 100, solid, "{hits} hit");
                // A pixel in the starting view is 2.6e-3.
                assert!(far[0] < 2e-4, "{name}, {method:?}: a jump of {}", far[0]);
                // Where the ring stops the spray, a particle goes straight on until the
                // short step in which it is hit is over.
                let most = if method.1 > 0.0 { 0.06 } else { 2e-4 };
                assert!(far[1] < most, "{name}, {method:?}: a jump of {}", far[1]);
                // A kick as from a point throws what is close to it at any speed.
                let point = method.0 == TracerMethod::Kicks;
                assert!(point || turn < 250.0, "{name}, {method:?}: {turn}");
                // By rounding a particle may be on one side of the distance here and
                // on the other there. Where the ring stops the spray, those that
                // leave its zone take the tint then.
                let most = if method.1 > 0.0 { 200 } else { 8 };
                assert!(early <= most, "{early} tints");
            }
        }
    }
}

/// A run in which every frame is drawn, on the way through each step and further
/// ahead, has the bits of one that is never drawn, and of one drawn the quick way.
#[test]
fn drawing_changes_no_bit() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(149, 120_000).unwrap();
    for (name, moons) in &cases() {
        for method in METHODS {
            for chunk in [Some(50_000), None] {
                let run = |drawn: Option<bool>| {
                    let mut ring = started(ctx, &sc, h.dt, chunk, moons, method);
                    ring.sim.go_ahead(true);
                    for k in 0..24 {
                        if let Some(fine) = drawn {
                            ring.sim.draw_finely(fine);
                            // With the step, after it, and past the next ones.
                            for tau in [0.3, 0.8, 2.6].map(|t| t * h.dt) {
                                ring.sim.want_image(view(tau));
                                ring.sim.fly_to(ring.client(), tau);
                                match chunk {
                                    Some(_) => drop(ring.sim.image(ring.client(), view(tau))),
                                    None => drop(ring.sim.sprites(ring.client(), tau)),
                                }
                            }
                            ring.sim.want_image(view([0.0, 0.4][k % 2] * h.dt));
                        }
                        ring.advance(1 + k as u64 % 3).unwrap();
                    }
                    (words(&ring), ring.sim.upload_bytes)
                };
                let none = run(None);
                for fine in [true, false] {
                    let (drawn, bytes) = run(Some(fine));
                    for (k, (a, b)) in none.0.iter().zip(&drawn).enumerate() {
                        let differ = a.iter().zip(b).filter(|(a, b)| a != b).count();
                        let of = ["state", "diag", "closest", "tilts", "fresh"][k];
                        assert_eq!(differ, 0, "{of}: {name}, {method:?}, {chunk:?}, {fine}");
                    }
                    assert_eq!(none.1, bytes, "{name}, {method:?}, {chunk:?}, {fine}");
                }
            }
        }
    }
}

/// A replay that waits for a batch of several steps shows the ring as the batch, which
/// it takes in one go, leaves it after so many steps, and in between as from there.
/// Going back shows that place.
#[test]
fn ahead_of_a_batch_is_what_its_steps_give() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(150, 60_000).unwrap();
    for (name, moons) in &cases() {
        for method in METHODS {
            for chunk in [Some(25_000), None] {
                let mut ring = started(ctx, &sc, h.dt, chunk, moons, method);
                ring.sim.draw_finely(true);
                ring.sim.go_ahead(true);
                ring.advance(3).unwrap();
                let start = ring.sim.snapshot(&ctx.client).unwrap();
                let parts = [0.0, 0.5, 1.0, 1.5, 4.0, 4.25, 2.5, 7.75];
                let all = parts.map(|t| shown(&ring, t));
                let step = |to: u64, ring: &mut GpuRing| {
                    ring.sim.restore(&ctx.client, &start);
                    if to > 0 {
                        ring.advance_batches(&[to], true).unwrap();
                    }
                };
                for (t, all) in parts.iter().zip(&all) {
                    step(*t as u64, &mut ring);
                    let now = shown(&ring, t.fract());
                    let far = now.0.iter().zip(&all.0).map(|(a, b)| (*a - *b).norm());
                    let (most, off) = far.fold((0.0f64, 0), |(most, off), d| {
                        (most.max(d), off + (d > 1e-5) as usize)
                    });
                    let tints = now.1.iter().zip(&all.1).filter(|(a, b)| a != b).count();
                    if most > 1e-5 {
                        println!(
                            "{name}, {method:?}, {chunk:?}: {t} steps on {off} are off, {most:.1e}"
                        );
                    }
                    // A batch rounds otherwise than its steps one by one. Close to a moon
                    // that is not solid, that soon makes a difference.
                    let near = method.0 == TracerMethod::AboutMoons && *t >= 2.0;
                    let few = if near { now.0.len() / 500 } else { 0 };
                    assert!(
                        off <= few && tints == 0,
                        "{name}, {method:?}: {t} {off} {most}"
                    );
                }
                step(0, &mut ring);
                assert!(shown(&ring, 1.5) == all[3], "{name}: after going back");
                // Without a copy it goes round, as far as that is. With solid moons it
                // stops just before the end of the step.
                ring.sim.go_ahead(false);
                match ring.sim.splashes() {
                    true => assert!(shown(&ring, 1.5) == shown(&ring, 0.999_999)),
                    false => {
                        let tau = 1.5 * ring.sim.dt;
                        assert!(ring.sim.read_shown(ring.client(), tau).is_none());
                        let sprites = ring.sim.sprites(ring.client(), tau);
                        assert!(sprites.is_none_or(|s| s.tau == tau));
                    }
                }
            }
        }
    }
}

/// The copy that goes ahead takes no more memory than is asked for before, also with
/// the zone in which the ring stops the spray, and gives it back.
#[test]
fn the_copy_gives_its_memory_back() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(153, 8_000_000).unwrap();
    let client = &ctx.client;
    let held = || {
        client.memory_cleanup().unwrap();
        client
            .memory_report(cubecl::MemoryScope::Device)
            .usage()
            .bytes_reserved
    };
    let moons = [thrown(0, 3e-4, 0.0)];
    for density in [0.0, 1.0] {
        let method = (TracerMethod::Solid, density);
        let mut ring = started(ctx, &sc, h.dt, Some(8_000_000), &moons, method);
        ring.sim.draw_finely(true);
        ring.advance(6).unwrap();
        let v = view(2.5 * h.dt);
        // With its own picture and zone.
        ring.sim.fly_to(client, 0.5 * h.dt);
        ring.sim.image(client, view(0.5 * h.dt));
        let before = held();
        let asked = ring.sim.ahead_bytes();
        ring.sim.go_ahead(true);
        ring.sim.fly_to(client, v.tau);
        ring.sim.image(client, v);
        let took = held() - before;
        println!("density {density}: {took} bytes over {before}, asked for {asked}");
        assert!(ring.sim.has_gone_ahead() && ring.sim.ahead_held() == asked);
        // The library takes memory in pages, of up to 64 MB for small things.
        const PAGE: u64 = 64 << 20;
        assert!(took > 190_000_000 && took < asked + PAGE);
        ring.sim.drop_ahead(client);
        let left = client.memory_report(cubecl::MemoryScope::Device).usage();
        assert!(!ring.sim.has_gone_ahead() && ring.sim.ahead_held() == 0);
        assert!(left.bytes_reserved < before + PAGE, "{left:?}");
    }
}

/// A picture that is asked for again is not worked out again: a small ring stands
/// still at no cost.
#[test]
fn a_picture_is_worked_out_once() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(154, 60_000).unwrap();
    for method in METHODS {
        for chunk in [Some(25_000), None] {
            let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(0, 1e-5, 0.0)], method);
            ring.sim.draw_finely(true);
            ring.sim.go_ahead(true);
            ring.advance(5).unwrap();
            let draw = |ring: &GpuRing, parts: f64| {
                let (c, before) = (ring.client(), ring.sim.pictures());
                let pos = match chunk {
                    Some(_) => ring.sim.image(c, view(parts * h.dt)).unwrap(),
                    None => ring.sim.sprites(c, parts * h.dt).unwrap().pos,
                };
                let all = c.read_one(pos).unwrap();
                (all.to_vec(), ring.sim.pictures() - before)
            };
            for parts in [0.4, 2.4] {
                let (first, new) = draw(&ring, parts);
                assert_eq!(new, 1);
                assert!(draw(&ring, parts) == (first.clone(), 0));
                // Another moment, another way, another step.
                let (later, new) = draw(&ring, parts + 0.2);
                assert!(new == 1 && later != first);
                let same = |(again, new): (Vec<u8>, u64)| {
                    // What flies in the zone does not go back within a step.
                    assert!(
                        again == first || method.1 > 0.0,
                        "{method:?} {chunk:?} {parts}"
                    );
                    new
                };
                assert_eq!(same(draw(&ring, parts)), 1);
                ring.sim.draw_finely(false);
                assert!(draw(&ring, parts).0 != first);
                ring.sim.draw_finely(true);
                // A small ring may still have it from before.
                assert!(same(draw(&ring, parts)) == 1 || chunk.is_none());
                ring.advance(1).unwrap();
                let (next, new) = draw(&ring, parts);
                assert!(new == 1 && next != first);
            }
        }
    }
}

/// A ring that has no moon left is drawn on its way too.
#[test]
fn a_ring_without_moons_glides() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(152, 60_000).unwrap();
    for method in METHODS {
        for chunk in [Some(25_000), None] {
            let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(0, 1e-5, 0.0)], method);
            ring.sim.draw_finely(true);
            ring.advance(4).unwrap();
            // It is set down as one of several, whatever it was before.
            let all: Vec<MoonState> = ring.sim.shown_moons(0.0).iter().map(Moon::state).collect();
            ring.start_moons(&all).unwrap();
            let (tick, id) = (ring.sim.step, all[0].id);
            ring.moon_event(&MoonEvent::Remove { tick, id }).unwrap();
            assert!(ring.sim.shown_moons(0.0).is_empty());
            let (a, _) = shown(&ring, END);
            ring.advance(1).unwrap();
            let (b, _) = shown(&ring, 0.0);
            let far = a.iter().zip(&b).map(|(a, b)| (*a - *b).norm());
            assert!(far.fold(0.0, f64::max) < 1e-5, "{method:?}, {chunk:?}");
        }
    }
}

/// The light of a large ring is the same with two writes for a particle as with
/// four, and every particle that is in the picture gives its share.
#[test]
fn light_between_steps_is_the_same_with_two_writes_as_with_four() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let usual = TWO_WRITES_FROM.load(Relaxed);
    let (h, sc) = Header::ring_scenario(151, 90_000).unwrap();
    for (name, moons) in &cases() {
        for method in METHODS {
            let mut ring = started(ctx, &sc, h.dt, Some(40_000), moons, method);
            ring.sim.draw_finely(true);
            for k in 1..8 {
                ring.advance(2).unwrap();
                let v = view(h.dt * k as f64 / 8.0);
                let of = |from: usize| {
                    TWO_WRITES_FROM.store(from, Relaxed);
                    let drawn = image(&ring, v);
                    TWO_WRITES_FROM.store(usual, Relaxed);
                    // So that the next one is not taken for this one.
                    image(&ring, View { radial: true, ..v });
                    drawn
                };
                let (two, four) = (of(0), of(usize::MAX));
                assert!(two == four, "{name}, {method:?}, {k}");
                assert!(two.iter().any(|w| *w > 0));
            }
        }
    }
}
