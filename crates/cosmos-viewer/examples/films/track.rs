//! Numbers at seconds with a curve through them: what the films' cameras follow.

use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

/// A master: ten bits, almost without loss.
pub const MASTER: [&str; 22] = [
    "-vf",
    "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int",
    "-c:v",
    "hevc_nvenc",
    "-preset",
    "p5",
    "-rc",
    "constqp",
    "-qp",
    "9",
    "-pix_fmt",
    "p010le",
    "-tag:v",
    "hvc1",
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];

/// Numbers at seconds, and a curve through them.
pub struct Track {
    pub keys: Vec<(f64, f64)>,
    /// It is at rest at its first and at its last key.
    pub rest: [bool; 2],
}

impl Track {
    /// No jump in speed and no overshoot (Fritsch and Carlson).
    pub fn sharp(&self, at: f64) -> f64 {
        let k = &self.keys;
        let n = k.len();
        if n == 1 {
            return k[0].1;
        }
        let rise = |i: usize| (k[i + 1].1 - k[i].1) / (k[i + 1].0 - k[i].0);
        let slope = |i: usize| {
            if i == 0 {
                return if self.rest[0] { 0.0 } else { rise(0) };
            }
            if i == n - 1 {
                return if self.rest[1] { 0.0 } else { rise(n - 2) };
            }
            let (d, e) = (rise(i - 1), rise(i));
            if d * e <= 0.0 {
                0.0
            } else {
                2.0 * d * e / (d + e)
            }
        };
        if at <= k[0].0 {
            return k[0].1 + slope(0) * (at - k[0].0);
        }
        if at >= k[n - 1].0 {
            return k[n - 1].1 + slope(n - 1) * (at - k[n - 1].0);
        }
        let i = k.partition_point(|x| x.0 <= at) - 1;
        let long = k[i + 1].0 - k[i].0;
        let u = (at - k[i].0) / long;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * k[i].1
            + (u3 - 2.0 * u2 + u) * long * slope(i)
            + (3.0 * u2 - 2.0 * u3) * k[i + 1].1
            + (u3 - u2) * long * slope(i + 1)
    }

    /// The same, with its corners rounded over `soft` seconds.
    pub fn at(&self, at: f64, soft: f64) -> f64 {
        if soft <= 0.0 || self.keys.len() == 1 {
            return self.sharp(at);
        }
        let (mut sum, mut all) = (0.0, 0.0);
        for i in -12..=12 {
            let x = i as f64 / 12.0;
            let w = (1.0 - x * x).powi(2);
            sum += w * self.sharp(at + x * soft);
            all += w;
        }
        sum / all
    }
}

impl Track {
    /// `[[second, number], ...]`; the word "moving" at an end: not at rest there.
    pub fn read(t: &Value) -> Track {
        let keys = t.as_array().expect("a list");
        let mut rest = [true; 2];
        let mut own = vec![];
        for (i, k) in keys.iter().enumerate() {
            if let Some(word) = k.as_str() {
                assert_eq!(word, "moving");
                rest[(i > 0) as usize] = false;
                continue;
            }
            own.push((k[0].as_f64().unwrap(), k[1].as_f64().unwrap()));
        }
        assert!(own.is_sorted_by(|a, b| a.0 < b.0), "out of order");
        Track { keys: own, rest }
    }
}

/// Everything of a file: plain numbers, and tracks under `tracks`.
pub struct Shot {
    pub numbers: HashMap<String, f64>,
    pub tracks: HashMap<String, Track>,
}

impl Shot {
    pub fn read(path: &Path) -> Shot {
        let text = std::fs::read_to_string(path).expect("the shot");
        let v: Value = serde_json::from_str(&text).expect("JSON");
        let all = v.as_object().expect("an object").iter();
        let own = v["tracks"].as_object().expect("tracks").iter();
        Shot {
            numbers: all
                .filter_map(|(k, x)| Some((k.clone(), x.as_f64()?)))
                .collect(),
            tracks: own.map(|(k, t)| (k.clone(), Track::read(t))).collect(),
        }
    }

    pub fn at(&self, name: &str, t: f64) -> Option<f64> {
        let soft = self.numbers.get("soft").copied().unwrap_or(0.3);
        self.tracks.get(name).map(|k| k.at(t, soft))
    }
}
