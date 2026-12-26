//! How the bundles of loops swing to a side, by what was measured on the Sun.
//!
//! All of them do it a little all the time: 0.17 Mm on average, in 1.08 seconds for each Mm
//! of their length (Anfinogentov and others 2015, arXiv 1509.05519). An eruption beside them
//! pushes some of them aside by a few Mm. They swing back and forth and are at rest again after
//! a few times: the swing falls to 1/e in 1.53 periods (Goddard and others 2016, arXiv
//! 1511.03558), and a wave runs along a loop and back at 1,330 km/s.

use super::super::{AGE, Star, shape};
use super::rope::{Eruption, Kind, WAITS};
use super::{Glow, ease};
use std::f64::consts::TAU;

/// Mm that a bundle swings to either side all the time, on average.
const ALWAYS: f64 = 0.17;
/// Mm a minute at which a wave runs along a loop.
const WAVE: f64 = 1.33 * 60.0;
/// Mm a minute at which the push of an eruption gets to them. Made up: as fast as that.
const PUSH: f64 = 60.0;
/// Periods in which a swing falls to 1/e.
const FADES: f64 = 1.53;
/// Times a second in the picture up to which one still sees a swing as one, and from which
/// it would only flicker. There it has faded away.
const TOO_FAST: [f64; 2] = [0.5, 1.0];

/// Minutes that a bundle `long` Mm long takes to swing to and fro by itself.
pub fn period(long: f64) -> f64 {
    (1.08 * long / 60.0).clamp(1.2, 10.0)
}

/// How much is left of a swing that takes `period` minutes when `pace` minutes pass in a second.
fn seen(period: f64, pace: f64) -> f64 {
    1.0 - ease(TOO_FAST[0], TOO_FAST[1], pace / period)
}

/// An eruption that pushes loops: where it was, when, and how hard.
struct Push {
    at: glam::DVec3,
    began: f64,
    much: f64,
    reach: f64,
    own: i32,
}

/// Only eruptions do it: 57 of 58 such swings had one beside them (Zimovets and Nakariakov
/// 2015), and a flare alone does not.
fn pushes(going_on: &[Eruption], minutes: f64) -> Vec<Push> {
    (going_on.iter())
        .filter(|e| e.rope && (0.0..90.0).contains(&(minutes - e.began - WAITS)))
        .map(|e| Push {
            at: e.at,
            began: e.began + WAITS,
            much: e.size.clamp(0.0, 1.0).sqrt()
                * match e.kind {
                    Kind::Jet => 0.5,
                    _ => 1.0,
                },
            reach: 40.0 + 60.0 * e.size,
            own: (e.own * 1e3) as i32,
        })
        .collect()
}

/// How far the top of each bundle is to its side at a minute, in Mm on the Sun.
pub(super) fn swings(
    all: &[Glow],
    minutes: f64,
    going_on: &[Eruption],
    star: &Star,
    pace: f64,
) -> Vec<f32> {
    let pushes = pushes(going_on, minutes);
    let one = |g: &Glow| {
        let seed = (g.number * 1e6) as i32;
        let own = |j: i32, k: i32| f64::from(shape::hash(seed, j, k));
        let long = f64::from(g.long);
        // Whole swings in [`AGE`], so that nothing jumps when that is over.
        let turns = (AGE / period(long)).round();
        let phase = TAU * ((turns * minutes / AGE).fract() + own(g.group as i32, 401));
        let much = ALWAYS * (0.4 + 1.2 * own(g.group as i32, 402));
        let mut out = much * phase.sin() * seen(period(long), pace);
        // Short ones hardly swing: of 58 the shortest was 77 Mm long.
        let can = ease(40.0, 100.0, long);
        if can == 0.0 {
            return out as f32;
        }
        let takes = (2.0 * long / WAVE).max(1.2);
        let high = f64::from(g.top.length()) / star.scale - star.radius / star.scale;
        for p in &pushes {
            let at = p.at * star.radius;
            let far = |p: glam::Vec3| p.as_dvec3().distance(at) / star.scale;
            let far = far(g.feet[0]).min(far(g.feet[1]));
            let near = (-(far / p.reach).powi(2)).exp();
            let x = (minutes - p.began - far / PUSH) / takes;
            if near < 1e-3 || x <= 0.0 || x > 12.0 {
                continue;
            }
            // Some of them stay where they are. Most of those that do not go 1 to 5 Mm.
            let much = ease(0.35, 0.55, own(p.own, 403)) * (1.8 + 7.0 * own(p.own, 404).powi(2));
            // A low one not by more than a part of its height.
            let much = much.min(0.2 * high.max(0.0));
            // Away from it, as the shader has the side of a loop.
            let aside = (g.feet[1] - g.feet[0]).cross(g.top).as_dvec3();
            let away = aside
                .normalize_or_zero()
                .dot((g.top.as_dvec3() - at).normalize_or_zero());
            let away = away.signum() * (0.4 + 0.6 * away.abs());
            let swing = (TAU * x).sin() * (-x / FADES).exp() * ease(0.0, 0.2, x);
            out += much * can * near * p.much * away * swing * seen(takes, pace);
        }
        out as f32
    };
    all.iter().map(one).collect()
}
