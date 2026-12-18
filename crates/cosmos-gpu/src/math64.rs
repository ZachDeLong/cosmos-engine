//! Software f64 transcendentals for GPU kernels.
//!
//! Vulkan's GLSL.std.450 provides sin, cos and atan only for 16- and 32-bit
//! floats, so f64 kernels need their own. These are the fdlibm kernels
//! (Sun Microsystems, freely redistributable) with Cody–Waite argument
//! reduction by π/2 in three parts, accurate to a few ulp for |x| < 10⁶.
//! Used by the precision lab (`lab`), never by the production f32 kernels.

// Constants are written exactly as published by fdlibm.
#![allow(clippy::excessive_precision, clippy::approx_constant)]

use cubecl::prelude::*;

/// Reduce `x` by π/2: returns (y, q) with x = y + q·π/2 (mod 2π),
/// |y| ≤ π/4 and q ∈ {0, 1, 2, 3}. Exact products for |x| < 2²⁰·π/2.
#[cube]
pub fn reduce_pio2(x: f64) -> (f64, u32) {
    let n = f64::round(x * 6.36619772367581382433e-1f64);
    let y = ((x - n * 1.57079632673412561417e0f64) - n * 6.07710050630396597660e-11f64)
        - n * 2.02226624871116645580e-21f64;
    let q = u32::cast_from(i32::cast_from(n) & 3i32);
    (y, q)
}

/// (sin x, cos x) for |x| < 10⁶.
#[cube]
pub fn sincos64(x: f64) -> (f64, f64) {
    let (y, q) = reduce_pio2(x);
    let z = y * y;
    let rs = 8.33333333332248946124e-3f64
        + z * (-1.98412698298579493134e-4f64
            + z * (2.75573137070700676789e-6f64
                + z * (-2.50507602534068634195e-8f64 + z * 1.58969099521155010221e-10f64)));
    let s = y + y * z * (-1.66666666666666324348e-1f64 + z * rs);
    let rc = z
        * (4.16666666666666019037e-2f64
            + z * (-1.38888888888741095749e-3f64
                + z * (2.48015872894767294178e-5f64
                    + z * (-2.75573143513906633035e-7f64
                        + z * (2.08757232129817482790e-9f64
                            + z * -1.13596475577881948265e-11f64)))));
    let hz = 0.5f64 * z;
    let w = 1.0f64 - hz;
    let c = w + (((1.0f64 - w) - hz) + z * rc);
    let mut sn = s;
    let mut cs = c;
    if q == 1 {
        sn = c;
        cs = -s;
    } else if q == 2 {
        sn = -s;
        cs = -c;
    } else if q == 3 {
        sn = -c;
        cs = s;
    }
    (sn, cs)
}

/// x reduced to (−π, π] (f64), via the same three-part reduction.
#[cube]
pub fn reduce_2pi(x: f64) -> f64 {
    let (y, q) = reduce_pio2(x);
    let mut t = y;
    if q == 1 {
        t = y + 1.57079632679489661923e0f64;
    } else if q == 2 {
        // ±π: keep the sign of y so the result stays in (−π, π].
        if y > 0.0 {
            t = y - 3.14159265358979323846e0f64;
        } else {
            t = y + 3.14159265358979323846e0f64;
        }
    } else if q == 3 {
        t = y - 1.57079632679489661923e0f64;
    }
    t
}

/// atan(x), fdlibm s_atan.c.
#[cube]
pub fn atan64(x0: f64) -> f64 {
    let neg = x0 < 0.0;
    let mut x = f64::abs(x0);
    let mut hi = 0.0f64;
    let mut lo = 0.0f64;
    let mut reduced = false;
    if x >= 0.4375f64 {
        reduced = true;
        if x < 0.6875f64 {
            x = (2.0f64 * x - 1.0f64) / (2.0f64 + x);
            hi = 4.63647609000806093515e-1f64;
            lo = 2.26987774529616870924e-17f64;
        } else if x < 1.1875f64 {
            x = (x - 1.0f64) / (x + 1.0f64);
            hi = 7.85398163397448278999e-1f64;
            lo = 3.06161699786838301793e-17f64;
        } else if x < 2.4375f64 {
            x = (x - 1.5f64) / (1.0f64 + 1.5f64 * x);
            hi = 9.82793723247329054082e-1f64;
            lo = 1.39033110312309984516e-17f64;
        } else {
            x = -1.0f64 / x;
            hi = 1.57079632679489655800e0f64;
            lo = 6.12323399573676603587e-17f64;
        }
    }
    let z = x * x;
    let w = z * z;
    let s1 = z
        * (3.33333333333329318027e-1f64
            + w * (1.42857142725034663711e-1f64
                + w * (9.09088713343650656196e-2f64
                    + w * (6.66107313738753120669e-2f64
                        + w * (4.97687799461593236017e-2f64 + w * 1.62858201153657823623e-2f64)))));
    let s2 = w
        * (-1.99999999998764832476e-1f64
            + w * (-1.11111104054623557880e-1f64
                + w * (-7.69187620504482999495e-2f64
                    + w * (-5.83357013379057348645e-2f64 + w * -3.65315727442169155270e-2f64))));
    let mut r = x - x * (s1 + s2);
    if reduced {
        r = hi - ((x * (s1 + s2) - lo) - x);
    }
    if neg {
        r = -r;
    }
    r
}

#[cube(launch)]
fn probe64(x: &[f64], out: &mut [f64], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let v = x[i as usize];
        let (s, c) = sincos64(v);
        let b = (i * 4) as usize;
        out[b] = s;
        out[b + 1] = c;
        out[b + 2] = atan64(v);
        out[b + 3] = reduce_2pi(v);
    }
}

/// Evaluate (sin, cos, atan, reduce_2pi) on the GPU for each input (tests).
pub fn probe(ctx: &crate::GpuContext, x: &[f64]) -> Vec<[f64; 4]> {
    let n = x.len();
    let client = &ctx.client;
    let xh = client.create_from_slice(f64::as_bytes(x));
    let oh = client.empty(n * 32);
    probe64::launch(
        client,
        CubeCount::Static((n as u32).div_ceil(128), 1, 1),
        CubeDim::new_1d(128),
        crate::wh::arg(&xh, n),
        crate::wh::arg(&oh, n * 4),
        n as u32,
    );
    let b = client.read_one(oh).expect("GPU read");
    f64::from_bytes(&b)[..n * 4].as_chunks::<4>().0.to_vec()
}

#[cube(launch)]
fn trig32(x: &[f32], out: &mut [f32], n: u32) {
    let i = ABSOLUTE_POS as u32;
    if i < n {
        let a = x[i as usize];
        let b = (i * 4) as usize;
        out[b] = f32::sin(a);
        out[b + 1] = f32::cos(a);
        out[b + 2] = f32::atan(a);
        out[b + 3] = 0.0;
    }
}

/// GPU f32 (hardware) sin, cos and atan of each input: the pilot probe of
/// the precision study.
pub fn trig_probe32(ctx: &crate::GpuContext, x: &[f32]) -> Vec<[f32; 4]> {
    let n = x.len();
    let client = &ctx.client;
    let xh = client.create_from_slice(f32::as_bytes(x));
    let oh = client.empty(n * 16);
    trig32::launch(
        client,
        CubeCount::Static((n as u32).div_ceil(128), 1, 1),
        CubeDim::new_1d(128),
        crate::wh::arg(&xh, n),
        crate::wh::arg(&oh, n * 4),
        n as u32,
    );
    let b = client.read_one(oh).expect("GPU read");
    f32::from_bytes(&b)[..n * 4].as_chunks::<4>().0.to_vec()
}
