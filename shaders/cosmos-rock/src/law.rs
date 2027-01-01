//! What a material does at a density and a heat: pressure, speed of sound, temperature, and
//! how much of it is melted and boiled. Read from a small table that `crates/cosmos-rock`
//! makes. The shaders and the host both include this file, the host in f32 and in f64
//! (research/notes/true-rock.md).
//!
//! **The table.** A column belongs to a density. Up a column the heat grows, and where the
//! material changes its nature on the way, the column has a mark: it begins to melt, all of
//! it is melted, the last vapour or the last drop is gone. Three marks cut a column into four
//! stretches, and each stretch has the same number of rows in all columns. So the lines on
//! which the pressure has a kink run along rows of the table, never through a cell, and
//! interpolation does not smear them.
//!
//! Marks and rows count from the coldest heat of a density, which is a smooth curve of its
//! own: cold rock that is pressed together has much heat and is cold all the same. The rows
//! hold only what the pressure is above the one that belongs to that curve, rho^2 du/drho. So
//! cold matter that is pressed and let go stays cold.
//!
//! In fours of numbers: 6 for the head, the buckets (4 in one), 2 for each column (density,
//! coldest heat, how that grows with the density, first mark; second mark, third mark, begins
//! to melt, all is melted), then the rows of each column: pressure, speed of sound,
//! temperature, share of vapour. Vapour over solid or melt has a pressure that grows by powers
//! of ten up a column. For matter thinner than the solid or the melt, those two stretches (the
//! first and the third) hold its eighth root. Where the columns of one kind end and the next
//! begin, there are two for the same density.
//!
//! SI units: kg/m^3, J/kg, Pa, m/s, K.

#[allow(unused_imports)]
use super::{Float, Four, R, Table, four, split};

/// What is found.
#[derive(Clone, Copy)]
pub struct Look {
    pub pressure: R,
    pub sound: R,
    pub kelvin: R,
    /// Which share of what is not vapour is melted.
    pub melt: R,
    /// Which share of all is vapour. What is hotter than the critical point counts as vapour
    /// if it is thinner than there, else as liquid.
    pub vapour: R,
}

/// Where a density and a heat lie: the first of the rows below in both columns, how far
/// along between the columns and between the rows, and the two marks for melting.
#[derive(Clone, Copy)]
pub struct Cell {
    pub left: u32,
    pub right: u32,
    pub across: R,
    pub up: R,
    /// The same as `up`, for the temperature.
    pub warm: R,
    pub melt: R,
    /// The density within the table, and how many times hotter it is than the table's end.
    pub rho: R,
    pub over: R,
    /// The coldest heat there, and the third mark above it.
    pub cold: R,
    pub hot: R,
    /// The pressure of the coldest there.
    pub stiff: R,
    /// Whether the rows hold the eighth root of the pressure.
    pub root: bool,
}

/// Fours before the buckets.
pub const HEAD: u32 = 6;
/// Buckets in an octave of density.
pub const FINE: R = 16.0;

#[inline]
fn mix(a: R, b: R, f: R) -> R {
    a + (b - a) * f
}

/// The column at or below a density.
#[inline]
fn column(t: &Table, rho: R) -> u32 {
    let h = four(t, 0);
    let (e, m) = split(rho);
    let b = (e + m) * FINE - h.x;
    let b = b.max(0.0).min(h.y - 1.0) as u32;
    let q = four(t, HEAD + b / 4);
    let first = match b % 4 {
        0 => q.x,
        1 => q.y,
        2 => q.z,
        _ => q.w,
    };
    let mut c = first as u32;
    let last = h.z as u32 - 2;
    let start = four(t, 1).z as u32;
    // The table is made so that this is enough.
    let mut k = 0;
    while k < 4 {
        if c < last && four(t, start + 2 * (c + 1)).x <= rho {
            c += 1;
        }
        k += 1;
    }
    c
}

#[allow(clippy::manual_clamp)]
pub fn cell(t: &Table, rho: R, u: R) -> Cell {
    let (h0, h1) = (four(t, 0), four(t, 1));
    let (rows, h3, h4) = (four(t, 2), four(t, 3), four(t, 4));
    let rho = rho.max(h1.x).min(h1.y);
    let c = column(t, rho);
    let at = h1.z as u32 + 2 * c;
    let (a, b, a2, b2) = (
        four(t, at),
        four(t, at + 2),
        four(t, at + 1),
        four(t, at + 3),
    );
    let wide = b.x - a.x;
    let f = (rho - a.x) / wide;
    let g = 1.0 - f;
    let cold = (a.y * (1.0 + 2.0 * f) + a.z * wide * f) * g * g
        + (b.y * (1.0 + 2.0 * g) - b.z * wide * g) * f * f;
    let grows =
        (b.y - a.y) / wide * 6.0 * f * g + a.z * g * (1.0 - 3.0 * f) + b.z * f * (1.0 - 3.0 * g);
    let one = mix(a.w, b.w, f);
    let two = mix(a2.x, b2.x, f);
    let three = mix(a2.y, b2.y, f);
    let (begins, ends) = (mix(a2.z, b2.z, f), mix(a2.w, b2.w, f));
    // The heat above the coldest.
    let u = (u - cold).max(0.0);
    // The stretch, and how far up in it, in rows.
    let (from, many, s);
    let mut low = false;
    let mut from_cold = 1.0;
    let mut root = false;
    let mut over = 1.0;
    if u >= three {
        // Rows for ever larger steps, `h4.y` in an octave.
        let (e, m) = split(1.0 + (u - three) / h4.x);
        many = rows.w;
        s = ((e + m) * h4.y).min(many);
        over = (u / (three + h3.w)).max(1.0);
        from = rows.x + rows.y + rows.z + 3.0;
    } else if u >= two {
        let (e, m) = split(1.0 + (u - two) / (three - two) * h4.z);
        many = rows.z;
        s = (e + m) * h4.w;
        from = rows.x + rows.y + 2.0;
        root = rho < h0.w;
    } else if u >= one {
        many = rows.y;
        s = ((u - one) / (two - one)).sqrt().sqrt() * many;
        from = rows.x + 1.0;
        low = true;
        from_cold = 1.0 - (one / two).sqrt().sqrt();
    } else {
        many = rows.x;
        // Solid that nothing presses is as warm as its heat says, whatever its density.
        let h5 = four(t, 5);
        let full = if rho < h5.y { one } else { h5.z };
        s = (u / full).sqrt().sqrt() * many;
        from = 0.0;
        low = true;
        root = rho < h3.z;
    }
    let k = s.floor().min(many - 1.0).max(0.0);
    // The heat of cold matter grows with the fourth power of the temperature, so that of the
    // rows does with the fourth power of their number.
    let mut up = s - k;
    let mut warm = up;
    if low {
        let (a, b) = (k * k, (k + 1.0) * (k + 1.0));
        up = (s * s * s * s - a * a) / (b * b - a * a);
        // The pressure goes straight with the heat. The temperature does so only when the
        // matter is warm, and goes with the rows when it is cold.
        warm = up + (warm - up) * (1.0 - s / many) * from_cold;
    }
    let high = rows.x + rows.y + rows.z + rows.w + 4.0;
    let left = h1.w as u32 + c * high as u32 + (from + k) as u32;
    Cell {
        left,
        right: left + high as u32,
        across: f,
        up: up.max(0.0).min(1.0),
        warm: warm.max(0.0).min(1.0),
        melt: ((u - begins) / (ends - begins).max(1.0)).max(0.0).min(1.0),
        rho,
        over,
        cold,
        hot: three,
        stiff: rho * rho * grows,
        root,
    }
}

/// The heat at which matter of this density begins to melt.
pub fn begins(t: &Table, rho: R) -> R {
    let c = cell(t, rho, 0.0);
    let at = four(t, 1).z as u32 + 2 * column(t, c.rho);
    c.cold + mix(four(t, at + 1).z, four(t, at + 3).z, c.across)
}

/// Everything that the table knows about a density and a heat.
pub fn look(t: &Table, rho: R, u: R) -> Look {
    let c = cell(t, rho, u);
    let (a, b) = (four(t, c.left), four(t, c.left + 1));
    let (d, e) = (four(t, c.right), four(t, c.right + 1));
    // First between the columns, along the rows, then up.
    let (f, g) = (c.across, c.up);
    let mut pressure = mix(mix(a.x, d.x, f), mix(b.x, e.x, f), g);
    if c.root {
        let two = pressure * pressure;
        pressure = two * two * two * two;
    } else {
        pressure = (pressure + c.stiff).max(0.0);
    }
    let sound = mix(mix(a.y, d.y, f), mix(b.y, e.y, f), g);
    let kelvin = mix(mix(a.z, d.z, f), mix(b.z, e.z, f), c.warm);
    let vapour = mix(mix(a.w, d.w, f), mix(b.w, e.w, f), g);
    // Thinner than the table: a thin gas. Denser: about as stiff as cold matter is at its
    // edge. Hotter: the pressure of a hot gas grows with the heat.
    let far = rho.max(0.0) / c.rho;
    pressure *= if far > 1.0 {
        far * far * far.sqrt()
    } else {
        far
    };
    pressure *= c.over;
    Look {
        pressure,
        sound: sound * c.over.sqrt() * far.max(1.0),
        kelvin: kelvin * c.over,
        melt: c.melt,
        vapour,
    }
}

/// Pressure and speed of sound as the pieces of the gas kernels want them: never slower than
/// a tenth of the sound in the cold material, as with Tillotson's formula.
pub fn push(t: &Table, rho: R, u: R) -> (R, R) {
    let l = look(t, rho, u);
    (l.pressure, l.sound.max(0.1 * four(t, 3).y))
}
