//! Natural colours from light that was measured in a few filters, for the tools
//! that make the planets' maps and Saturn's ring.

/// How much light at each of some wavelengths (nm) counts for red, green and blue
/// on a screen: the eye's response (Wyman, Sloan and Shirley 2013), and straight
/// lines between the wavelengths. Something that throws back all light alike
/// comes out white.
pub fn eye(at: &[f64]) -> Vec<[f32; 3]> {
    let bell = |l: f64, m: f64, a: f64, b: f64| {
        let s = if l < m { a } else { b };
        (-0.5 * ((l - m) / s).powi(2)).exp()
    };
    let mut sum = vec![[0.0f64; 3]; at.len()];
    let mut whole = [0.0f64; 3];
    for l in (380..=780).step_by(2).map(f64::from) {
        let x = 1.056 * bell(l, 599.8, 37.9, 31.0) + 0.362 * bell(l, 442.0, 16.0, 26.7)
            - 0.065 * bell(l, 501.1, 20.4, 26.2);
        let y = 0.821 * bell(l, 568.8, 46.9, 40.5) + 0.286 * bell(l, 530.9, 16.3, 31.1);
        let z = 1.217 * bell(l, 437.0, 11.8, 36.0) + 0.681 * bell(l, 459.0, 26.0, 13.8);
        // Sunlight, as from a surface of 5772 K.
        let sun = (l / 550.0).powi(-5) / ((14_387_769.0 / (l * 5772.0)).exp() - 1.0);
        let rgb = [
            3.2406 * x - 1.5372 * y - 0.4986 * z,
            -0.9689 * x + 1.8758 * y + 0.0415 * z,
            0.0557 * x - 0.2040 * y + 1.0570 * z,
        ]
        .map(|c| c * sun);
        let k = at
            .iter()
            .take_while(|a| **a <= l)
            .count()
            .clamp(1, at.len() - 1);
        let t = ((l - at[k - 1]) / (at[k] - at[k - 1])).clamp(0.0, 1.0);
        for i in 0..3 {
            sum[k - 1][i] += rgb[i] * (1.0 - t);
            sum[k][i] += rgb[i] * t;
            whole[i] += rgb[i];
        }
    }
    let share = |s: &[f64; 3]| std::array::from_fn(|i| (s[i] / whole[i]) as f32);
    sum.iter().map(share).collect()
}

pub fn seen_by(eye: &[[f32; 3]], at: impl Fn(usize) -> f32) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for (k, w) in eye.iter().enumerate() {
        let v = at(k);
        (0..3).for_each(|i| out[i] += w[i] * v);
    }
    out.map(|c| c.max(0.0))
}
