//! Heads-up display: telemetry and controls. Restrained dark styling;
//! numbers in monospace; colour only where something needs attention.

use crate::sim::{Clock, STEPS_PER_INNER_ORBIT, hill_radius};
use cosmos_core::scenario::{RING_MOON_A, RING_MOON_MASS, RING_PLANET_MASS};
use cosmos_core::session::Mode;
use cosmos_gpu::ring::Summary;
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
    /// Run file path for Save and Open.
    pub run_path: String,
    /// Result of the last file action: (ok, message).
    pub file_status: Option<(bool, String)>,
    /// Tick typed into the transport's "go to" box.
    pub goto_tick: u64,
    /// Tick under a drag on the timeline (seek on release).
    pub scrub: Option<u64>,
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
            run_path: "ring-run.cosmosrp".into(),
            file_status: None,
            goto_tick: 0,
            scrub: None,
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
    pub save_run: bool,
    pub open_run: bool,
    pub restart_replay: bool,
    /// Seek the replay to this tick.
    pub seek: Option<u64>,
}

/// Closest approach of any tracer to the moon, cumulative since reset.
///
/// Always given in simulation length units (the moon's initial orbital
/// radius is 1). Hill radii are added only when every step since reset used
/// the fixture moon (no edits) and it has mass, so the minimum's epoch and
/// normalization are known; after an edit or with a massless moon there is
/// no Hill conversion, no division by zero and no infinity. Returns the text
/// and whether any tracer was flagged.
pub fn closest_approach(sum: &Summary, gm_moon: f64, edits: usize) -> (String, bool) {
    let flagged = sum.encounter_tracers > 0;
    let d = sum.min_moon_distance;
    let lead = if flagged {
        format!("{} tracers flagged", grouped(sum.encounter_tracers))
    } else {
        "none".to_string()
    };
    if !d.is_finite() {
        return (lead, flagged);
    }
    let mut text = format!("{lead}  (closest {d:.3e} length units since reset");
    let rh = hill_radius(gm_moon, RING_MOON_A);
    if edits == 0 && rh > 0.0 {
        let h = d / rh;
        if h.is_finite() {
            text.push_str(&format!(", {h:.2} R_Hill"));
        }
    }
    text.push(')');
    (text, flagged)
}

/// One line describing the run: recording, replay progress or why not.
fn run_line(clock: &Clock) -> (String, Color32) {
    let run = &clock.run;
    if let Some(why) = run.halted() {
        return (format!("stopped: {why}"), BAD);
    }
    let edits = clock.sim().edits.len();
    match run.mode() {
        Mode::Recording => (
            format!(
                "recording  ·  tick {}  ·  {} edits",
                grouped(run.tick()),
                edits
            ),
            ACCENT,
        ),
        Mode::Unrecorded(why) => (format!("not recorded: {why}"), DIM),
        Mode::Playback => {
            let p = run.player().expect("playback");
            let end = p.replay().final_tick();
            let file = clock
                .source
                .as_ref()
                .and_then(|s| s.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "file".into());
            if p.is_finished() {
                (
                    format!("replay of {file} finished at tick {}", grouped(end)),
                    ACCENT,
                )
            } else {
                let next = p
                    .next_batch()
                    .map(|n| {
                        format!(
                            "  ·  next batch {} (credit {})",
                            grouped(n),
                            grouped(p.credit())
                        )
                    })
                    .unwrap_or_default();
                (
                    format!(
                        "replaying {file}  ·  tick {} of {}{next}",
                        grouped(run.tick()),
                        grouped(end)
                    ),
                    WARN,
                )
            }
        }
    }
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
    let sim = clock.sim();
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
                let (enc, flagged) = closest_approach(sum, sim.moon_gm(), sim.edits.len());
                let enc = if flagged {
                    mono(enc).color(WARN)
                } else {
                    mono(enc)
                };
                row(ui, "Encounters", enc);
                let bad = sum.newton_failures + sum.non_finite_tracers;
                let num = mono(format!(
                    "{} Newton failures, {} non-finite  (max {} iter)",
                    sum.newton_failures, sum.non_finite_tracers, sum.newton_max
                ));
                row(ui, "Numerics", if bad > 0 { num.color(BAD) } else { num });
                ui.separator();
                ui.end_row();
                let (line, color) = run_line(clock);
                row(ui, "Run", mono(line).color(color));
                if let Some(e) = &clock.error {
                    row(ui, "", mono(e.clone()).color(BAD));
                }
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
            let live = !clock.is_playback() && !clock.seeking();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(live, |ui| {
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
            });
            if !live {
                ui.label(
                    RichText::new("Edits come from the run file during a replay.")
                        .color(DIM)
                        .small(),
                );
            }
            ui.label(
                RichText::new("Moon dragging stays disabled until the encounter fallback is validated.")
                    .color(DIM)
                    .small(),
            );
            ui.add_space(6.0);
            ui.label(RichText::new("Run file (record and replay)").color(DIM));
            ui.add(egui::TextEdit::singleline(&mut d.run_path).desired_width(250.0));
            ui.horizontal(|ui| {
                let can_save = !matches!(clock.run.mode(), Mode::Unrecorded(_));
                if ui.add_enabled(can_save, egui::Button::new("Save")).clicked() {
                    act.save_run = true;
                }
                if ui.button("Open and replay").clicked() {
                    act.open_run = true;
                }
                if ui
                    .add_enabled(clock.is_playback(), egui::Button::new("Restart replay"))
                    .clicked()
                {
                    act.restart_replay = true;
                }
            });
            if let Some((ok, msg)) = &d.file_status {
                ui.label(
                    RichText::new(msg.as_str())
                        .color(if *ok { ACCENT } else { BAD })
                        .small(),
                );
            }
            ui.label(
                RichText::new("Reset starts a new recorded run. A bad file leaves the running one untouched.")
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
    transport(ctx, clock, d, &mut act);
    act
}

/// Speed presets on the transport bar, in moon periods per second.
const SPEED_PRESETS: [f64; 5] = [0.1, 0.5, 2.0, 10.0, 100.0];

/// x position of `tick` on a track spanning `rect`.
fn tick_x(rect: egui::Rect, tick: u64, end: u64) -> f32 {
    let f = if end == 0 {
        0.0
    } else {
        tick as f64 / end as f64
    };
    rect.left() + rect.width() * f as f32
}

/// The timeline and transport bar of a replay (package B): recorded
/// boundaries, edit markers with their epochs, the playhead, the terminal
/// tick, scrub-to-seek and marker navigation. Shown during playback only.
fn transport(ctx: &egui::Context, clock: &mut Clock, d: &mut Display, act: &mut Actions) {
    let Some(tl) = clock.timeline.clone() else {
        return;
    };
    let width = (ctx.content_rect().width() - 40.0).max(400.0);
    egui::Window::new(RichText::new("TIMELINE").color(ACCENT).strong())
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -14.0])
        .resizable(false)
        .collapsible(true)
        .min_width(width)
        .max_width(width)
        .show(ctx, |ui| {
            let tick = clock.run.tick();
            let end = tl.final_tick;
            let seeking = clock.seek;
            ui.horizontal(|ui| {
                ui.add_enabled_ui(true, |ui| {
                    if ui.button("|< Start").on_hover_text("Seek to tick 0").clicked() {
                        act.seek = Some(0);
                    }
                    let prev = tl.prev_edit(tick);
                    if ui
                        .add_enabled(prev.is_some(), egui::Button::new("< Edit"))
                        .on_hover_text("Seek to the previous edit")
                        .clicked()
                    {
                        act.seek = prev;
                    }
                    let label = if clock.paused { "Play" } else { "Pause" };
                    if ui.button(label).clicked() {
                        clock.paused = !clock.paused;
                        if let Some(s) = clock.seek.as_mut() {
                            s.resume = !clock.paused;
                        }
                    }
                    let next = tl.next_edit(tick);
                    if ui
                        .add_enabled(next.is_some(), egui::Button::new("Edit >"))
                        .on_hover_text("Seek to the next edit")
                        .clicked()
                    {
                        act.seek = next;
                    }
                    if ui.button("End >|").on_hover_text("Seek to the final tick").clicked() {
                        act.seek = Some(end);
                    }
                });
                ui.separator();
                ui.label(RichText::new("speed").color(DIM));
                for v in SPEED_PRESETS {
                    let on = (clock.speed - v).abs() < 1e-9;
                    if ui.selectable_label(on, format!("{v}")).clicked() {
                        clock.speed = v;
                    }
                }
                ui.label(RichText::new("periods/s").color(DIM));
                ui.separator();
                ui.label(RichText::new("go to tick").color(DIM));
                ui.add(
                    egui::DragValue::new(&mut d.goto_tick)
                        .range(0..=end)
                        .speed(1.0),
                );
                if ui.button("Go").clicked() {
                    act.seek = Some(d.goto_tick);
                }
            });

            // Track.
            let (rect, resp) =
                ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::click_and_drag());
            let track = rect.shrink2(egui::vec2(8.0, 0.0));
            let p = ui.painter_at(rect);
            let mid = track.top() + 30.0;
            p.line_segment(
                [egui::pos2(track.left(), mid), egui::pos2(track.right(), mid)],
                egui::Stroke::new(2.0, Color32::from_rgb(52, 58, 70)),
            );
            // Recorded boundaries, when they are sparse enough to see.
            if tl.boundaries.len() as f32 <= track.width() / 3.0 {
                for &b in &tl.boundaries {
                    let x = tick_x(track, b, end);
                    p.line_segment(
                        [egui::pos2(x, mid - 3.0), egui::pos2(x, mid + 3.0)],
                        egui::Stroke::new(1.0, DIM),
                    );
                }
            }
            // Played part.
            let xh = tick_x(track, tick, end);
            p.line_segment(
                [egui::pos2(track.left(), mid), egui::pos2(xh, mid)],
                egui::Stroke::new(2.0, ACCENT),
            );
            // Edit markers with epoch numbers.
            let font = egui::FontId::monospace(10.0);
            for m in &tl.markers {
                let x = tick_x(track, m.tick, end);
                let tri = vec![
                    egui::pos2(x, mid - 4.0),
                    egui::pos2(x - 5.0, mid - 13.0),
                    egui::pos2(x + 5.0, mid - 13.0),
                ];
                p.add(egui::Shape::convex_polygon(tri, WARN, egui::Stroke::NONE));
                p.text(
                    egui::pos2(x, mid - 15.0),
                    egui::Align2::CENTER_BOTTOM,
                    format!("E{}", m.epoch),
                    font.clone(),
                    WARN,
                );
            }
            // Terminal tick.
            p.text(
                egui::pos2(track.right(), mid + 6.0),
                egui::Align2::RIGHT_TOP,
                grouped(end),
                font.clone(),
                DIM,
            );
            p.text(
                egui::pos2(track.left(), mid + 6.0),
                egui::Align2::LEFT_TOP,
                "0",
                font.clone(),
                DIM,
            );
            // Seek target.
            if let Some(s) = seeking {
                let x = tick_x(track, s.landing.tick, end);
                p.line_segment(
                    [egui::pos2(x, mid - 10.0), egui::pos2(x, mid + 10.0)],
                    egui::Stroke::new(2.0, WARN),
                );
            }
            if let Some(k) = d.scrub {
                let x = tick_x(track, k, end);
                p.line_segment(
                    [egui::pos2(x, mid - 10.0), egui::pos2(x, mid + 10.0)],
                    egui::Stroke::new(1.0, Color32::from_rgb(230, 230, 230)),
                );
            }
            // Playhead.
            p.circle_filled(egui::pos2(xh, mid), 5.0, ACCENT);
            let to_tick = |x: f32| -> u64 {
                let f = ((x - track.left()) / track.width()).clamp(0.0, 1.0) as f64;
                (f * end as f64).round() as u64
            };
            if let Some(pos) = resp.interact_pointer_pos() {
                d.scrub = Some(to_tick(pos.x));
            }
            if (resp.drag_stopped() || resp.clicked())
                && let Some(k) = d.scrub.take()
            {
                act.seek = Some(k);
            }
            if let Some(pos) = resp.hover_pos() {
                let k = to_tick(pos.x);
                let near = tl
                    .markers
                    .iter()
                    .min_by_key(|m| m.tick.abs_diff(k))
                    .filter(|m| (tick_x(track, m.tick, end) - pos.x).abs() < 8.0);
                let text = match near {
                    Some(m) => format!(
                        "edit E{} at tick {}: m/M {:.2e} → {:.2e}",
                        m.epoch,
                        grouped(m.tick),
                        m.before / RING_PLANET_MASS,
                        m.after / RING_PLANET_MASS
                    ),
                    None => {
                        let l = tl.landing(k);
                        if l.exact() {
                            format!("tick {} (a recorded boundary)", grouped(k))
                        } else {
                            format!(
                                "tick {} lies inside a recorded batch; a seek lands at {}",
                                grouped(k),
                                grouped(l.tick)
                            )
                        }
                    }
                };
                resp.on_hover_text(text);
            }

            // Status line.
            let epoch = tl.epoch_at(tick);
            let mass = clock.run.moon_mass();
            let mut line = format!(
                "tick {} of {}  ·  epoch {} of {}  ·  moon m/M {:.2e}  ·  {} batches, {} edits",
                grouped(tick),
                grouped(end),
                epoch,
                tl.markers.len(),
                mass / RING_PLANET_MASS,
                grouped(tl.boundaries.len() as u64 - 1),
                tl.markers.len()
            );
            if epoch > 0 {
                line.push_str("  ·  edited epoch: exploratory");
            }
            ui.label(mono(line));
            if let Some(s) = seeking {
                let how = if s.restarted {
                    "replaying from the fixture"
                } else {
                    "continuing forward"
                };
                let mut t = format!(
                    "seeking to tick {} ({how}, whole recorded batches)  ·  now at {}  ·  edits disabled",
                    grouped(s.landing.tick),
                    grouped(tick)
                );
                if !s.landing.exact() {
                    t.push_str(&format!(
                        "  ·  {} lies inside a recorded batch",
                        grouped(s.landing.requested)
                    ));
                }
                ui.label(mono(t).color(WARN));
            } else if let Some(l) = clock.last_landing {
                let t = if l.exact() {
                    format!("seek landed exactly at tick {}", grouped(l.tick))
                } else {
                    format!(
                        "seek to {} landed at {}, the last recorded boundary before it (a replay never splits a batch)",
                        grouped(l.requested),
                        grouped(l.tick)
                    )
                };
                ui.label(mono(t).color(DIM));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flagged() -> Summary {
        Summary {
            encounter_tracers: 3,
            encounter_steps: 40,
            min_moon_distance: 0.004,
            ..Default::default()
        }
    }

    #[test]
    fn unedited_run_shows_length_and_hill_units() {
        let (text, warn) = closest_approach(&flagged(), RING_MOON_MASS, 0);
        assert!(warn);
        let rh = hill_radius(RING_MOON_MASS, 1.0);
        assert!(text.contains("4.000e-3 length units since reset"), "{text}");
        assert!(
            text.contains(&format!("{:.2} R_Hill", 0.004 / rh)),
            "{text}"
        );
    }

    /// Review 001 risk 2: a flagged run, then the moon's mass is changed and
    /// the moon removed while paused. The minimum stays in length units with
    /// no Hill conversion, infinity or NaN.
    #[test]
    fn flagged_run_then_mass_change_and_removal_drop_hill_units() {
        let sum = flagged();
        for (gm, edits) in [(6e-5, 1), (0.0, 2), (RING_MOON_MASS, 3)] {
            let (text, warn) = closest_approach(&sum, gm, edits);
            assert!(warn);
            assert!(text.contains("4.000e-3 length units since reset"), "{text}");
            assert!(!text.contains("R_Hill"), "{text}");
            assert!(!text.contains("inf") && !text.contains("NaN"), "{text}");
        }
        // Massless fixture moon without edits: no normalization either.
        let (text, _) = closest_approach(&sum, 0.0, 0);
        assert!(!text.contains("R_Hill") && !text.contains("inf"), "{text}");
    }

    #[test]
    fn no_minimum_yet_says_none() {
        let sum = Summary {
            min_moon_distance: f64::INFINITY,
            ..Default::default()
        };
        assert_eq!(
            closest_approach(&sum, RING_MOON_MASS, 0),
            ("none".into(), false)
        );
    }
}
