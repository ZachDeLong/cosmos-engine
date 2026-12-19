//! Resonance guide overlay (MILESTONE-2-PLAN package C).
//!
//! Draws the circles and labels `cosmos_reference::guides` says are valid
//! for the run as it is now, on egui's background layer above the ring and
//! below the HUD windows. Presentation only: it reads the moon mass and the
//! number of applied edits, never the tracer state.
//!
//! Physical resonances are solid amber circles with their label at the
//! nearest point of the circle. Timestep aliases are thin dashed blue
//! circles named by (j, k), with one legend line saying they are integrator
//! artefacts. Both are hidden while the moon is massless.

use cosmos_reference::guides::{self, GuideSet, Kind, Validity};
use egui::{Align2, Color32, FontId, Pos2, Shape, Stroke};
use glam::{Mat4, Vec4};

const SEGMENTS: usize = 192;
const PHYSICAL: Color32 = Color32::from_rgba_premultiplied(190, 140, 60, 190);
const RELABELLED: Color32 = Color32::from_rgba_premultiplied(130, 110, 80, 150);
const ALIAS: Color32 = Color32::from_rgba_premultiplied(70, 110, 150, 140);
const TEXT: Color32 = Color32::from_rgb(214, 200, 170);

/// The guide set for the current timestep, rebuilt only if it changes.
pub struct Overlay {
    dt_bits: u64,
    set: GuideSet,
}

impl Overlay {
    pub fn new(dt: f64) -> Self {
        Self {
            dt_bits: dt.to_bits(),
            set: GuideSet::nominal(dt),
        }
    }

    fn refresh(&mut self, dt: f64) {
        if dt.to_bits() != self.dt_bits {
            *self = Self::new(dt);
        }
    }

    /// Paint for a run at timestep `dt` whose moon has `moon_mass` after
    /// `edits` applied edits. `view_proj` is the scene camera; `size_px` the
    /// surface size in pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        ctx: &egui::Context,
        dt: f64,
        moon_mass: f64,
        edits: usize,
        with_aliases: bool,
        view_proj: Mat4,
        size_px: (f32, f32),
    ) {
        self.refresh(dt);
        let v = guides::validity(moon_mass, edits);
        let shown = self.set.shown(v, with_aliases);
        if shown.is_empty() {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let painter = ctx.layer_painter(egui::LayerId::background());
        let font = FontId::proportional(11.0);
        for (g, label) in shown {
            let pts = circle(view_proj, g.radius as f32, size_px, ppp);
            let Some(near) = pts
                .iter()
                .flatten()
                .max_by(|a, b| a.y.total_cmp(&b.y))
                .copied()
            else {
                continue;
            };
            match g.kind {
                Kind::Physical => {
                    let c = if v == Validity::Nominal {
                        PHYSICAL
                    } else {
                        RELABELLED
                    };
                    for run in runs(&pts) {
                        painter.add(Shape::line(run, Stroke::new(1.3, c)));
                    }
                    painter.text(
                        near + egui::vec2(0.0, 4.0),
                        Align2::CENTER_TOP,
                        label,
                        font.clone(),
                        TEXT,
                    );
                }
                Kind::StepAlias { .. } => {
                    for run in runs(&pts) {
                        painter.extend(Shape::dashed_line(&run, Stroke::new(0.8, ALIAS), 4.0, 5.0));
                    }
                    let far = pts
                        .iter()
                        .flatten()
                        .min_by(|a, b| a.y.total_cmp(&b.y))
                        .copied()
                        .unwrap_or(near);
                    painter.text(
                        far - egui::vec2(0.0, 2.0),
                        Align2::CENTER_BOTTOM,
                        &g.name,
                        FontId::proportional(9.0),
                        ALIAS,
                    );
                }
            }
        }
        if with_aliases {
            let rect = ctx.content_rect();
            painter.text(
                rect.center_bottom() - egui::vec2(0.0, 10.0),
                Align2::CENTER_BOTTOM,
                guides::alias_legend(v),
                font,
                ALIAS,
            );
        }
    }
}

/// Project a planet-centred point in the ring plane to screen points, or
/// `None` behind the camera or far outside the view.
pub fn project(view_proj: Mat4, x: f32, y: f32, size_px: (f32, f32), ppp: f32) -> Option<Pos2> {
    let c = view_proj * Vec4::new(x, y, 0.0, 1.0);
    if c.w <= 1e-6 {
        return None;
    }
    let (nx, ny) = (c.x / c.w, c.y / c.w);
    if !(nx.abs() <= 4.0 && ny.abs() <= 4.0) {
        return None;
    }
    Some(Pos2::new(
        (nx + 1.0) * 0.5 * size_px.0 / ppp,
        (1.0 - ny) * 0.5 * size_px.1 / ppp,
    ))
}

/// A closed circle of radius `r`, one entry per vertex (the first repeated
/// at the end), `None` where a vertex cannot be drawn.
fn circle(view_proj: Mat4, r: f32, size_px: (f32, f32), ppp: f32) -> Vec<Option<Pos2>> {
    (0..=SEGMENTS)
        .map(|i| {
            let a = std::f32::consts::TAU * (i % SEGMENTS) as f32 / SEGMENTS as f32;
            project(view_proj, r * a.cos(), r * a.sin(), size_px, ppp)
        })
        .collect()
}

/// Contiguous drawable stretches of at least two vertices of a closed
/// circle (`pts` ends with a repeat of its first vertex). The walk starts
/// at a gap, so no stretch is cut at the seam.
fn runs(pts: &[Option<Pos2>]) -> Vec<Vec<Pos2>> {
    let ring = &pts[..pts.len().saturating_sub(1)];
    let Some(gap) = ring.iter().position(Option::is_none) else {
        return if pts.len() > 1 {
            vec![pts.iter().flatten().copied().collect()]
        } else {
            Vec::new()
        };
    };
    let mut out = Vec::new();
    let mut cur = Vec::new();
    for k in 0..ring.len() {
        match ring[(gap + k) % ring.len()] {
            Some(p) => cur.push(p),
            None => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    #[test]
    fn home_view_projects_the_guides_onto_the_screen() {
        let (vp, _, _) = Camera::new().matrices(16.0 / 9.0);
        let size = (1920.0, 1080.0);
        let set = GuideSet::nominal(cosmos_core::replay::Header::ring(1, 1).unwrap().dt);
        for g in &set.physical {
            let pts = circle(vp, g.radius as f32, size, 1.0);
            assert!(pts.iter().all(Option::is_some), "{} fully visible", g.name);
            for p in pts.iter().flatten() {
                assert!((0.0..=1920.0).contains(&p.x) && (0.0..=1080.0).contains(&p.y));
            }
        }
        // The planet centre lands near the middle of the screen.
        let c = project(vp, 0.0, 0.0, size, 1.0).unwrap();
        assert!(
            (c.x - 960.0).abs() < 200.0 && (c.y - 540.0).abs() < 200.0,
            "{c:?}"
        );
        // Larger radius, larger on screen.
        let span = |r: f32| {
            let xs: Vec<f32> = circle(vp, r, size, 1.0)
                .into_iter()
                .flatten()
                .map(|p| p.x)
                .collect();
            xs.iter().copied().fold(f32::MIN, f32::max)
                - xs.iter().copied().fold(f32::MAX, f32::min)
        };
        assert!(span(0.83) > span(0.63));
    }

    #[test]
    fn points_behind_the_camera_split_the_circle() {
        let p = |x: f32| Some(Pos2::new(x, 0.0));
        // Closed: A B _ C _ D E A. C is a lone vertex; D E joins A B
        // across the seam.
        let r = runs(&[p(0.0), p(1.0), None, p(2.0), None, p(3.0), p(4.0), p(0.0)]);
        assert_eq!(
            r,
            vec![vec![
                Pos2::new(3.0, 0.0),
                Pos2::new(4.0, 0.0),
                Pos2::new(0.0, 0.0),
                Pos2::new(1.0, 0.0)
            ]]
        );
        // Fully visible: one closed stretch.
        assert_eq!(runs(&[p(0.0), p(1.0), p(2.0), p(0.0)]).len(), 1);
        assert_eq!(runs(&[p(0.0), p(1.0), p(2.0), p(0.0)])[0].len(), 4);
        assert!(runs(&[None, None]).is_empty());
        // A camera behind the ring plane origin sees nothing at w <= 0.
        let behind = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(0.0, 0.0, 0.0, -1.0));
        assert_eq!(project(behind, 0.6, 0.0, (100.0, 100.0), 1.0), None);
    }
}
