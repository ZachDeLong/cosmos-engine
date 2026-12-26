//! The asteroids of the solar system (docs/SOLAR-SYSTEM.md, ADR-051): how the
//! belt's kernel steps them, on the CPU.
//!
//! An asteroid that goes about the Sun is stored as its orbit: six 32-bit whole
//! numbers, of which a step along the orbit changes only the last, by an
//! addition. So nothing can drift but what the planets change. The planets pull
//! once a step, and what a pull does to an orbit is worked out exactly, as a
//! change, so that no digits cancel ([`kick`]).
//!
//! Near a planet or a passing star the step is taken about that body instead
//! (`near.rs` on claude/near-moon, here in space). Such an asteroid, and one
//! that is leaving the Sun, is stored as place and speed, measured from the body
//! it goes about. So what a star takes along stays as sharp as its orbit about
//! the star, however far they go.
//!
//! The stored state is always that at the end of the way along the orbit, with
//! the pull still to come: half of it closes the last step, half opens the next.
//! Whether it is owed is a bit of the state. So the numbers do not depend on how
//! steps are put together in batches.
//!
//! Everything is generic over the number type: `f32` as a plain processor rounds
//! it, [`Card`] as we think a graphics card does, and `f64` to compare with.
//! Units: the Sun's G M is 1 and so is the unit of length, which is Jupiter's
//! distance ([`AU`]).

// `!(x > 0)` also turns away a NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use crate::moons::{Discs, Ended, MAX_MOONS, Moon, Moons};
use crate::whole::Whole;
use cosmos_core::belt_run::DAY;
use cosmos_core::rng::Rng;
use cosmos_core::{Vec3, detmath};
use std::f64::consts::TAU;
use std::ops::{Add, Div, Mul, Neg, Sub};

/// Astronomical units in the unit of length.
pub const AU: f64 = 5.2044;
/// Years in the unit of time.
pub const YEAR: f64 = 11.862 / TAU;
pub const JUPITER: f64 = 1.0 / 1047.35;
pub const SATURN: f64 = 1.0 / 3497.9;

/// The long step: a sixteenth of an orbit at 2 au, 65 days.
pub fn long_step() -> f64 {
    let a = 2.0 / AU;
    TAU * a * a.sqrt() / 16.0
}
/// The shortest step is this part of it: a day.
pub const FINEST: u32 = 64;
/// The clock ticks in this part of it: 23 minutes. A step of an asteroid may end at any
/// tick where the player does something ([`crate::whole`]).
pub const TICKS: u64 = FINEST as u64 * DAY;
/// A step of the bodies is given up when it has to be cut into more parts than
/// this. A star that skims the Sun needs some hundreds. Two bodies that circle
/// each other just outside of touching would need millions, and every step of
/// the run would take seconds.
const MOST_TRIES: u32 = 10_000;
/// How many years `tick` ticks are.
pub fn years(tick: u64) -> f64 {
    tick as f64 * long_step() / TICKS as f64 * YEAR
}

/// From this mass on a body is a star.
const STAR: f64 = 0.02;

/// A step is taken about a body if the asteroid would come within this many
/// Hill radii of it, going straight on.
pub const REACH: f64 = 1.0;

// ---------------------------------------------------------------- numbers

/// What the arithmetic needs of a number type.
pub trait Num:
    Copy
    + PartialOrd
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Div<Output = Self>
    + Neg<Output = Self>
{
    /// Kepler's equation is solved when the last correction is under this.
    const DONE: f64;
    fn of(x: f64) -> Self;
    fn wide(self) -> f64;
    fn root(self) -> Self;
    /// Sine and cosine of an angle up to about 1.
    fn small(self) -> (Self, Self);
    /// By the library, for steps about a body.
    fn by(self, f: impl Fn(f64) -> f64) -> Self {
        Self::of(f(self.wide()))
    }
}

impl Num for f64 {
    const DONE: f64 = 1e-8;
    fn of(x: f64) -> Self {
        x
    }
    fn wide(self) -> f64 {
        self
    }
    fn root(self) -> Self {
        self.sqrt()
    }
    fn small(self) -> (Self, Self) {
        self.sin_cos()
    }
}

/// The polynomials of FreeBSD's `k_sinf` and `k_cosf`: no hardware sine, so no
/// question of how a card rounds one.
fn sine_and_cosine<T: Num>(x: T) -> (T, T) {
    let c = T::of;
    let z = x * x;
    let s = c(-0.166_666_666_416_265_24)
        + z * (c(0.008_333_329_385_889_463)
            + z * (c(-0.000_198_393_348_360_966_32) + z * c(0.000_002_718_311_493_989_822)));
    let k = c(-0.499_999_997_251_031)
        + z * (c(0.041_666_623_323_739_06)
            + z * (c(-0.001_388_676_377_460_993) + z * c(0.000_024_390_448_796_277_41)));
    (x + x * z * s, c(1.0) + z * k)
}

impl Num for f32 {
    const DONE: f64 = 1e-4;
    fn of(x: f64) -> Self {
        x as f32
    }
    fn wide(self) -> f64 {
        self as f64
    }
    fn root(self) -> Self {
        self.sqrt()
    }
    fn small(self) -> (Self, Self) {
        sine_and_cosine(self)
    }
}

/// f32 on a graphics card that multiplies by a reciprocal rounded toward zero,
/// and rounds square roots toward zero. A guess (research/notes/asteroid-belt.md).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Card(pub f32);

fn toward_zero(x: f64) -> f32 {
    let r = x as f32;
    if (r as f64).abs() > x.abs() {
        f32::from_bits(r.to_bits() - 1)
    } else {
        r
    }
}

macro_rules! card {
    ($($trait:ident $f:ident $op:tt),*) => {$(
        impl $trait for Card {
            type Output = Self;
            fn $f(self, o: Self) -> Self {
                Self(self.0 $op o.0)
            }
        }
    )*};
}
card!(Add add +, Sub sub -, Mul mul *);
impl Div for Card {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        Self(self.0 * toward_zero(1.0 / o.0 as f64))
    }
}
impl Neg for Card {
    type Output = Self;
    fn neg(self) -> Self {
        Self(-self.0)
    }
}
impl Num for Card {
    const DONE: f64 = 1e-4;
    fn of(x: f64) -> Self {
        Self(x as f32)
    }
    fn wide(self) -> f64 {
        self.0 as f64
    }
    fn root(self) -> Self {
        Self(toward_zero((self.0 as f64).sqrt()))
    }
    fn small(self) -> (Self, Self) {
        sine_and_cosine(self)
    }
}

fn abs<T: Num>(x: T) -> T {
    if x < T::of(0.0) { -x } else { x }
}
fn max<T: Num>(a: T, b: T) -> T {
    if a < b { b } else { a }
}
fn min<T: Num>(a: T, b: T) -> T {
    if b < a { b } else { a }
}

type V<T> = [T; 3];
fn dot<T: Num>(a: V<T>, b: V<T>) -> T {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
/// a + b s
fn add<T: Num>(a: V<T>, b: V<T>, s: T) -> V<T> {
    [a[0] + b[0] * s, a[1] + b[1] * s, a[2] + b[2] * s]
}
fn sub<T: Num>(a: V<T>, b: V<T>) -> V<T> {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn of<T: Num>(v: Vec3) -> V<T> {
    [T::of(v.x), T::of(v.y), T::of(v.z)]
}
fn wide<T: Num>(v: V<T>) -> Vec3 {
    Vec3::new(v[0].wide(), v[1].wide(), v[2].wide())
}
/// `gm` d / |d|³.
fn pull<T: Num>(gm: T, d: V<T>) -> V<T> {
    let d2 = dot(d, d);
    let g = gm / (d2 * d2.root());
    [d[0] * g, d[1] * g, d[2] * g]
}

// ---------------------------------------------------------------- the orbit

/// An orbit about the Sun, but for where on it: 1/size; the eccentricity as a
/// vector (`k`, `h`) in the orbit's own axes; and the tilt as (`q`, `p`), the
/// tangent of half of it. The axes are what the x and y axes become when z is
/// tipped straight onto the orbit's normal.
#[derive(Clone, Copy, Debug)]
pub struct Orbit<T> {
    pub al: T,
    pub h: T,
    pub k: T,
    pub p: T,
    pub q: T,
}

/// The changes of an orbit, and of the mean longitude in radians.
#[derive(Clone, Copy, Debug)]
pub struct Change<T> {
    pub al: T,
    pub h: T,
    pub k: T,
    pub p: T,
    pub q: T,
    pub l: T,
}

/// An asteroid on its orbit: place and speed in the orbit's axes, and those axes.
#[derive(Clone, Copy, Debug)]
struct Spot<T> {
    x: T,
    y: T,
    xd: T,
    yd: T,
    rr: T,
    /// e cos and e sin of the eccentric anomaly.
    ec: T,
    es: T,
    /// √(1 - e²) and √(1/size).
    root: T,
    sa: T,
    f: V<T>,
    g: V<T>,
    w: V<T>,
}

fn axes<T: Num>(p: T, q: T) -> [V<T>; 3] {
    let c = T::of;
    let (one, two) = (c(1.0), c(2.0));
    let s = one / (one + p * p + q * q);
    let (pq, tp, tq) = (two * p * q * s, two * p * s, two * q * s);
    [
        [(one - p * p + q * q) * s, pq, -tp],
        [pq, (one + p * p - q * q) * s, tq],
        [tp, -tq, (one - p * p - q * q) * s],
    ]
}

/// Sine and cosine of a whole number of 2⁻³² turns.
fn of_turn<T: Num>(l: u32) -> (T, T) {
    let quarter = l.wrapping_add(1 << 29) >> 30;
    let rest = l.wrapping_sub(quarter << 30) as i32;
    let (s, c) = (T::of(rest as f64) * T::of(TAU / 4_294_967_296.0)).small();
    match quarter & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

impl<T: Num> Orbit<T> {
    /// Kepler's equation by Halley's rule, for the difference of the eccentric
    /// and the mean longitude. `at`: sine and cosine of the latter. Also how
    /// many rounds it took.
    fn spot(&self, at: (T, T)) -> (Spot<T>, u32) {
        let c = T::of;
        let (one, half) = (c(1.0), c(0.5));
        let (sl, cl) = at;
        let Self { al, h, k, p, q } = *self;
        let e2 = h * h + k * k;
        let (ec, es) = (k * cl + h * sl, k * sl - h * cl);
        let mut d = es / (one - c(2.0) * ec + e2).root();
        let (mut sd, mut cd) = d.small();
        let mut rounds = 0;
        while rounds < 8 {
            rounds += 1;
            let bend = ec * sd + es * cd;
            let (f, f1) = (d - bend, one - ec * cd + es * sd);
            let by = f / (f1 - half * bend * (f / f1));
            if abs(by) < c(T::DONE) {
                (sd, cd) = (sd - by * cd, cd + by * sd);
                break;
            }
            d = d - by;
            (sd, cd) = d.small();
        }
        let (s, co) = (sl * cd + cl * sd, cl * cd - sl * sd);
        let (a, sa) = (one / al, al.root());
        let root = (one - e2).root();
        let b = one / (one + root);
        let (ec, es) = (k * co + h * s, k * s - h * co);
        let hkb = h * k * b;
        let (across, along) = (one - h * h * b, one - k * k * b);
        let v = sa / (one - ec);
        let [f, g, w] = axes(p, q);
        let spot = Spot {
            x: a * (across * co + hkb * s - k),
            y: a * (along * s + hkb * co - h),
            xd: v * (hkb * co - across * s),
            yd: v * (along * co - hkb * s),
            rr: a * (one - ec),
            ec,
            es,
            root,
            sa,
            f,
            g,
            w,
        };
        (spot, rounds)
    }

    /// The orbit through a place with a speed, and the mean longitude there in
    /// radians. `None` if it does not fit the stored form: see [`Self::fits`].
    pub fn new(r: V<T>, v: V<T>) -> Option<(Self, T)> {
        let c = T::of;
        let (one, two) = (c(1.0), c(2.0));
        let rn = dot(r, r).root();
        let v2 = dot(v, v);
        let al = two / rn - v2;
        let l = [
            r[1] * v[2] - r[2] * v[1],
            r[2] * v[0] - r[0] * v[2],
            r[0] * v[1] - r[1] * v[0],
        ];
        let ln = dot(l, l).root();
        // Falling straight in, or turned over.
        if !(ln > c(1e-6) && l[2] > c(-0.5) * ln) {
            return None;
        }
        let up = one / (ln + l[2]);
        let (p, q) = (l[0] * up, -(l[1] * up));
        let [f, g, _] = axes(p, q);
        let rv = dot(r, v);
        let near = v2 - one / rn;
        let e: V<T> = std::array::from_fn(|i| r[i] * near - v[i] * rv);
        let (k, h) = (dot(e, f), dot(e, g));
        let o = Self { al, h, k, p, q };
        if !o.fits() {
            return None;
        }
        let (x, y) = (dot(r, f), dot(r, g));
        let root = (one - h * h - k * k).root();
        let b = one / (one + root);
        let by = al / root;
        let co = k + ((one - k * k * b) * x - h * k * b * y) * by;
        let s = h + ((one - h * h * b) * y - h * k * b * x) * by;
        let ff = c(detmath::atan2(s.wide(), co.wide()));
        Some((o, ff + h * co - k * s))
    }

    /// Whether the six whole numbers can hold it: bound, not more oval than
    /// 0.95, a size between 0.65 and 333 au, tilted by less than 120°.
    fn fits(&self) -> bool {
        let c = T::of;
        let e2 = self.h * self.h + self.k * self.k;
        let u2 = self.p * self.p + self.q * self.q;
        self.al > c(1.0 / 64.0) && self.al < c(8.0) && e2 < c(0.9025) && u2 < c(3.0)
    }
}

impl<T: Num> Spot<T> {
    fn place(&self) -> V<T> {
        let (f, g) = (self.f, self.g);
        std::array::from_fn(|i| f[i] * self.x + g[i] * self.y)
    }
    fn speed(&self) -> V<T> {
        let (f, g) = (self.f, self.g);
        std::array::from_fn(|i| f[i] * self.xd + g[i] * self.yd)
    }
}

/// What a sudden change `dv` of the speed does to an orbit: exact, and each
/// result a sum of small terms.
///
/// A push out of the orbit's plane tips the plane about the line from the Sun,
/// so in the tipped plane it is a push along the way, of the second order. The
/// tilt as a complex number U = q + i p goes to (U + T) / (1 - U* T), where T is
/// the tangent of half the tipping angle, and the axes turn by twice the angle
/// of 1 - U* T, backwards. `None` if the push nearly stops or turns the motion.
fn kick<T: Num>(o: &Orbit<T>, at: &Spot<T>, dv: V<T>) -> Option<Change<T>> {
    let c = T::of;
    let (one, two) = (c(1.0), c(2.0));
    let (x, y, rr) = (at.x, at.y, at.rr);
    let (dx, dy, dw) = (dot(dv, at.f), dot(dv, at.g), dot(dv, at.w));
    // Angular momentum before, after in the old plane, and after.
    let l = at.root / at.sa;
    let turn = x * dy - y * dx;
    let l1 = l + turn;
    if !(l1 > c(0.3) * l) {
        return None;
    }
    let out = rr * rr * dw * dw;
    let whole = (l1 * l1 + out).root();
    let more = out * (one - turn / (l1 + whole)) / (whole + l);
    let dl = turn + more;
    let by = more / (rr * rr);
    let (ex, ey) = (dx - by * y, dy + by * x);

    // In the tipped plane.
    let rdv = x * dx + y * dy;
    let vdv = two * (at.xd * ex + at.yd * ey) + ex * ex + ey * ey;
    let rv = x * at.xd + y * at.yd;
    let dk = vdv * x - rdv * (at.xd + ex) - rv * ex;
    let dh = vdv * y - rdv * (at.yd + ey) - rv * ey;
    let al1 = o.al - vdv;
    if !(al1 > c(0.0)) {
        return None;
    }
    let sa1 = al1.root();
    let dsa = -(vdv / (sa1 + at.sa));
    // How the mean longitude changes at this place: by what the angle between
    // the true and the eccentric one does, and e sin of the latter.
    let ds = rdv * sa1 + rv * dsa;
    let droot = dl * sa1 + l * dsa;
    let dc = rr * vdv;
    let deep = one + at.root - at.ec;
    let deeper = deep + droot - dc;
    if !(deeper > c(1e-3)) {
        return None;
    }
    let t0 = at.es / deep;
    let dt = (ds - t0 * (droot - dc)) / deeper;
    let between = two * angle(dt / (one + t0 * (t0 + dt)));

    // The axes turn.
    let tt = dw / (whole + l1);
    let z = (o.q * y - o.p * x) * tt;
    let co = one - (o.q * x + o.p * y) * tt;
    let n = one / (co * co + z * z);
    let up = tt * (one + o.p * o.p + o.q * o.q) * n;
    let (a, b) = (-(two * z * z * n), two * co * z * n);
    let (k1, h1) = (o.k + dk, o.h + dh);
    Some(Change {
        al: -vdv,
        h: dh + a * h1 + b * k1,
        k: dk + a * k1 - b * h1,
        p: up * (x * z + y * co),
        q: up * (x * co - y * z),
        l: two * angle(z / co) - between - ds,
    })
}

/// The angle whose tangent is `t`.
fn angle<T: Num>(t: T) -> T {
    let c = T::of;
    if T::DONE < 1e-6 || abs(t) > c(0.1) {
        return t.by(f64::atan);
    }
    let z = t * t;
    t - t * z * (c(1.0 / 3.0) - z * (c(0.2) - z * c(1.0 / 7.0)))
}

// ---------------------------------------------------------------- about a body

/// Where a step about a body ends.
#[derive(Clone, Copy, Debug)]
pub struct End<T> {
    pub s: V<T>,
    pub w: V<T>,
    /// Closest distance on the way.
    pub near: T,
    pub rounds: u32,
}

/// G₀ and G₁ at x/2, and G₃ at x: for a bound orbit of energy -alpha/2,
/// cos(y x/2), sin(y x/2)/y and (x - sin(y x)/y)/alpha with y² = alpha.
fn stumpff<T: Num>(alpha: T, x: T) -> (T, T, T) {
    let c = T::of;
    let (one, half) = (c(1.0), c(0.5));
    let z = c(0.25) * alpha * x * x;
    if abs(z) < c(0.3) {
        let (mut a, mut b, mut g) = (one, one, one);
        let terms = if T::DONE < 1e-6 { 10 } else { 5 };
        for n in (1..=terms).rev() {
            let n = 2.0 * n as f64;
            a = one - a * z * c(1.0 / ((n - 1.0) * n));
            b = one - b * z * c(1.0 / (n * (n + 1.0)));
            g = one - g * z * c(4.0 / ((n + 2.0) * (n + 3.0)));
        }
        return (a, half * x * b, x * x * x * c(1.0 / 6.0) * g);
    }
    let y = abs(alpha).root();
    let (g0, g1) = if alpha > c(0.0) {
        let u = half * y * x;
        (u.by(f64::cos), u.by(f64::sin) / y)
    } else {
        let up = (half * y * x).by(f64::exp);
        let down = one / up;
        (half * (up + down), half * (up - down) / y)
    };
    (g0, g1, (x - c(2.0) * g0 * g1) / alpha)
}

/// Motion about a point of mass 1 for a time `h`, on any kind of orbit:
/// `about_moon` of claude/near-moon in space, which says how it works. Time is
/// measured from the closest point, so no digits cancel however deep or fast
/// the pass is. `None` if it sits on the point.
pub fn about<T: Num>(s: V<T>, w: V<T>, h: T) -> Option<End<T>> {
    use std::f64::consts::PI;
    let c = T::of;
    let (zero, one, two, half) = (c(0.0), c(1.0), c(2.0), c(0.5));
    let fine = T::DONE < 1e-6;
    let r0 = dot(s, s).root();
    if !(r0 > zero) {
        return None;
    }
    let sigma = dot(s, w);
    // The way out, and the way round.
    let u = s.map(|x| x / r0);
    let mut t = add(w, u, -(sigma / r0));
    let w2 = dot(w, w);
    let mut n = dot(t, t).root();
    if n > c(1e-9) * w2.root() {
        t = t.map(|x| x / n);
    } else {
        // Straight in or out: any side will do.
        let e = if abs(u[0]) < half {
            [one, zero, zero]
        } else {
            [zero, one, zero]
        };
        t = add(e, u, -dot(e, u));
        let m = dot(t, t).root();
        t = t.map(|x| x / m);
        n = zero;
    }
    let l = r0 * n;
    let alpha = two / r0 - w2;
    let y = abs(alpha).root();

    // Eccentricity and closest distance.
    let ec = one - alpha * r0;
    let e = if alpha > zero {
        max((ec * ec + alpha * sigma * sigma).root(), c(1e-12))
    } else {
        (one - alpha * l * l).root()
    };
    let q = l * l / (one + e);

    // Where it is on the orbit, and the time since the closest point.
    let (g0, g1) = if ec >= zero {
        let g0 = (half + half * ec / e).root();
        (g0, half * sigma / (e * g0))
    } else {
        let g1 = (half * (e - ec) / (e * alpha)).root();
        let g0 = half * abs(sigma) / (e * g1);
        (g0, if sigma < zero { -g1 } else { g1 })
    };
    let z = alpha * g1 * g1;
    let x0 = if abs(z) < c(if fine { 0.002 } else { 0.06 }) {
        let far = c(105.0 / 3456.0) + z * (c(945.0 / 42240.0) + z * c(10395.0 / 599040.0));
        let k = c(1.0 / 6.0) + z * (c(3.0 / 40.0) + z * (c(15.0 / 336.0) + z * far));
        two * g1 * (one + z * k)
    } else if alpha > zero {
        two * c((y * g1).wide().atan2(g0.wide())) / y
    } else {
        let x = two * (y * abs(g1) + g0).by(f64::ln) / y;
        if g1 < zero { -x } else { x }
    };
    let t0 = q * x0 + e * stumpff(alpha, x0).2;
    let t1 = t0 + h;
    let mut late = t1;
    if alpha > zero {
        let turn = c(2.0 * PI) / (alpha * y);
        late = late - turn * (late / turn + half).by(f64::floor);
    }
    let before = late < zero;
    let late = abs(late);

    // Newton's rule from above, where it only comes down.
    let mut x = zero;
    if late > zero {
        if alpha > zero {
            x = (late / (c(0.1013) * e)).by(|x| x.powf(1.0 / 3.0));
            x = min(min(x, c(PI) / y), (alpha * y * late + e) / y);
        } else {
            x = (c(6.0) * late / e).by(|x| x.powf(1.0 / 3.0));
            let far = y * x;
            if far > one {
                let v = (y * y * y * late + far) / e;
                x = min(x, (v + (v * v + one).root()).by(f64::ln) / y);
            }
        }
        if late < x * q {
            x = late / q;
        }
    }
    let done = c(if fine { 1e-8 } else { 2e-4 });
    let (mut a, mut b) = (one, zero);
    let mut rounds = 0;
    while rounds < 12 {
        rounds += 1;
        let g = stumpff(alpha, x);
        (a, b) = (g.0, g.1);
        let d = (q * x + e * g.2 - late) / (q + two * e * b * b);
        if !(d * y > done || d > done * x) {
            // Close enough to correct to first order.
            (a, b) = (a + half * d * alpha * b, b - half * d * a);
            break;
        }
        x = x - d;
    }
    if before {
        b = -b;
    }

    // Turn by the angle between the two places, and set the speeds.
    let r1 = q + two * e * b * b;
    let (c0, s0) = (l * g0, (one + e) * g1);
    let (c1, s1) = (l * a, (one + e) * b);
    let (p, m) = (c1 * c0 + s1 * s0, s1 * c0 - c1 * s0);
    let k = one / max(abs(p), abs(m));
    let (p, m) = (p * k, m * k);
    let n = one / (p * p + m * m);
    let (co, si) = ((p * p - m * m) * n, two * p * m * n);
    let out: V<T> = std::array::from_fn(|i| co * u[i] + si * t[i]);
    let round: V<T> = std::array::from_fn(|i| co * t[i] - si * u[i]);
    let (vr, vt) = (two * e * a * b / r1, l / r1);
    let end = End {
        s: out.map(|x| x * r1),
        w: std::array::from_fn(|i| out[i] * vr + round[i] * vt),
        near: if t0 < zero && t1 > zero {
            q
        } else {
            min(r0, r1)
        },
        rounds,
    };
    let sum = dot(end.s, [one; 3]) + dot(end.w, [one; 3]);
    sum.wide().is_finite().then_some(end)
}

/// The same about a mass `gm`.
fn about_mass<T: Num>(gm: T, s: V<T>, w: V<T>, h: T) -> Option<(V<T>, V<T>)> {
    let root = gm.root();
    let e = about(s, w.map(|x| x / root), h * root)?;
    Some((e.s, e.w.map(|x| x * root)))
}

// ---------------------------------------------------------------- the planets

/// A planet or star at the start of a step.
#[derive(Clone, Copy, Debug)]
pub struct Row<T> {
    pub r: V<T>,
    pub v: V<T>,
    pub gm: T,
    /// G m / |r|³.
    pub ind: T,
    /// (The distance within which steps are taken about it)².
    pub reach: T,
}

/// All of them, and how long the step is that starts here.
#[derive(Clone, Debug)]
pub struct Moment<T> {
    pub dt: T,
    pub bodies: Vec<Row<T>>,
}

/// How fast time runs in units in which the Sun's mass is 1.
pub fn faster(sun: f64) -> f64 {
    if sun == 1.0 { 1.0 } else { sun.sqrt() }
}

/// `all` in units in which the mass in the middle, `sun`, is 1: lengths stay.
pub fn in_suns(sun: f64, all: &[Moon]) -> Vec<Moon> {
    if sun == 1.0 {
        return all.to_vec();
    }
    let slower = 1.0 / faster(sun);
    let one = |m: &Moon| Moon {
        gm: m.gm / sun,
        v: m.v * slower,
        ..*m
    };
    all.iter().map(one).collect()
}

/// The start of a step of length `dt` as the asteroids see it, in units in which the mass
/// in the middle, `sun`, is 1, and the length `before` of the last one in the same.
pub fn moment<T: Num>(sun: f64, dt: f64, all: &[Moon], before: f64) -> (Moment<T>, f64) {
    if sun == 1.0 {
        return (Moment::new(dt, all), before);
    }
    let by = faster(sun);
    (Moment::new(dt * by, &in_suns(sun, all)), before * by)
}

impl<T: Num> Moment<T> {
    pub fn new(dt: f64, all: &[Moon]) -> Self {
        let row = |m: &Moon| {
            let d = m.r.norm();
            let near = REACH * detmath::cbrt(m.gm / 3.0) * d;
            Row {
                r: of(m.r),
                v: of(m.v),
                gm: T::of(m.gm),
                ind: T::of(m.gm / (d * d * d)),
                reach: T::of(near * near),
            }
        };
        Self {
            dt: T::of(dt),
            bodies: all.iter().map(row).collect(),
        }
    }

    /// What pulls at `r`, less what it does to the Sun.
    fn pulls(&self, r: V<T>) -> V<T> {
        let mut a = [T::of(0.0); 3];
        for m in &self.bodies {
            a = add(add(a, pull(m.gm, sub(m.r, r)), T::of(1.0)), m.r, -m.ind);
        }
        a
    }

    /// The same for something at `s` from body `j`, less what it does to that
    /// body: the Sun and the other bodies.
    fn tide(&self, j: usize, s: V<T>) -> V<T> {
        let one = T::of(1.0);
        let q = self.bodies[j].r;
        let mut a = sub(pull(one, q), pull(one, add(s, q, one)));
        for (_, o) in self.bodies.iter().enumerate().filter(|(i, _)| *i != j) {
            let d = sub(o.r, q);
            a = add(a, sub(pull(o.gm, sub(d, s)), pull(o.gm, d)), one);
        }
        a
    }

    /// The nearest body that something at `r`, going straight on, comes within
    /// reach of. `own`: a body it is stored about, and place and speed from it.
    fn wanted(&self, r: V<T>, v: V<T>, own: Option<(usize, V<T>, V<T>)>) -> Option<usize> {
        let zero = T::of(0.0);
        let mut best: Option<(T, usize)> = None;
        for (j, m) in self.bodies.iter().enumerate().filter(|x| x.1.gm > zero) {
            let (d, w) = match own {
                Some((i, p, q)) if i == j => (p, q),
                _ => (sub(r, m.r), sub(v, m.v)),
            };
            let e = w.map(|x| x * self.dt);
            let (d2, l2, b) = (dot(d, d), dot(e, e), -dot(d, e));
            let near = d2 < m.reach
                || d2 - T::of(2.0) * b + l2 < m.reach
                || (b > zero && b < l2 && (d2 - m.reach) * l2 < b * b);
            if near && best.is_none_or(|x| d2 < x.0) {
                best = Some((d2, j));
            }
        }
        best.map(|x| x.1)
    }
}

/// What a step of the bodies came to: [`Heavies::step_in_place`].
#[derive(Clone, Debug)]
pub struct Stepped {
    pub ended: Vec<(u64, Ended)>,
    pub there: Vec<Moon>,
    pub turn: Option<Turn>,
}

/// The planets and what else has mass, in f64, and the clock.
#[derive(Clone, Debug)]
pub struct Heavies {
    /// Those that pull at asteroids. In a run of version 1 these are all.
    pub moons: Moons,
    /// In parts of [`long_step`] / [`TICKS`].
    pub tick: u64,
    /// Never shorter than this part of the long step.
    pub most_parts: u32,
    /// Everything that has mass, in a run of version 2. `moons` follows from it.
    pub whole: Option<Whole>,
}

/// What becomes of the asteroids' stored states when the bodies change.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    /// Where each body will be in the list, or `None` if it goes.
    pub slots: Vec<Option<usize>>,
    /// What becomes of the middle.
    pub push: Push,
}

/// The Sun has another place, speed or mass, and all is measured from it, in units in
/// which its mass is 1: `r` and `v` are taken from every place and speed, and that is
/// then multiplied by `scale`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Push {
    pub r: Vec3,
    pub v: Vec3,
    pub scale: f64,
}

impl Push {
    pub const NONE: Self = Self {
        r: Vec3::ZERO,
        v: Vec3::ZERO,
        scale: 1.0,
    };
}

impl Heavies {
    pub fn new(list: Vec<Moon>) -> Self {
        assert!(list.len() <= MAX_MOONS);
        let mut moons = Moons::new(1.0, long_step(), list);
        // The Sun's own size, and something small for the others.
        moons.discs = Discs {
            planet: 0.0009,
            moon: 0.000_01,
            escape: f64::INFINITY,
        };
        moons.most_tries = MOST_TRIES;
        Self {
            moons,
            tick: 0,
            most_parts: FINEST,
            whole: None,
        }
    }

    /// Mass of what is in the middle.
    pub fn sun(&self) -> f64 {
        self.moons.gm_central
    }

    /// In how many parts the long step is taken now. A heavy body near the belt
    /// changes its pull too fast for 65 days. A planet counts by its closest
    /// point to the Sun, so that its steps do not change on the way round. A
    /// star counts by how long it takes to pass or to fall from where it is.
    pub fn parts(&self) -> u32 {
        let sun = self.sun();
        let mut parts = 1;
        // Under a heavier Sun all go round faster, as the root of its mass.
        while parts < FINEST && ((parts * parts) as f64) < sun {
            parts *= 2;
        }
        for m in self.moons.list.iter().filter(|m| m.gm > 1.5e-4) {
            let near = m.orbit(sun).map(|(a, e)| a * (1.0 - e));
            let want = match near.filter(|_| m.gm < STAR) {
                Some(q) if q < 0.1 => 32,
                Some(q) if q < 0.15 => 16,
                Some(q) if q < 0.25 => 8,
                Some(q) if q < 0.5 => 4,
                Some(_) => 1,
                None => {
                    let d = m.r.norm();
                    let fall = (d * d * d / (sun + m.gm)).sqrt();
                    let steps = fall.min(d / m.v.norm()) / long_step();
                    let of = |&p: &u32| steps * p as f64 >= 12.0;
                    [1, 2, 4, 8, 16, 32].into_iter().find(of).unwrap_or(FINEST)
                }
            };
            parts = parts.max(want);
        }
        parts.min(self.most_parts)
    }

    pub fn dt(&self) -> f64 {
        let parts = self.parts();
        match self.cut(parts) {
            Some(ticks) => crate::whole::time(ticks),
            None => long_step() / parts as f64,
        }
    }

    /// How many ticks the next step takes.
    pub fn stride(&self) -> u64 {
        let parts = self.parts();
        self.cut(parts).unwrap_or(TICKS / parts as u64)
    }

    /// Whether the next step is shorter than it would be, for what is done at its end.
    pub fn is_cut(&self) -> bool {
        self.cut(self.parts()).is_some()
    }

    /// How many ticks the next step takes if something will be done in the middle of it.
    fn cut(&self, parts: u32) -> Option<u64> {
        let left = self.whole.as_ref()?.until?.checked_sub(self.tick)?;
        (0 < left && left < TICKS / parts as u64).then_some(left)
    }

    /// Time since the start, in years.
    pub fn years(&self) -> f64 {
        years(self.tick)
    }

    /// One step of the length that [`Self::dt`] says. If that takes too many
    /// parts, [`Moons::stuck`] is set and the step has not been taken: go on from
    /// a copy made before it, or not at all.
    pub fn step(&mut self) -> Vec<Ended> {
        if self.whole.is_some() {
            return self.step_whole().ended.into_iter().map(|e| e.1).collect();
        }
        self.moons.dt = self.dt();
        self.tick += self.stride();
        self.moons.step()
    }

    /// One step: those that ended, each with the tick, and what then stands in the
    /// places the bodies had before: one that ended goes on alone without mass to where
    /// it would be, because a step about it may have begun. If anything is another way
    /// from now on, also how.
    pub fn step_in_place(&mut self) -> Stepped {
        if self.whole.is_some() {
            return self.step_whole();
        }
        let (was, dt) = (self.moons.list.clone(), self.dt());
        let ended = self.step();
        if ended.is_empty() {
            return Stepped {
                ended: vec![],
                there: self.moons.list.clone(),
                turn: None,
            };
        }
        let here = |id: u32| self.moons.list.iter().position(|m| m.id == id);
        let slots: Vec<Option<usize>> = was.iter().map(|m| here(m.id)).collect();
        let there = |(m, slot): (&Moon, &Option<usize>)| match slot {
            Some(k) => self.moons.list[*k],
            None => {
                let mut one = Moons::new(1.0, dt, vec![*m]);
                one.discs = self.moons.discs;
                one.most_tries = self.moons.most_tries;
                let r = m.r + m.v * dt;
                let on = one.ahead(dt).first().copied().unwrap_or(Moon { r, ..*m });
                Moon { gm: 0.0, ..on }
            }
        };
        let there = was.iter().zip(&slots).map(there).collect();
        let push = Push::NONE;
        Stepped {
            ended: ended.into_iter().map(|e| (self.tick, e)).collect(),
            there,
            turn: Some(Turn { slots, push }),
        }
    }

    /// The bodies that pull at asteroids `tau` into the next step, in the places they
    /// have now, for drawing.
    pub fn shown(&self, tau: f64) -> Vec<Moon> {
        if self.whole.is_some() {
            return self.shown_whole(tau);
        }
        let mut m = self.moons.clone();
        m.dt = self.dt();
        m.ahead(tau)
    }

    /// `n` steps: the bodies at the start of each, and at the end.
    pub fn follow(&mut self, n: usize) -> Vec<(f64, Vec<Moon>)> {
        let mut all = vec![(self.dt(), self.moons.list.clone())];
        for _ in 0..n {
            self.step();
            all.push((self.dt(), self.moons.list.clone()));
        }
        all
    }
}

// ---------------------------------------------------------------- an asteroid

/// Units of the stored numbers: 1/size, the oval and the tilt, a turn.
const AL: f64 = 268_435_456.0;
const HK: f64 = 1_073_741_824.0;
const TURN: f64 = 4_294_967_296.0;

/// The low bits of [`Asteroid::tag`]: 0 for an orbit about the Sun, 1 for place
/// and speed from the Sun, 2 + j for those from body j.
const FORM: u32 = 15;
/// Half of the last step's pull is still to come.
const OWED: u32 = 16;
/// A solver failed. It has not happened.
const LOST: u32 = 32;
/// It has gone about a planet or star at some time.
const MET: u32 = 64;
/// Steps keep these: [`MET`], what kind it is, and how bright.
const KEPT: u32 = !63;
const KIND: u32 = 8;
const CLASS: u32 = 16;

/// 28 bytes: the kernel's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asteroid {
    pub words: [u32; 6],
    pub tag: u32,
}

/// What a step from place and speed comes to.
enum Next<T> {
    /// About the Sun: place and speed after the pull.
    Sun(V<T>, V<T>),
    /// About a body: place and speed from it at the end of the step.
    Body(usize, V<T>, V<T>),
    Lost,
}

/// A step from place `p` and speed `q` measured from the Sun (0) or a body
/// (j + 1). `owed`: the length of the step whose second half of the pull is due.
/// `go`: how far to go about a body, less than the step for a place on the way.
#[allow(clippy::too_many_arguments)]
fn step_free<T: Num>(
    base: usize,
    p: V<T>,
    mut q: V<T>,
    owed: T,
    now: &Moment<T>,
    next: &Moment<T>,
    go: T,
) -> Next<T> {
    let (one, half) = (T::of(1.0), T::of(0.5));
    let own = base.checked_sub(1);
    let zero = [T::of(0.0); 3];
    let (o, ov) = own.map_or((zero, zero), |j| (now.bodies[j].r, now.bodies[j].v));
    let (r, v) = (add(p, o, one), add(q, ov, one));
    let to = now.wanted(r, v, own.map(|j| (j, p, q)));
    let opening = if to.is_none() { now.dt } else { T::of(0.0) };
    let due = owed + opening;
    if due > T::of(0.0) {
        q = add(q, now.pulls(r), half * due);
    }
    let Some(j) = to else {
        return Next::Sun(r, add(q, ov, one));
    };
    let m = &now.bodies[j];
    let (s, mut w) = if own == Some(j) {
        (p, q)
    } else {
        (sub(r, m.r), sub(add(q, ov, one), m.v))
    };
    let h = half * now.dt;
    w = add(w, now.tide(j, s), h);
    let Some((s, w)) = about_mass(m.gm, s, w, go) else {
        return Next::Lost;
    };
    Next::Body(j, s, add(w, next.tide(j, s), h))
}

fn rounded(x: f64) -> i32 {
    x.round_ties_even() as i32
}

impl Asteroid {
    /// At the start of a run: place and speed from the Sun. Half the pull of a
    /// step that never was is taken back, so that all are owed one.
    pub fn new(r: Vec3, v: Vec3, now: &Moment<f64>) -> Self {
        let back = add(of(v), now.pulls(of(r)), -0.5 * now.dt);
        match Orbit::<f64>::new(of(r), back) {
            Some((o, l)) => Self {
                words: Self::pack(&o, l),
                tag: OWED,
            },
            None => Self {
                words: Self::free::<f64>(of(r), back),
                tag: 1 | OWED,
            },
        }
    }

    fn pack<T: Num>(o: &Orbit<T>, l: T) -> [u32; 6] {
        let hk = |x: T| rounded(x.wide() * HK) as u32;
        let turns = l.wide() / TAU;
        [
            (o.al.wide() * AL).round_ties_even() as u32,
            hk(o.h),
            hk(o.k),
            hk(o.p),
            hk(o.q),
            ((turns - turns.floor()) * TURN).round_ties_even() as u64 as u32,
        ]
    }

    fn free<T: Num>(p: V<T>, q: V<T>) -> [u32; 6] {
        let w = |x: T| (x.wide() as f32).to_bits();
        [w(p[0]), w(p[1]), w(p[2]), w(q[0]), w(q[1]), w(q[2])]
    }

    fn orbit<T: Num>(&self) -> Orbit<T> {
        let hk = |x: u32| T::of(x as i32 as f64) * T::of(1.0 / HK);
        let [al, h, k, p, q, _] = self.words;
        Orbit {
            al: T::of(al as f64) * T::of(1.0 / AL),
            h: hk(h),
            k: hk(k),
            p: hk(p),
            q: hk(q),
        }
    }

    /// The same, marked as of a kind up to 255.
    pub fn of_kind(self, kind: u8) -> Self {
        let tag = self.tag & !(255 << KIND) | (kind as u32) << KIND;
        Self { tag, ..self }
    }

    /// The same, marked as of a class of brightness from 1 to 63: only for the
    /// picture. 0: like all others.
    pub fn of_class(self, class: u8) -> Self {
        let tag = self.tag & !(63 << CLASS) | (class as u32 & 63) << CLASS;
        Self { tag, ..self }
    }

    pub fn class(&self) -> u8 {
        (self.tag >> CLASS) as u8 & 63
    }

    pub fn kind(&self) -> u8 {
        (self.tag >> KIND) as u8
    }

    pub fn lost(&self) -> bool {
        self.tag & LOST != 0
    }

    /// Whether it has been near a planet or star.
    pub fn met(&self) -> bool {
        self.tag & MET != 0
    }

    /// Whether it is stored as an orbit about the Sun.
    pub fn in_orbit(&self) -> bool {
        self.tag & FORM == 0
    }

    /// The body it is stored about, if any.
    pub fn about_body(&self) -> Option<usize> {
        ((self.tag & FORM) as usize).checked_sub(2)
    }

    /// Place and speed from the Sun at the start of step `now`. The speed is
    /// complete: with the pull that is owed.
    pub fn state(&self, before: f64, now: &Moment<f64>) -> (Vec3, Vec3) {
        let (r, v) = if self.in_orbit() {
            let (spot, _) = self.orbit::<f64>().spot(of_turn(self.words[5]));
            (spot.place(), spot.speed())
        } else {
            let x = self.words.map(|w| f32::from_bits(w) as f64);
            let (p, q) = ([x[0], x[1], x[2]], [x[3], x[4], x[5]]);
            match self.about_body() {
                Some(j) => (add(p, now.bodies[j].r, 1.0), add(q, now.bodies[j].v, 1.0)),
                None => (p, q),
            }
        };
        let due = if self.tag & OWED != 0 { before } else { 0.0 };
        (wide(r), wide(add(v, now.pulls(r), 0.5 * due)))
    }

    /// One step, from `now` to `next`. `before`: how long the last one was, or
    /// this one at the start of a run.
    pub fn step<T: Num>(&mut self, before: T, now: &Moment<T>, next: &Moment<T>) {
        if self.lost() {
            return;
        }
        let zero = T::of(0.0);
        let owed = if self.tag & OWED != 0 { before } else { zero };
        let after = if self.in_orbit() {
            let o = self.orbit::<T>();
            let (spot, _) = o.spot(of_turn(self.words[5]));
            let (r, v) = (spot.place(), spot.speed());
            if now.wanted(r, v, None).is_none() {
                let due = T::of(0.5) * (owed + now.dt);
                let dv = now.pulls(r).map(|x| x * due);
                if let Some(to) = kick(&o, &spot, dv).map(|d| self.changed(&d))
                    && to.orbit::<T>().fits()
                {
                    *self = to;
                    self.along(now.dt);
                    return;
                }
            }
            step_free(0, r, v, owed, now, next, now.dt)
        } else {
            let x = self.words.map(|w| T::of(f32::from_bits(w) as f64));
            let (p, q) = ([x[0], x[1], x[2]], [x[3], x[4], x[5]]);
            let base = (self.tag & FORM) as usize - 1;
            step_free(base, p, q, owed, now, next, now.dt)
        };
        match after {
            Next::Sun(r, v) => {
                if let Some((o, l)) = Orbit::new(r, v) {
                    self.words = Self::pack(&o, l);
                    self.tag = self.tag & KEPT | OWED;
                    self.along(now.dt);
                } else if let Some(e) = about(r, v, now.dt) {
                    self.words = Self::free(e.s, e.w);
                    self.tag = self.tag & KEPT | 1 | OWED;
                } else {
                    self.tag |= LOST;
                }
            }
            Next::Body(j, s, w) => {
                self.words = Self::free(s, w);
                self.tag = self.tag & KEPT | MET | (2 + j as u32);
            }
            Next::Lost => self.tag |= LOST,
        }
    }

    /// Before the bodies are changed: take the pull that is owed, so that the
    /// next step starts from a complete state. `slots`: where each body will be
    /// from now on, or `None` if it goes; what went about that one is measured
    /// from the Sun again.
    pub fn settle<T: Num>(&mut self, before: T, now: &Moment<T>, slots: &[Option<usize>]) {
        if self.lost() {
            return;
        }
        let half = T::of(0.5);
        let owed = self.tag & OWED != 0;
        if self.in_orbit() {
            if !owed {
                return;
            }
            let o = self.orbit::<T>();
            let (spot, _) = o.spot(of_turn(self.words[5]));
            let r = spot.place();
            let dv = now.pulls(r).map(|x| x * (half * before));
            let to = kick(&o, &spot, dv).map(|d| self.changed(&d));
            if let Some(to) = to.filter(|t| t.orbit::<T>().fits()) {
                *self = to;
            } else {
                self.words = Self::free(r, add(spot.speed(), dv, T::of(1.0)));
                self.tag |= 1;
            }
            self.tag &= !OWED;
            return;
        }
        let x = self.words.map(|w| T::of(f32::from_bits(w) as f64));
        let (mut p, mut q) = ([x[0], x[1], x[2]], [x[3], x[4], x[5]]);
        let one = T::of(1.0);
        let mut form = 1;
        if let Some(j) = self.about_body() {
            // Such a step owes nothing.
            match slots[j] {
                Some(to) => form = 2 + to as u32,
                None => {
                    let b = &now.bodies[j];
                    (p, q) = (add(p, b.r, one), add(q, b.v, one));
                }
            }
        } else if owed {
            q = add(q, now.pulls(p), half * before);
        }
        self.words = Self::free(p, q);
        self.tag = self.tag & KEPT | form;
    }

    /// After [`Self::settle`], which leaves nothing owed: what is in the middle is
    /// another way. What went about the Sun is place and speed from then on, until the
    /// next step finds its new orbit.
    pub fn push<T: Num>(&mut self, by: &Push) {
        if self.lost() {
            return;
        }
        let scale = T::of(by.scale);
        let (r, v) = if self.in_orbit() {
            let (spot, _) = self.orbit::<T>().spot(of_turn(self.words[5]));
            (spot.place(), spot.speed())
        } else {
            let x = self.words.map(|w| T::of(f32::from_bits(w) as f64));
            ([x[0], x[1], x[2]], [x[3], x[4], x[5]])
        };
        if self.about_body().is_some() {
            self.words = Self::free(r, v.map(|x| x * scale));
            return;
        }
        let (r, v) = (sub(r, of(by.r)), sub(v, of(by.v)));
        self.words = Self::free(r, v.map(|x| x * scale));
        self.tag = self.tag & KEPT | 1;
    }

    fn changed<T: Num>(&self, d: &Change<T>) -> Self {
        let [al, h, k, p, q, l] = self.words;
        let to = |x: u32, d: T, unit: f64| x.wrapping_add(rounded((d * T::of(unit)).wide()) as u32);
        Self {
            words: [
                to(al, d.al, AL),
                to(h, d.h, HK),
                to(k, d.k, HK),
                to(p, d.p, HK),
                to(q, d.q, HK),
                to(l, d.l, TURN / TAU),
            ],
            tag: self.tag & KEPT | OWED,
        }
    }

    /// Along the orbit: one addition.
    fn along<T: Num>(&mut self, dt: T) {
        let al = T::of(self.words[0] as f64) * T::of(1.0 / AL);
        let turns = dt * T::of(1.0 / TAU) * al * al.root();
        self.words[5] = self.words[5].wrapping_add((turns * T::of(TURN)).wide() as u32);
    }
}

/// The same steps in f64 from place to place: what the method gives without
/// rounding.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    base: usize,
    p: V<f64>,
    q: V<f64>,
    owed: bool,
    pub lost: bool,
    /// It has been near a planet or star.
    pub met: bool,
}

impl Control {
    pub fn new(r: Vec3, v: Vec3) -> Self {
        Self {
            base: 0,
            p: of(r),
            q: of(v),
            owed: false,
            lost: false,
            met: false,
        }
    }

    pub fn step(&mut self, before: f64, now: &Moment<f64>, next: &Moment<f64>) {
        if self.lost {
            return;
        }
        let owed = if self.owed { before } else { 0.0 };
        match step_free(self.base, self.p, self.q, owed, now, next, now.dt) {
            Next::Sun(r, v) => match about(r, v, now.dt) {
                Some(e) => (self.base, self.p, self.q, self.owed) = (0, e.s, e.w, true),
                None => self.lost = true,
            },
            Next::Body(j, s, w) => {
                (self.base, self.p, self.q, self.owed) = (j + 1, s, w, false);
                self.met = true;
            }
            Next::Lost => self.lost = true,
        }
    }

    /// Before the bodies are changed: [`Asteroid::settle`].
    pub fn settle(&mut self, before: f64, now: &Moment<f64>, slots: &[Option<usize>]) {
        let (r, v) = self.state(before, now);
        match self.base.checked_sub(1).and_then(|j| slots[j]) {
            // Such a step owes nothing.
            Some(to) => self.base = to + 1,
            None => (self.base, self.p, self.q) = (0, of(r), of(v)),
        }
        self.owed = false;
    }

    /// [`Asteroid::push`].
    pub fn push(&mut self, by: &Push) {
        if self.base == 0 {
            self.p = sub(self.p, of(by.r));
            self.q = sub(self.q, of(by.v));
        }
        self.q = self.q.map(|x| x * by.scale);
    }

    /// Where it is `tau` into the step from `now`, for a picture. `shown`: where
    /// the bodies are then.
    pub fn place(&self, before: f64, now: &Moment<f64>, tau: f64, shown: &[Moon]) -> Option<Vec3> {
        if self.lost {
            return None;
        }
        let owed = if self.owed { before } else { 0.0 };
        match step_free(self.base, self.p, self.q, owed, now, now, tau) {
            Next::Sun(r, v) => about(r, v, tau).map(|e| wide(e.s)),
            Next::Body(j, s, _) => shown.get(j).map(|m| m.r + wide(s)),
            Next::Lost => None,
        }
    }

    pub fn state(&self, before: f64, now: &Moment<f64>) -> (Vec3, Vec3) {
        let (r, v) = match self.base.checked_sub(1) {
            Some(j) => (
                add(self.p, now.bodies[j].r, 1.0),
                add(self.q, now.bodies[j].v, 1.0),
            ),
            None => (self.p, self.q),
        };
        let due = if self.owed { before } else { 0.0 };
        (wide(r), wide(add(v, now.pulls(r), 0.5 * due)))
    }
}

// ---------------------------------------------------------------- where they start

/// What an asteroid of [`made_up`] is.
pub const MAIN: u8 = 0;
pub const HILDA: u8 = 1;
pub const TROJAN: u8 = 2;
/// A real one: `crate::known`.
pub const KNOWN: u8 = 3;

/// A part of a made-up belt: place, speed and kind of `n` asteroids. Every
/// `block` is another part, always the same. `jupiter`: its mean longitude.
///
/// Made up in the likeness of the real one: the gaps, the ovals, the tilts, the
/// Hildas (3%) and Jupiter's Trojans (7%) are put in by hand from published
/// ranges, and the last two are some 7 times too many, so that they show.
///
/// Every platform makes the same bits: only `+ - * /`, `sqrt` and [`detmath`].
pub fn made_up(block: u64, n: usize, jupiter: f64) -> Vec<(Vec3, Vec3, u8)> {
    let mut g = Rng::new(block.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x6265_6c74);
    let rayleigh = |g: &mut Rng, s: f64| s * (-2.0 * detmath::ln(g.uniform_open0())).sqrt();
    let dense = |a: f64| {
        let gap = |at: f64, wide: f64, deep: f64| {
            let x = (a - at) / wide;
            1.0 - deep * detmath::exp(-(x * x))
        };
        let base = match a {
            a if a < 2.5 => 0.75,
            a if a < 3.27 => 1.0,
            _ => 0.05,
        };
        let edge = ((a - 2.12) / 0.06).clamp(0.0, 1.0);
        let inner = gap(2.5, 0.022, 0.97) * gap(2.825, 0.018, 0.9);
        base * edge * inner * gap(2.956, 0.014, 0.75) * gap(3.276, 0.035, 0.95)
    };
    let one = |_| {
        let what = g.uniform();
        let turn = |g: &mut Rng| g.range(0.0, TAU);
        let (kind, a, e, angles) = if what < 0.9 {
            let a = loop {
                let a = g.range(2.05, 3.45);
                if g.uniform() < dense(a) {
                    break a;
                }
            };
            let e = rayleigh(&mut g, 0.1).min(0.3);
            let tilt = rayleigh(&mut g, 0.12).min(0.6);
            let [x, y, z] = [turn(&mut g), turn(&mut g), turn(&mut g)];
            (MAIN, a, e, [tilt, x, y, z])
        } else if what < 0.93 {
            // Three rounds to Jupiter's two, and farthest out never near it:
            // 3 λ' - 2 λ - ϖ swings about 0.
            let e = 0.08 + 0.17 * g.uniform();
            let tilt = rayleigh(&mut g, 0.09).min(0.6);
            let (node, peri) = (turn(&mut g), turn(&mut g));
            let swing = 0.45 * (g.uniform() + g.uniform() - 1.0);
            let half = if g.uniform() < 0.5 { TAU / 2.0 } else { 0.0 };
            let mean = (3.0 * jupiter - peri + swing) / 2.0 + half;
            let a = 3.965 + 0.02 * (g.uniform() - 0.5);
            (HILDA, a, e, [tilt, node, peri, mean])
        } else {
            let side = if g.uniform() < 0.6 { 1.0 } else { -1.0 };
            let swing = 0.2 * (g.uniform() + g.uniform() + g.uniform() - 1.5);
            let mean = jupiter + side * (TAU / 6.0 + swing + 0.1 * g.uniform());
            let e = rayleigh(&mut g, 0.045).min(0.2);
            let tilt = rayleigh(&mut g, 0.17).min(0.6);
            let a = 5.2029 + 0.08 * (g.uniform() - 0.5);
            (TROJAN, a, e, [tilt, turn(&mut g), turn(&mut g), mean])
        };
        let (r, v) = ellipse(1.0, a / AU, e, angles);
        (r, v, kind)
    };
    (0..n).map(one).collect()
}

/// Asteroids around the gaps at 3:1, 5:2, 7:3 and 2:1, in turn, each within
/// `wide` au of one: size of the orbit in au, place and speed. For long runs.
pub fn around_gaps(n: usize, wide: f64, seed: u64) -> Vec<(f64, Vec3, Vec3)> {
    let mut g = Rng::new(seed);
    let one = |i: usize| {
        let e = g.range(0.0, 0.1);
        let tilt = (0.1 * (-2.0 * g.uniform_open0().ln()).sqrt()).min(1.0);
        let a = gap([3.0, 2.5, 7.0 / 3.0, 2.0][i % 4]) + g.range(-wide, wide);
        let turn = [0; 3].map(|_| g.range(0.0, TAU));
        let (r, v) = ellipse(1.0, a / AU, e, [tilt, turn[0], turn[1], turn[2]]);
        (a, r, v)
    };
    (0..n).map(one).collect()
}

/// Where something goes round `ratio` times while Jupiter goes round once, in au.
pub fn gap(ratio: f64) -> f64 {
    AU * ratio.powf(-2.0 / 3.0)
}

/// Place and speed on an ellipse about a mass `mu`. Angles in radians: tilt,
/// ascending node, longitude of the closest point, mean longitude.
pub fn ellipse(mu: f64, a: f64, e: f64, [tilt, node, peri, mean]: [f64; 4]) -> (Vec3, Vec3) {
    let m = mean - peri;
    let mut x = m + e * detmath::sin_cos(m).0;
    for _ in 0..60 {
        let (s, c) = detmath::sin_cos(x);
        let by = (x - e * s - m) / (1.0 - e * c);
        x -= by;
        if by.abs() < 1e-15 * (1.0 + x.abs()) {
            break;
        }
    }
    let (sx, cx) = detmath::sin_cos(x);
    let (b, n) = ((1.0 - e * e).sqrt(), (mu / (a * a * a)).sqrt());
    let rate = n / (1.0 - e * cx);
    let [peri, tilt, node] = [peri - node, tilt, node].map(detmath::sin_cos);
    let turn = |x: f64, y: f64| {
        let (s, c) = peri;
        let (x, y) = (c * x - s * y, s * x + c * y);
        let (y, z) = (y * tilt.1, y * tilt.0);
        let (s, c) = node;
        Vec3::new(c * x - s * y, s * x + c * y, z)
    };
    (
        turn(a * (cx - e), a * b * sx),
        turn(-a * sx * rate, a * b * cx * rate),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any(g: &mut Rng, e: f64, tilt: f64) -> (Vec3, Vec3) {
        let angles = [0; 3].map(|_| g.range(0.0, TAU));
        let a = g.range(0.35, 1.4);
        let (e, tilt) = (g.range(0.0, e), g.range(0.0, tilt));
        ellipse(1.0, a, e, [tilt, angles[0], angles[1], angles[2]])
    }

    /// A push of up to `size` in each direction.
    fn push(g: &mut Rng, size: f64) -> Vec3 {
        let mut one = || g.range(-size, size);
        Vec3::new(one(), one(), one())
    }

    fn apart(a: Vec3, b: Vec3) -> f64 {
        (a - b).norm()
    }

    fn narrow<T: Num>(o: &Orbit<f64>) -> Orbit<T> {
        let c = T::of;
        Orbit {
            al: c(o.al),
            h: c(o.h),
            k: c(o.k),
            p: c(o.p),
            q: c(o.q),
        }
    }

    /// From place to orbit and back, for all orbits that are stored.
    #[test]
    fn an_orbit_says_where_it_is() {
        let mut g = Rng::new(3);
        let (mut most, mut single, mut rounds) = (0.0f64, 0.0f64, 0);
        for _ in 0..100_000 {
            let (r, v) = any(&mut g, 0.94, 1.9);
            let (o, l) = Orbit::<f64>::new(of(r), of(v)).unwrap();
            let (s, _) = o.spot(l.sin_cos());
            let off = apart(wide(s.place()), r) + apart(wide(s.speed()), v) / v.norm();
            most = most.max(off);
            let (t, n) = narrow::<f32>(&o).spot((l.sin() as f32, l.cos() as f32));
            rounds = rounds.max(n);
            single = single.max(apart(wide(t.place()), r));
        }
        println!("off by {most:.1e} at most; in f32 by {single:.1e}, after {rounds} rounds");
        assert!(most < 1e-10 && single < 1e-5 && rounds <= 4);
    }

    /// A pull changes the stored orbit into the one through the same place with
    /// the new speed: exactly, however large it is and wherever it points.
    #[test]
    fn a_pull_is_exact() {
        let mut g = Rng::new(4);
        let (mut most, mut taken) = (0.0f64, 0);
        for i in 0..200_000 {
            let (r, v) = any(&mut g, 0.9, 1.2);
            let size = 10f64.powf(g.range(-7.0, -0.3));
            let dv = push(&mut g, size);
            let (o, l) = Orbit::<f64>::new(of(r), of(v)).unwrap();
            let (s, _) = o.spot(l.sin_cos());
            let Some(d) = kick(&o, &s, of(dv)) else {
                continue;
            };
            let to = Orbit {
                al: o.al + d.al,
                h: o.h + d.h,
                k: o.k + d.k,
                p: o.p + d.p,
                q: o.q + d.q,
            };
            if !to.fits() {
                continue;
            }
            taken += 1;
            let (t, _) = to.spot((l + d.l).sin_cos());
            let off = apart(wide(t.place()), r) + apart(wide(t.speed()), v + dv);
            assert!(off < 1e-9, "{i}: {off:e} after {size:e}");
            most = most.max(off);
        }
        println!("{taken} pulls, off by {most:.1e} at most");
        assert!(taken > 150_000);
    }

    /// The same in f32: the change is good to a few parts in a million of
    /// itself, and leans neither way.
    #[test]
    fn a_small_pull_keeps_its_digits() {
        const SIZE: f64 = 1e-4;
        const N: usize = 200_000;
        fn run<T: Num>(name: &str) -> [f64; 2] {
            let mut g = Rng::new(5);
            let (mut worst, mut lean) = (vec![], [0.0; 6]);
            for _ in 0..N {
                let (r, v) = any(&mut g, 0.3, 0.4);
                let (o, l) = Orbit::<f64>::new(of(r), of(v)).unwrap();
                let l = (l.rem_euclid(TAU) / TAU * TURN) as u32;
                let dv = push(&mut g, SIZE);
                let (s, _) = o.spot(of_turn(l));
                let want = kick(&o, &s, of(dv)).unwrap();
                let o = narrow::<T>(&o);
                let (s, _) = o.spot(of_turn(l));
                let got = kick(&o, &s, of(dv)).unwrap();
                let want = [want.al, want.h, want.k, want.p, want.q, want.l];
                let got = [got.al, got.h, got.k, got.p, got.q, got.l].map(|x| x.wide());
                let off: Vec<f64> = (0..6).map(|i| (got[i] - want[i]) / SIZE).collect();
                for i in 0..6 {
                    lean[i] += off[i] / N as f64;
                }
                worst.push(off.iter().fold(0.0, |a: f64, b| a.max(b.abs())));
            }
            worst.sort_by(f64::total_cmp);
            let lean = lean.into_iter().fold(0.0, |a: f64, b| a.max(b.abs()));
            let [half, most] = [0.5, 0.999].map(|x| worst[(x * (N - 1) as f64) as usize]);
            println!("{name}: off by {half:.1e} (half), {most:.1e} (99.9%), leans by {lean:.1e}");
            [most, lean]
        }
        for x in [run::<f32>("f32"), run::<Card>("card")] {
            assert!(x[0] < 2e-5 && x[1] < 5e-8, "{x:?}");
        }
    }

    /// Steps about a body in space, against the library and against themselves.
    #[test]
    fn about_a_body() {
        let mut g = Rng::new(6);
        let mut off = [vec![], vec![], vec![]];
        for _ in 0..200_000 {
            let r = push(&mut g, 1.0);
            let fall = (2.0 / r.norm()).sqrt();
            let size = fall * g.range(0.0, 1.6);
            let v = push(&mut g, size);
            let h = g.range(0.0, 0.6);
            let one = about::<f64>(of(r), of(v), h).unwrap();
            let part = about::<f64>(of(r), of(v), 0.3 * h).unwrap();
            let two = about(part.s, part.w, 0.7 * h).unwrap();
            off[0].push(apart(wide(one.s), wide(two.s)));
            let single = about::<f32>(of(r), of(v), h as f32).unwrap();
            off[1].push(apart(wide(one.s), wide(single.s)));
            if let Ok((s, _, _)) = crate::kepler::kepler_drift(1.0, r, v, h) {
                off[2].push(apart(wide(one.s), s));
            }
        }
        let limits = [1e-10, 1e-4, 1e-10];
        for ((o, what), limit) in off
            .iter_mut()
            .zip(["in two parts", "f32", "library"])
            .zip(limits)
        {
            o.sort_by(f64::total_cmp);
            let p = |x: f64| o[(x * (o.len() - 1) as f64) as usize];
            let n = o.len();
            println!("{what}: {n}, off by {:.1e}, 99.9% {:.1e}", p(0.5), p(0.999));
            assert!(n > 40_000 && p(0.999) < limit);
        }
        // Straight in and out again, and at rest.
        for v in [Vec3::new(-1.0, 0.0, 0.0), Vec3::ZERO] {
            let e = about::<f32>([0.3, 0.0, 0.0], of(v), 0.4).unwrap();
            assert!(e.s[1].abs() + e.s[2].abs() < 1e-3, "{e:?}");
        }
    }

    /// f32 where a product and the sum behind it are rounded once, as a driver may
    /// do or not do: nothing that CubeCL or naga writes forbids either.
    #[derive(Clone, Copy, Debug)]
    struct Fused {
        v: f32,
        /// The product before it was rounded, or the value.
        exact: f64,
    }

    fn fused(v: f32) -> Fused {
        Fused { v, exact: v as f64 }
    }

    impl PartialEq for Fused {
        fn eq(&self, o: &Self) -> bool {
            self.v == o.v
        }
    }
    impl PartialOrd for Fused {
        fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
            self.v.partial_cmp(&o.v)
        }
    }
    impl Add for Fused {
        type Output = Self;
        fn add(self, o: Self) -> Self {
            // One product is kept whole, not two.
            let first = self.exact != self.v as f64;
            let sum = match first {
                true => self.exact + o.v as f64,
                false => self.v as f64 + o.exact,
            };
            fused(sum as f32)
        }
    }
    impl Sub for Fused {
        type Output = Self;
        fn sub(self, o: Self) -> Self {
            self + -o
        }
    }
    impl Mul for Fused {
        type Output = Self;
        fn mul(self, o: Self) -> Self {
            let exact = self.v as f64 * o.v as f64;
            let v = exact as f32;
            Self { v, exact }
        }
    }
    impl Div for Fused {
        type Output = Self;
        fn div(self, o: Self) -> Self {
            fused(self.v / o.v)
        }
    }
    impl Neg for Fused {
        type Output = Self;
        fn neg(self) -> Self {
            Self {
                v: -self.v,
                exact: -self.exact,
            }
        }
    }
    impl Num for Fused {
        const DONE: f64 = 1e-4;
        fn of(x: f64) -> Self {
            fused(x as f32)
        }
        fn wide(self) -> f64 {
            self.v as f64
        }
        fn root(self) -> Self {
            fused(self.v.sqrt())
        }
        fn small(self) -> (Self, Self) {
            sine_and_cosine(self)
        }
    }

    /// Whole numbers do not contain how a card rounds: whether products are fused
    /// with sums shows in what is stored after a single step. So the same bits on
    /// replay rest on a driver that does the same thing every time (ADR-052).
    #[test]
    fn fusing_shows_in_what_is_stored() {
        let star = Moon {
            id: 9,
            gm: 0.5,
            r: Vec3::new(-0.9, -0.6, 0.2),
            v: Vec3::new(1.1, 0.33, -0.33),
        };
        let mut shares = vec![];
        for (name, list) in [
            ("at home", crate::belt_run::planets()),
            (
                "a star about",
                [crate::belt_run::planets(), vec![star]].concat(),
            ),
        ] {
            let mut h = Heavies::new(list);
            let begin = Moment::<f64>::new(h.dt(), &h.moons.list);
            let mut all: Vec<Asteroid> = made_up(5, 50_000, 0.6)
                .into_iter()
                .map(|(r, v, _)| Asteroid::new(r, v, &begin))
                .collect();
            let path = h.follow(41);
            let at: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
            for k in 0..40 {
                let before = at[k.max(1) - 1].dt;
                all.iter_mut()
                    .for_each(|a| a.step(before, &at[k], &at[k + 1]));
            }
            let [now, next] = [40, 41].map(|k: usize| Moment::<Fused>::new(path[k].0, &path[k].1));
            // (how many, how many that differ), on orbits and as place and speed.
            let mut count = [[0usize; 2]; 2];
            for a in &all {
                let (mut one, mut other) = (*a, *a);
                one.step(at[39].dt, &at[40], &at[41]);
                other.step(Fused::of(path[39].0), &now, &next);
                let free = !one.in_orbit() as usize;
                count[free][0] += 1;
                count[free][1] += (one != other) as usize;
            }
            let [orbits, free] = count.map(|[n, d]| d as f64 / n.max(1) as f64);
            println!(
                "{name}: {:.1}% of {} orbits and {:.1}% of {} places and speeds differ",
                100.0 * orbits,
                count[0][0],
                100.0 * free,
                count[1][0],
            );
            shares.push((orbits, free));
        }
        assert!(shares[0].0 > 0.005 && shares[1].0 > 0.3 && shares[1].1 > 0.8);
    }

    /// With Jupiter in the belt and a star that passes, asteroids go through all
    /// forms, and none is lost.
    #[test]
    fn none_is_lost() {
        let mut g = Rng::new(7);
        let (r, v) = ellipse(1.0 + JUPITER, 0.7, 0.3, [0.02, 1.0, 0.0, 3.0]);
        let gm = JUPITER;
        let star = Moon {
            id: 1,
            gm: 0.5,
            r: Vec3::new(-3.0, -2.1, 1.0),
            v: Vec3::new(1.1, 0.33, -0.33),
        };
        let mut h = Heavies::new(vec![Moon { id: 0, gm, r, v }, star]);
        let path = h.follow(1300);
        let start = Moment::<f64>::new(path[0].0, &path[0].1);
        let at: Vec<Moment<f32>> = path.iter().map(|(d, m)| Moment::new(*d, m)).collect();
        let mut forms = [0; 3];
        for _ in 0..500 {
            let (r, v) = any(&mut g, 0.3, 0.2);
            let mut a = Asteroid::new(r, v, &start);
            for k in 0..1300 {
                let before = at[k.max(1) - 1].dt;
                a.step(before, &at[k], &at[k + 1]);
                forms[(a.tag & FORM).min(2) as usize] += 1;
                assert!(!a.lost());
            }
        }
        println!("on orbits, free, about a body: {forms:?}");
        assert!(forms.iter().all(|&n| n > 1000));
    }
}
