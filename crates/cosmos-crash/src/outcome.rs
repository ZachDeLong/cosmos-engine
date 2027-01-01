//! What became of two worlds: which bodies are left, what hangs together by its own weight,
//! and one sentence about it.

use crate::crash::{Heap, Worlds};
use crate::stuff::Made;
use crate::tally::{EARTHLY, MOON, Tally, lumps};
use glam::DVec3;

/// A body with all that it holds by its weight, moons and disc too.
#[derive(Clone, Debug)]
pub struct Rest {
    pub mass: f64,
    /// How much of it hangs together as its largest lump.
    pub lump: f64,
    /// Shares of iron, ice, and of what came with the smaller world.
    pub iron: f64,
    pub ice: f64,
    pub theia: f64,
    pub x: DVec3,
    pub v: DVec3,
    /// Its angular momentum around its own middle.
    pub turn: DVec3,
    pub pieces: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Outcome {
    /// The largest first.
    pub rests: Vec<Rest>,
    pub total: f64,
    /// Which of `rests` a piece belongs to; 255: to none.
    pub of: Vec<u8>,
}

impl Outcome {
    /// Bodies of at least `least` pieces. The way of Marcus et al. 2009 and Leinhardt and
    /// Stewart 2012: from the largest lump on, everything that is too slow to get away from
    /// all that was found so far, seen from its middle, until nothing changes.
    pub fn of(heap: &Heap, least: usize) -> Self {
        Self::within(heap, least, |_, _| f64::INFINITY)
    }

    /// The same where something large is near by: a body of the mass and at the place that
    /// `rules` gets holds nothing farther away than that says.
    pub fn within(heap: &Heap, least: usize, rules: impl Fn(f64, DVec3) -> f64) -> Self {
        let n = heap.pieces.len();
        let mut of = vec![255u8; n];
        let total = heap.total();
        let link = 1.5 * (heap.one / 0.15).cbrt();
        let mut rests: Vec<Rest> = vec![];
        for lump in lumps(heap, link, least) {
            if rests.len() == 12 {
                break;
            }
            // What is left of it when others have taken theirs.
            let free = |of: &[u8]| -> Vec<u32> {
                let own = lump.pieces.iter().copied();
                own.filter(|&i| of[i as usize] == 255).collect()
            };
            let seed = free(&of);
            if seed.len() < least.max(lump.pieces.len() / 2) {
                continue;
            }
            let sum = |list: &mut dyn Iterator<Item = usize>| {
                let (mut m, mut x, mut v) = (0.0, DVec3::ZERO, DVec3::ZERO);
                for i in list {
                    let own = heap.mass(i);
                    m += own;
                    x += heap.pieces[i].x * own;
                    v += heap.pieces[i].v * own;
                }
                (m, x / m, v / m)
            };
            let (mut m, mut x, mut v) = sum(&mut seed.iter().map(|&i| i as usize));
            let lump_mass = m;
            let mut held: Vec<bool> = vec![];
            for _ in 0..40 {
                let most = rules(m, x);
                let next: Vec<bool> = (0..n)
                    .map(|i| {
                        let p = &heap.pieces[i];
                        let r = p.x.distance(x).max(1e-6);
                        of[i] == 255 && r < most && 0.5 * p.v.distance_squared(v) < m / r
                    })
                    .collect();
                if next == held || !next.contains(&true) {
                    break;
                }
                held = next;
                (m, x, v) = sum(&mut (0..n).filter(|&i| held[i]));
            }
            let own: Vec<usize> = (0..held.len()).filter(|&i| held[i]).collect();
            if own.len() < least {
                continue;
            }
            let share = |which: &dyn Fn(usize) -> bool| {
                let some = own.iter().filter(|&&i| which(i));
                // Nothing at all adds up to -0.
                some.map(|&i| heap.mass(i)).sum::<f64>().abs() / m
            };
            rests.push(Rest {
                mass: m,
                lump: lump_mass.min(m),
                iron: share(&|i| heap.made(i) == Made::Iron),
                ice: share(&|i| heap.made(i) == Made::Ice),
                theia: share(&|i| heap.theia[i]),
                x,
                v,
                turn: heap.turn(own.iter().copied(), x, v),
                pieces: own.len(),
            });
            let k = rests.len() as u8 - 1;
            for i in own {
                of[i] = k;
            }
        }
        // By their mass; the numbers in `of` go along.
        let mut order: Vec<usize> = (0..rests.len()).collect();
        order.sort_by(|&a, &b| rests[b].mass.total_cmp(&rests[a].mass));
        let mut place = [255u8; 256];
        for (new, &old) in order.iter().enumerate() {
            place[old] = new as u8;
        }
        for k in &mut of {
            *k = place[usize::from(*k)];
        }
        Self {
            rests: order.iter().map(|&k| rests[k].clone()).collect(),
            total,
            of,
        }
    }

    /// Mass that nothing holds.
    pub fn free(&self) -> f64 {
        self.total - self.rests.iter().map(|r| r.mass).sum::<f64>()
    }
}

/// How the blow ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Merged,
    /// The two go their ways.
    FlewOn,
    /// Less than half of all hangs together.
    BlownApart,
}

/// What is said about a crash: how it ended, and the numbers behind it.
#[derive(Clone, Debug)]
pub struct Verdict {
    pub end: End,
    pub words: String,
    pub outcome: Outcome,
    /// Around the largest body.
    pub tally: Tally,
}

fn percent(x: f64) -> String {
    let p = 100.0 * x;
    if p < 1.0 {
        "Less than 1%".into()
    } else {
        format!("{p:.0}%")
    }
}

/// A share in words, for the inside of a sentence.
fn part(x: f64) -> &'static str {
    match x {
        x if x < 0.02 => "almost nothing",
        x if x < 0.12 => "a little",
        x if x < 0.3 => "a good part",
        x if x < 0.45 => "a third",
        x if x < 0.6 => "half",
        x if x < 0.9 => "most",
        _ => "nearly all",
    }
}

/// `worlds` as they were before.
pub fn verdict(heap: &Heap, worlds: &Worlds) -> Verdict {
    let least = (heap.pieces.len() / 1000).clamp(20, 200);
    let outcome = Outcome::of(heap, least);
    let [earth, theia] = [&worlds.earth, &worlds.theia];
    let dense = if (earth.mass - 0.887).abs() < 1e-6 {
        EARTHLY
    } else {
        earth.mass / (4.0 / 3.0 * std::f64::consts::PI * earth.radius.powi(3))
    };
    let start = outcome
        .rests
        .first()
        .map_or((DVec3::ZERO, DVec3::ZERO), |r| (r.x, r.v));
    let tally = Tally::around(heap, start, dense);
    let total = outcome.total;
    let first = outcome.rests.first().map_or(0.0, |r| r.mass);
    // The one that is mostly what the smaller world was.
    let other = (outcome.rests.iter().skip(1))
        .find(|r| r.mass > 0.1 * theia.mass && (r.theia > 0.5 || r.mass > 0.5 * theia.mass));
    let away = |x: f64| format!("{} of the mass flew off", percent(x / total));
    let moons = tally.disc / MOON;
    let ring = || {
        if tally.disc > 0.002 * total {
            let much = if moons >= 0.1 {
                format!("{moons:.1} Moons")
            } else {
                format!("{:.1}% of the mass", 100.0 * tally.disc / total)
            };
            format!(" A disc of {much} is left around it.")
        } else {
            String::new()
        }
    };
    let (end, words) = if first < 0.1 * total {
        let words = "Blown to pieces: the largest that is left has less than a tenth of the mass.";
        (End::BlownApart, words.into())
    } else if first < 0.5 * total && other.is_none_or(|o| o.mass < 0.6 * theia.mass) {
        let words = format!(
            "Blown apart. The largest piece has {} of the mass, and {}.",
            percent(first / total).to_lowercase(),
            away(outcome.free())
        );
        (End::BlownApart, words)
    } else if let Some(o) = other {
        // Iron stays: what is missing is mantle, or ice.
        let was = theia.mass * (1.0 - theia.recipe.iron);
        let is = o.mass * (1.0 - o.iron);
        let gone = (1.0 - is / was.max(1e-9)).clamp(0.0, 1.0);
        let what = if theia.recipe.iron > 0.0 {
            "mantle"
        } else {
            "mass"
        };
        // Two of a size are both told of, by the one that lost more.
        let both = theia.mass > 0.95 * earth.mass;
        let lost = match (both, gone < 0.02) {
            (true, true) => "Both flew on, nearly whole".to_owned(),
            (true, false) => format!("Both flew on, and lost {} of their {what}", part(gone)),
            (false, true) => "The smaller one flew on, nearly whole".to_owned(),
            (false, false) => format!(
                "The smaller one flew on, without {} of its {what}",
                part(gone)
            ),
        };
        (End::FlewOn, format!("{lost}.{}", ring()))
    } else {
        let lost = outcome.free() + outcome.rests.iter().skip(1).map(|r| r.mass).sum::<f64>();
        let words = if lost > 0.35 * total {
            format!("The larger one is left, stripped. {}.", away(lost))
        } else {
            format!("They merged. {}.{}", away(lost), ring())
        };
        (End::Merged, words)
    };
    Verdict {
        end,
        words,
        outcome,
        tally,
    }
}
