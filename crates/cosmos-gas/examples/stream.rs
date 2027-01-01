//! The show's star as it is drawn out into a stream and comes back: all pieces at some moments,
//! to see how even the stream is (research/notes/star-stream.md).
//!
//! `cargo run --release -p cosmos-gas --example stream -- OUT [pieces=, weight=1, until=, keep=1, at=a+b+c]`:
//! with `weight=1` the gas's own weight counts all the time, else until `until`.
//! With `keep=1` also a file `MOMENT.gas`, here, for `pictures_of_what_was_kept` of the viewer.
//! Each file is, in f32: time, pieces, the mass of one, 0; then four for the place and reach of
//! each, for its speed and entropy, for `Now::dense`, and for its push.

use cosmos_gas::card::Card;
use cosmos_gas::gas::{Gas, Law};
use cosmos_gas::throw::Throw;
use std::collections::HashMap;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let keys: HashMap<&str, &str> = args[1..].iter().filter_map(|a| a.split_once('=')).collect();
    let number = |k: &str, own: f64| keys.get(k).map_or(own, |x| x.parse().unwrap());
    let at = keys.get("at").copied().unwrap_or("1000+1800+2050+2400");
    let card = Card::new().unwrap();
    let throw = Throw::dwarf();
    let calm = throw.calm(&card, number("pieces", 2e5) as usize);
    let law = Law {
        widest: 10.0,
        ..throw.law()
    };
    let mut gas = Gas::new(&card, &throw.placed(&calm), law);
    let last = number("until", throw.weightless());
    let always = number("weight", 0.0) > 0.5;
    let began = Instant::now();
    // So many rounds at once: with a million pieces few, or the driver gives up on the card.
    let each = if gas.count > 300_000 { 1 } else { 8 };
    let mut rounds = 0;
    for moment in at.split('+').map(|x| x.parse::<f64>().unwrap()) {
        if !always && gas.law.pull > 0.0 && moment > last {
            rounds += gas.until(&card, last, each);
            gas.set(&card.queue, Law { pull: 0.0, ..law });
        }
        rounds += gas.until(&card, moment, each);
        let now = gas.now(&card);
        assert_eq!(now.full, 0);
        println!(
            "t {:.1}: {rounds} rounds, {:.0} s, {} eaten, heat {:.3e}",
            now.time,
            began.elapsed().as_secs_f64(),
            now.eaten,
            now.made.iter().map(|m| f64::from(*m)).sum::<f64>() / f64::from(gas.count)
        );
        let head = [now.time as f32, gas.count as f32, gas.mass, 0.0];
        let mut all: Vec<u8> = bytemuck::cast_slice(&head).to_vec();
        for part in [&now.place, &now.speed, &now.dense, &now.push] {
            all.extend_from_slice(bytemuck::cast_slice(part));
        }
        std::fs::write(format!("{}-{moment:.0}.f32", args[0]), all).unwrap();
        if number("keep", 0.0) > 0.5 {
            // As `the_show_is_kept` of the viewer keeps it.
            let kept = [&now.time.to_le_bytes()[..], &gas.keep(&card)].concat();
            std::fs::write(format!("{moment:.0}.gas"), kept).unwrap();
        }
    }
}
