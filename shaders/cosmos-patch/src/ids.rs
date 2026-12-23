//! What a pixel shows, as a number. The shaders and the host
//! (`crates/cosmos-viewer/src/patch_draw.rs`) both include this file, because
//! they have to agree.
//!
//! 0 is nothing. In a patch of `n` particles, the sphere of the one in place
//! `slot` of the buffers, in image `k` of the patch, is `k * n + slot + 1`. The
//! boulder in image `k` is [`BOULDER`]` + k`.

/// Most images of the patch in one frame.
pub const IMAGES: u32 = 4096;
/// The boulder has the highest numbers. All others are left to the particles:
/// with 2 million, that is 2,147 images.
pub const BOULDER: u32 = u32::MAX - IMAGES + 1;

/// So many images of a patch of `n` particles have numbers of their own.
#[allow(dead_code)]
pub fn most_images(n: u32) -> u32 {
    IMAGES.min((BOULDER - 1) / n)
}
