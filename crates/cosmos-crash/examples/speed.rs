//! Why a state is slow: `speed STATE.bin`. The steps of all pieces, and which are finest.

use cosmos_crash::keep;
use cosmos_gas::card::Card;
use cosmos_gas::single::rock::Mark;

fn main() -> Result<(), String> {
    let card = Card::new()?;
    for f in std::env::args().skip(1) {
        let heap = keep::load(&f)?;
        let gas = heap.gas(&card);
        let t0 = gas.now(&card).time;
        let began = std::time::Instant::now();
        gas.until(&card, 0.3, 32);
        let now = gas.now(&card);
        println!(
            "{f}: {:.2} s for {:.2}",
            began.elapsed().as_secs_f64(),
            now.time - t0
        );
        let mut bins = [0; 32];
        let mut worst: Vec<u32> = vec![];
        for (i, d) in now.dense.iter().enumerate() {
            let m = Mark::open(d.w);
            bins[m.bin as usize] += 1;
            let need = 0.3 * now.place[i].w / m.sound;
            let force = 0.25 * (now.place[i].w / now.push[i].truncate().length()).sqrt();
            worst.push(((gas.law.longest / need.min(force)).log2().max(0.0) * 1000.0) as u32);
        }
        println!("  longest {:.4}, bins {:?}", gas.law.longest, &bins[..13]);
        let mut order: Vec<usize> = (0..worst.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(worst[i]));
        for &i in order.iter().take(12) {
            let bin = f64::from(worst[i]) / 1e3;
            let (p, v, d) = (now.place[i], now.speed[i], now.dense[i]);
            println!(
                "  bin {bin}: r {:.2} h {:.4} v {:.2} u {:.3} rho {:.2e} P/rho {:.3} sound {:.2} push {:.1} iron {} omega {:.2}",
                p.truncate().length(),
                p.w,
                v.truncate().length(),
                v.w,
                d.x,
                d.z,
                Mark::open(d.w).sound,
                now.push[i].truncate().length(),
                i < heap.iron,
                1.0 / d.y
            );
        }
        println!("{:.3?}", gas.timed(&card, 20));
    }
    Ok(())
}
