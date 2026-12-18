//! Heads-up display: telemetry and controls. Restrained dark styling;
//! numbers in monospace; colour only where something needs attention.

use crate::sim::{Clock, STEPS_PER_INNER_ORBIT, hill_radius};
use cosmos_core::scenario::{RING_MOON_MASS, RING_PLANET_MASS};
use cosmos_reference::comparison::moon_period;
use egui::{Color32, RichText};

pub struct Display {
    pub color_mode: u32,
    pub color_gain: f32,
    pub intensity: f32,
    pub sprite_px: f32,
    pub exposure: f32,
    pub show_orbit: bool,
    pub show_hud: bool,
    /// Moon mass ratio m_moon / m_planet being edited (applied on request).
    pub moon_ratio: f64,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            color_mode: 0,
            color_gain: 6000.0,
            intensity: 0.018,
            sprite_px: 1.25,
            exposure: 1.3,
            show_orbit: true,
            show_hud: true,
            moon_ratio: RING_MOON_MASS / RING_PLANET_MASS,
        }
    }
}

/// Frame statistics shown in the HUD.
#[derive(Default)]
pub struct Stats {
    pub fps: f64,
    pub frame_ms_mean: f64,
    pub frame_ms_p95: f64,
    pub frame_ms_p99: f64,
    pub physics_ms_per_step: Option<f64>,
    pub render_ms: Option<f64>,
    pub actual_speed: f64,
    pub surface: (u32, u32),
    pub present_mode: String,
}

#[derive(Default)]
pub struct Actions {
    pub reset_sim: bool,
    pub reset_camera: bool,
}

const ACCENT: Color32 = Color32::from_rgb(150, 178, 214);
const DIM: Color32 = Color32::from_rgb(120, 126, 138);
const WARN: Color32 = Color32::from_rgb(230, 170, 90);
const BAD: Color32 = Color32::from_rgb(235, 100, 90);

pub fn style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.window_fill = Color32::from_rgba_unmultiplied(10, 12, 16, 228);
    v.panel_fill = v.window_fill;
    v.window_stroke = egui::Stroke::new(1.0, Color32::from_rgb(34, 38, 46));
    v.override_text_color = Some(Color32::from_rgb(208, 212, 220));
    v.selection.bg_fill = Color32::from_rgb(54, 72, 98);
    v.widgets.inactive.bg_fill = Color32::from_rgb(26, 29, 36);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(26, 29, 36);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(38, 43, 52);
    v.window_shadow = egui::Shadow::NONE;
    v.window_corner_radius = egui::CornerRadius::same(4);
    ctx.set_visuals(v);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 5.0);
        s.spacing.window_margin = egui::Margin::same(12);
    });
}

fn row(ui: &mut egui::Ui, label: &str, value: RichText) {
    ui.label(RichText::new(label).color(DIM));
    ui.label(value.monospace());
    ui.end_row();
}

fn mono(s: impl Into<String>) -> RichText {
    RichText::new(s.into()).monospace()
}

fn grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn ui(ctx: &egui::Context, clock: &mut Clock, d: &mut Display, st: &Stats) -> Actions {
    let mut act = Actions::default();
    if !d.show_hud {
        return act;
    }
    let sim = &clock.sim;
    let sum = &clock.summary;

    egui::Window::new(
        RichText::new("COSMOS ENGINE  ·  RING")
            .color(ACCENT)
            .strong(),
    )
    .anchor(egui::Align2::LEFT_TOP, [14.0, 14.0])
    .resizable(false)
    .collapsible(true)
    .title_bar(true)
    .show(ctx, |ui| {
        egui::Grid::new("telemetry")
            .num_columns(2)
            .spacing([18.0, 4.0])
            .show(ui, |ui| {
                row(ui, "Frame rate", mono(format!("{:>6.1} fps", st.fps)));
                row(
                    ui,
                    "Frame time",
                    mono(format!(
                        "{:.2} ms  p95 {:.2}  p99 {:.2}",
                        st.frame_ms_mean, st.frame_ms_p95, st.frame_ms_p99
                    )),
                );
                let phys = st
                    .physics_ms_per_step
                    .map(|m| {
                        format!(
                            "{:.3} ms/step  ({:.3} ns/tracer-step, {} steps this frame)",
                            m,
                            m * 1e6 / sim.n as f64,
                            clock.steps_last_frame
                        )
                    })
                    .unwrap_or_else(|| "–".into());
                row(ui, "GPU physics", mono(phys));
                row(
                    ui,
                    "GPU render",
                    mono(
                        st.render_ms
                            .map(|m| format!("{m:.3} ms"))
                            .unwrap_or("–".into()),
                    ),
                );
                row(
                    ui,
                    "Surface",
                    mono(format!(
                        "{}×{}  {}",
                        st.surface.0, st.surface.1, st.present_mode
                    )),
                );
                ui.separator();
                ui.end_row();
                row(
                    ui,
                    "Tracers",
                    mono(format!("{}  GPU-resident", grouped(sim.n as u64))),
                );
                row(
                    ui,
                    "Integrator",
                    mono(format!(
                        "Wisdom–Holman, polar f32, {STEPS_PER_INNER_ORBIT:.0} steps/inner orbit"
                    )),
                );
                row(
                    ui,
                    "Step",
                    mono(format!("{}  (Δt {:.5})", grouped(sim.step), sim.dt)),
                );
                row(
                    ui,
                    "Simulated",
                    mono(format!("{:.3} moon periods", clock.moon_periods_elapsed())),
                );
                let speed = if clock.paused {
                    RichText::new("paused").monospace().color(DIM)
                } else if clock.limited {
                    mono(format!(
                        "{:.2} / {:.2} periods/s  physics-limited",
                        st.actual_speed, clock.speed
                    ))
                    .color(WARN)
                } else {
                    mono(format!("{:.2} periods/s", st.actual_speed))
                };
                row(ui, "Speed", speed);
                row(
                    ui,
                    "Moon",
                    mono(format!(
                        "m/M = {:.2e}   edits {}",
                        sim.moon_gm() / RING_PLANET_MASS,
                        sim.edits.len()
                    )),
                );
                ui.separator();
                ui.end_row();
                let rh = hill_radius(sim.moon_gm(), 1.0);
                let enc = if sum.encounter_tracers > 0 {
                    mono(format!(
                        "{} tracers flagged  (closest {:.2} R_Hill)",
                        grouped(sum.encounter_tracers),
                        sum.min_moon_distance / rh
                    ))
                    .color(WARN)
                } else if rh > 0.0 && sum.min_moon_distance.is_finite() {
                    mono(format!(
                        "none  (closest {:.1} R_Hill)",
                        sum.min_moon_distance / rh
                    ))
                } else {
                    mono("none")
                };
                row(ui, "Encounters", enc);
                let bad = sum.newton_failures + sum.non_finite_tracers;
                let num = mono(format!(
                    "{} Newton failures, {} non-finite  (max {} iter)",
                    sum.newton_failures, sum.non_finite_tracers, sum.newton_max
                ));
                row(ui, "Numerics", if bad > 0 { num.color(BAD) } else { num });
            });
    });

    egui::Window::new(RichText::new("CONTROLS").color(ACCENT).strong())
        .anchor(egui::Align2::RIGHT_TOP, [-14.0, 14.0])
        .resizable(false)
        .collapsible(true)
        .default_width(270.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let label = if clock.paused { "Resume" } else { "Pause" };
                if ui.button(label).clicked() {
                    clock.paused = !clock.paused;
                }
                if ui.button("Reset simulation").clicked() {
                    act.reset_sim = true;
                }
                if ui.button("Reset view").clicked() {
                    act.reset_camera = true;
                }
            });
            ui.add_space(4.0);
            ui.label(RichText::new("Simulation speed (moon periods / s)").color(DIM));
            ui.add(
                egui::Slider::new(&mut clock.speed, 0.01..=300.0)
                    .logarithmic(true)
                    .max_decimals(2),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Moon mass  m/M  (applied at the next step)").color(DIM));
            ui.add(
                egui::Slider::new(&mut d.moon_ratio, 1e-7..=3e-4)
                    .logarithmic(true)
                    .custom_formatter(|v, _| format!("{v:.2e}")),
            );
            ui.horizontal(|ui| {
                if ui.button("Apply").clicked() {
                    clock.pending_gm = Some(d.moon_ratio * RING_PLANET_MASS);
                }
                if ui.button("Massless").clicked() {
                    clock.pending_gm = Some(0.0);
                }
                if ui.button("Fixture").clicked() {
                    d.moon_ratio = RING_MOON_MASS / RING_PLANET_MASS;
                    clock.pending_gm = Some(RING_MOON_MASS);
                }
            });
            ui.label(
                RichText::new("Moon dragging stays disabled until the encounter fallback is validated.")
                    .color(DIM)
                    .small(),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Display").color(DIM));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.color_mode, 0, "Density");
                ui.selectable_value(&mut d.color_mode, 1, "Radial velocity");
            });
            if d.color_mode == 1 {
                ui.add(
                    egui::Slider::new(&mut d.color_gain, 100.0..=200000.0)
                        .logarithmic(true)
                        .text("gain"),
                );
                ui.label(
                    RichText::new("v_r / |v|: blue inward, amber outward, measured from the simulation.")
                        .color(DIM)
                        .small(),
                );
            }
            ui.add(egui::Slider::new(&mut d.intensity, 0.005..=0.5).logarithmic(true).text("brightness"));
            ui.add(egui::Slider::new(&mut d.sprite_px, 0.75..=4.0).text("sprite px"));
            ui.add(egui::Slider::new(&mut d.exposure, 0.2..=6.0).logarithmic(true).text("exposure"));
            ui.checkbox(&mut d.show_orbit, "Moon orbit");
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "Drag: orbit · Right/middle drag: pan · Wheel: zoom\nSpace pause · R reset · C view · [ ] speed · M colour · H HUD\nPlanet and moon discs are markers; both are point masses. T_moon = {:.4}",
                    moon_period()
                ))
                .color(DIM)
                .small(),
            );
        });
    act
}
