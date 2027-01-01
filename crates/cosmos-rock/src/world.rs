//! Worlds at rest: a ball of layers that its own weight holds together, and in which no heat
//! goes from one place to another except where a layer begins with a temperature of its own.

use crate::table::Matter;
use std::f64::consts::PI;

pub const G: f64 = 6.674_30e-11;
pub const EARTH: f64 = 5.972_2e24;
pub const EARTH_RADIUS: f64 = 6.371e6;

/// A layer of a world: how much of the mass it is, and how hot it is where it begins, at its
/// top. `None`: as hot as the layer above it at its bottom.
#[derive(Clone, Copy)]
pub struct Layer<'a> {
    pub matter: &'a Matter,
    pub share: f64,
    pub top: Option<f64>,
}

/// A place in a world: radius, mass within, density, heat, pressure, temperature, SI units.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub r: f64,
    pub m: f64,
    pub rho: f64,
    pub u: f64,
    pub p: f64,
    pub kelvin: f64,
    pub layer: usize,
}

pub struct World {
    /// From the surface to the middle.
    pub places: Vec<Place>,
    pub radius: f64,
}

/// Density and heat along the way of matter that is pressed without heat from outside.
struct Pressed(Vec<[f64; 3]>);

impl Pressed {
    fn new(m: &Matter, kelvin: f64, p: f64, to: f64) -> Self {
        let a = m.rest_at(kelvin, p);
        let (mut rho, mut u) = (a.rho, a.u);
        let mut all = vec![[a.p, rho, u]];
        let (_, dense) = m.range();
        while all[all.len() - 1][0] < to && rho < dense {
            let h = 5e-4;
            let rate = |x: f64, u: f64| m.pressure(x, u) / x;
            let at = |f: f64| rho * (f * h).exp();
            let k1 = rate(rho, u);
            let k2 = rate(at(0.5), u + 0.5 * h * k1);
            let k3 = rate(at(0.5), u + 0.5 * h * k2);
            let k4 = rate(at(1.0), u + h * k3);
            u += h / 6.0 * (k1 + 2.0 * (k2 + k3) + k4);
            rho = at(1.0);
            let p = m.pressure(rho, u);
            if p > all[all.len() - 1][0] {
                all.push([p, rho, u]);
            }
        }
        Self(all)
    }

    fn at(&self, p: f64) -> (f64, f64) {
        let k = self
            .0
            .partition_point(|t| t[0] < p)
            .clamp(1, self.0.len() - 1);
        let (a, b) = (self.0[k - 1], self.0[k]);
        let f = ((p - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0);
        (a[1] + (b[1] - a[1]) * f, a[2] + (b[2] - a[2]) * f)
    }
}

impl World {
    /// `layers` from the outside in. `air` presses on the surface.
    pub fn new(mass: f64, layers: &[Layer], air: f64) -> Self {
        let (mut low, mut high) = (0.2, 6.0);
        let size = EARTH_RADIUS * (mass / EARTH).cbrt();
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            // Too small a ball has mass left when it comes to the middle.
            if inwards(mass, layers, air, mid * size).1 {
                low = mid;
            } else {
                high = mid;
            }
        }
        let radius = high * size;
        Self {
            places: inwards(mass, layers, air, radius).0,
            radius,
        }
    }

    pub fn middle(&self) -> &Place {
        &self.places[self.places.len() - 1]
    }

    /// The outer edge of a layer.
    pub fn edge(&self, layer: usize) -> &Place {
        let own = self.places.iter().find(|p| p.layer == layer);
        own.unwrap_or(self.middle())
    }
}

/// From the surface in, and whether mass is left over in the middle.
fn inwards(mass: f64, layers: &[Layer], air: f64, radius: f64) -> (Vec<Place>, bool) {
    let mut all: Vec<Place> = vec![];
    let (mut r, mut m, mut p) = (radius, mass, air);
    let mut below = mass;
    let mut hot = 300.0;
    let steps = 3000.0;
    for (n, l) in layers.iter().enumerate() {
        below -= l.share * mass;
        let last = n + 1 == layers.len();
        let way = Pressed::new(l.matter, l.top.unwrap_or(hot), p, 1e14);
        while m > below.max(0.0) && r > 1e-3 * radius {
            let (rho, u) = way.at(p);
            let kelvin = l.matter.look(rho, u).kelvin;
            all.push(Place {
                r,
                m,
                rho,
                u,
                p,
                kelvin,
                layer: n,
            });
            let mut h = (radius / steps).min(0.2 * r);
            let rate = |r: f64, m: f64, p: f64| {
                let rho = way.at(p).0;
                (4.0 * PI * r * r * rho, G * m * rho / (r * r))
            };
            let left = m - below.max(0.0);
            let (a, _) = rate(r, m, p);
            if !last && a * h > left {
                h = left / a * (1.0 + 1e-9);
            }
            let (a, b) = rate(r, m, p);
            let (a, b) = rate(r - 0.5 * h, m - 0.5 * h * a, p + 0.5 * h * b);
            r -= h;
            m -= h * a;
            p += h * b;
            if !p.is_finite() || p > 1e14 {
                return (all, true);
            }
        }
        hot = all.last().map_or(hot, |a| a.kelvin);
        if m <= 0.0 {
            return (all, false);
        }
    }
    let rest = m / mass;
    (all, rest > 1e-9)
}
