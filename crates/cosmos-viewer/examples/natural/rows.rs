//! Work on a picture row by row, for the tool that makes the planets' maps.

use std::sync::Mutex;

/// Do `what` for each row of `data`, on most of the processor, or on as many threads as
/// `COSMOS_HANDS` says.
pub fn rows<T: Send>(data: &mut [T], long: usize, what: impl Fn(usize, &mut [T]) + Sync) {
    let all = Mutex::new(data.chunks_mut(long).enumerate());
    let hands = std::env::var("COSMOS_HANDS").ok();
    let hands = hands.and_then(|n| n.parse().ok()).unwrap_or(HANDS);
    std::thread::scope(|s| {
        for _ in 0..hands {
            s.spawn(|| {
                loop {
                    let next = all.lock().unwrap().next();
                    let Some((y, row)) = next else { return };
                    what(y, row);
                }
            });
        }
    });
}

/// Leaves some of the processor to others.
const HANDS: usize = 10;
