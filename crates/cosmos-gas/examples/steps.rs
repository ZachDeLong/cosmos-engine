//! Who makes the steps of the show's gas short, and what they cost (research/notes/star-speed.md).
//!
//! `cargo run --release -p cosmos-gas --example steps -- OUT [pieces=, until=, at=a+b+c, over=5, from=FILE, keep=1, own=0, courant=, force=, widest=, finer=]`:
//! `until`: when the gas's own weight ends (default: as the show has it). For each moment what
//! the pieces' steps are and what they would be alone, and then what `over` GM/c^3 from there on
//! cost. `from`: goes on from a file that `keep=1` made, `OUT-MOMENT.gas`.

use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law, TICKS};
use cosmos_gas::throw::Throw;
use glam::{UVec4, Vec4};
use std::collections::HashMap;
use std::time::Instant;

const COSTS: [u32; 5] = [1, 1, 1, 1, 1];

struct Did {
    rounds: u32,
    bunches: [u32; 3],
    sorts: u32,
    ms: f64,
}

/// On until a moment, as the show does it but without pictures, and what that took.
fn go(card: &Card, gas: &Gas, until: f64) -> Did {
    let ticks = (until / f64::from(gas.law.longest) * f64::from(TICKS)) as u32;
    let plan = |k: usize, all: &[u32]| all[Gas::PLAN + 5 + k];
    let read = || -> (Vec<u32>, Vec<u32>) {
        let all = card.read(&[&gas.clock, &gas.plan]);
        (
            bytemuck::pod_collect_to_vec(&all[0]),
            bytemuck::pod_collect_to_vec(&all[1]),
        )
    };
    let (_, first) = read();
    let began = Instant::now();
    loop {
        let mut encoder = card.device.create_command_encoder(&Default::default());
        for _ in 0..1 {
            gas.work(&card.queue, &mut encoder, 1 << 24, COSTS, ticks, 16);
        }
        card.queue.submit([encoder.finish()]);
        let (clock, now) = read();
        assert_eq!(
            clock[4] + clock[5] + clock[6] + clock[7],
            0,
            "something did not fit"
        );
        if clock[0] >= ticks && now[Gas::PLAN] == 0 {
            let since = |k: usize| plan(k, &now) - plan(k, &first);
            return Did {
                rounds: since(0),
                bunches: [since(2), since(3), since(4)],
                sorts: since(5),
                ms: began.elapsed().as_secs_f64() * 1e3,
            };
        }
    }
}

/// The bins of the pieces: as they are, and as each would have it alone by the sound that goes
/// through it and by its push.
fn bins(card: &Card, gas: &Gas) {
    let all = card.read(&[&gas.place, &gas.state, &gas.dense, &gas.push, &gas.guess]);
    let of = |k: usize| -> Vec<Vec4> { bytemuck::pod_collect_to_vec(&all[k]) };
    let (place, dense, push, speed) = (of(0), of(2), of(3), of(4));
    let state: Vec<UVec4> = bytemuck::pod_collect_to_vec(&all[1]);
    let law = &gas.law;
    let n = place.len();
    let halves = |dt: f32| (law.longest / dt).max(1.0).log2().ceil().min(12.0) as usize;
    let by_sound = |i: usize| {
        let c = (law.gamma * dense[i].z).sqrt();
        halves(law.courant * place[i].w / c.max(1e-20))
    };
    let by_push = |i: usize| {
        let a = push[i].truncate().length().max(1e-20);
        halves(law.force * (place[i].w / a).sqrt())
    };
    let mut table = [[0usize; 13]; 4];
    // For each bin that is: how far from the hole, how dense, how hot, how fast by itself.
    let mut who = vec![vec![]; 13];
    for i in 0..n {
        if place[i].w <= 0.0 {
            continue;
        }
        let (is, a, b) = ((state[i].y & 255).min(12) as usize, by_sound(i), by_push(i));
        table[0][is] += 1;
        table[1][a] += 1;
        table[2][b] += 1;
        table[3][a.max(b)] += 1;
        who[is].push(i);
    }
    println!("  pieces by how often the longest step is halved: 0 to 12, thousands");
    for (name, row) in ["it is", "sound", "push", "alone"].iter().zip(&table) {
        let row: Vec<String> = row
            .iter()
            .map(|x| format!("{:6.1}", *x as f64 / 1e3))
            .collect();
        println!("  {name:6} {}", row.join(" "));
    }
    // Bunches: what they do now, what 64 pieces of a bunch do alone at their finest, and what
    // perfectly own steps would be.
    let (mut now, mut finest, mut own) = (0.0, 0.0, 0.0);
    for from in (0..n).step_by(64) {
        let some = from..(from + 64).min(n);
        let (mut a, mut b) = (0, 0);
        for i in some {
            if place[i].w > 0.0 {
                let alone = by_sound(i).max(by_push(i));
                a = a.max((state[i].y & 255).min(12));
                b = b.max(alone as u32);
                own += f64::from(1u32 << alone) / 64.0;
            }
        }
        now += f64::from(1u32 << a);
        finest += f64::from(1u32 << b);
    }
    let each = f64::from(law.longest);
    println!(
        "  bunches that end a step, per GM/c^3: {:.0} as it is, {:.0} at the finest alone of each bunch, {:.0} if each piece had its own",
        now / each,
        finest / each,
        own / each
    );
    let middle = |of: &dyn Fn(usize) -> f32, some: &[usize]| -> [f32; 3] {
        let mut all: Vec<f32> = some.iter().map(|i| of(*i)).collect();
        all.sort_by(f32::total_cmp);
        [0.1, 0.5, 0.9].map(|p| all[((all.len() - 1) as f64 * p) as usize])
    };
    println!(
        "  bin: pieces; 10, 50, 90 of 100: from the hole, reach, sound, speed for sound over 0.3 h"
    );
    for (bin, some) in who.iter().enumerate().filter(|w| !w.1.is_empty()) {
        let r = middle(&|i| place[i].truncate().length(), some);
        let h = middle(&|i| place[i].w, some);
        let c = middle(&|i| (law.gamma * dense[i].z).sqrt(), some);
        let v = middle(&|i| speed[i].truncate().length(), some);
        println!(
            "  {bin:3}: {:6}; r {r:6.1?}; h {h:.3?}; c {c:.4?}; v {v:.2?}",
            some.len()
        );
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    let number = |k: &str, own: f64| keys.get(k).map_or(own, |x| x.parse().unwrap());
    let at = keys
        .get("at")
        .copied()
        .unwrap_or("2050+2150+2250+2350+2450+2550");
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let law = Law {
        widest: number("widest", 10.0) as f32,
        courant: (number("courant", 0.3) / number("finer", 1.0)) as f32,
        force: (number("force", 0.25) / number("finer", 1.0)) as f32,
        own_steps: number("own", 1.0) > 0.5,
        // All steps by so much shorter: not with `from`.
        longest: throw.law().longest / number("finer", 1.0) as f32,
        ..throw.law()
    };
    let last = number("until", throw.weightless());
    let pieces = number("pieces", 2e5) as usize;
    let kept = keys.get("from").map(|f| std::fs::read(f).expect("kept"));
    let star = if kept.is_some() {
        cosmos_gas::star::Star::new().pieces(pieces, throw.mass(), throw.radius(), 1.2)
    } else {
        throw.calm(&card, pieces)
    };
    let mut gas = Gas::new(&card, &throw.placed(&star), law);
    if let Some(kept) = &kept {
        let (time, all) = kept.split_at(8);
        gas.go_on(&card, all).expect("as many pieces");
        if f64::from_le_bytes(time.try_into().unwrap()) > last {
            gas.set(&card.queue, Law { pull: 0.0, ..law });
        }
    }
    let over = number("over", 5.0);
    for moment in at.split('+').map(|x| x.parse::<f64>().unwrap()) {
        if gas.law.pull > 0.0 && moment > last {
            go(&card, &gas, last);
            gas.set(&card.queue, Law { pull: 0.0, ..law });
        }
        let to = go(&card, &gas, moment);
        println!(
            "t {moment}: to here {} rounds, {:.1} s",
            to.rounds,
            to.ms / 1e3
        );
        if number("keep", 0.0) > 0.5 {
            let time = gas.now(&card).time;
            let kept = [&time.to_le_bytes()[..], &gas.keep(&card)].concat();
            std::fs::write(format!("{}-{moment:.0}.gas", args[0]), kept).unwrap();
        }
        if number("quiet", 0.0) < 0.5 {
            bins(&card, &gas);
        }
        if over > 0.0 {
            let d = go(&card, &gas, moment + over);
            let each = |x: u32| f64::from(x) / over;
            println!(
                "  per GM/c^3: {:.1} rounds, {:.0} {:.0} {:.0} bunches in density, pull, push ({:.2} of all in each round), {:.1} sorts, {:.1} ms, {:.2} ms a round",
                each(d.rounds),
                each(d.bunches[0]),
                each(d.bunches[1]),
                each(d.bunches[2]),
                f64::from(d.bunches[0]) / f64::from(d.rounds) / f64::from(gas.bunches()),
                each(d.sorts) / 256.0,
                d.ms / over,
                d.ms / f64::from(d.rounds)
            );
        }
        if number("times", 0.0) > 0.5 {
            let all: Vec<String> = (gas.timed(&card, 16).iter())
                .map(|(n, t)| format!("{n} {t:.2}"))
                .collect();
            println!("  ms in a round: {}", all.join(", "));
        }
    }
}
