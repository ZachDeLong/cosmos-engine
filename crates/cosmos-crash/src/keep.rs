//! Pieces in a file, so that a run can be looked at again and worlds at rest need not be
//! made again.

use crate::crash::Heap;
use crate::stuff::{Made, Stuff};
use crate::world::Piece;
use glam::Vec4;
use std::io::Write;

const MARK: &[u8; 8] = b"crash-02";

/// Every piece as eight numbers of 4 bytes, all iron first, then rock, then ice.
pub fn save(path: &str, heap: &Heap) -> Result<(), String> {
    let mut all = MARK.to_vec();
    for m in Made::ALL {
        for theia in [false, true] {
            let own = (heap.theia.iter().enumerate())
                .filter(|&(i, &t)| heap.made(i) == m && t == theia)
                .count() as u64;
            all.extend(own.to_le_bytes());
        }
    }
    all.extend(heap.one.to_le_bytes());
    all.extend(u64::from(heap.stuff == Stuff::Tillotson).to_le_bytes());
    for p in &heap.pieces {
        let (a, b) = p.on_card();
        all.extend(bytemuck::cast_slice(&[a, b]));
    }
    std::fs::File::create(path)
        .and_then(|mut f| f.write_all(&all))
        .map_err(|e| format!("{path}: {e}"))
}

pub fn load(path: &str) -> Result<Heap, String> {
    let all = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    from(&all).ok_or(format!("{path} is not a run"))
}

/// The same from memory.
pub fn from(all: &[u8]) -> Option<Heap> {
    if all.get(..8)? != MARK {
        return None;
    }
    let word = |k: usize| -> Option<[u8; 8]> { all.get(8 + 8 * k..16 + 8 * k)?.try_into().ok() };
    let mut count = [0; 6];
    for (k, c) in count.iter_mut().enumerate() {
        *c = u64::from_le_bytes(word(k)?) as usize;
    }
    let one = f64::from_le_bytes(word(6)?);
    let old = u64::from_le_bytes(word(7)?) == 1;
    let list: Vec<Vec4> = bytemuck::pod_collect_to_vec(all.get(72..)?);
    if list.len() != 2 * count.iter().sum::<usize>() {
        return None;
    }
    Some(Heap {
        pieces: (list.as_chunks::<2>().0.iter())
            .map(|p| Piece::from_card(p[0], p[1]))
            .collect(),
        iron: count[0] + count[1],
        ice: count[..4].iter().sum(),
        one,
        theia: (count.iter().enumerate())
            .flat_map(|(k, &c)| std::iter::repeat_n(k % 2 == 1, c))
            .collect(),
        stuff: if old { Stuff::Tillotson } else { Stuff::Tables },
    })
}
