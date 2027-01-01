//! What the gas of a thrown star does close to the hole and where its stream crosses itself:
//! how much heat friction makes there and how much wider the stream leaves than it came.
//! Checks 3 to 6 of `research/notes/gas-in-game.md`, for a run alone and for one in the game.

use crate::double::law::{fall, kept};
use crate::gas::Now;
use crate::throw::Throw;
use glam::DVec3;

/// Nearer than this counts as close to the hole.
pub const NEAR: f64 = 25.0;
/// Where the star's own way crosses itself (gas.md, 1b).
pub const CROSS: f64 = 47.6;
pub const BINS: usize = 40;

/// Place, speed and moment of a piece on its way in or out at [`NEAR`].
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Gate {
    x: [f64; 3],
    v: [f64; 3],
    time: f64,
}

/// One way past the hole.
#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Pass {
    into: Gate,
    out: Gate,
    /// Heat made meanwhile, and the most energy of motion, both over the mass.
    heat: f64,
    motion: f64,
}

#[derive(Clone, Copy, Default, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
pub struct Piece {
    pass: [Pass; 2],
    x: [f64; 3],
    v: [f64; 3],
    /// Heat that friction has made in it.
    pub made: f64,
    /// How often it came in, and whether it is there now.
    times: u32,
    inside: u32,
}

/// Free fall from there to the distance [`NEAR`] and the moment of that, forwards.
fn gate(mut x: DVec3, mut v: DVec3, mut time: f64, end: f64, g: f64) -> Gate {
    let inwards = x.length() > NEAR;
    let step = 0.05;
    while time < end {
        let (a, b) = fall(x, v, step, g);
        if (a.length() > NEAR) != inwards {
            let (r, s) = (x.length(), a.length());
            let part = (r - NEAR) / (r - s);
            let (a, b) = fall(x, v, step * part, g);
            return Gate {
                x: a.into(),
                v: b.into(),
                time: time + step * part,
            };
        }
        (x, v, time) = (a, b, time + step);
    }
    Gate {
        x: x.into(),
        v: v.into(),
        time: end,
    }
}

impl Piece {
    /// All of them at the star's middle, at the beginning of its way.
    pub fn all(throw: &Throw, many: usize) -> Vec<Self> {
        let (x, v) = throw.start();
        let one = Self {
            x: x.into(),
            v: v.into(),
            ..Default::default()
        };
        vec![one; many]
    }
}

pub struct Sample {
    pub time: f64,
    /// New heat nearer than [`NEAR`] and beyond, over the mass of the star, and by place.
    pub near: f64,
    pub far: f64,
    pub bins: [f64; BINS],
    pub eaten: f64,
    /// Shares of the star that came in a second time, and that are beyond the crossing after it.
    pub back: f64,
    pub over: f64,
    /// Share that is not eaten and does not get away.
    pub bound: f64,
}

/// Shares eaten and bound and all heat until then, at the last look before `time`.
pub fn ends(samples: &[Sample], time: f64) -> [f64; 3] {
    let own = || samples.iter().take_while(|s| s.time <= time);
    let last = own().last();
    let heat = own().map(|s| s.near + s.far).sum();
    [
        last.map_or(0.0, |s| s.eaten),
        last.map_or(0.0, |s| s.bound),
        heat,
    ]
}

/// One look at all pieces at `now`, after the one at `before`.
pub fn follow(pieces: &mut [Piece], now: &Now, before: f64, g: f64) -> Sample {
    let all = pieces.len() as f64;
    let mut s = Sample {
        time: now.time,
        near: 0.0,
        far: 0.0,
        bins: [0.0; BINS],
        eaten: f64::from(now.eaten) / all,
        back: 0.0,
        over: 0.0,
        bound: 0.0,
    };
    for (i, p) in pieces.iter_mut().enumerate() {
        let x = now.place[i].truncate().as_dvec3();
        let v = now.speed[i].truncate().as_dvec3();
        let r = x.length();
        let made = f64::from(now.made[i]);
        let new = made - p.made;
        p.made = made;
        s.bins[((r / 5.0) as usize).min(BINS - 1)] += new / all;
        if r < NEAR {
            s.near += new / all;
        } else {
            s.far += new / all;
        }
        if now.place[i].w <= 0.0 {
            continue;
        }
        s.bound += f64::from(u8::from(kept(x, v, g).0 < 0.0)) / all;
        let inside = r < NEAR;
        if inside && p.inside == 0 {
            p.times += 1;
            if p.times <= 2 {
                p.pass[p.times as usize - 1].into =
                    gate(p.x.into(), p.v.into(), before, now.time, g);
            }
        }
        let k = p.times as usize;
        if (1..=2).contains(&k) {
            let pass = &mut p.pass[k - 1];
            if inside || p.inside == 1 {
                pass.heat += new;
                pass.motion = pass.motion.max(kept(x, v, g).0 + 1.0 / r);
            }
            if !inside && p.inside == 1 {
                pass.out = gate(p.x.into(), p.v.into(), before, now.time, g);
            }
        }
        if p.times == 2 && !inside && r > CROSS {
            s.over += 1.0 / all;
        }
        if p.times >= 2 {
            s.back += 1.0 / all;
        }
        p.inside = u32::from(inside);
        (p.x, p.v) = (x.into(), v.into());
    }
    s
}

fn middle(all: &mut [f64], share: f64) -> f64 {
    if all.is_empty() {
        return f64::NAN;
    }
    all.sort_by(f64::total_cmp);
    all[(share * (all.len() - 1) as f64) as usize]
}

/// The middle one of all distances from the middle: across the way in its plane, and above it.
fn widths(gates: &[Gate]) -> [f64; 2] {
    let n = gates.len() as f64;
    let v: DVec3 = gates.iter().map(|g| DVec3::from(g.v)).sum::<DVec3>() / n;
    let side = DVec3::new(-v.y, v.x, 0.0).normalize();
    [side, DVec3::Z].map(|to| {
        // The middle line wanders while this gas goes through. That is no width.
        let time = gates.iter().map(|g| g.time).sum::<f64>() / n;
        let mean = gates.iter().map(|g| to.dot(g.x.into())).sum::<f64>() / n;
        let (mut up, mut down) = (0.0, 1e-30);
        for g in gates {
            up += (g.time - time) * (to.dot(g.x.into()) - mean);
            down += (g.time - time).powi(2);
        }
        let mut at: Vec<f64> = gates
            .iter()
            .map(|g| to.dot(g.x.into()) - up / down * (g.time - time))
            .collect();
        let half = middle(&mut at, 0.5);
        let mut off: Vec<f64> = at.iter().map(|a| (a - half).abs()).collect();
        middle(&mut off, 0.5)
    })
}

/// Where free fall alone would bring what came in there, at [`NEAR`] on the way out.
fn free(into: &Gate, g: f64) -> Gate {
    let (mut x, mut v, mut t) = (DVec3::from(into.x), DVec3::from(into.v), into.time);
    // Past the gate first.
    for _ in 0..20 {
        (x, v) = fall(x, v, 0.05, g);
        t += 0.05;
    }
    gate(x, v, t, t + 1e3, g)
}

/// Says what came out.
pub fn told(samples: &[Sample], pieces: &[Piece], throw: &Throw) {
    let g = throw.einstein;
    let all = pieces.len() as f64;
    let sum = |from: f64, to: f64| {
        let own = samples.iter().filter(|s| s.time > from && s.time <= to);
        own.fold((0.0, 0.0), |a, s| (a.0 + s.near, a.1 + s.far))
    };
    // The first crossing: the first moment when, with a hundredth of the star back, more new
    // heat is made beyond NEAR than nearer, in this and the next three samples together.
    let cross = samples.windows(4).find(|w| {
        let (a, b) = w
            .iter()
            .fold((0.0, 0.0), |a, s| (a.0 + s.near, a.1 + s.far));
        w[0].back >= 0.01 && b > a
    });
    let end = samples.last().map_or(0.0, |s| s.time);
    let at = cross.map_or(end, |w| w[0].time);
    let over = samples.iter().find(|s| s.over >= 0.01).map(|s| s.time);
    println!(
        "first crossing at {at:.0} (found: {}); a hundredth of the star is past {CROSS} again at {over:?}",
        cross.is_some()
    );
    let (near, far) = sum(-1.0, at);
    let quarter = 0.25 * throw.period();
    let (near2, far2) = sum(at, at + quarter);
    println!(
        "heat before it {:.4e}: nearer than {NEAR} {near:.4e}, beyond {far:.4e}; in the quarter orbit after it {:.4e} (nearer {near2:.4e}): {:.1} times as much; run ends {:.0} later",
        near + far,
        near2 + far2,
        (near2 + far2) / (near + far),
        end - at,
    );
    let mut bins = [0.0; BINS];
    for s in samples
        .iter()
        .filter(|s| s.time > at && s.time <= at + quarter)
    {
        for (b, x) in bins.iter_mut().zip(&s.bins) {
            *b += x;
        }
    }
    let whole: f64 = bins.iter().sum();
    let most = (0..BINS)
        .max_by(|a, b| bins[*a].total_cmp(&bins[*b]))
        .unwrap();
    let place = |share: f64| {
        let mut sum = 0.0;
        for (k, b) in bins.iter().enumerate() {
            if sum + b >= share * whole {
                return 5.0 * (k as f64 + (share * whole - sum) / b);
            }
            sum += b;
        }
        f64::NAN
    };
    println!(
        "made there: most at {:.1}, a quarter within {:.1}, half {:.1}, three quarters {:.1}; asked {:.1} to {:.1}",
        5.0 * most as f64 + 2.5,
        place(0.25),
        place(0.5),
        place(0.75),
        0.75 * CROSS,
        1.25 * CROSS
    );
    let (mut heat, mut motion) = (0.0, 0.0);
    for k in 0..2 {
        let own: Vec<&Pass> = pieces
            .iter()
            .map(|p| &p.pass[k])
            .filter(|p| p.out.time > 0.0 && p.out.time <= at)
            .collect();
        let (a, b) = own
            .iter()
            .fold((0.0, 0.0), |s, p| (s.0 + p.heat, s.1 + p.motion));
        heat += a;
        motion += b;
        let mut each: Vec<f64> = own.iter().map(|p| p.heat / p.motion).collect();
        println!(
            "passage {}: {:.3} of the star; heat over energy of motion {:.3e}; of single pieces: half below {:.2e}, nine tenths below {:.2e}",
            k + 1,
            own.len() as f64 / all,
            a / b,
            middle(&mut each, 0.5),
            middle(&mut each, 0.9),
        );
    }
    println!("both passages: {:.3e}", heat / motion);
    // More gas, that no crossing has touched on its way in.
    let own = |k: usize| {
        let all = pieces.iter().map(move |p| &p.pass[k]);
        all.filter(|p| p.out.time > 0.0 && p.into.time <= at)
    };
    let (a, b) = own(1).fold((0.0, 0.0), |s, p| (s.0 + p.heat, s.1 + p.motion));
    println!(
        "return of all {:.4} that came in before the crossing: {:.3e}",
        own(1).count() as f64 / all,
        a / b
    );
    let mut long: Vec<f64> = own(1).map(|p| p.out.time - p.into.time).collect();
    println!(
        "it stays nearer than {NEAR} for {:.0}, {:.0}, {:.0} (a tenth, half, nine tenths)",
        middle(&mut long, 0.1),
        middle(&mut long, 0.5),
        middle(&mut long, 0.9)
    );
    // The same gas at NEAR on the way in and on the way out, a hundredth of the star at a time.
    let mut own: Vec<&Pass> = pieces
        .iter()
        .map(|p| &p.pass[1])
        .filter(|p| p.out.time > 0.0 && p.into.time <= at)
        .collect();
    own.sort_by(|a, b| a.into.time.total_cmp(&b.into.time));
    let some = pieces.len() / 100;
    let (mut flat, mut high, mut free_flat, mut free_high) = (vec![], vec![], vec![], vec![]);
    for part in own.chunks_exact(some.max(1)) {
        let into: Vec<Gate> = part.iter().map(|p| p.into).collect();
        let out: Vec<Gate> = part.iter().map(|p| p.out).collect();
        let fell: Vec<Gate> = part.iter().map(|p| free(&p.into, g)).collect();
        let ([a, b], [c, d], [e, f]) = (widths(&into), widths(&out), widths(&fell));
        println!(
            "  in at {:.0}: across {a:.3} to {c:.3} (free fall {e:.3}), above {b:.3} to {d:.3} (free fall {f:.3})",
            part[0].into.time
        );
        flat.push(c / a);
        high.push(d / b);
        free_flat.push(e / a);
        free_high.push(f / b);
    }
    println!(
        "width after over before, the middle one of {} parts: across {:.2} (free fall {:.2}), above {:.2} (free fall {:.2})",
        flat.len(),
        middle(&mut flat, 0.5),
        middle(&mut free_flat, 0.5),
        middle(&mut high, 0.5),
        middle(&mut free_high, 0.5),
    );
    // How it all ends.
    let bound = pieces
        .iter()
        .filter(|p| kept(p.x.into(), p.v.into(), g).0 < 0.0)
        .count();
    let made: f64 = pieces.iter().map(|p| p.made).sum::<f64>() / all;
    println!(
        "at {end:.0}: eaten {:.4}, made {made:.5e}, bound {:.4} (with what is eaten)",
        samples.last().map_or(0.0, |s| s.eaten),
        bound as f64 / all
    );
}
