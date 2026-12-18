//! Deterministic math built only from correctly rounded IEEE-754 operations.
//!
//! Platform `cbrt`/`powf` may differ in the last bit between libms. These
//! versions use `+ - * /` only, in a fixed order, so they give identical bits
//! everywhere. They are not guaranteed correctly rounded, only reproducible.

/// Cube root of a finite non-negative number.
pub fn cbrt(x: f64) -> f64 {
    assert!(x.is_finite() && x >= 0.0, "cbrt domain: {x}");
    if x == 0.0 {
        return 0.0;
    }
    // Scale into [1, 8) by exact powers of two (8 = 2^3, so the root scales by 2).
    let mut m = x;
    let mut scale = 1.0;
    while m >= 8.0 {
        m *= 0.125;
        scale *= 2.0;
    }
    while m < 1.0 {
        m *= 8.0;
        scale *= 0.5;
    }
    // cbrt(m) ∈ [1, 2). Newton from 1.5 reaches full precision in ≤ 6 steps;
    // a fixed count keeps the operation sequence identical for every input.
    let mut y = 1.5;
    for _ in 0..8 {
        y -= (y * y * y - m) / (3.0 * y * y);
    }
    y * scale
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_libm_within_two_ulp() {
        let mut x = 1e-300_f64;
        while x < 1e300 {
            let a = cbrt(x);
            let b = x.cbrt();
            let ulp = b * f64::EPSILON;
            assert!((a - b).abs() <= 2.0 * ulp, "x={x} ours={a} libm={b}");
            x *= 1.37;
        }
    }

    #[test]
    fn exact_cubes() {
        for k in 0..50 {
            let k = k as f64;
            assert_eq!(cbrt(k * k * k), k);
        }
    }
}
