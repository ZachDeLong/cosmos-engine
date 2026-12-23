//! Resonance guide overlay (MILESTONE-2-PLAN package C).
//!
//! Draws the circles and labels `cosmos_reference::guides` says are valid
//! for the run as it is now, on egui's background layer above the ring and
//! below the HUD windows. Presentation only: it reads the moon's mass and
//! orbit and the number of applied edits, never the tracer state.
//!
//! Physical resonances are solid amber circles with their label at the
//! nearest point of the circle. Timestep aliases are thin dashed blue
//! circles named by (j, k), with one legend line saying they are integrator
//! artefacts. Both are hidden while the moon is massless. Once it has been
//! moved, the resonances follow its present orbit if that is circular, and
//! the aliases are hidden. This module also draws the orbit offered while the
//! moon is being dragged (ADR-037).

use cosmos_core::scenario::RING_PLANET_MASS;
use cosmos_reference::guides::{self, GuideSet, Kind, MoonOrbit, Validity};
use egui::{Align2, Color32, FontId, Pos2, Shape, Stroke};
use glam::{Mat4, Vec4};

const SEGMENTS: usize = 192;
const PHYSICAL: Color32 = Color32::from_rgba_premultiplied(190, 140, 60, 190);
const RELABELLED: Color32 = Color32::from_rgba_premultiplied(130, 110, 80, 150);
const ALIAS: Color32 = Color32::from_rgba_premultiplied(70, 110, 150, 140);
const ALIAS_TEXT: Color32 = Color32::from_rgb(150, 190, 230);
pub const TEXT: Color32 = Color32::from_rgb(236, 222, 190);
/// Dark halo under every guide line and label, so guides stay legible over
/// the bright ring (milestone 3 usability fix).
pub const HALO: Color32 = Color32::from_rgba_premultiplied(6, 7, 10, 170);
const LABEL_BG: Color32 = Color32::from_rgba_premultiplied(8, 9, 12, 215);

/// Text on a dark rounded backing, anchored like `painter.text`. Returns the
/// backing's rectangle.
pub fn backed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
) -> egui::Rect {
    let g = painter.layout_no_wrap(text.to_string(), font, color);
    let rect = align.anchor_size(pos, g.size());
    let back = rect.expand2(egui::vec2(4.0, 1.5));
    painter.rect_filled(back, 3.0, LABEL_BG);
    painter.galley(rect.min, g, color);
    back
}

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
    /// `edits` applied edits (`moved` is its present orbit if one of them
    /// was a move). `view_proj` is the scene camera; `size_px` the surface size in
    /// pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        ctx: &egui::Context,
        dt: f64,
        moon_mass: f64,
        edits: usize,
        moved: Option<MoonOrbit>,
        with_aliases: bool,
        view_proj: Mat4,
        size_px: (f32, f32),
        clip: Option<egui::Rect>,
    ) {
        self.refresh(dt);
        let v = guides::validity(moon_mass, edits, moved);
        let own = moved
            .filter(|_| v == Validity::MovedOrbit)
            .map(|o| GuideSet::for_orbit(o.a, moon_mass / RING_PLANET_MASS));
        let shown = own.as_ref().unwrap_or(&self.set).shown(v, with_aliases);
        if shown.is_empty() {
            return;
        }
        let ppp = ctx.pixels_per_point();
        let mut painter = ctx.layer_painter(egui::LayerId::background());
        // Keep guides out of the docked timeline (milestone 3 fix).
        if let Some(c) = clip {
            painter = painter.with_clip_rect(c);
        }
        let font = FontId::proportional(12.0);
        let mut names = Vec::new();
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
                    let c = match v {
                        Validity::NominalPrediction => RELABELLED,
                        _ => PHYSICAL,
                    };
                    for run in runs(&pts) {
                        painter.add(Shape::line(run.clone(), Stroke::new(3.4, HALO)));
                        painter.add(Shape::line(run, Stroke::new(1.5, c)));
                    }
                    names.push((near, label));
                }
                Kind::StepAlias { .. } => {
                    for run in runs(&pts) {
                        painter.extend(Shape::dashed_line(&run, Stroke::new(2.6, HALO), 4.0, 5.0));
                        painter.extend(Shape::dashed_line(&run, Stroke::new(1.0, ALIAS), 4.0, 5.0));
                    }
                    let far = pts
                        .iter()
                        .flatten()
                        .min_by(|a, b| a.y.total_cmp(&b.y))
                        .copied()
                        .unwrap_or(near);
                    backed_text(
                        &painter,
                        far - egui::vec2(0.0, 3.0),
                        Align2::CENTER_BOTTOM,
                        &g.name,
                        FontId::proportional(crate::hud::SMALLEST),
                        ALIAS_TEXT,
                    );
                }
            }
        }
        // Names go on top of every line. Inner circles come first, so each
        // name is placed below the last one.
        let mut free = f32::NEG_INFINITY;
        for (near, name) in names {
            let at = Pos2::new(near.x, (near.y + 5.0).max(free + 2.5));
            let font = font.clone();
            free = backed_text(&painter, at, Align2::CENTER_TOP, &name, font, TEXT).bottom();
        }
        if with_aliases && own.is_none() {
            let rect = ctx.content_rect();
            backed_text(
                &painter,
                rect.center_bottom() - egui::vec2(0.0, 10.0),
                Align2::CENTER_BOTTOM,
                &guides::alias_legend(v),
                font,
                ALIAS_TEXT,
            );
        }
    }
}

/// The moon being dragged: the orbit it would get if let go now, the band of
/// half-width `limit` around it in which tracers would be marked, and where
/// the moon would be put. `orbit` is a closed path.
pub fn paint_drag(
    ctx: &egui::Context,
    pos: [f64; 2],
    orbit: &[[f64; 2]],
    limit: f64,
    text: &str,
    view_proj: Mat4,
    size_px: (f32, f32),
) {
    const BAND: Color32 = Color32::from_rgba_premultiplied(70, 40, 12, 70);
    const LINE: Color32 = Color32::from_rgb(240, 200, 130);
    let ppp = ctx.pixels_per_point();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let path = |shift: f64| -> Vec<Option<Pos2>> {
        orbit
            .iter()
            .map(|p| {
                let r = p[0].hypot(p[1]);
                let k = (r + shift).max(0.0) / r;
                project(
                    view_proj,
                    (p[0] * k) as f32,
                    (p[1] * k) as f32,
                    size_px,
                    ppp,
                )
            })
            .collect()
    };
    if limit > 0.0 {
        let (inner, outer) = (path(-limit), path(limit));
        let mut mesh = egui::Mesh::default();
        for (a, b) in inner.windows(2).zip(outer.windows(2)) {
            if let ([Some(a0), Some(a1)], [Some(b0), Some(b1)]) = (a, b) {
                let i = mesh.vertices.len() as u32;
                for p in [a0, a1, b0, b1] {
                    mesh.colored_vertex(*p, BAND);
                }
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i + 1, i + 3, i + 2);
            }
        }
        painter.add(Shape::mesh(mesh));
    }
    for run in runs(&path(0.0)) {
        painter.add(Shape::line(run.clone(), Stroke::new(3.4, HALO)));
        painter.add(Shape::line(run, Stroke::new(1.5, LINE)));
    }
    if let Some(p) = project(view_proj, pos[0] as f32, pos[1] as f32, size_px, ppp) {
        painter.circle(p, 8.0, LINE.gamma_multiply(0.55), Stroke::new(1.5, LINE));
        backed_text(
            &painter,
            p - egui::vec2(0.0, 14.0),
            Align2::CENTER_BOTTOM,
            text,
            FontId::proportional(12.0),
            TEXT,
        );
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

/// Each moon's number below it, clear of the resonance labels above; the selected one's in a stronger colour. Each
/// has its place in the ring plane and the radius of its disc.
pub fn paint_names(
    ctx: &egui::Context,
    names: &[(String, [f32; 2], f32, bool)],
    view_proj: Mat4,
    size_px: (f32, f32),
    clip: Option<egui::Rect>,
) {
    const CHOSEN: Color32 = Color32::from_rgb(255, 255, 255);
    let ppp = ctx.pixels_per_point();
    let mut painter = ctx.layer_painter(egui::LayerId::background());
    if let Some(c) = clip {
        painter = painter.with_clip_rect(c);
    }
    for (name, [x, y], radius, chosen) in names {
        let Some(at) = project(view_proj, *x, *y, size_px, ppp) else {
            continue;
        };
        // How large its disc looks: w is the distance along the view.
        let w = (view_proj * Vec4::new(*x, *y, 0.0, 1.0)).w;
        let scale = view_proj.row(1).truncate().length() * 0.5 * size_px.1 / ppp;
        let r = radius * scale / w;
        let color = if *chosen { CHOSEN } else { ALIAS_TEXT };
        if *chosen {
            painter.circle_stroke(at, r + 4.0, Stroke::new(1.5, CHOSEN));
        }
        let below = at + egui::vec2(0.0, r + 7.0);
        let font = FontId::proportional(12.0);
        backed_text(&painter, below, Align2::CENTER_TOP, name, font, color);
    }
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

    /// Labels painted for a moon at `a`: (text, rectangle).
    fn labels(a: Option<f64>, e: f64, size: (f32, f32)) -> Vec<(String, egui::Rect)> {
        let dt = cosmos_core::replay::Header::ring(1, 1).unwrap().dt;
        let (vp, _, _) = Camera::new().matrices(size.0 / size.1);
        let moved = a.map(|a| MoonOrbit { a, e });
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, size.into())),
            ..Default::default()
        };
        let edits = moved.is_some() as usize;
        let mut out = ctx.run_ui(raw, |ui| {
            Overlay::new(dt).paint(ui.ctx(), dt, 1e-5, edits, moved, true, vp, size, None);
        });
        out.textures_delta.clear();
        let text = out.shapes.iter().filter_map(|c| match &c.shape {
            Shape::Text(t) => Some((t.galley.text().to_owned(), t.visual_bounding_rect())),
            _ => None,
        });
        text.filter(|(t, _)| t.contains(" resonance ")).collect()
    }

    #[test]
    fn labels_follow_a_moved_moon_without_overlapping() {
        for size in [(1280.0, 720.0), (1600.0, 960.0), (1024.0, 576.0)] {
            for (a, n) in [(None, 3), (Some(0.9), 3), (Some(0.75), 2), (Some(0.6), 0)] {
                let l = labels(a, 0.0, size);
                assert_eq!(l.len(), n, "{a:?} {l:?}");
                assert!(
                    l.iter()
                        .all(|(t, _)| t.ends_with("moved moon") == a.is_some())
                );
                for w in l.windows(2) {
                    assert!(w[0].1.bottom() <= w[1].1.top(), "{a:?} at {size:?}: {w:?}");
                }
            }
            assert!(labels(Some(0.9), 0.1, size).is_empty(), "eccentric orbit");
        }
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
