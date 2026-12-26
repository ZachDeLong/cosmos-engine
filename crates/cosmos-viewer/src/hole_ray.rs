//! Light about a black hole that does not spin, as the trial had it: a table of
//! where such a hole shows each place is made with it, with which the falling star
//! begins its search, and the tests hold the new way of the rays (`kerr.rs`)
//! against it.
//!
//! Lengths and times are in units of the hole's mass: GM/c² and GM/c³. The
//! horizon is at 2, light circles at 3. A ray stays in one plane through the
//! middle. In it, `phi` is the angle from the eye's own direction, u = 1/r, and
//! the ray obeys
//!
//! ```text
//! u'' = 3 u² - u          (exact, Schwarzschild; without 3 u² a straight line)
//! ```

type R = f64;

/// Where light can circle: the least b = L/E of a ray that comes back is
/// 3 sqrt(3). For the host, and to be read.
#[allow(dead_code)]
pub const CRITICAL: R = 5.196_152_422_706_632;
/// A ray at some angle: u, its slope du/dphi, and how both change with the
/// angle at the eye, which is how far apart neighbouring rays are. `late` is a
/// part of the light's travel time, see [`delay`].
#[derive(Clone, Copy)]
pub struct Ray {
    pub u: R,
    pub w: R,
    pub du: R,
    pub dw: R,
    pub late: R,
}

/// A ray from an eye that hovers at `r0`, at an angle to the way straight in, as
/// that eye measures it, with this cosine and sine.
pub fn start(r0: R, cos: R, sin: R) -> Ray {
    let u = 1.0 / r0;
    let f = (1.0 - 2.0 * u).sqrt();
    Ray {
        u,
        w: u * f * cos / sin,
        du: 0.0,
        dw: -u * f / (sin * sin),
        late: 0.0,
    }
}

/// 1/b of a ray: it stays the same along all of it.
pub fn one_over_b(r0: R, sin: R) -> R {
    (1.0 - 2.0 / r0).sqrt() / (r0 * sin)
}

/// How far to go in one step.
pub fn stride(w: R) -> R {
    (0.04 / w.abs().max(1e-6)).min(0.11)
}

fn bend(u: R) -> R {
    (3.0 * u - 1.0) * u
}

impl Ray {
    /// A step of `h` in phi (Nyström, fourth order).
    pub fn step(self, h: R, one_over_b: R) -> Ray {
        let Ray { u, w, du, dw, late } = self;
        let hh = h * h;
        let a = bend(u);
        let um = u + 0.5 * h * w + 0.125 * hh * a;
        let b = bend(um);
        let ue = u + h * w + 0.5 * hh * b;
        let c = bend(ue);
        let da = (6.0 * u - 1.0) * du;
        let dm = du + 0.5 * h * dw + 0.125 * hh * da;
        let db = (6.0 * um - 1.0) * dm;
        let de = du + h * dw + 0.5 * hh * db;
        let dc = (6.0 * ue - 1.0) * de;
        let sixth = 1.0 / 6.0;
        let wm = w + h * (5.0 * a + 8.0 * b - c) / 24.0;
        let we = w + h * sixth * (a + 4.0 * b + c);
        let slow = 1.0 / (one_over_b + w.abs())
            + 4.0 / (one_over_b + wm.abs())
            + 1.0 / (one_over_b + we.abs());
        Ray {
            u: u + h * w + hh * sixth * (a + 2.0 * b),
            w: we,
            du: du + h * dw + hh * sixth * (da + 2.0 * db),
            dw: dw + h * sixth * (da + 4.0 * db + dc),
            late: late + h * sixth * slow,
        }
    }

    /// How far in phi to where it is infinitely far away, if that is close.
    #[allow(dead_code)] // The tests go all the way out.
    pub fn to_far(self) -> R {
        self.u / (-self.w).max(1e-9)
    }
}

/// The radius that light would seem to have to go if it went straight out at
/// speed 1 all the time.
pub fn tortoise(r: R) -> R {
    r + 2.0 * (0.5 * r - 1.0).ln()
}

/// How long light from here took to the eye, less `tortoise` of the eye.
/// `least` is the tortoise radius of the closest point if the ray has passed
/// it, counted from the eye.
pub fn delay(ray: &Ray, passed: bool, least: R) -> R {
    let t = tortoise(1.0 / ray.u);
    if passed {
        t - 2.0 * least + ray.late
    } else {
        ray.late - t
    }
}
