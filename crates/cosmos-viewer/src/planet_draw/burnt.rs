//! A world after an impact that melts it (research/notes/broken-look.md): how hot it glows,
//! how long, and what comes after. The shader's part is `molten.rs` of `cosmos-crash`.

/// The clouds of rock that hide such a world glow as hot as this, and so many watts leave
/// each square metre of them (Sleep, Zahnle and Neuhoff 2001).
pub const KELVIN: f64 = 2300.0;
const FLOW: f64 = 1.6e6;
/// Hours after the hit in which debris that falls back closes over the whole world. On the
/// ways that it flies, half round the Earth takes 0.7 hours at the least and longer for most
/// of it. Where it lies before that the pieces say.
const CLOSES: (f64, f64) = (0.05, 3.8);
/// The light around it reaches so many of its radii beyond its edge, as in `molten.rs`.
pub const HALO: f64 = 0.35;
/// The clouds rain out in this part of the time that they glowed.
const ENDS: f64 = 0.2;
/// Years that steam stays over a world that had water.
const STEAM: f64 = 2e6;
const YEAR: f64 = 365.25 * 86_400.0;

/// Dimmer than this nobody sees rock glow, by night or by day (research/notes/ice-look.md).
const DARK: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burnt {
    /// How hot it glows.
    pub kelvin: f64,
    /// How much of it the clouds hide, and days since the hit.
    pub hidden: f64,
    pub days: f64,
    /// How much of the clouds has given way to a crust, how much of that steam hides, and how
    /// much of its cracks glows.
    pub crust: f64,
    pub steam: f64,
    pub embers: f64,
}

fn step(a: f64, b: f64, x: f64) -> f64 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How long a world of `km` radius glows this hot that took up so many joules.
pub fn years(joules: f64, km: f64, kelvin: f64) -> f64 {
    let ground = 4.0 * std::f64::consts::PI * (km * 1e3).powi(2);
    joules / (ground * FLOW * (kelvin / KELVIN).powi(4)) / YEAR
}

/// How hot rock is after a hit at so many km/s, once nothing presses on it: 470 K after 3 and
/// 1,175 K after 6 by our tables. No hotter than its own vapour lets one see, and 0 if it is
/// too dark to be seen.
pub fn heat(km_s: f64) -> f64 {
    let own = 235.0 + 26.1 * km_s * km_s;
    if own < DARK { 0.0 } else { own.min(KELVIN) }
}

/// How much of it is hidden so many `hours` after the hit.
pub fn hidden(hours: f64) -> f64 {
    step(CLOSES.0, CLOSES.1, hours)
}

impl Burnt {
    /// So many `days` after a hit whose heat lasts `years`. `wet`: it had seas or thick air.
    pub fn after(days: f64, years: f64, kelvin: f64, wet: bool) -> Self {
        let now = days / 365.25;
        let crust = step(years, years * (1.0 + ENDS), now);
        let steam = 1.0 - step(STEAM, 1.5 * STEAM, now);
        Self {
            kelvin,
            hidden: hidden(days * 24.0),
            days,
            crust,
            steam: if wet { steam * crust } else { 0.0 },
            embers: (-(now - years).max(0.0) / years.max(1e-9)).exp(),
        }
    }

    /// A moon with ice on top: what fell back buries the old ground for good, and nothing
    /// glows. White and plain, as steam over a crust is drawn.
    pub fn buried(days: f64) -> Self {
        Self {
            kelvin: 0.0,
            hidden: hidden(days * 24.0),
            days,
            crust: 1.0,
            steam: 1.0,
            embers: 0.0,
        }
    }

    /// Words for the shader: `burnt` and `later`.
    pub fn words(&self) -> [f32; 8] {
        let all = [
            1e-3 * self.kelvin,
            self.hidden,
            self.days,
            self.crust,
            self.steam,
            self.embers,
            0.0,
            0.0,
        ];
        all.map(|x| x as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Point 4 of the note.
    #[test]
    fn it_glows_as_long_as_was_published() {
        let moon_forming = years(4e31, 6371.0, KELVIN);
        let ours = years(3.7e30, 6371.0, KELVIN);
        println!("{moon_forming:.0} and {ours:.0} years");
        assert!((moon_forming / 1500.0 - 1.0).abs() < 0.1);
        assert!((ours / 145.0 - 1.0).abs() < 0.1);
    }

    /// Our Moon falls onto the Earth at 10 km/s, one asteroid of 300 km onto another at 0.3.
    #[test]
    fn only_what_was_hot_glows() {
        assert_eq!(heat(9.9), KELVIN);
        assert_eq!(heat(0.3), 0.0);
        assert!((heat(6.0) - 1175.0).abs() < 5.0);
        // A cooler one takes longer for the same heat.
        assert!(years(1e29, 3000.0, 1175.0) > 14.0 * years(1e29, 3000.0, KELVIN));
        let ice = Burnt::buried(1.0);
        assert_eq!((ice.hidden, ice.crust, ice.embers), (1.0, 1.0, 0.0));
    }

    #[test]
    fn it_closes_and_ends() {
        let at = |days| Burnt::after(days, 100.0, KELVIN, true);
        assert_eq!(at(0.0).hidden, 0.0);
        assert_eq!((at(1.0).hidden, at(1.0).crust), (1.0, 0.0));
        let late = at(200.0 * 365.25);
        assert_eq!((late.crust, late.steam), (1.0, 1.0));
        assert!(late.embers < 0.4);
        assert_eq!(
            Burnt::after(200.0 * 365.25, 100.0, KELVIN, false).steam,
            0.0
        );
    }
}
