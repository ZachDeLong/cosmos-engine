//! The belt's kernel (ADR-051): the same bits however steps are put together,
//! drawn or not; close to f64; and nothing is lost when bodies come and go.
//!
//! Skip without a GPU unless `COSMOS_REQUIRE_GPU=1`.

use cosmos_core::Vec3;
use cosmos_gpu::GpuContext;
use cosmos_gpu::belt::{Belt, Sight, UNITS};
use cosmos_reference::belt::{
    AU, Asteroid, Control, Heavies, JUPITER, Moment, SATURN, ellipse, made_up,
};
use cosmos_reference::moons::{Fate, Moon};
use std::sync::{Mutex, MutexGuard, OnceLock};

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

fn planet(id: u32, gm: f64, a: f64, e: f64, angles: [f64; 4]) -> Moon {
    let (r, v) = ellipse(1.0 + gm, a / AU, e, angles);
    Moon { id, gm, r, v }
}

fn planets() -> Vec<Moon> {
    vec![
        planet(5, JUPITER, 5.2, 0.048, [0.0228, 1.75, 0.257, 0.6]),
        planet(6, SATURN, 9.54, 0.054, [0.0434, 1.98, 1.616, 3.2]),
    ]
}

/// Half a Sun, 15 au away on its way through the belt.
fn star() -> Moon {
    Moon {
        id: 99,
        gm: 0.5,
        r: Vec3::new(-2.0, -1.8, 0.8),
        v: Vec3::new(1.2, 0.5, -0.4),
    }
}

/// The belt from above, 80 au wide.
fn sight(tau: f64) -> Sight {
    let mut m = [0.0f32; 16];
    let s = (2.0 * AU / 80.0) as f32;
    (m[0], m[5], m[10], m[15]) = (s, s, -0.01, 1.0);
    Sight {
        view_proj: m,
        size: (400, 400),
        tau,
    }
}

fn start(n: usize, h: &Heavies) -> Vec<Asteroid> {
    let now = Moment::<f64>::new(h.dt(), &h.moons.list);
    made_up(1, n, 0.6)
        .into_iter()
        .map(|(r, v, kind)| Asteroid::new(r, v, &now).of_kind(kind))
        .collect()
}

fn light(ctx: &GpuContext, belt: &Belt) -> Vec<u32> {
    let (h, words) = belt.image().expect("an image");
    let bytes = ctx.client.read_one(h).expect("read");
    let all: Vec<u32> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    all[..words].to_vec()
}

#[test]
fn the_same_bits_in_any_batches_drawn_or_not() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let mut list = planets();
    list.push(star());
    let h = Heavies::new(list);
    let first = start(20_011, &h);
    let run = |batches: &[usize], draw: bool| {
        let mut belt = Belt::new(&ctx.client, &first, h.clone());
        for &n in batches {
            let see = draw.then(|| sight(0.01));
            belt.advance(&ctx.client, n, see.as_ref());
        }
        belt
    };
    let whole = run(&[300], false);
    let all = whole.read(&ctx.client);
    let ones = run(&[1; 300], false);
    assert!(all == ones.read(&ctx.client), "one at a time");
    let mut drawn = run(&[7, 90, 3, 200], true);
    assert!(all == drawn.read(&ctx.client), "drawn");

    // All forms are there, their kinds are kept, and none is lost.
    let orbits = all.iter().filter(|a| a.in_orbit()).count();
    let about = all.iter().filter(|a| a.about_body() == Some(2)).count();
    let free = all.len() - orbits - all.iter().filter(|a| a.about_body().is_some()).count();
    println!("on orbits {orbits}, about the star {about}, free {free}");
    assert!(orbits > 2000 && about > 500 && free > 500);
    assert!(all.iter().zip(&first).all(|(a, b)| a.kind() == b.kind()));
    assert!(all.iter().all(|a| !a.lost()));

    // A picture from the stepping pass is the one drawn by itself, and holds
    // the light of all that are in view.
    let with = light(ctx, &drawn);
    drawn.draw(&ctx.client, &sight(0.01));
    assert!(with == light(ctx, &drawn), "the two ways to draw");
    let sum: u64 = with.iter().map(|&x| x as u64).sum();
    let bodies = drawn.shown(0.0);
    let now = Moment::<f64>::new(drawn.heavies.dt(), &bodies);
    let inside = |a: &&Asteroid| {
        let r = a.state(drawn.before, &now).0 * AU;
        // Half a pixel less than the picture.
        r.x.abs() < 39.9 && r.y.abs() < 39.9
    };
    let want = all.iter().filter(inside).count() as f64;
    let got = sum as f64 / UNITS as f64;
    assert!((got / want - 1.0).abs() < 0.002, "{got} {want}");
}

#[test]
fn near_f64_after_a_star() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let mut list = planets();
    list.push(star());
    let h = Heavies::new(list);
    let path = h.clone().follow(200);
    let at: Vec<Moment<f64>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
    let begin = made_up(2, 3000, 0.6);
    let first: Vec<Asteroid> = begin
        .iter()
        .map(|&(r, v, _)| Asteroid::new(r, v, &at[0]))
        .collect();
    let mut belt = Belt::new(&ctx.client, &first, h);
    belt.advance(&ctx.client, 200, None);
    let mut off = vec![];
    for (a, &(r, v, _)) in belt.read(&ctx.client).iter().zip(&begin) {
        let mut c = Control::new(r, v);
        for k in 0..200 {
            c.step(path[k.max(1) - 1].0, &at[k], &at[k + 1]);
        }
        let want = c.state(belt.before, &at[200]).0;
        off.push((a.state(belt.before, &at[200]).0 - want).norm() * AU);
    }
    off.sort_by(f64::total_cmp);
    println!(
        "off by {:.1e} au (half), {:.1e} (95%)",
        off[1500], off[2850]
    );
    assert!(off[1500] < 3e-4 && off[2850] < 5e-3);
}

/// A star is put in and taken out again, Jupiter is weighed and then falls into
/// the Sun: nothing jumps, and nothing is lost.
#[test]
fn bodies_come_and_go() {
    let Some(ctx) = context() else { return };
    let _g = exclusive();
    let h = Heavies::new(planets());
    let first = start(4000, &h);
    let mut belt = Belt::new(&ctx.client, &first, h);
    belt.advance(&ctx.client, 20, None);
    // The star goes to the front, so every body changes its place.
    belt.change_list(&ctx.client, |l| l.insert(0, star()));
    belt.advance(&ctx.client, 150, None);
    let with = belt.read(&ctx.client);
    let about = with.iter().filter(|a| a.about_body() == Some(0)).count();
    assert!(about > 100, "{about} go about the star");
    // Without it, those are measured from the Sun, at the same place.
    let (now, was) = (
        Moment::<f64>::new(belt.heavies.dt(), &belt.heavies.moons.list),
        belt.before,
    );
    belt.change_list(&ctx.client, |l| {
        l.retain(|m| m.id != 99);
        l[0].gm *= 2.0;
    });
    let after = belt.read(&ctx.client);
    let then = Moment::<f64>::new(belt.heavies.dt(), &belt.heavies.moons.list);
    for (a, b) in with.iter().zip(&after) {
        let ((r, v), (s, w)) = (a.state(was, &now), b.state(belt.before, &then));
        assert!(!b.lost() && b.about_body() != Some(2));
        assert!((r - s).norm() < 1e-5 * (1.0 + r.norm()), "{r:?} {s:?}");
        assert!((v - w).norm() < 1e-5 * (1.0 + v.norm()), "{v:?} {w:?}");
    }
    // Jupiter stands still, and falls.
    belt.change_list(&ctx.client, |l| {
        let r = l[0].r;
        l[0].v = r * (-0.2 / r.norm());
    });
    let mut ended = vec![];
    for _ in 0..200 {
        ended.extend(belt.advance(&ctx.client, 50, None));
        if !ended.is_empty() {
            break;
        }
    }
    assert_eq!(ended.len(), 1);
    let (tick, e) = ended[0];
    assert_eq!((e.id, e.fate), (5, Fate::HitPlanet));
    assert!(tick <= belt.heavies.tick);
    assert_eq!(belt.heavies.moons.list.len(), 1);
    assert!(belt.read(&ctx.client).iter().all(|a| !a.lost()));
}
