//! Energy and angular momentum of states that `run` has kept, on the processor: `kept
//! FIRST.bin STATE.bin ...`. A million pieces take a minute or two each.

use cosmos_crash::keep;
use cosmos_crash::tally::Kept;

fn main() -> Result<(), String> {
    let mut first: Option<Kept> = None;
    for f in std::env::args().skip(1) {
        let e = Kept::of(&keep::load(&f)?);
        let a = *first.get_or_insert(e);
        println!(
            "{f}: energy {:+.3}% of the motion at first, heat {:.4}, turn {:+.4}%, push {:.1e}",
            100.0 * (e.energy() - a.energy()) / a.motion,
            e.heat,
            100.0 * (e.turn.z / a.turn.z - 1.0),
            e.push.length()
        );
    }
    Ok(())
}
