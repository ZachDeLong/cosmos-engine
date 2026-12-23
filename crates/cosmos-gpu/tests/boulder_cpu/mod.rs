//! The CPU trial of a boulder in the ring patch, taken in as it stands, as the
//! reference for `cosmos_gpu::patch::boulder`. Used by `tests/boulder.rs` and
//! `examples/boulder.rs`.
#![allow(dead_code)]

#[allow(warnings, clippy::all)]
mod model {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../research/notes/boulder.rs"
    ));
    pub use ring::boulder::*;
}

#[allow(unused_imports)]
pub use model::{Ball, Judge, one_move};
