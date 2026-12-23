//! Pushing a moon that is on its way.
//!
//! Time stands still while the player pulls an arrow out of a moon. The push is
//! added to the motion it has, and the line shows the path this gives. It is
//! worked out with the steps that the run itself will take, so the pull of the
//! other moons is in it. In the record this is an ordinary throw.
//!
//! It starts with the right mouse button on a moon, and that button sends the
//! moon off when it is let go. Started from the moon panel, a click does. Nothing
//! of it is on screen otherwise.

use crate::Gfx;
use crate::guides::{self, HALO, TEXT, backed_text};
use crate::sim::MoonChange;
use cosmos_core::Vec3;
use cosmos_core::replay::{MOVE_R_MAX, MOVE_R_MIN, MoonMove};
use cosmos_gpu::ring::RingSim;
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Moon, Moons, PLANET_DISC, disc_radius};
use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, vec2};
use glam::{Mat4, Vec4};
use std::f64::consts::TAU;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::keyboard::{Key, NamedKey};

/// A pull of length 1, the distance from the planet to where the ring's own
/// moon starts, adds this much of the speed of a round orbit.
const STRENGTH: f64 = 0.6;
/// This close to the moon, in points, the arrow is not out yet and nothing
/// changes. On a larger disc, as far as that goes.
const REST: f32 = 8.0;
/// Points of a path in each step, and the most steps it can have.
const FINE: u32 = 8;
const LONGEST: u32 = 400;

/// Brighter than the resonance guides, which are gold too.
const LINE: Color32 = Color32::from_rgb(255, 226, 160);
const ARROW: Color32 = Color32::from_rgb(255, 250, 238);
const GREY: Color32 = Color32::from_rgb(140, 142, 148);

const PULL: &str = "Pull to push it. Let go here and nothing changes.";
const POINT: &str = "Point where to push it and click. Esc leaves it alone.";
const TOO_FAR: &str = "Only a moon at radius 0.45 to 1.0 can be pushed.";
/// A push lies in the ring's plane, and so does what the record takes.
const TILTED: &str = "Only a moon in the ring's plane can be pushed.";
const TOO_WILD: &str = "No moon may have such an orbit. Pull another way.";

/// Whether the record takes a moon with this motion. The limits are those of a
/// throw.
fn is_allowed(m: &Moon) -> bool {
    let pos = [m.r.x, m.r.y];
    let round = MoonMove::circular(0, pos, m.gm).vel;
    let push = [m.v.x - round[0], m.v.y - round[1]];
    // It gives back less than it was asked for if that is too much.
    let got = MoonMove::thrown(0, pos, push, m.gm);
    is_near(m) && (got.vel[0] - m.v.x).hypot(got.vel[1] - m.v.y) < 1e-9
}

fn is_near(m: &Moon) -> bool {
    // Rounding may put the ring's own moon a hair outside.
    (MOVE_R_MIN - 1e-9..=MOVE_R_MAX + 1e-9).contains(&m.r.norm())
}

/// The moons at the last step boundary, or the one moon of a ring without others.
fn moons_of(sim: &RingSim) -> Moons {
    let one = || Moons::new(sim.two_body.gm_central, sim.dt, sim.shown_moons(0.0));
    sim.moons().cloned().unwrap_or_else(one)
}

/// What a push does to a moon.
#[derive(Clone, Debug)]
pub struct Push {
    /// The moon at the last step boundary. From there it comes to where it is
    /// shown now, and has its new velocity there, so nothing jumps.
    start: Moon,
    /// How much of what was asked for it gets, and that as a share of its speed.
    given: f64,
    part: f64,
    path: Path,
}

impl Push {
    /// `push` is added to the velocity of moon `id` where it is shown, `tau`
    /// after the step boundary that `all` are at. If the orbit would be one that
    /// no moon may have, it gets as much of the push as possible.
    fn new(all: &Moons, tau: f64, id: u32, push: Vec3) -> Result<Self, &'static str> {
        let m = all.get(id).ok_or(TOO_FAR)?;
        if !all.ahead(tau).iter().any(|x| (x.id, x.gm) == (id, m.gm)) {
            // It has just merged, and that is not in the run yet.
            return Err(TOO_WILD);
        }
        // There, as if there were only the planet, and back. What others do to
        // it meanwhile cancels out, and no push gives exactly what it was.
        let mu = all.gm_central + m.gm;
        let (r, v, _) = kepler_drift(mu, m.r, m.v, tau).map_err(|_| TOO_WILD)?;
        let start = |given: f64| {
            let (r, v, _) = kepler_drift(mu, r, v + push * given, -tau).ok()?;
            Some(Moon { r, v, ..*m })
        };
        let fits = |given: f64| start(given).filter(is_allowed);
        let (given, start) = match (fits(1.0), fits(0.0)) {
            (Some(m), _) => (1.0, m),
            (None, Some(mut m)) => {
                let (mut some, mut much) = (0.0, 1.0);
                for _ in 0..40 {
                    let half = 0.5 * (some + much);
                    match fits(half) {
                        Some(then) => (some, m) = (half, then),
                        None => much = half,
                    }
                }
                (some, m)
            }
            (None, None) if start(0.0).is_some_and(|m| is_near(&m)) => return Err(TOO_WILD),
            (None, None) => return Err(TOO_FAR),
        };
        let mut then = all.clone();
        *then.get_mut(id).ok_or(TOO_FAR)? = start;
        Ok(Self {
            start,
            given,
            part: given * push.norm() / v.norm(),
            path: Path::new(then, tau, id),
        })
    }

    fn change(&self) -> MoonChange {
        let m = &self.start;
        let pos = [m.r.x, m.r.y];
        let round = MoonMove::circular(0, pos, m.gm).vel;
        let push = [m.v.x - round[0], m.v.y - round[1]];
        MoonChange::Steer {
            id: m.id,
            pos,
            push,
        }
    }

    fn text(&self) -> String {
        let Path { near, far, .. } = self.path;
        let orbit = match self.path.hits {
            Some(Some(other)) => format!("hits moon {}", other + 1),
            Some(None) => "falls onto the planet".into(),
            None if far - near < 0.002 => format!("orbit radius {near:.3}"),
            None => format!("orbit from {near:.3} to {far:.3}"),
        };
        let percent = 100.0 * self.part;
        let digits = usize::from(percent < 9.95);
        let most = if self.given < 1.0 {
            ", the most it may get"
        } else {
            ""
        };
        format!("push {percent:.digits$}%{most} · {orbit}")
    }
}

/// Where a moon goes: once around the planet, or until it hits something.
#[derive(Clone, Debug)]
struct Path {
    points: Vec<[f64; 2]>,
    near: f64,
    far: f64,
    /// It ends at this moon, or at the planet.
    hits: Option<Option<u32>>,
}

impl Path {
    /// From `tau` after the step boundary that `all` are at.
    fn new(mut all: Moons, tau: f64, id: u32) -> Self {
        let dt = all.dt;
        let mut path = Self {
            points: Vec::new(),
            near: f64::MAX,
            far: 0.0,
            hits: None,
        };
        let mut left = TAU;
        let mut from = tau / dt;
        for _ in 0..LONGEST {
            let before = all.clone();
            all.step();
            let Some(a) = before.get(id) else { break };
            // What touched in this step, and when in it.
            let mut new = all.impacts.iter().filter(|i| i.steps == 1);
            let hit = new.find(|i| i.id == id || i.into == Some(id));
            let part = |s: f64| match (hit, all.get(id)) {
                (None, Some(b)) => Some(between(a, b, dt, s)),
                _ => before.at(s * dt).get(id).map(|m| m.r),
            };
            let until = hit.map_or(1.0, |i| (i.at - 1e-9).max(from));
            for k in 0..=FINE {
                let s = from + (until - from) * f64::from(k) / f64::from(FINE);
                if let Some(r) = part(s)
                    && path.add([r.x, r.y], &mut left)
                {
                    return path;
                }
            }
            if let Some(i) = hit {
                path.hits = Some(if i.id == id { i.into } else { Some(i.id) });
                break;
            }
            from = 0.0;
        }
        path
    }

    /// Add a point. True if that closes the round, of which `left` is missing.
    fn add(&mut self, p: [f64; 2], left: &mut f64) -> bool {
        let mut p = p;
        if let Some(&[x, y]) = self.points.last() {
            let turn = (x * p[1] - y * p[0]).atan2(x * p[0] + y * p[1]);
            if turn >= *left {
                let s = *left / turn;
                p = [x + (p[0] - x) * s, y + (p[1] - y) * s];
            }
            *left -= turn;
        }
        let r = p[0].hypot(p[1]);
        (self.near, self.far) = (self.near.min(r), self.far.max(r));
        self.points.push(p);
        *left <= 0.0
    }
}

/// A share `s` of the way from `a` to `b`, which takes the time `h`. Within a
/// step this is off by less than a hundredth of a moon's radius.
fn between(a: &Moon, b: &Moon, h: f64, s: f64) -> Vec3 {
    let (s2, s3) = (s * s, s * s * s);
    a.r * (2.0 * s3 - 3.0 * s2 + 1.0)
        + b.r * (3.0 * s2 - 2.0 * s3)
        + (a.v * (s3 - 2.0 * s2 + s) + b.v * (s3 - s2)) * h
}

/// How the scene is seen: the view and where from, its size in pixels, and how
/// many of them make a point.
#[derive(Clone, Copy, Debug)]
pub struct Sight {
    pub view: Mat4,
    pub eye: glam::Vec3,
    pub size: (f32, f32),
    pub ppp: f32,
}

impl Sight {
    fn see(&self, [x, y]: [f64; 2]) -> Option<Pos2> {
        guides::project(self.view, x as f32, y as f32, self.size, self.ppp)
    }

    /// The same, unless the planet stands before it.
    fn see_past_planet(&self, p: [f64; 2]) -> Option<Pos2> {
        let way = glam::Vec3::new(p[0] as f32, p[1] as f32, 0.0) - self.eye;
        let near = (-self.eye.dot(way) / way.length_squared()).clamp(0.0, 1.0);
        let open = (self.eye + way * near).length() > PLANET_DISC as f32;
        open.then(|| self.see(p)).flatten()
    }

    /// How large `radius` looks at `p`, in points.
    fn large(&self, [x, y]: [f64; 2], radius: f64) -> f32 {
        let deep = (self.view * Vec4::new(x as f32, y as f32, 0.0, 1.0)).w;
        let scale = self.view.row(1).truncate().length() * 0.5 * self.size.1 / self.ppp;
        radius as f32 * scale / deep.max(1e-6)
    }
}

/// A moon that is being aimed.
#[derive(Clone, Debug)]
pub struct Aim {
    id: u32,
    /// Letting go of this button sends it off. Whether it is down.
    by: MouseButton,
    held: bool,
    was_paused: bool,
    /// The step the run stands at.
    tick: u64,
    /// Where the moon is shown, how far from it the arrow starts, in points, and
    /// where the pointer is in the ring's plane, once it is off the moon.
    at: [f64; 2],
    rest: f32,
    tip: Option<[f64; 2]>,
    /// What letting go does now. `None`: nothing.
    pub push: Option<Result<Push, &'static str>>,
    /// What that was worked out from.
    known: Option<([f64; 3], usize)>,
}

impl Aim {
    pub fn new(id: u32, by: MouseButton, held: bool, was_paused: bool, tick: u64) -> Self {
        Self {
            id,
            by,
            held,
            was_paused,
            tick,
            at: [0.0; 2],
            rest: REST,
            tip: None,
            push: None,
            known: None,
        }
    }

    /// The pointer is at `pointer`, in pixels, or nowhere in particular. False
    /// if there is no such moon any more.
    pub fn follow(
        &mut self,
        sim: &RingSim,
        tau: f64,
        sight: &Sight,
        pointer: Option<(f64, f64)>,
    ) -> bool {
        let all = moons_of(sim);
        let shown = all.ahead(tau);
        let Some(m) = shown.iter().find(|m| m.id == self.id) else {
            return false;
        };
        self.at = [m.r.x, m.r.y];
        self.rest = REST.max(sight.large(self.at, disc_radius(m.gm)));
        let why = match all.get(self.id) {
            Some(m) if m.r.z != 0.0 || m.v.z != 0.0 => Some(TILTED),
            Some(m) if is_near(m) => None,
            _ => Some(TOO_FAR),
        };
        if let Some(why) = why {
            (self.tip, self.push, self.known) = (None, Some(Err(why)), None);
            return true;
        }
        let far = |p: (f64, f64)| {
            let at = sight.see(self.at)?;
            let p = Pos2::new(p.0 as f32 / sight.ppp, p.1 as f32 / sight.ppp);
            Some(at.distance(p)).filter(|far| *far > self.rest)
        };
        let Some((p, far)) = pointer.and_then(|p| Some((p, far(p)?))) else {
            (self.tip, self.push, self.known) = (None, None, None);
            return true;
        };
        // Over the horizon there is no such place. The arrow stays as it was.
        self.tip = crate::camera::ring_plane(sight.view, p, sight.size).or(self.tip);
        let Some(tip) = self.tip else { return true };
        // It grows from nothing where the arrow starts.
        let out = f64::from(1.0 - self.rest / far);
        let round = ((all.gm_central + m.gm) / m.r.norm()).sqrt();
        let k = STRENGTH * round * out;
        let push = Vec3::new(tip[0] - self.at[0], tip[1] - self.at[1], 0.0) * k;
        let known = ([push.x, push.y, m.gm], sim.edits.len());
        if self.known != Some(known) {
            self.known = Some(known);
            self.push = Some(Push::new(&all, tau, self.id, push));
        }
        true
    }

    /// A mouse button went down or up. `Some` if that is the end: true to send
    /// the moon off, false to leave it alone.
    pub fn button(&mut self, button: MouseButton, down: bool, over_ui: bool) -> Option<bool> {
        match (button == self.by, down) {
            (true, true) => self.held |= !over_ui,
            (true, false) => return self.held.then_some(true),
            // Any other one calls it off.
            (false, true) if !over_ui => return Some(false),
            (false, _) => {}
        }
        None
    }

    /// What letting go now does to the moon.
    pub fn change(&self) -> Option<MoonChange> {
        let push = self.push.as_ref()?.as_ref().ok()?;
        Some(push.change())
    }

    pub fn paint(&self, ctx: &egui::Context, sight: &Sight, clip: Option<Rect>) {
        let mut painter = ctx.layer_painter(egui::LayerId::background());
        if let Some(c) = clip {
            painter = painter.with_clip_rect(c);
        }
        let Some(moon) = sight.see(self.at) else {
            return;
        };
        let line = |points: Vec<Pos2>, wide: f32, color: Color32| {
            painter.add(Shape::line(points.clone(), Stroke::new(wide + 1.9, HALO)));
            painter.add(Shape::line(points, Stroke::new(wide, color)));
        };
        let push = self.push.as_ref().and_then(|p| p.as_ref().ok());
        if let Some(path) = push.map(|p| &p.path) {
            let seen = path.points.iter().map(|p| sight.see_past_planet(*p));
            let seen: Vec<_> = seen.collect();
            for part in seen.split(Option::is_none).filter(|p| p.len() > 1) {
                line(part.iter().flatten().copied().collect(), 2.2, LINE);
            }
            if let (Some(_), Some(Some(p))) = (path.hits, seen.last()) {
                for d in [vec2(6.0, 6.0), vec2(6.0, -6.0)] {
                    line(vec![*p - d, *p + d], 2.0, ARROW);
                }
            }
        }
        painter.circle_stroke(moon, self.rest, Stroke::new(1.5, LINE));
        let mut up = false;
        if let Some(tip) = self.tip.and_then(|t| sight.see(t)) {
            let (way, given) = (tip - moon, push.map_or(1.0, |p| p.given as f32));
            let (dir, long) = (way.normalized(), way.length() - self.rest);
            let from = moon + dir * self.rest;
            let end = from + dir * long * given;
            let color = if push.is_some() { ARROW } else { GREY };
            if given < 1.0 {
                // The pointer is farther out than the push can go.
                painter.line_segment([end, tip], Stroke::new(1.0, GREY));
            }
            let head = (long * given).min(11.0);
            let neck = end - dir * head;
            line(vec![from, neck], 2.2, color);
            let side = dir.rot90() * head * 0.5;
            let head = vec![end, neck + side, neck - side];
            painter.add(Shape::convex_polygon(head, color, Stroke::new(1.0, HALO)));
            up = dir.y < 0.0;
        }
        let text = match &self.push {
            None if self.by == MouseButton::Left => POINT.into(),
            None => PULL.into(),
            Some(Ok(p)) => p.text(),
            Some(Err(why)) => (*why).into(),
        };
        // On the side where the arrow is not. The moon's number is below it.
        let (off, align) = match up {
            true => (self.rest + 24.0, Align2::CENTER_TOP),
            false => (-self.rest - 7.0, Align2::CENTER_BOTTOM),
        };
        let font = FontId::proportional(12.0);
        backed_text(&painter, moon + vec2(0.0, off), align, &text, font, TEXT);
    }
}

impl Gfx {
    pub(crate) fn sight(&self) -> Sight {
        let (view, size) = self.view();
        Sight {
            view,
            eye: self.camera.eye(),
            size,
            ppp: self.window.scale_factor() as f32,
        }
    }

    /// Time stands still until moon `id` is sent off by letting go of `by`.
    fn take_aim(&mut self, id: u32, by: MouseButton, held: bool) {
        self.clock.selected = id;
        let (paused, tick) = (self.clock.paused, self.clock.run.tick());
        self.aim = Some(Aim::new(id, by, held, paused, tick));
        self.clock.paused = true;
        self.follow_aim();
    }

    /// Once a frame. What is drawn after this is what letting go does.
    pub(crate) fn follow_aim(&mut self) {
        let Some(mut a) = self.aim.take() else { return };
        // Another run, or it goes back in time: that decides whether it plays.
        if !self.clock.can_move_moon() || self.clock.run.tick() != a.tick {
            return;
        }
        // On its way from the button to the moon the pointer means nothing yet.
        let idle = !a.held && self.egui_ctx.is_pointer_over_egui();
        let pointer = (!idle).then_some(self.mouse);
        let (sim, tau) = (self.clock.sim(), self.clock.tau());
        if a.follow(sim, tau, &self.sight(), pointer) {
            self.aim = Some(a);
        } else {
            self.clock.paused = a.was_paused;
        }
    }

    /// Send the moon off, or leave it alone.
    pub(crate) fn end_aim(&mut self, go: bool) {
        let Some(a) = self.aim.take() else { return };
        self.clock.paused = a.was_paused;
        if let Some(change) = a.change().filter(|_| go) {
            self.clock.pending_moons.push(change);
            // Whoever went back to push it another way wants to see it.
            self.clock.paused &= !self.clock.looking_back();
        }
    }

    /// The button in the moon panel.
    pub(crate) fn toggle_aim(&mut self) {
        if self.aim.is_some() {
            self.end_aim(false);
        } else if let Some(m) = self.clock.selected() {
            self.take_aim(m.id, MouseButton::Left, false);
        }
    }

    /// What an input event means for the aim. True if it means nothing else.
    pub(crate) fn aim_input(&mut self, event: &WindowEvent, over_ui: bool) -> bool {
        let Some(a) = self.aim.as_mut() else {
            let right = matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Right,
                    ..
                }
            );
            if right
                && !over_ui
                && self.drag.is_none()
                && let Some(d) = self.drag_from_pointer()
            {
                self.take_aim(d.id, MouseButton::Right, true);
            }
            return self.aim.is_some();
        };
        match event {
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(go) = a.button(*button, *state == ElementState::Pressed, over_ui) {
                    self.end_aim(go);
                }
                true
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = (position.x, position.y);
                true
            }
            WindowEvent::Focused(false) => {
                self.end_aim(false);
                false
            }
            // Any other key would have to wait until this is over.
            WindowEvent::KeyboardInput { event, .. } => {
                if event.logical_key == Key::Named(NamedKey::Escape) {
                    self.end_aim(false);
                }
                true
            }
            _ => false,
        }
    }

    /// `--script-aim`: pull the arrow this far out of the selected moon, or let
    /// go.
    pub(crate) fn script_aim(&mut self, pull: Option<[f64; 2]>) {
        let Some([x, y]) = pull else {
            return self.end_aim(true);
        };
        let (Some(m), sight) = (self.clock.selected(), self.sight()) else {
            return;
        };
        if let Some(p) = sight.see([m.r.x + x, m.r.y + y]) {
            self.mouse = ((p.x * sight.ppp).into(), (p.y * sight.ppp).into());
        }
        if self.aim.is_none() {
            self.take_aim(m.id, MouseButton::Right, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;
    use crate::sim::Clock;

    const DT: f64 = 0.16;

    fn moon(id: u32, gm: f64, r: [f64; 2], push: [f64; 2]) -> Moon {
        let m = MoonMove::thrown(0, r, push, gm);
        let [r, v] = [m.pos, m.vel].map(|[x, y]| Vec3::new(x, y, 0.0));
        Moon { id, gm, r, v }
    }

    fn sight(distance: f32) -> Sight {
        let (mut c, size) = (Camera::new(), (1600.0, 960.0));
        c.now.distance = distance;
        let view = c.matrices(size.0 / size.1).0;
        Sight {
            view,
            eye: c.eye(),
            size,
            ppp: 1.0,
        }
    }

    /// Distance of `p` from the line.
    fn off(path: &Path, p: Vec3) -> f64 {
        let all = path.points.windows(2).map(|w| {
            let [a, b] = [w[0], w[1]].map(|[x, y]| Vec3::new(x, y, 0.0));
            let (d, q) = (b - a, p - a);
            let s = (q.dot(d) / d.norm2().max(1e-300)).clamp(0.0, 1.0);
            (q - d * s).norm()
        });
        all.fold(f64::MAX, f64::min)
    }

    /// Once around, wherever in a step the moon is shown, alone or with others
    /// that pull at it: the moon goes along the line, and starts with the push
    /// added to what it had.
    #[test]
    fn a_moon_goes_where_the_line_says() {
        let alone = vec![moon(0, 1e-5, [0.7, 0.1], [0.1, 0.15])];
        let mut several = alone.clone();
        several.push(moon(4, 2e-4, [0.3, 0.75], [0.0; 2]));
        several.push(moon(7, 1e-4, [-0.6, 0.0], [0.05, 0.0]));
        for list in [alone, several] {
            let mut all = Moons::new(1.0, DT, list);
            all.step();
            for tau in [0.0, 0.3 * DT, 0.95 * DT] {
                let shown = all.ahead(tau)[0];
                let push = Vec3::new(0.04, -0.06, 0.0);
                let p = Push::new(&all, tau, 0, push).unwrap();
                assert_eq!(p.given, 1.0);
                let mut then = all.clone();
                *then.get_mut(0).unwrap() = p.start;
                let now = then.ahead(tau)[0];
                let jump = (now.r - shown.r).norm();
                assert!(jump < 1e-5, "it jumped by {jump}");
                assert!((now.v - shown.v - push).norm() < 1e-4);
                assert_eq!(p.path.hits, None);
                let mut turned = 0.0;
                let mut last = now.r;
                for k in 1.. {
                    let m = then.ahead(tau + 0.23 * DT * k as f64);
                    let r = if k < 60 { m[0].r } else { break };
                    turned += last.cross(r).z.atan2(last.dot(r));
                    last = r;
                    if turned > TAU {
                        break;
                    }
                    assert!(off(&p.path, r) < 3e-4, "{} at step {k}", off(&p.path, r));
                }
                let ends = [p.path.points[0], *p.path.points.last().unwrap()];
                let round = ends.map(|p| p[1].atan2(p[0]));
                assert!((round[0] - round[1]).abs() < 1e-3, "once around: {round:?}");
            }
        }
    }

    /// A small push of a moon on a stretched orbit changes it a little. It does
    /// not make it round, and no push at all would change nothing.
    #[test]
    fn a_push_is_added_to_the_motion_there_is() {
        let m = moon(0, 1e-5, [0.7, 0.0], [0.0, 0.12]);
        let all = Moons::new(1.0, DT, vec![m]);
        let (a, e) = m.orbit(1.0).unwrap();
        assert!(e > 0.19);
        let shape = |push: f64| {
            let p = Push::new(&all, 0.4 * DT, 0, Vec3::new(push, 0.0, 0.0)).unwrap();
            p.start.orbit(1.0).unwrap()
        };
        let (a0, e0) = shape(1e-12);
        assert!((a0 - a).abs() < 1e-9 && (e0 - e).abs() < 1e-9);
        let (a1, e1) = shape(0.01);
        assert!((a1 - a).abs() > 1e-4 && (a1 - a).abs() < 0.02 && (e1 - e).abs() < 0.02);
    }

    /// Too much of a push gives as much as the record takes, and the line shows
    /// that. Where the record takes no throw at all the text says so.
    #[test]
    fn a_push_has_the_limits_of_a_throw() {
        let all = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.0, -0.7], [0.0; 2])]);
        for push in [[2.0, 0.0], [-2.0, 0.0], [0.0, 2.0], [0.0, -2.0]] {
            let push = Vec3::new(push[0], push[1], 0.0);
            let p = Push::new(&all, 0.5 * DT, 0, push).unwrap();
            assert!(p.given > 0.01 && p.given < 0.5 && is_allowed(&p.start));
            assert!(p.path.near > 0.45 - 1e-3 && p.text().contains("the most"));
            let more = Push::new(&all, 0.5 * DT, 0, push * (p.given * 1.001));
            assert!(more.unwrap().given < 1.0, "there was more to give");
        }
        // The ring's own moon starts right at the limit.
        let edge = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.6, 0.8], [0.0; 2])]);
        let small = Vec3::new(0.03, 0.0, 0.0);
        assert!(Push::new(&edge, 0.0, 0, small).is_ok());
        // Thrown outwards it soon is beyond.
        let mut far = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.9, 0.0], [0.0, 0.14])]);
        (0..10).for_each(|_| drop(far.step()));
        assert!(far.list[0].r.norm() > 1.05);
        assert_eq!(Push::new(&far, 0.0, 0, small).unwrap_err(), TOO_FAR);
    }

    /// The line ends where the moon would hit another one, at that moment.
    #[test]
    fn the_line_ends_at_a_hit() {
        let (s, c) = 0.7f64.sin_cos();
        let ahead = moon(3, 1e-5, [0.7 * c, 0.7 * s], [0.0; 2]);
        let all = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.7, 0.0], [0.0; 2]), ahead]);
        assert_eq!(
            Push::new(&all, 0.0, 0, Vec3::new(0.0, 1e-6, 0.0))
                .unwrap()
                .path
                .hits,
            None
        );
        // Slower, on a tighter orbit, it catches up with the other one or not.
        let hit = (1..200).find_map(|k| {
            let push = Vec3::new(0.0, -0.0006 * k as f64, 0.0);
            let p = Push::new(&all, 0.02, 0, push).unwrap();
            p.path.hits.is_some().then_some(p)
        });
        let p = hit.expect("one of these hits it");
        assert_eq!(p.path.hits, Some(Some(3)));
        assert!(p.text().ends_with("hits moon 4"));
        let mut then = all.clone();
        *then.get_mut(0).unwrap() = p.start;
        while then.impacts.is_empty() {
            then.step();
        }
        let i = then.impacts[0];
        let [x, y] = *p.path.points.last().unwrap();
        let apart = (Vec3::new(x, y, 0.0) - i.pos).norm();
        assert!((apart - disc_radius(1e-5)).abs() < 1e-4, "{apart}");
    }

    /// The planet hides what is behind it, and nothing else.
    #[test]
    fn the_planet_hides_the_far_side() {
        let s = sight(2.7);
        let (far, near) = (-s.eye * 0.6 / s.eye.length(), s.eye * 0.6 / s.eye.length());
        let flat = |p: glam::Vec3| [p.x as f64, p.y as f64];
        // From this high only what is close behind it is hidden.
        assert_eq!(s.see_past_planet(flat(far * 0.7)), None);
        assert!(s.see(flat(far * 0.7)).is_some());
        assert!(s.see_past_planet(flat(far * 1.8)).is_some());
        assert!(s.see_past_planet(flat(near)).is_some());
        assert!(s.see_past_planet([0.0, 0.8]).is_some());
    }

    /// The button that began it ends it, any other one calls it off, and what is
    /// pressed on the panels does not count.
    #[test]
    fn letting_go_sends_it_off() {
        use MouseButton::{Left, Middle, Right};
        let mut a = Aim::new(0, Right, true, false, 0);
        assert_eq!(a.button(Left, false, false), None);
        assert_eq!(a.button(Right, false, true), Some(true));
        assert_eq!(a.button(Left, true, false), Some(false));
        // From the panel: a click, and not the one on the panel itself.
        let mut a = Aim::new(0, Left, false, false, 0);
        assert_eq!(a.button(Left, false, true), None);
        assert_eq!(a.button(Left, true, true), None);
        assert_eq!(a.button(Left, false, false), None);
        assert_eq!(a.button(Middle, true, true), None);
        assert_eq!(a.button(Left, true, false), None);
        assert_eq!(a.button(Left, false, false), Some(true));
        assert_eq!(a.button(Right, true, false), Some(false));
    }

    /// In the run itself: where the pointer pulls, the moon goes, along the line
    /// that was drawn. It keeps its place, and so does the ring. On the moon the
    /// pointer does nothing.
    #[test]
    fn what_is_drawn_is_what_happens() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for others in [0, 2] {
            let mut c = Clock::new(gpu, 256, 12, None, None, 0).unwrap();
            let (pos, push) = ([0.7, 0.0], [0.05, 0.1]);
            c.pending_moons.push(MoonChange::Throw { id: 0, pos, push });
            for k in 0..others {
                // Inside its way and outside of it.
                let pos = [[-0.4, 0.25], [0.1, -0.98]][k];
                let (mass, push) = (1e-5, [0.0; 2]);
                c.pending_moons.push(MoonChange::Add { mass, pos, push });
            }
            c.speed = 0.3;
            for _ in 0..40 {
                let steps = c.plan(1.0 / 60.0);
                c.step(steps);
            }
            let tau = c.tau();
            assert!(tau > 0.1 * c.dt(), "in the middle of a step");
            let place = |c: &Clock| c.sim().shown_moons(c.tau())[0];
            let (before, edits) = (place(&c), c.sim().edits.len());
            for s in [sight(2.7), sight(0.6), sight(9.0)] {
                let mut a = Aim::new(0, MouseButton::Right, true, false, c.run.tick());
                let at = s.see([before.r.x, before.r.y]).unwrap();
                let mut pull = |x: f32, y: f32| {
                    let p = Some(((at.x + x) as f64, (at.y + y) as f64));
                    assert!(a.follow(c.sim(), tau, &s, p));
                    a.push.clone().map(|p| p.unwrap().part)
                };
                assert_eq!(pull(0.0, 0.0), None);
                let rest = REST.max(s.large([before.r.x, before.r.y], disc_radius(before.gm)));
                assert_eq!(pull(0.99 * rest, 0.0), None);
                let least = pull(1.02 * rest, 0.0).unwrap();
                assert!(least > 0.0 && least < 3e-3, "{least}");
                assert!(pull(rest + 20.0, 0.0).unwrap() > least);
                assert_eq!(pull(0.0, 1.0), None, "back on the moon");
                assert_eq!(a.change(), None);
            }
            let s = sight(2.7);
            let mut a = Aim::new(0, MouseButton::Right, true, false, c.run.tick());
            let at = s.see([before.r.x, before.r.y]).unwrap();
            let p = ((at.x + 40.0) as f64, (at.y - 25.0) as f64);
            assert!(a.follow(c.sim(), tau, &s, Some(p)));
            let push = a.push.clone().unwrap().unwrap();
            c.pending_moons.push(a.change().unwrap());
            c.paused = true;
            c.plan(0.0);
            assert_eq!(c.error, None);
            assert_eq!((c.tau(), c.sim().edits.len()), (tau, edits + 1));
            let after = place(&c);
            assert!((after.r - before.r).norm() < 1e-6, "it jumped");
            let gained = (after.v - before.v).norm() / before.v.norm();
            assert!((gained - push.part).abs() < 1e-4, "{gained} {}", push.part);
            // Once around.
            c.paused = false;
            assert_eq!(push.path.hits, None);
            let (mut turned, mut last) = (0.0, after.r);
            while turned < 0.98 * TAU {
                let steps = c.plan(1.0 / 60.0);
                c.step(steps);
                let r = place(&c).r;
                turned += last.cross(r).z.atan2(last.dot(r));
                last = r;
                let beside = off(&push.path, r);
                assert!(beside < 3e-4, "{beside} beside the line, {others} others");
            }
        }
    }
}
