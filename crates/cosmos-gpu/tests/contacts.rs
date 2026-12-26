//! Splashed ice that hits the ring (ADR-048) on the GPU: against the f64 version
//! with the same chances, on replay, and when it is worked out in pieces.

use cosmos_core::replay::{ENCOUNTER_HILL_FACTOR, Header, Receipt, Replay};
use cosmos_core::run4::{MoonEvent, MoonState, TracerMethod};
use cosmos_core::scenario::Scenario;
use cosmos_core::session::{RingBackend, Session};
use cosmos_core::{Vec3, scenario};
use cosmos_gpu::GpuContext;
use cosmos_gpu::compact::{CHUNK, View};
use cosmos_gpu::contacts::{self, HALF, KNOCKED, MET, SPLASHED};
use cosmos_gpu::ring_session::{GpuRing, SeekCandidates};
use cosmos_gpu::solid::MOST_WORK;
use cosmos_reference::contacts as reference;
use cosmos_reference::contacts::{Near, Rule};
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Moon, Moons, disc_radius};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

static GPU: Mutex<()> = Mutex::new(());

fn exclusive() -> MutexGuard<'static, ()> {
    GPU.lock().unwrap_or_else(|e| e.into_inner())
}

fn context() -> Option<&'static GpuContext> {
    static CTX: OnceLock<Option<GpuContext>> = OnceLock::new();
    CTX.get_or_init(|| match GpuContext::new() {
        Ok(c) => Some(c),
        Err(e) if std::env::var_os("COSMOS_REQUIRE_GPU").is_some() => panic!("no GPU: {e:?}"),
        Err(_) => None,
    })
    .as_ref()
}

/// On its way into the ring from outside, as when a player throws it.
fn thrown(gm: f64) -> Moon {
    let mut m = Moon::circular(0, gm, Vec3::new(0.95, 0.0, 0.0), 1.0);
    m.v += Vec3::new(-0.28, 0.0, 0.0);
    m
}

fn started(
    ctx: &GpuContext,
    sc: &Scenario,
    dt: f64,
    chunk: Option<usize>,
    moons: &[Moon],
    depth: f64,
) -> GpuRing {
    let factor = ENCOUNTER_HILL_FACTOR;
    let mut ring = match chunk {
        Some(c) => GpuRing::compact(ctx, sc, dt, factor, c).unwrap(),
        None => GpuRing::plain(ctx, sc, dt, factor, None).unwrap(),
    };
    ring.set_method(TracerMethod::Solid).unwrap();
    let states: Vec<MoonState> = moons.iter().map(Moon::state).collect();
    ring.start_moons(&states).unwrap();
    ring.sim.set_density(depth).unwrap();
    ring
}

/// Everything that comes near the moon in the next `steps`, in f64.
fn near(sc: &Scenario, moons: &Moons, depth: f64, steps: u32) -> Near {
    let planet = (sc.state.massive.pos[0], sc.state.massive.vel[0]);
    let t = &sc.state.tracers;
    let disc = disc_radius(moons.list[0].gm);
    let path: Vec<Vec3> = (0..=steps)
        .map(|k| moons.at(k as f64 * moons.dt).list[0].r)
        .collect();
    let wide = (HALF + 3.0) * disc;
    let (mut number, mut r, mut v) = (Vec::new(), Vec::new(), Vec::new());
    for (i, (p, s)) in t.pos.iter().zip(&t.vel).enumerate() {
        let (p, s) = (*p - planet.0, *s - planet.1);
        let comes = path.iter().enumerate().any(|(k, m)| {
            let then = kepler_drift(1.0, p, s, k as f64 * moons.dt);
            then.is_ok_and(|(q, ..)| (q.x - m.x).abs() < wide && (q.y - m.y).abs() < wide)
        });
        if comes {
            number.push(i as u32);
            r.push(p);
            v.push(s);
        }
    }
    let area = std::f64::consts::PI * (scenario::RING_R_MAX.powi(2) - scenario::RING_R_MIN.powi(2));
    let mut n = Near::new(
        moons.list[0],
        disc,
        r,
        v,
        t.pos.len() as f64 / area,
        Some(Rule {
            hands: reference::hands(t.pos.len() as f64 / area * (reference::CELL * disc).powi(2)),
            ..Rule::new(depth)
        }),
        HALF * disc,
        moons.dt,
    );
    n.number = number;
    n
}

/// A ring that a thrown moon has gone through for `steps` steps, in whose next one it
/// comes to the ring again. Every step is without the switch.
fn aged(ctx: &GpuContext, sc: &Scenario, dt: f64, chunk: Option<usize>, steps: u64) -> GpuRing {
    let mut ring = started(ctx, sc, dt, chunk, &[thrown(1e-4)], 0.0);
    ring.advance(steps).unwrap();
    let hits = |r: &GpuRing| contacts::plan(r.sim.moons().unwrap()).is_some();
    while hits(&ring) {
        ring.advance(1).unwrap();
    }
    while !hits(&ring) {
        ring.advance(1).unwrap();
    }
    ring
}

/// Where a ring's particles are at its step.
fn places(ring: &GpuRing) -> Vec<Vec3> {
    let all = ring.sim.read_outputs(ring.client()).0;
    all.iter()
        .map(|q| Vec3::new(q[0].into(), q[1].into(), q[2].into()))
        .collect()
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// `sc`, with the particles where they are in `ring` now and flying as they do there.
///
/// How they fly is in the state and in how their orbits lie. Not in `out_vel`: that is
/// for the colours, has no vertical speed, and forward as much as on a flat orbit.
fn as_they_fly(ring: &GpuRing, sc: &Scenario) -> Scenario {
    let c = ring.client();
    let (state, tilts) = (ring.sim.read_state(c), ring.sim.read_tilts(c).unwrap());
    let turn = std::f64::consts::TAU;
    let mut now = sc.clone();
    let planet = std::mem::take(&mut now.state.massive.pos[0]);
    now.state.massive.vel[0] = Vec3::ZERO;
    let t = &mut now.state.tracers;
    for (i, at) in places(ring).into_iter().enumerate() {
        // Its speed on the circle that it started on.
        let circle = (t.pos[i] - planet).norm().powf(-0.5);
        let [_, out, along, _] = state[i].map(f64::from);
        let node = f64::from(tilts[i] & 65535) / 65536.0 * turn;
        let steep = f64::from(tilts[i] >> 16) / 65535.0 * 0.5 * turn;
        let axis = Vec3::new(
            node.sin() * steep.sin(),
            -node.cos() * steep.sin(),
            steep.cos(),
        );
        let up = at / at.norm();
        t.vel[i] = (up * out + cross(axis, up) * (1.0 + along)) * circle;
        t.pos[i] = at;
    }
    now
}

/// How many have splashed only, been knocked on, and splashed and hit something.
fn kinds(of: impl Iterator<Item = u32>) -> [usize; 3] {
    let mut all = [0; 3];
    of.filter(|x| *x > 0).for_each(|x| all[x as usize - 1] += 1);
    all
}

/// One whole step of a particle at `r` with the velocity `v`, as the ring's own kernel
/// takes it if it meets nothing: half a kick by the moon, on around the planet, and half
/// a kick. What pulls it out of its orbit's plane is left out (ADR-043).
fn whole_step(r: Vec3, v: Vec3, [from, to]: [&Moon; 2], dt: f64) -> (Vec3, Vec3) {
    let axis = cross(r, v) / cross(r, v).norm();
    let half = |r: Vec3, m: &Moon| {
        let d = m.r - r;
        let near = d.norm().max(disc_radius(m.gm));
        let a = d * (m.gm / near.powi(3)) - m.r * (m.gm / m.r.norm().powi(3));
        (a - axis * a.dot(axis)) * (0.5 * dt)
    };
    let (r, v, _) = kepler_drift(1.0, r, v + half(r, from), dt).unwrap();
    (r, v + half(r, to))
}

/// What a comparison in f64 begins with is how the ring really flies: from there it comes
/// in one step to where the card puts it, also what has splashed long ago.
#[test]
fn an_old_ring_is_read_as_it_flies() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(501, 200_000).unwrap();
    let mut ring = aged(ctx, &sc, h.dt, None, 1_100);
    let now = as_they_fly(&ring, &sc).state.tracers;
    let lie = ring.sim.read_tilts(c).unwrap();
    let from = ring.sim.moons().unwrap().list[0];
    ring.advance(1).unwrap();
    let to = ring.sim.moons().unwrap().list[0];
    let (then, lies) = (places(&ring), ring.sim.read_tilts(c).unwrap());
    let mut off = [Vec::new(), Vec::new()];
    for i in 0..then.len() {
        // Not the lost ones, which are parked far away, and not who is hit now.
        if now.pos[i].norm() < 100.0 && lies[i] == lie[i] {
            let (r, _) = whole_step(now.pos[i], now.vel[i], [&from, &to], h.dt);
            off[(lie[i] > 0) as usize].push((r - then[i]).norm());
        }
    }
    for (off, what) in off.iter_mut().zip(["never hit", "hit before"]) {
        off.sort_by(f64::total_cmp);
        let [half, most] = [0.5, 0.999].map(|part| off[(part * off.len() as f64) as usize]);
        println!(
            "{} {what}: half within {half:.1e}, 99.9% within {most:.1e}",
            off.len()
        );
        assert!(off.len() > 20_000 && most < 1e-4, "{what}: {most}");
    }
}

/// How the ice around the moon has fared, in f64 and on the card: see [`kinds`].
struct Fates {
    want: [usize; 3],
    got: [usize; 3],
    /// Percent with the same fate in both.
    same: f64,
}

/// The percentage of the spray that has hit something.
fn hits([splashed, _, both]: [usize; 3]) -> f64 {
    100.0 * both as f64 / (splashed + both) as f64
}

/// Nine steps from where `ring` is now, on the card and in f64 with the same particles,
/// chances, cells and short steps. `as_ring`: what nothing has touched takes the ring's
/// own whole steps in f64 too, as it does on the card.
fn nine_steps(
    ctx: &GpuContext,
    ring: &mut GpuRing,
    sc: &Scenario,
    depth: f64,
    as_ring: bool,
) -> Fates {
    let mut moons = ring.sim.moons().unwrap().clone();
    let (begins, dt) = (ring.sim.step as u32, moons.dt);
    let mut cpu = near(&as_they_fly(ring, sc), &moons, depth, 9);
    ring.sim.set_density(depth).unwrap();
    for k in begins..begins + 9 {
        // Before the moon comes to the ring the step is not cut up.
        let parts = contacts::plan(&moons).map_or(8, |p| p.parts);
        let (from, was) = (
            moons.list[0],
            as_ring.then(|| (cpu.r.clone(), cpu.v.clone())),
        );
        (cpu.dt, cpu.step) = (dt / parts as f64, k * 128);
        (0..parts).for_each(|_| cpu.step());
        moons.step();
        if let Some((r, v)) = was {
            for i in (0..r.len()).filter(|&i| cpu.touched[i] == 0) {
                (cpu.r[i], cpu.v[i]) = whole_step(r[i], v[i], [&from, &moons.list[0]], dt);
            }
        }
        ring.advance(1).unwrap();
    }
    assert!((cpu.moon.r - moons.list[0].r).norm() < 1e-9);
    let fresh = ring.sim.read_fresh(&ctx.client).unwrap();
    let ([count, _], room) = ring.sim.zone_count(&ctx.client).unwrap();
    let state = |t: u8| match t {
        t if t & reference::MET != 0 => MET,
        t if t & reference::SPLASHED != 0 => SPLASHED,
        t if t & reference::KNOCKED != 0 => KNOCKED,
        _ => 0,
    };
    // Only in the zone is it kept on the card what has happened to them. Each side counts
    // who is there by its own places: small differences grow, and some fly elsewhere.
    let here = |r: &Vec3| {
        let d = *r - cpu.moon.r;
        d.x.abs() < cpu.half && d.y.abs() < cpu.half && d.z.abs() < cpu.half
    };
    let some: Vec<usize> = (0..cpu.r.len()).filter(|&i| here(&cpu.r[i])).collect();
    let want = kinds(some.iter().map(|&i| state(cpu.touched[i])));
    let there = places(ring)
        .into_iter()
        .zip(&fresh)
        .filter(|(r, _)| here(r));
    let got = kinds(there.map(|(_, f)| *f));
    let same = some
        .iter()
        .filter(|&&i| state(cpu.touched[i]) == fresh[cpu.number[i] as usize]);
    let same = 100.0 * same.count() as f64 / some.len() as f64;
    println!(
        "mass {:e}, depth {depth}, from step {begins}: {} in the zone ({count} of {room} places), f64 {want:?} {:.1}%, card {got:?} {:.1}%, the same for {same:.2}%",
        cpu.moon.gm,
        some.len(),
        hits(want),
        hits(got)
    );
    Fates { want, got, same }
}

/// The same particles, chances, cells and short steps in f64 and on the card:
/// nearly all of the ice meets the same fate, and the shares agree.
#[test]
fn the_spray_hits_the_ring_as_in_f64() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let (h, sc) = Header::ring_scenario(5, 1_000_000).unwrap();
    for (gm, depth, chunk) in [
        (1e-5, 0.1, None),
        (1e-5, 0.5, Some(300_000)),
        (1e-5, 1.5, None),
        (3e-4, 0.5, None),
    ] {
        let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(gm)], depth);
        let end = nine_steps(ctx, &mut ring, &sc, depth, false);
        assert!(end.want[0] + end.want[2] > 500, "too few to tell");
        assert!((hits(end.want) - hits(end.got)).abs() < 2.0);
        assert!(end.same > 80.0, "{:.1}% with the same fate", end.same);
    }
}

/// The same in an old ring, much of whose ice flies high since an earlier hit. One ring
/// says little: how many are knocked on differs by a tenth from one to the next.
///
/// The moon hits one in a hundred fewer there than in f64, because the ring's own kernel
/// leaves out what pulls ice down onto it (ADR-043). In f64 without that the numbers are
/// the same.
#[test]
fn the_spray_hits_an_old_ring_as_in_f64() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    for (as_ring, apart) in [(false, 2.0), (true, 0.6)] {
        let (mut want, mut got) = ([0.0; 2], [0.0; 2]);
        for seed in 5..13 {
            let (h, sc) = Header::ring_scenario(seed, 1_000_000).unwrap();
            let mut ring = aged(ctx, &sc, h.dt, None, 1_100);
            let end = nine_steps(ctx, &mut ring, &sc, 0.5, as_ring);
            assert!((hits(end.want) - hits(end.got)).abs() < 2.0);
            assert!(end.same > 80.0, "{:.1}% with the same fate", end.same);
            for (sum, [splashed, knocked, both]) in [(&mut want, end.want), (&mut got, end.got)] {
                sum[0] += (splashed + both) as f64;
                sum[1] += knocked as f64;
            }
        }
        let more = [0, 1].map(|k| 100.0 * (got[k] / want[k] - 1.0));
        println!(
            "in f64 {}: the card has {:+.1}% splashed and {:+.1}% knocked on",
            if as_ring { "as the ring" } else { "exactly" },
            more[0],
            more[1]
        );
        assert!(more[0].abs() < apart && more[1].abs() < 3.0, "{more:?}");
    }
}

/// In an old ring the ice is many turns behind where it would be without a moon, or
/// ahead. The square around the moon must find it where it is all the same.
#[test]
fn an_old_ring_is_hit_where_it_is() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(501, 200_000).unwrap();
    for steps in [1_100, 20_000] {
        let mut ring = aged(ctx, &sc, h.dt, None, steps);
        let angles: Vec<f32> = ring.sim.read_state(c).iter().map(|q| q[3]).collect();
        let most = |[a, b]: [f32; 2], ph: &f32| [a.min(*ph), b.max(*ph)];
        let turned = angles.iter().fold([0.0f32; 2], most);
        println!(
            "step {}: angles from {} to {}",
            ring.sim.step, turned[0], turned[1]
        );
        assert!(turned[0] < -14.0, "the ring is not old enough");
        let place = |ring: &GpuRing| {
            let shown = ring.sim.sprites(c, 0.0).unwrap();
            let bytes = c.read_one(shown.pos.clone()).unwrap();
            let all = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|w| f32::from_le_bytes(*w));
            all.collect::<Vec<f32>>()
        };
        let through = place(&ring);
        ring.sim.set_density(0.3).unwrap();
        let stopped = place(&ring);
        let ([_, zone], _) = ring.sim.zone_count(c).unwrap();
        assert!(zone > 500, "{zone} in the zone");
        // Both add the angle to that of the clock, and round that in their own way. The
        // larger it is, the coarser its steps.
        let pairs = through
            .as_chunks::<4>()
            .0
            .iter()
            .zip(stopped.as_chunks::<4>().0);
        for ((a, b), ph) in pairs.zip(&angles).filter(|p| p.1.is_finite()) {
            let [a, b] = [a, b].map(|q| Vec3::new(q[0].into(), q[1].into(), q[2].into()));
            let (far, step) = ((a - b).norm(), f64::from(ph.abs() * f32::EPSILON));
            assert!(
                far < 1e-5 + 2.0 * step * a.norm(),
                "{ph}: drawn {far} from {a:?}"
            );
        }
        // And whoever is hit was near the moon.
        let from = ring.sim.moons().unwrap().list[0];
        ring.advance(1).unwrap();
        let to = ring.sim.moons().unwrap().list[0];
        let near = (HALF + 2.0) * disc_radius(from.gm) + (to.r - from.r).norm();
        let fresh = ring.sim.read_fresh(c).unwrap();
        let hit = kinds(fresh.iter().copied());
        assert!(hit[0] + hit[2] > 20, "{hit:?}");
        for (p, _) in places(&ring).iter().zip(&fresh).filter(|(_, f)| **f > 0) {
            assert!((*p - to.r).norm() < near, "{:?}, moon {:?}", p, to.r);
        }
    }
}

fn view(tau: f64) -> View {
    let mut m = [0.0f32; 16];
    // Straight down, one unit of the ring to half the image.
    (m[0], m[5], m[15]) = (0.9, 0.9, 1.0);
    View {
        view_proj: m,
        eye: [0.0, 0.0, 50.0],
        planet_radius: 0.3,
        moon_radius: 0.022,
        tau,
        size: (640, 640),
        radial: false,
        gain: 10.0,
    }
}

/// Drawing a few frames in every step, or none, one step at a time or all in one
/// call, and going back into the middle of the hit: always the same words. A
/// second later nothing is fresh any more.
#[test]
fn a_hit_is_the_same_however_it_is_worked_out() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(5, 400_000).unwrap();
    for chunk in [None, Some(150_000)] {
        let make = || started(ctx, &sc, h.dt, chunk, &[thrown(1e-5)], 0.3);
        let batches = [2u64, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 3, 40];
        // As in slow motion: some frames in every step.
        let mut slow = make();
        let mut middle = None;
        let mut sums = Vec::new();
        for (k, b) in batches.into_iter().enumerate() {
            for tau in [0.0, 0.2, 0.21, 0.6, 0.95] {
                slow.sim.sprites(c, tau * h.dt);
                slow.sim.image(c, view(tau * h.dt));
            }
            if k == 6 {
                middle = slow.sim.snapshot(c);
            }
            slow.advance(b).unwrap();
            sums.push(slow.sim.checksum_live(c));
        }
        // As in a seek.
        let mut fast = make();
        fast.advance_batches(&batches, false).unwrap();
        // The last picture's sprites are not written then.
        fast.advance(1).unwrap();
        slow.advance(1).unwrap();
        let end = slow.sim.checksum_live(c);
        assert_eq!(fast.sim.checksum_live(c), end, "{chunk:?}");
        // Back into the hit, half a step drawn, and on again.
        slow.sim.restore(c, &middle.unwrap());
        let fresh = |r: &GpuRing| kinds(r.sim.read_fresh(c).unwrap().into_iter());
        let there = fresh(&slow);
        assert!(there.iter().all(|&n| n > 50), "{there:?}");
        slow.sim.sprites(c, 0.5 * h.dt);
        for (k, b) in batches.into_iter().enumerate().skip(6) {
            slow.advance(b).unwrap();
            assert_eq!(slow.sim.checksum_live(c), sums[k], "batch {k}");
        }
        assert_eq!(fresh(&slow), [0; 3], "the moon has left the ring");
        assert_eq!(slow.sim.upload_bytes, slow.analytic_upload_bytes);
        // Another density is another run, and none is a run without all this.
        let mut other = started(ctx, &sc, h.dt, chunk, &[thrown(1e-5)], 0.5);
        other.advance_batches(&batches, false).unwrap();
        other.advance(1).unwrap();
        assert_ne!(other.sim.checksum_live(c), end);
    }
}

/// Particles that nothing has touched keep what the ring's own kernel says, so
/// there is nothing to see where the zone ends.
#[test]
fn untouched_particles_do_not_notice() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(5, 400_000).unwrap();
    let mut with = started(ctx, &sc, h.dt, None, &[thrown(1e-5)], 0.5);
    let mut without = started(ctx, &sc, h.dt, None, &[thrown(1e-5)], 0.0);
    let mut ever = vec![0u32; sc.state.tracers.pos.len()];
    for _ in 0..14 {
        with.advance(1).unwrap();
        without.advance(1).unwrap();
        let now = with.sim.read_fresh(c).unwrap();
        ever.iter_mut().zip(now).for_each(|(e, n)| *e |= n);
    }
    let (a, b) = (with.sim.read_state(c), without.sim.read_state(c));
    let tilts = [&with, &without].map(|r| r.sim.read_tilts(c).unwrap());
    let bits = |s: &[f32; 4]| s.map(f32::to_bits);
    let mut kept = 0;
    for i in 0..ever.len() {
        if ever[i] == 0 && tilts[0][i] == 0 {
            // It would have hit the moon, but for something in the way.
            if tilts[1][i] == 0 {
                assert_eq!(bits(&a[i]), bits(&b[i]), "{i}");
                kept += 1;
            }
        }
    }
    let touched = ever.iter().filter(|e| **e > 0).count();
    println!("{touched} touched, {kept} with the same bits");
    assert!(touched > 3000 && kept > 300_000);
}

fn sum(s: &Session<GpuRing>) -> u64 {
    s.backend().sim.checksum_live(s.backend().client())
}

/// Where the moon is in the middle of its hit, eight steps after the throw.
const MIDDLE: u64 = 8;

/// A ring with a density in the middle of a hit, nothing drawn so far.
fn in_the_middle(ctx: &GpuContext, chunk: Option<usize>, moons: &[Moon]) -> GpuRing {
    let (h, sc) = Header::ring_scenario(5, 400_000).unwrap();
    let mut ring = started(ctx, &sc, h.dt, chunk, moons, 0.3);
    ring.advance(MIDDLE).unwrap();
    ring
}

fn show(ring: &GpuRing, client: &cosmos_gpu::context::Client, part: f64) {
    let tau = part * ring.sim.dt;
    ring.sim.sprites(client, tau);
    ring.sim.image(client, view(tau));
}

fn moved(ring: &GpuRing, pos: [f64; 2], vel: [f64; 2]) -> MoonEvent {
    let (tick, id) = (ring.sim.step, 0);
    MoonEvent::Move { tick, id, pos, vel }
}

/// Drawing never changes a run, also when the moon is changed at the step that is
/// on screen: taken away and brought back, made heavier, or thrown again. Then the
/// zone is made anew from the same ring as in a replay, which draws nothing there.
#[test]
fn a_change_at_a_step_that_was_drawn_is_the_same_as_undrawn() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    for chunk in [None, Some(150_000)] {
        for way in ["there and back", "heavier", "thrown again"] {
            let end = |drawn: bool| {
                let mut ring = in_the_middle(ctx, chunk, &[thrown(1e-5)]);
                let see = |ring: &GpuRing| {
                    if drawn {
                        [0.0, 0.3, 0.9].iter().for_each(|&part| show(ring, c, part));
                    }
                };
                see(&ring);
                let m = ring.sim.moons().unwrap().list[0];
                let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
                let changes = match way {
                    "there and back" => vec![
                        moved(&ring, pos.map(|x| -x), vel.map(|x| -x)),
                        moved(&ring, pos, vel),
                    ],
                    "heavier" => vec![MoonEvent::Mass {
                        tick: MIDDLE,
                        id: 0,
                        before: m.gm,
                        after: 8e-5,
                    }],
                    _ => vec![moved(&ring, pos, [vel[0] + 0.1, vel[1] - 0.2])],
                };
                for e in &changes {
                    ring.moon_event(e).unwrap();
                    see(&ring);
                }
                let mut sums = Vec::new();
                for b in [1, 1, 2, 9] {
                    ring.advance(b).unwrap();
                    sums.push(ring.sim.checksum_live(c));
                    see(&ring);
                }
                sums
            };
            assert_eq!(end(true), end(false), "{way}, {chunk:?}");
        }
    }
}

/// A moon that is taken out of the ring in the middle of its hit leaves nothing
/// fresh behind. Its next hit would count that as its own spray.
#[test]
fn a_moon_taken_away_leaves_nothing_fresh() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let mut ring = in_the_middle(ctx, None, &[thrown(1e-5)]);
    let fresh = |r: &GpuRing| kinds(r.sim.read_fresh(c).unwrap().into_iter());
    assert!(fresh(&ring).iter().all(|&n| n > 50));
    let away = moved(&ring, [1.0, 0.0], [0.0, 1.0]);
    ring.moon_event(&away).unwrap();
    ring.advance(1).unwrap();
    assert_eq!(fresh(&ring), [0; 3]);
    // And when the ring stops the spray no more, its memory is given back.
    assert!(ring.sim.spray_bytes() > 1 << 20);
    ring.sim.set_density(0.0).unwrap();
    assert_eq!(ring.sim.spray_bytes(), 0);
}

/// A ring that lets the spray through keeps nothing for it, also after going back to
/// where it did so.
#[test]
fn without_the_switch_nothing_is_kept_for_it() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(6, 200_000).unwrap();
    let mut ring = started(ctx, &sc, h.dt, Some(1 << 16), &[thrown(1e-5)], 0.0);
    let start = ring.sim.snapshot(c).unwrap();
    ring.advance(MIDDLE).unwrap();
    assert_eq!(ring.sim.spray_bytes(), 0);
    let mut dense = || {
        ring.sim.restore(c, &start);
        assert_eq!(ring.sim.spray_bytes(), 0);
        ring.sim.set_density(0.3).unwrap();
        ring.advance(MIDDLE).unwrap();
        assert!(ring.sim.spray_bytes() > 1 << 20);
        ring.sim.checksum_live(c)
    };
    assert_eq!(dense(), dense());

    // To the start of a run, where there are no several moons yet.
    let factor = ENCOUNTER_HILL_FACTOR;
    let mut ring = GpuRing::compact(ctx, &sc, h.dt, factor, 1 << 16).unwrap();
    ring.set_method(TracerMethod::Solid).unwrap();
    let start = ring.sim.snapshot(c).unwrap();
    ring.start_moons(&[thrown(3e-4).state()]).unwrap();
    ring.sim.set_density(1.5).unwrap();
    ring.advance(MIDDLE).unwrap();
    let held = || {
        let of = c.memory_report(cubecl::MemoryScope::Device);
        of.usage().bytes_reserved
    };
    // Nothing else that could be given back.
    c.memory_cleanup().unwrap();
    let (took, before) = (ring.sim.spray_bytes(), held());
    ring.sim.restore(c, &start);
    let after = held();
    println!("{took} bytes for the spray, {before} held before and {after} after");
    assert!(before > after + took / 2, "the driver has them back");
}

/// When another moon merges into the one that ploughs, that one jumps to where the
/// two balance. The spray around it must not: it goes on as it flew.
#[test]
fn a_merger_in_the_middle_of_a_hit_does_not_drag_the_spray() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let dt = Header::ring_scenario(5, 1).unwrap().0.dt;
    // The first one skims along the ring's outer edge, slower than the ring. The
    // second, as heavy, comes down onto it from outside in the sixth step, when its
    // disc is not over the ring yet. Worked out backwards from there.
    let mut first = Moon::circular(0, 1e-5, Vec3::new(0.845, 0.0, 0.0), 1.0);
    first.v.y -= 0.15;
    let mut other = Moon::circular(1, 1e-5, Vec3::new(0.907, 0.0, 0.0), 1.0);
    other.v = first.v + Vec3::new(-0.2, 0.0, 0.0);
    let back = |m: &Moon| Moon { v: -m.v, ..*m };
    let mut all = Moons::new(1.0, dt, [first, other].iter().map(back).collect());
    (0..5).for_each(|_| assert!(all.step().is_empty()));
    let moons: Vec<Moon> = all.list.iter().map(back).collect();
    for chunk in [None, Some(150_000)] {
        let (h, sc) = Header::ring_scenario(5, 400_000).unwrap();
        let mut ring = started(ctx, &sc, h.dt, chunk, &moons, 0.3);
        let mut met = false;
        // Whatever has flown around the first moon so far.
        let mut was = vec![0; 400_000];
        for k in 0..12 {
            let two = ring.sim.moons().unwrap().list.len() == 2;
            let now = ring.sim.read_fresh(c).unwrap();
            was.iter_mut().zip(now).for_each(|(was, now)| *was |= now);
            let before = ring.sim.read_outputs(c);
            ring.advance(1).unwrap();
            let after = ring.sim.read_outputs(c);
            if !two || ring.sim.moons().unwrap().list.len() == 2 {
                continue;
            }
            met = true;
            let some: Vec<usize> = (0..was.len()).filter(|&i| was[i] > 0).collect();
            assert!(some.len() > 1000, "{} at {k}", some.len());
            let v = |p: &[f32; 4]| Vec3::new(p[0] as f64, p[1] as f64, 0.0);
            // On from the middle of the two velocities, less what gravity bends.
            let off = some.iter().map(|&i| {
                let mean = (v(&before.1[i]) + v(&after.1[i])) * 0.5;
                (v(&after.0[i]) - v(&before.0[i]) - mean * h.dt).norm()
            });
            let mut off: Vec<f64> = off.collect();
            off.sort_by(f64::total_cmp);
            let half = off[off.len() / 2] / disc_radius(1e-5);
            println!(
                "{} of the spray, half of it within {half:.3} discs",
                some.len()
            );
            assert!(half < 0.15, "{half}");
        }
        assert!(met, "they never met");
    }
}

/// The same hit, over and over for twenty seconds. A driver may round differently
/// from one moment to the next, and Nvidia's did: some seconds in, for a fifth of a
/// second, a run came out differently (research/notes/spray-repeats.md).
#[test]
fn a_hit_repeats_however_long_the_card_has_been_at_it() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(154, 1_000_000).unwrap();
    for (depth, seconds) in [(0.3, 20.0), (0.0, 8.0)] {
        let mut ring = started(ctx, &sc, h.dt, None, &[thrown(1e-5)], depth);
        let start = ring.sim.snapshot(c).unwrap();
        let from = std::time::Instant::now();
        let (mut rounds, mut first) = (0, None);
        while from.elapsed().as_secs_f64() < seconds {
            ring.sim.restore(c, &start);
            ring.advance_batches(&[1; MIDDLE as usize], false).unwrap();
            let sum = ring.sim.checksum_live(c);
            let same = *first.get_or_insert(sum) == sum;
            let at = from.elapsed().as_secs_f64();
            assert!(same, "round {rounds}, after {at:.2} s, density {depth}");
            rounds += 1;
        }
        println!("density {depth}: {rounds} times the same");
    }
}

/// A slow graphics card must not be busy with one submission for two seconds, or Windows
/// resets its driver. The short steps keep to the same limit as the ring's own steps, and
/// where submissions end changes nothing.
#[test]
fn a_hit_comes_in_submissions_that_a_slow_card_can_take() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let usual = MOST_WORK.load(Relaxed);
    let (h, sc) = Header::ring_scenario(9, 1_000_000).unwrap();
    for chunk in [None, Some(400_000)] {
        let run = |most: u64| {
            MOST_WORK.store(most, Relaxed);
            let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(3e-4)], 0.3);
            ring.advance_batches(&[1; 14], false).unwrap();
            let end = ring.sim.checksum_live(&ctx.client);
            MOST_WORK.store(usual, Relaxed);
            (end, ring.sim.most_work().unwrap())
        };
        let (end, most) = run(3_000_000);
        println!("{most} tracer-steps in one submission at most, {chunk:?}");
        assert!(most <= 3_000_000, "{most}");
        // In fewer of them, which also says that the hit is counted.
        let whole = run(1_000_000_000);
        assert!(whole.0 == end && whole.1 > 100_000_000, "{whole:?}");
    }
}

/// Whether there is room for all the ice in the zone does not depend on how large
/// an earlier one was.
#[test]
fn room_in_the_zone_does_not_depend_on_earlier_ones() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let end = |large_before: bool| {
        let mut ring = in_the_middle(ctx, None, &[thrown(1e-5)]);
        ring.sim.set_zone_room(20);
        let change = |before, after| MoonEvent::Mass {
            tick: MIDDLE,
            id: 0,
            before,
            after,
        };
        // Only a picture needs a zone as large as this moon's.
        ring.moon_event(&change(1e-5, 3e-4)).unwrap();
        if large_before {
            show(&ring, c, 0.5);
        }
        ring.moon_event(&change(3e-4, 1e-5)).unwrap();
        ring.advance(1).unwrap();
        ring.sim.checksum_live(c)
    };
    assert_eq!(end(true), end(false));
}

/// A run in which the ring's density is set, changed in the middle of a hit and
/// set back to 0, and a second moon comes along. The moon is thrown again and made
/// heavier in the middle of a hit too. The run is drawn, as in the window. From its
/// file it plays back to the same words, also after seeking back to before any of
/// that, and without drawing.
fn plays_back(ctx: &GpuContext, seed: u64, n: u64, chunk: Option<usize>) {
    let (header, sc) = Header::ring_scenario(seed, n).unwrap();
    let ring = |sc: &Scenario, dt: f64| match chunk {
        Some(c) => GpuRing::compact(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, c).unwrap(),
        None => GpuRing::plain(ctx, sc, dt, ENCOUNTER_HILL_FACTOR, None).unwrap(),
    };
    let live = ring(&sc, header.dt);
    drop(sc);
    let mut s = Session::record(live, header, Receipt::default()).unwrap();
    s.frame(20).unwrap();
    // Not without solid moons, and not before the first throw.
    assert!(s.set_density(0.3).is_err());
    s.set_solid(true).unwrap();
    assert!(s.set_density(0.3).is_err() && s.density() == 0.0);
    s.throw_moon_of(0, [0.95, 0.0], [-0.28, 0.0]).unwrap();
    assert!(s.set_density(0.3).unwrap() && !s.set_density(0.3).unwrap());
    assert!(s.set_density(1.6).is_err() && s.set_density(f64::NAN).is_err());
    assert_eq!(s.density(), 0.3);
    let mut stops = Vec::new();
    let mut play = |s: &mut Session<GpuRing>, batches: &[u64]| {
        for &b in batches {
            let sim = &s.backend().sim;
            sim.want_image(view(0.3 * sim.dt));
            s.frame(b).unwrap();
            stops.push((s.tick(), sum(s)));
            show(s.backend(), &ctx.client, 0.7);
        }
        // Where something is changed next, a seek makes the change too.
        stops.pop();
    };
    play(&mut s, &[1, 1, 1, 4, 1]);
    let kinds = kinds(s.backend().sim.read_fresh(&ctx.client).unwrap().into_iter());
    assert!(kinds.iter().all(|&n| n > 50), "in the middle: {kinds:?}");
    assert!(s.set_density(1.2).unwrap());
    play(&mut s, &[1]);
    assert!(s.edit_mass_of(0, 4e-5).unwrap());
    play(&mut s, &[1]);
    let m = s.backend().sim.moons().unwrap().list[0];
    let pos = [m.r.x, m.r.y];
    s.throw_moon_of(0, pos, [m.r.x * -0.4, m.r.y * -0.4])
        .unwrap();
    play(&mut s, &[1, 1, 30, 1]);
    s.add_moon(1e-5, [0.0, 0.7], [0.0, 0.0]).unwrap();
    play(&mut s, &[3, 40, 1]);
    assert!(s.set_density(0.0).unwrap());
    play(&mut s, &[60, 1]);
    stops.push((s.tick(), sum(&s)));
    let bytes = s.encode().unwrap();
    drop(s);

    let r = Arc::new(Replay::decode(&bytes).unwrap());
    assert_eq!((r.format_version(), r.method()), (5, TracerMethod::Solid));
    let mut each = SeekCandidates::QUALIFIED;
    each.keyframes = chunk.is_none();
    for c in [SeekCandidates::QUALIFIED, SeekCandidates::INCUMBENT, each] {
        let open = || {
            let build = |r: &Replay, sc: Scenario| Ok(ring(&sc, r.header().dt).with_candidates(c));
            Session::play(Arc::clone(&r), build).unwrap()
        };
        let mut p = open();
        for &(t, want) in stops.iter().rev().chain(stops.last()) {
            if t < p.tick() && !p.rewind().unwrap() {
                drop(p);
                p = open();
            }
            while !p.seek_done(t) {
                p.seek_toward_capped(t, 64, 0, u64::MAX).unwrap();
            }
            assert_eq!((p.tick(), sum(&p)), (t, want), "{}", c.label());
        }
        assert_eq!(p.density(), 0.0);
    }
}

#[test]
fn a_run_with_a_density_plays_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    plays_back(ctx, 151, 300_000, Some(110_000));
    plays_back(ctx, 152, 300_000, None);
}

#[test]
#[ignore = "1M and 50M tracers: minutes and several GB"]
fn large_runs_with_a_density_play_back_to_the_same_words() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    plays_back(ctx, 153, 1_000_000, None);
    plays_back(ctx, 154, 50_000_000, Some(CHUNK));
}

/// The ring's own pass lists who will be in the next zone, and after going back another
/// kernel does. They may differ at the edge. How many are in it, which decides whether
/// there is room, must not.
#[test]
fn a_zone_is_as_full_after_going_back() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(8, 3_000_000).unwrap();
    for chunk in [None, Some(1 << 20)] {
        let mut ring = started(ctx, &sc, h.dt, chunk, &[thrown(1e-5)], 0.3);
        let mut zones = 0;
        for _ in 0..12 {
            ring.advance(1).unwrap();
            let count = |ring: &GpuRing| {
                ring.sim.fly_to(c, 0.0)?;
                ring.sim.zone_count(c)
            };
            let live = count(&ring);
            let here = ring.sim.snapshot(c).unwrap();
            ring.sim.restore(c, &here);
            let back = count(&ring);
            assert_eq!(live.map(|l| l.0[1]), back.map(|b| b.0[1]));
            if let (Some((a, room)), Some((b, _))) = (live, back) {
                println!(
                    "{} or {} listed, {} in it, room for {room}",
                    a[0], b[0], a[1]
                );
                assert!(a[1] > 0 && a[1] <= a[0] && a[0] as usize - (a[1] as usize) < room / 26);
                zones += 1;
            }
        }
        assert!(zones > 4, "{zones}");
    }
}

/// With more ice around the moon than there is room for, the ring goes on as if it
/// did not stop the spray, and all of it is still drawn in every frame but the
/// first of a step.
#[test]
fn too_much_ice_for_the_zone_passes_through() {
    let _g = exclusive();
    let Some(ctx) = context() else { return };
    let c = &ctx.client;
    let (h, sc) = Header::ring_scenario(5, 1_000_000).unwrap();
    for chunk in [None, Some(400_000)] {
        let make = |depth| started(ctx, &sc, h.dt, chunk, &[thrown(1e-5)], depth);
        let (mut full, mut without) = (make(0.5), make(0.0));
        let mut over = 0;
        for k in 0..14 {
            // There is room only in the second half of the hit.
            let percent = if k < 7 { 1 } else { 130 };
            full.sim.set_zone_room(percent);
            full.sim.want_image(view(0.0));
            full.advance_batches(&[1], true).unwrap();
            without.advance(1).unwrap();
            if let Some(([count, _], room)) = full.sim.zone_count(c) {
                over += (count as usize > room) as u32;
            }
            if k < 7 {
                let (a, b) = (full.sim.read_state(c), without.sim.read_state(c));
                let bits =
                    |s: &[[f32; 4]]| s.iter().map(|q| q.map(f32::to_bits)).collect::<Vec<_>>();
                assert!(bits(&a) == bits(&b), "step {k}");
                assert!(
                    full.sim.read_fresh(c).unwrap().iter().all(|&f| f == 0),
                    "{k}"
                );
            }
        }
        assert!(over > 4, "{over} steps with too much");
        let found = kinds(full.sim.read_fresh(c).unwrap().into_iter());
        println!("{over} full, then {found:?}");
    }
}
