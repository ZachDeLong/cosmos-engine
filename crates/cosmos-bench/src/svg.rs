//! Minimal SVG line plots for validation reports: axes with ticks, line
//! series, vertical reference lines, an optional horizontal band, a legend.
//! No dependencies; deterministic output.

use std::fmt::Write as _;

pub struct Series {
    pub name: String,
    pub points: Vec<(f64, f64)>,
    pub color: &'static str,
    pub width: f64,
    pub dashed: bool,
}

impl Series {
    pub fn new(name: impl Into<String>, points: Vec<(f64, f64)>, color: &'static str) -> Self {
        Self {
            name: name.into(),
            points,
            color,
            width: 1.4,
            dashed: false,
        }
    }

    pub fn dashed(mut self) -> Self {
        self.dashed = true;
        self
    }

    pub fn thin(mut self) -> Self {
        self.width = 0.9;
        self
    }
}

pub struct Plot {
    pub title: String,
    pub x_label: String,
    pub y_label: String,
    pub series: Vec<Series>,
    /// (x, label)
    pub vlines: Vec<(f64, String)>,
    /// (y_low, y_high, label) shaded band
    pub band: Option<(f64, f64, String)>,
    pub x_range: Option<(f64, f64)>,
    pub y_range: Option<(f64, f64)>,
    pub log_y: bool,
    pub markers: bool,
}

pub const PALETTE: [&str; 6] = [
    "#2b6cb0", "#c05621", "#2f855a", "#6b46c1", "#b7791f", "#4a5568",
];

fn nice_ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let span = (hi - lo).max(1e-300);
    let raw = span / n as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * mag)
        .find(|s| span / s <= n as f64)
        .unwrap_or(10.0 * mag);
    let mut t = (lo / step).ceil() * step;
    let mut out = Vec::new();
    while t <= hi + step * 1e-9 {
        out.push(if t.abs() < step * 1e-9 { 0.0 } else { t });
        t += step;
    }
    out
}

fn fmt_tick(v: f64) -> String {
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 1e4 || v.abs() < 1e-3 {
        format!("{v:.0e}")
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl Plot {
    pub fn new(title: &str, x_label: &str, y_label: &str) -> Self {
        Self {
            title: title.into(),
            x_label: x_label.into(),
            y_label: y_label.into(),
            series: Vec::new(),
            vlines: Vec::new(),
            band: None,
            x_range: None,
            y_range: None,
            log_y: false,
            markers: false,
        }
    }

    pub fn render(&self) -> String {
        let (w, h) = (900.0, 440.0);
        let (l, r, t, b) = (78.0, 190.0, 40.0, 52.0);
        let pw = w - l - r;
        let ph = h - t - b;
        let ty = |y: f64| if self.log_y { y.max(1e-300).log10() } else { y };
        let all = self.series.iter().flat_map(|s| s.points.iter());
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for &(x, y) in all {
            if x.is_finite() && y.is_finite() && (!self.log_y || y > 0.0) {
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(ty(y));
                y1 = y1.max(ty(y));
            }
        }
        if let Some((a, c)) = self.x_range {
            (x0, x1) = (a, c);
        }
        if let Some((a, c)) = self.y_range {
            (y0, y1) = (ty(a), ty(c));
        }
        if let Some((lo, hi, _)) = &self.band
            && self.y_range.is_none()
        {
            y0 = y0.min(ty(*lo));
            y1 = y1.max(ty(*hi));
        }
        if (y1 - y0).abs() < 1e-300 {
            y0 -= 1.0;
            y1 += 1.0;
        } else if self.y_range.is_none() {
            let pad = (y1 - y0) * 0.06;
            y0 -= pad;
            y1 += pad;
        }
        let sx = |x: f64| l + (x - x0) / (x1 - x0) * pw;
        let sy = |y: f64| t + ph - (ty(y) - y0) / (y1 - y0) * ph;
        let mut o = String::new();
        let _ = write!(
            o,
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" font-family="Helvetica, Arial, sans-serif" font-size="12"><rect width="{w}" height="{h}" fill="#ffffff"/>"##
        );
        let _ = write!(
            o,
            r##"<text x="{}" y="22" font-size="14" font-weight="600" fill="#1a202c">{}</text>"##,
            l,
            esc(&self.title)
        );
        // Band.
        if let Some((lo, hi, label)) = &self.band {
            let (ya, yb) = (sy(*hi).max(t), sy(*lo).min(t + ph));
            let _ = write!(
                o,
                r##"<rect x="{l}" y="{ya:.1}" width="{pw}" height="{:.1}" fill="#e2e8f0" opacity="0.7"/><text x="{:.1}" y="{:.1}" fill="#718096" font-size="11" text-anchor="end">{}</text>"##,
                (yb - ya).max(0.0),
                l + pw - 4.0,
                ya + 12.0,
                esc(label)
            );
        }
        // Grid and ticks.
        for xt in nice_ticks(x0, x1, 8) {
            let x = sx(xt);
            let _ = write!(
                o,
                r##"<line x1="{x:.1}" y1="{t}" x2="{x:.1}" y2="{}" stroke="#edf2f7"/><text x="{x:.1}" y="{}" text-anchor="middle" fill="#4a5568">{}</text>"##,
                t + ph,
                t + ph + 16.0,
                fmt_tick(xt)
            );
        }
        for yt in nice_ticks(y0, y1, 6) {
            let y = t + ph - (yt - y0) / (y1 - y0) * ph;
            let lab = if self.log_y {
                format!("1e{}", yt.round() as i64)
            } else {
                fmt_tick(yt)
            };
            if self.log_y && (yt - yt.round()).abs() > 1e-9 {
                continue;
            }
            let _ = write!(
                o,
                r##"<line x1="{l}" y1="{y:.1}" x2="{}" y2="{y:.1}" stroke="#edf2f7"/><text x="{}" y="{:.1}" text-anchor="end" fill="#4a5568">{}</text>"##,
                l + pw,
                l - 6.0,
                y + 4.0,
                lab
            );
        }
        // Reference lines.
        for (x, label) in &self.vlines {
            if *x < x0 || *x > x1 {
                continue;
            }
            let px = sx(*x);
            let _ = write!(
                o,
                r##"<line x1="{px:.1}" y1="{t}" x2="{px:.1}" y2="{}" stroke="#a0aec0" stroke-dasharray="4 3"/><text x="{px:.1}" y="{}" text-anchor="middle" fill="#718096" font-size="10">{}</text>"##,
                t + ph,
                t - 4.0,
                esc(label)
            );
        }
        // Series.
        let _ = write!(
            o,
            r##"<clipPath id="c"><rect x="{l}" y="{t}" width="{pw}" height="{ph}"/></clipPath>"##
        );
        for s in &self.series {
            let pts: Vec<String> = s
                .points
                .iter()
                .filter(|(x, y)| x.is_finite() && y.is_finite() && (!self.log_y || *y > 0.0))
                .map(|&(x, y)| format!("{:.2},{:.2}", sx(x), sy(y)))
                .collect();
            let dash = if s.dashed {
                r##" stroke-dasharray="6 4""##
            } else {
                ""
            };
            let _ = write!(
                o,
                r##"<polyline clip-path="url(#c)" fill="none" stroke="{}" stroke-width="{}"{dash} points="{}"/>"##,
                s.color,
                s.width,
                pts.join(" ")
            );
            if self.markers {
                for p in &pts {
                    let (x, y) = p.split_once(',').unwrap();
                    let _ = write!(
                        o,
                        r##"<circle cx="{x}" cy="{y}" r="2.6" fill="{}"/>"##,
                        s.color
                    );
                }
            }
        }
        // Axes, labels, legend.
        let _ = write!(
            o,
            r##"<rect x="{l}" y="{t}" width="{pw}" height="{ph}" fill="none" stroke="#a0aec0"/><text x="{:.1}" y="{}" text-anchor="middle" fill="#2d3748">{}</text><text transform="translate(18 {:.1}) rotate(-90)" text-anchor="middle" fill="#2d3748">{}</text>"##,
            l + pw / 2.0,
            h - 12.0,
            esc(&self.x_label),
            t + ph / 2.0,
            esc(&self.y_label)
        );
        for (i, s) in self.series.iter().enumerate() {
            let y = t + 14.0 + i as f64 * 18.0;
            let dash = if s.dashed {
                r##" stroke-dasharray="6 4""##
            } else {
                ""
            };
            let _ = write!(
                o,
                r##"<line x1="{}" y1="{y:.1}" x2="{}" y2="{y:.1}" stroke="{}" stroke-width="2"{dash}/><text x="{}" y="{:.1}" fill="#2d3748">{}</text>"##,
                l + pw + 14.0,
                l + pw + 38.0,
                s.color,
                l + pw + 44.0,
                y + 4.0,
                esc(&s.name)
            );
        }
        o.push_str("</svg>\n");
        o
    }

    pub fn save(&self, path: &std::path::Path) {
        std::fs::write(path, self.render()).expect("write svg");
    }
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
