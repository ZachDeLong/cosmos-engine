//! Reads the Minor Planet Center's orbit file, MPCORB.DAT, and says which of its
//! orbits are good enough to show (ADR-057). Its format:
//! <https://www.minorplanetcenter.net/iau/info/MPOrbitFormat.html>.
//!
//! The file is a download, so nothing in it is trusted: every field is a number
//! in a range or the line is refused.

use crate::belt::{AU, ellipse};
use cosmos_core::Vec3;

/// Longest line and most orbits that are read.
pub const LONGEST_LINE: usize = 400;
pub const MOST_ORBITS: usize = 1 << 23;

/// A line of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// Of a numbered one.
    pub number: Option<u32>,
    /// How bright it is, if that is known: its absolute magnitude.
    pub h: Option<f64>,
    /// The day of the elements, as a Julian date.
    pub epoch: f64,
    /// Where it is on its orbit, and the angles of the orbit, in degrees.
    pub anomaly: f64,
    pub peri: f64,
    pub node: f64,
    pub tilt: f64,
    pub oval: f64,
    /// In au.
    pub size: f64,
    /// How far it may be off along its orbit after ten years, in classes of the
    /// Minor Planet Center: 0 is best and 9 worst. `None` where it gives none.
    pub unsure: Option<u8>,
    /// The day it was last seen.
    pub seen: Option<f64>,
}

/// Upper ends of the classes 0 to 8 of `unsure`, in seconds of arc in ten years:
/// <https://www.minorplanetcenter.net/iau/info/UValue.html>. 9 has none.
const CLASSES: [f64; 9] = [
    1.0, 4.4, 19.6, 86.5, 382.0, 1692.0, 7488.0, 33_121.0, 146_502.0,
];
/// The worst class that is shown. An orbit of class 6 may be off by 2° in ten
/// years, so its size is known to half a percent. The next one would fill the
/// gaps of the belt with asteroids that are not there.
pub const WORST: u8 = 6;
/// How far one may be off along its orbit on the day it is shown, in degrees:
/// three pixels, seen from where the belt opens.
pub const FARTHEST_OFF: f64 = 1.0;

/// Why an orbit is left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Out {
    /// No class: a night or a few of an old sighting, or how oval it is was
    /// guessed.
    NoClass,
    /// Class 7 to 9: seen for some days or weeks.
    Class(u8),
    /// Last seen so long ago that it can be more than [`FARTHEST_OFF`] away.
    Lost,
}

impl Line {
    /// How far it may be off along its orbit on the day `day`, in degrees.
    pub fn off(&self, day: f64) -> Option<f64> {
        let class = CLASSES.get(self.unsure? as usize)?;
        let years = (day - self.seen?).max(0.0) / 365.25;
        Some(class / 3600.0 * years / 10.0)
    }

    /// Whether it may be shown on the day `day`.
    pub fn check(&self, day: f64) -> Result<(), Out> {
        match self.unsure {
            None => return Err(Out::NoClass),
            Some(u) if u > WORST => return Err(Out::Class(u)),
            _ => {}
        }
        match self.off(day) {
            Some(off) if off <= FARTHEST_OFF => Ok(()),
            _ => Err(Out::Lost),
        }
    }

    /// Place and speed from the Sun on the day of the elements.
    pub fn state(&self) -> (Vec3, Vec3) {
        let [tilt, node, peri, mean] = [
            self.tilt,
            self.node,
            self.node + self.peri,
            self.node + self.peri + self.anomaly,
        ]
        .map(f64::to_radians);
        ellipse(1.0, self.size / AU, self.oval, [tilt, node, peri, mean])
    }
}

/// The noon-less Julian date of a day in our calendar, at 0 h.
pub fn day_of(year: i32, month: u32, day: u32) -> Option<f64> {
    const LONG: [u32; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let long = *LONG.get(month.checked_sub(1)? as usize)? + (leap && month == 2) as u32;
    if !(1600..2200).contains(&year) || !(1..=long).contains(&day) {
        return None;
    }
    // March comes first, so that the leap day is last.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m as i32 + 2) / 5 + day as i32;
    Some(days as f64 + 1_721_118.5)
}

/// A packed day such as `K2669`: 2026, June, the 9th.
fn packed_day(s: &[u8]) -> Option<f64> {
    let &[century, y1, y2, month, day] = s else {
        return None;
    };
    let digit = |c: u8| c.is_ascii_digit().then(|| (c - b'0') as u32);
    let more =
        |c: u8| digit(c).or_else(|| (b'A'..=b'V').contains(&c).then(|| (c - b'A') as u32 + 10));
    let century = (b'I'..=b'L')
        .contains(&century)
        .then(|| century as i32 - b'A' as i32 + 10)?;
    let year = 100 * century + (10 * digit(y1)? + digit(y2)?) as i32;
    day_of(year, more(month)?, more(day)?)
}

/// Columns `from` to `to` of a line, counted from 1 as in the format.
fn field(line: &[u8], from: usize, to: usize) -> &[u8] {
    line.get(from - 1..to).unwrap_or(b"").trim_ascii()
}

fn number(line: &[u8], from: usize, to: usize, least: f64, most: f64) -> Option<f64> {
    let text = std::str::from_utf8(field(line, from, to)).ok()?;
    let x: f64 = text.parse().ok()?;
    (least..=most).contains(&x).then_some(x)
}

/// Read a line of the table. `None`: it is not one.
pub fn read(line: &[u8]) -> Option<Line> {
    if line.len() > LONGEST_LINE || !line.is_ascii() {
        return None;
    }
    let angle = |from, to| number(line, from, to, 0.0, 360.0);
    let unsure = match field(line, 106, 106) {
        [c @ b'0'..=b'9'] => Some(c - b'0'),
        b"" | b"E" | b"D" | b"F" => None,
        _ => return None,
    };
    let seen = match field(line, 195, 202) {
        s if s.len() == 8 => {
            let x: u32 = std::str::from_utf8(s).ok()?.parse().ok()?;
            day_of((x / 10_000) as i32, x / 100 % 100, x % 100)
        }
        _ => None,
    };
    // A numbered one has its number in brackets before its name.
    let name = field(line, 167, 194);
    let number_of = name.strip_prefix(b"(").and_then(|s| {
        let end = s.iter().position(|&c| c == b')')?;
        std::str::from_utf8(&s[..end]).ok()?.parse().ok()
    });
    // Unknown is blank or 99.99.
    let h = match field(line, 9, 13) {
        b"" | b"99.99" => None,
        _ => Some(number(line, 9, 13, -10.0, 50.0)?),
    };
    Some(Line {
        number: number_of,
        h,
        epoch: packed_day(field(line, 21, 25))?,
        anomaly: angle(27, 35)?,
        peri: angle(38, 46)?,
        node: angle(49, 57)?,
        tilt: number(line, 60, 68, 0.0, 180.0)?,
        // Beyond this `ellipse` may not find its way, and no known one is there.
        oval: number(line, 71, 79, 0.0, 0.999)?,
        size: number(line, 93, 103, 0.1, 1e5)?,
        unsure,
        seen,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planets::calendar;

    // Three lines of the file of 22 December 2026, by the Minor Planet Center.
    const CERES: &[u8] = b"00001    3.34  0.15 K2669 274.41935   73.29420   80.24863   10.58803  0.0796923  0.21430445   2.7655526  0 E2026-SD4  7376 127 1801-2026 0.82 M-v 30k MPCORBFIT  4000      (1) Ceres              20260922";
    const LOST: &[u8] = b"J79X00B 18.6   0.15 K2669   9.92267   77.08212   84.35353   24.55266  0.7097631  0.29879986   2.2158947  9 MPO 70208    16   1    4 days 1.39 M-v 3Eh MPCW       A803          1979 XB            19791215";
    const NIGHT: &[u8] = b"J91V00D 19.5   0.15 J91AV 346.42072   13.16438   47.08128   20.57240  0.1748047  0.37990502   1.8880755  E MPC 19470     9   1    2 days              Marsden    2006          1991 VD            19911106";

    #[test]
    fn lines_are_read_as_the_format_says() {
        let c = read(CERES).unwrap();
        assert_eq!((c.number, c.h, c.unsure), (Some(1), Some(3.34), Some(0)));
        assert_eq!(calendar(c.epoch), (2026, 6, 9));
        assert_eq!(calendar(c.seen.unwrap()), (2026, 9, 22));
        assert_eq!((c.anomaly, c.peri), (274.41935, 73.2942));
        assert_eq!((c.node, c.tilt), (80.24863, 10.58803));
        assert_eq!((c.oval, c.size), (0.0796923, 2.7655526));
        let mut dark = CERES.to_vec();
        for unknown in [b"99.99", b"     "] {
            dark[8..13].copy_from_slice(unknown);
            assert_eq!(read(&dark).unwrap().h, None);
        }
        let night = read(NIGHT).unwrap();
        assert_eq!((night.number, night.unsure), (None, None));
        assert_eq!(calendar(night.epoch), (1991, 10, 31));
    }

    #[test]
    fn what_has_no_good_orbit_is_left_out() {
        let day = day_of(2026, 12, 23).unwrap();
        assert_eq!(day, 2_461_397.5);
        let mut c = read(CERES).unwrap();
        assert_eq!(c.check(day), Ok(()));
        assert_eq!(read(LOST).unwrap().check(day), Err(Out::Class(9)));
        assert_eq!(read(NIGHT).unwrap().check(day), Err(Out::NoClass));
        // Class 6 is 2.08° in ten years: a degree after 4.8 years.
        c.unsure = Some(6);
        c.seen = Some(day - 4.7 * 365.25);
        assert_eq!(c.check(day), Ok(()));
        c.seen = Some(day - 4.9 * 365.25);
        assert_eq!(c.check(day), Err(Out::Lost));
        c.seen = None;
        assert_eq!(c.check(day), Err(Out::Lost));
    }

    #[test]
    fn days_are_those_of_the_calendar() {
        for (y, m, d) in [(1801, 1, 1), (1900, 2, 28), (2000, 2, 29), (2026, 12, 31)] {
            assert_eq!(calendar(day_of(y, m, d).unwrap()), (y as i64, m, d));
        }
        assert_eq!(day_of(1900, 2, 29), None);
        assert_eq!((day_of(2026, 0, 1), day_of(2026, 13, 1)), (None, None));
        for bad in ["K2269X", "K26", "Z2669", "K26W9", "K266W", "K2 69", ""] {
            assert_eq!(packed_day(bad.as_bytes()), None, "{bad}");
        }
    }

    /// Whatever is done to a line, it is read as numbers in their ranges or not
    /// at all.
    #[test]
    fn damaged_lines_do_no_harm() {
        let mut g = cosmos_core::rng::Rng::new(9);
        let mut taken = 0;
        for k in 0..200_000 {
            let mut line = CERES.to_vec();
            for _ in 0..1 + k % 4 {
                let at = (g.uniform() * line.len() as f64) as usize;
                line[at] = (g.uniform() * 256.0) as u8;
            }
            if k % 7 == 0 {
                line.truncate((g.uniform() * 210.0) as usize);
            }
            if let Some(l) = read(&line) {
                taken += 1;
                let (r, v) = l.state();
                assert!(r.is_finite() && v.is_finite(), "{l:?}");
            }
        }
        assert!(taken > 1000, "{taken}");
        assert_eq!(read(&[b'1'; 401]), None);
        assert_eq!(read(b""), None);
    }
}
