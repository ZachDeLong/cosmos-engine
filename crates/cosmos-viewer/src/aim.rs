//! Pushing a moon that is on its way.
//!
//! Time stands still while the player pulls an arrow out of a moon. The push is
//! added to the motion it has, and the line shows the path this gives. It is
//! worked out with the steps that the run itself will take, so the pull of the
//! other moons is in it. In the record this is an ordinary throw.
//!
//! It starts with the right mouse button on a moon, or with the left one on the arrow
//! of the moon whose card is open, and that button sends the moon off when it is let go.
//! Started from the card or the moon panel, or with a click on that arrow, a click does.

use crate::frame;
use crate::guides::{self, HALO, TEXT, backed_text};
use crate::hand;
use crate::sim::{Clock, MoonChange};
use crate::{CLICK_POINTS, Gfx};
use cosmos_core::Vec3;
use cosmos_core::replay::{CloseRule, MOVE_R_MIN, MoonMove, PUSH_NEAR_MAX, THROW_E_MAX};
use cosmos_gpu::ring::RingSim;
use cosmos_reference::kepler::kepler_drift;
use cosmos_reference::moons::{Moon, Moons, disc_radius};
use egui::{Align2, Color32, FontId, Id, LayerId, Order, Pos2, Rect, Shape, Stroke, vec2};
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
/// If only a part of a push fits that is less than this share of the moon's
/// speed, none does.
const LEAST: f64 = 5e-4;
/// Within a step a push can put a moon into another one only if that is this
/// close.
const NEIGHBOUR: f64 = 0.5;
/// Points of a path in each step, and the most steps it can have.
const FINE: u32 = 8;
const LONGEST: u32 = 400;

/// Brighter than the resonance guides, which are gold too.
const LINE: Color32 = Color32::from_rgb(255, 226, 160);
const ARROW: Color32 = Color32::from_rgb(255, 250, 238);
const GREY: Color32 = Color32::from_rgb(140, 142, 148);

const PULL: &str = "Pull to push it. Let go here and nothing changes.";
const POINT: &str = "Point where to push it and click. Esc leaves it alone.";
const TOO_CLOSE: &str = "Too close to the planet to push it. Wait until it is farther out.";
/// Farther out than 1, and the path stays too far out (ADR-053).
const TOO_FAR: &str =
    "Its path has to come within radius 1.1, a limit of this game. Pull another way.";
/// A push lies in the ring's plane, and so does what the record takes.
const TILTED: &str = "Only a moon in the ring's plane can be pushed.";
/// Its path is at a limit already. A drag to the planet does the one, a throw as
/// hard as can be the other.
const TOO_NEAR: &str = "Its path is as close to the planet as it may be. Pull it straight ahead.";
const TOO_LONG: &str = "Its path is as stretched as it may be. Pull another way.";
const TOO_WILD: &str = "No moon may have such an orbit. Pull another way.";
const MERGED: &str = "It has just hit another moon. Let it run on for a moment first.";
const AWAY: &str = "The moon is out of view. Zoom out, or press Esc.";

/// The same three without the panels, where nobody speaks of a radius.
const PLAIN_FAR: &str = "That would leave it too far out. Pull another way.";
const PLAIN_POINT: &str = "Point where to push it, and click";
const PLAIN_PULL: &str = "Let go here, and nothing changes";
/// Beside the pointer, which is farther out than the arrow may go.
const NO_MORE: &str = "The rules allow no more this way";

/// Whether the record takes a moon with this motion (ADR-038, ADR-053).
fn is_allowed(m: &Moon) -> bool {
    let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
    let close = CloseRule::Mark;
    MoonMove {
        tick: 0,
        pos,
        vel,
        close,
    }
    .fits(m.gm)
}

/// Whether moon `id` touches anything before `tau`, which is less than a step
/// after the boundary that `all` are at.
fn touches(all: &Moons, tau: f64, id: u32) -> bool {
    let then = all.at(tau);
    let mut new = then.impacts.iter().filter(|i| i.steps == 0);
    new.any(|i| i.id == id || i.into == Some(id))
}

/// The moons at the last step boundary, or the one moon of a ring without others.
fn moons_of(sim: &RingSim) -> Moons {
    let one = || Moons::new(sim.two_body.gm_central, sim.dt, sim.shown_moons(0.0));
    sim.moons().cloned().unwrap_or_else(one)
}

/// The moons at the last step that is shown, and the time shown since then.
/// [`Clock::plan`] makes the change at that step ([`Clock::catch_up`]).
fn last_shown(clock: &Clock) -> (Moons, f64) {
    let (mut all, steps) = (moons_of(clock.sim()), clock.steps_shown());
    (0..steps).for_each(|_| _ = all.step());
    let tau = clock.tau() - steps as f64 * clock.dt();
    (all, tau.max(0.0))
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
        let m = all.get(id).ok_or(MERGED)?;
        let shown = all.ahead(tau);
        let shown = shown.iter().find(|x| (x.id, x.gm) == (id, m.gm));
        let shown = shown.ok_or(MERGED)?;
        // To where it is shown as if there were only the planet, and back. What
        // others do to it meanwhile cancels out, and no push gives exactly what
        // it was. Only one that is leaving the planet has no such way.
        let mu = all.gm_central + m.gm;
        let there = kepler_drift(mu, m.r, m.v, tau);
        let (r, v) = there.map_or((shown.r, shown.v), |(r, v, _)| (r, v));
        let start = |given: f64| {
            let (r, v, _) = kepler_drift(mu, r, v + push * given, -tau).ok()?;
            Some(Moon { r, v, ..*m })
        };
        let with = |start: Moon| {
            let mut then = all.clone();
            then.get_mut(id).into_iter().for_each(|m| *m = start);
            then
        };
        let mut others = all.list.iter().filter(|o| o.id != id);
        let close = others.any(|o| (o.r - m.r).norm() < NEIGHBOUR);
        // The way back may lead into another moon.
        let free = |m: &Moon| !(close && touches(&with(*m), tau, id));
        let fits = |given: f64| start(given).is_some_and(|m| is_allowed(&m) && free(&m));
        // As much of it as fits. None of it may not either, if others have pulled
        // the moon onto an orbit that no throw gives. So look for any part.
        let part = |k: i32| 0.5f64.powf(f64::from(k) / 8.0);
        let least = LEAST * v.norm() / push.norm();
        let mut parts = (0..160).take_while(|k| *k == 0 || part(*k) > least);
        let Some(k) = parts.find(|k| fits(part(*k))) else {
            // Why not even a little of it. One that is leaving the planet has no
            // orbit until it gets more.
            let orbit = |given: f64| start(given).and_then(|m| m.orbit(all.gm_central));
            return Err(match orbit(least.min(1.0)).or_else(|| orbit(1.0)) {
                Some((a, e)) if a * (1.0 - e) > PUSH_NEAR_MAX => TOO_FAR,
                Some((a, e)) if a * (1.0 - e) < MOVE_R_MIN => TOO_NEAR,
                Some((_, e)) if e > THROW_E_MAX => TOO_LONG,
                _ => TOO_WILD,
            });
        };
        let (mut given, mut much) = (part(k), part((k - 1).max(0)));
        while much - given > 1e-9 {
            let half = 0.5 * (given + much);
            match fits(half) {
                true => given = half,
                false => much = half,
            }
        }
        let start = start(given).ok_or(TOO_WILD)?;
        Ok(Self {
            start,
            given,
            part: given * push.norm() / v.norm(),
            path: Path::new(with(start), tau, id),
        })
    }

    fn change(&self) -> MoonChange {
        let m = &self.start;
        let (pos, vel) = ([m.r.x, m.r.y], [m.v.x, m.v.y]);
        MoonChange::Steer { id: m.id, pos, vel }
    }

    /// What a player has to know of it before letting go.
    fn plain(&self) -> Option<String> {
        self.path.hits.map(|other| match other {
            Some(id) => format!("It will run into {}", crate::deeds::name(id)),
            None => "It will fall into the planet".into(),
        })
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
    /// How large the planet's disc is.
    pub planet: f64,
}

impl Sight {
    pub fn see(&self, [x, y]: [f64; 2]) -> Option<Pos2> {
        guides::project(self.view, x as f32, y as f32, self.size, self.ppp)
    }

    fn screen(&self) -> Rect {
        let size = vec2(self.size.0, self.size.1) / self.ppp;
        Rect::from_min_size(Pos2::ZERO, size)
    }

    /// The same, unless the planet stands before it.
    pub fn see_past_planet(&self, p: [f64; 2]) -> Option<Pos2> {
        let way = glam::Vec3::new(p[0] as f32, p[1] as f32, 0.0) - self.eye;
        let near = (-self.eye.dot(way) / way.length_squared()).clamp(0.0, 1.0);
        let open = (self.eye + way * near).length() > self.planet as f32;
        open.then(|| self.see(p)).flatten()
    }

    /// How large `radius` looks at `p`, in points.
    pub fn large(&self, [x, y]: [f64; 2], radius: f64) -> f32 {
        let deep = (self.view * Vec4::new(x as f32, y as f32, 0.0, 1.0)).w;
        let scale = self.view.row(1).truncate().length() * 0.5 * self.size.1 / self.ppp;
        radius as f32 * scale / deep.max(1e-6)
    }
}

/// `text`, moved as little as it takes to be in `area`. A moon far out is often
/// near the edge.
fn in_view(text: Rect, area: Rect) -> Rect {
    let x = text.left().min(area.right() - text.width());
    let y = text.top().min(area.bottom() - text.height());
    let at = Pos2::new(x.max(area.left()), y.max(area.top()));
    Rect::from_min_size(at, text.size())
}

/// A moon that is being aimed.
#[derive(Clone, Debug)]
pub struct Aim {
    id: u32,
    /// Letting go of this button sends it off. Whether it is down.
    by: MouseButton,
    held: bool,
    /// Whether it began with a press, and not in the panel or on the card.
    pulls: bool,
    was_paused: bool,
    /// The step the run stands at.
    tick: u64,
    /// Where the pointer was at first, in pixels, until it has left that place: a
    /// click beside the moon is no pull.
    from: Option<(f64, f64)>,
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
    /// `by` is down already at `from`, unless it is the left one: then the aim
    /// began in the panel.
    pub fn new(id: u32, by: MouseButton, from: (f64, f64)) -> Self {
        Self {
            id,
            by,
            held: by != MouseButton::Left,
            pulls: by != MouseButton::Left,
            was_paused: false,
            tick: 0,
            from: Some(from),
            at: [0.0; 2],
            rest: REST,
            tip: None,
            push: None,
            known: None,
        }
    }

    /// The left button is down on the moon's arrow.
    pub fn pulled(mut self) -> Self {
        (self.held, self.pulls) = (true, true);
        self
    }

    /// Which moon it is about.
    pub fn moon(&self) -> u32 {
        self.id
    }

    /// How far the pointer is from the moon, in points, or `None` if it is on it
    /// or the moon is out of view.
    fn away(&self, sight: &Sight, (x, y): (f64, f64)) -> Option<f32> {
        let at = sight.see(self.at).filter(|p| sight.screen().contains(*p))?;
        let p = Pos2::new(x as f32 / sight.ppp, y as f32 / sight.ppp);
        Some(at.distance(p)).filter(|far| *far > self.rest)
    }

    /// The pointer is at `pointer`, in pixels, or nowhere in particular. `all`
    /// are the moons at the last step boundary, after so many `changes`, and
    /// shown `tau` later. False if there is no such moon any more.
    pub fn follow(
        &mut self,
        (all, changes): (&Moons, usize),
        tau: f64,
        sight: &Sight,
        pointer: Option<(f64, f64)>,
    ) -> bool {
        let shown = all.ahead(tau);
        let Some(m) = shown.iter().find(|m| m.id == self.id) else {
            return false;
        };
        self.at = [m.r.x, m.r.y];
        self.rest = REST.max(sight.large(self.at, disc_radius(m.gm)));
        if let (Some(p), Some(from)) = (pointer, self.from)
            && (p.0 - from.0).hypot(p.1 - from.1) > CLICK_POINTS * f64::from(sight.ppp)
        {
            self.from = None;
        }
        // Not even a round orbit is allowed there.
        let too_close = |m: &Moon| {
            let round = MoonMove::circular(0, [m.r.x, m.r.y], m.gm);
            round.radius() < 1.0 && !round.fits(m.gm)
        };
        let why = match all.get(self.id) {
            Some(m) if m.r.z != 0.0 || m.v.z != 0.0 => Some(TILTED),
            Some(m) if too_close(m) => Some(TOO_CLOSE),
            _ => None,
        };
        if let Some(why) = why {
            (self.tip, self.push, self.known) = (None, Some(Err(why)), None);
            return true;
        }
        let pointer = pointer.filter(|_| self.from.is_none());
        let Some((p, far)) = pointer.and_then(|p| Some((p, self.away(sight, p)?))) else {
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
        let known = ([push.x, push.y, m.gm], changes);
        if self.known != Some(known) {
            self.known = Some(known);
            self.push = Some(Push::new(all, tau, self.id, push));
        }
        true
    }

    /// A mouse button went down or up. `Some` if that is the end: true to send
    /// the moon off, false to leave it alone.
    pub fn button(&mut self, button: MouseButton, down: bool, over_ui: bool) -> Option<bool> {
        let by_click = self.by == MouseButton::Left && self.from.is_some();
        match (button == self.by, down) {
            (true, true) => self.held |= !over_ui,
            // A click on the arrow, for touchpads: the next one sends it.
            (true, false) if self.pulls && self.held && by_click => {
                (self.held, self.pulls) = (false, false);
            }
            (true, false) => return self.held.then_some(true),
            // Any other one calls it off.
            (false, true) if !over_ui => return Some(false),
            (false, _) => {}
        }
        None
    }

    /// What letting go at `pointer` does to the moon: what is drawn, unless the
    /// pointer is back on the moon since then.
    pub fn change(&self, sight: &Sight, pointer: (f64, f64)) -> Option<MoonChange> {
        self.away(sight, pointer)?;
        let push = self.push.as_ref()?.as_ref().ok()?;
        Some(push.change())
    }

    /// The new way and the arrow, as they are without the panels.
    pub fn paint_plain(&self, ctx: &egui::Context, sight: &Sight) {
        let p = ctx.layer_painter(LayerId::background());
        let (screen, white) = (sight.screen(), Color32::WHITE);
        let Some(moon) = sight.see(self.at).filter(|p| screen.contains(*p)) else {
            let at = screen.center();
            frame::soft(&p, at, Align2::CENTER_CENTER, AWAY, 15.0, frame::INK);
            return;
        };
        let foot = frame::Places::on(ctx.content_rect()).foot;
        let push = self.push.as_ref().and_then(|p| p.as_ref().ok());
        let ring = |q: Pos2| q.distance(moon) < self.rest + 7.0;
        if let Some(path) = push.map(|p| &p.path) {
            let way = hand::seen(&path.points, sight, ring);
            hand::white_way(&p, &way);
            let end = path.points.last().and_then(|p| sight.see_past_planet(*p));
            if let (Some(_), Some(end)) = (path.hits, end) {
                for d in [vec2(6.0, 6.0), vec2(6.0, -6.0)] {
                    p.line_segment([end - d, end + d], Stroke::new(4.4, HALO));
                    p.line_segment([end - d, end + d], Stroke::new(2.4, white));
                }
            }
        }
        p.circle_stroke(moon, self.rest + 7.0, Stroke::new(2.0, white));
        let mut up = false;
        if let Some(tip) = self.tip.and_then(|t| sight.see(t)) {
            let (way, given) = (tip - moon, push.map_or(0.0, |p| p.given as f32));
            let (dir, start) = (way.normalized(), self.rest + 9.0);
            let from = moon + dir * start;
            let end = from + dir * (way.length() - start).max(0.0) * given;
            up = dir.y < 0.0;
            if given < 1.0 {
                let faint = Stroke::new(1.4, frame::INK.gamma_multiply(0.7));
                p.extend(Shape::dashed_line(&[end, tip], faint, 3.0, 5.0));
            }
            if given > 0.0 {
                arrow(&p, from, end, 3.0, white);
            }
            if push.is_some() && given < 1.0 {
                // Below the pointer, or above it where the buttons begin.
                let low = tip.y + 40.0 > foot.top();
                let (off, align) = match low {
                    true => (-16.0, Align2::CENTER_BOTTOM),
                    false => (22.0, Align2::CENTER_TOP),
                };
                let at = tip + vec2(0.0, off);
                words_in_view(&p, at, align, NO_MORE, sight, Rect::NOTHING);
            }
        }
        let text = match &self.push {
            None if !self.held => PLAIN_POINT.into(),
            None => PLAIN_PULL.into(),
            Some(Err(TOO_FAR)) => PLAIN_FAR.into(),
            Some(Err(why)) => (*why).into(),
            Some(Ok(p)) => match p.plain() {
                Some(text) => text,
                None => return,
            },
        };
        // On the side where the arrow is not.
        let (off, align) = match up && moon.y + self.rest + 44.0 < foot.top() {
            true => (self.rest + 14.0, Align2::CENTER_TOP),
            false => (-self.rest - 14.0, Align2::CENTER_BOTTOM),
        };
        let at = moon + vec2(0.0, off);
        words_in_view(&p, at, align, &text, sight, Rect::NOTHING);
    }

    pub fn paint(&self, ctx: &egui::Context, sight: &Sight, clip: Option<Rect>) {
        let mut painter = ctx.layer_painter(LayerId::background());
        if let Some(c) = clip {
            painter = painter.with_clip_rect(c);
        }
        let font = FontId::proportional(12.0);
        let screen = sight.screen();
        let Some(moon) = sight.see(self.at).filter(|p| screen.contains(*p)) else {
            let (at, align) = (screen.center(), Align2::CENTER_CENTER);
            backed_text(&painter, at, align, AWAY, font, TEXT);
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
        let laid = painter.layout_no_wrap(text.clone(), font.clone(), TEXT);
        let at = align.anchor_size(moon + vec2(0.0, off), laid.size());
        let at = in_view(at, painter.clip_rect().intersect(screen).shrink(8.0));
        // Above the panels: a moon may be behind one.
        let above = LayerId::new(Order::Tooltip, Id::unique("aim"));
        let painter = ctx.layer_painter(above);
        backed_text(&painter, at.min, Align2::LEFT_TOP, &text, font, TEXT);
    }
}

/// Words on the picture, moved as little as it takes to be read whole.
/// None at all where something else is `under` them already.
pub fn words_in_view(
    p: &egui::Painter,
    at: Pos2,
    align: Align2,
    text: &str,
    sight: &Sight,
    under: Rect,
) {
    let font = FontId::proportional(15.0);
    let laid = p.layout_no_wrap(text.into(), font, frame::INK);
    let at = align.anchor_size(at, laid.size());
    let at = in_view(at, sight.screen().shrink(12.0));
    if under.intersects(at) {
        return;
    }
    // They often stand before the bright planet.
    let dark = Color32::from_black_alpha(190);
    p.rect_filled(at.expand2(vec2(9.0, 4.0)), 8.0, dark);
    p.galley(at.min, laid, frame::INK);
}

/// An arrow with a dark edge. A short one is all head.
pub fn arrow(p: &egui::Painter, from: Pos2, end: Pos2, wide: f32, color: Color32) {
    let (long, dir) = (from.distance(end), (end - from).normalized());
    let head = (3.7 * wide).min(long);
    let neck = end - dir * head;
    let side = dir.rot90() * head * 0.55;
    let points = vec![end, neck + side, neck - side];
    let dark = Color32::from_black_alpha(130);
    p.line_segment([from, neck], Stroke::new(wide + 2.4, dark));
    p.add(Shape::closed_line(points.clone(), Stroke::new(2.4, dark)));
    p.line_segment([from, neck + dir], Stroke::new(wide, color));
    p.add(Shape::convex_polygon(points, color, Stroke::NONE));
}

impl Gfx {
    pub(crate) fn sight(&self) -> Sight {
        let (view, size) = self.view();
        Sight {
            view,
            eye: self.camera.eye(),
            size,
            ppp: self.egui_ctx.pixels_per_point(),
            planet: self.clock.sim().planet_disc(),
        }
    }

    /// Time stands still until the moon is sent off.
    fn take_aim(&mut self, aim: Aim) {
        if !self.clock.can_move_moon() {
            return;
        }
        self.clock.selected = aim.id;
        self.aim = Some(Aim {
            was_paused: self.clock.paused,
            tick: self.clock.run.tick(),
            ..aim
        });
        self.clock.paused = true;
        // If one of them is let go meanwhile, the camera does not hear of it.
        self.buttons = (false, false);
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
        let (all, tau) = last_shown(&self.clock);
        let all = (&all, self.clock.sim().edits.len());
        if a.follow(all, tau, &self.sight(), pointer) {
            self.aim = Some(a);
        } else {
            self.clock.paused = a.was_paused;
        }
    }

    /// Send the moon off, or leave it alone.
    pub(crate) fn end_aim(&mut self, go: bool) {
        let Some(a) = self.aim.take() else { return };
        self.clock.paused = a.was_paused;
        let change = a.change(&self.sight(), self.mouse);
        if let Some(change) = change.filter(|_| go) {
            self.clock.pending_moons.push(change);
            // Whoever went back to push it another way wants to see it, and whoever has
            // only the picture before them always does.
            self.clock.paused &= !self.clock.looking_back() && self.display.show_hud;
            self.display.front.pulled |= a.by == MouseButton::Left;
        }
    }

    /// The button in the moon panel.
    pub(crate) fn toggle_aim(&mut self) {
        if self.aim.is_some() {
            self.end_aim(false);
        } else if let Some(m) = self.clock.selected() {
            self.aim_by_click(m.id);
        }
    }

    /// The next click sends moon `id` off.
    pub(crate) fn aim_by_click(&mut self, id: u32) {
        self.take_aim(Aim::new(id, MouseButton::Left, self.mouse));
    }

    /// The left button went down on the arrow of moon `id`.
    pub(crate) fn pull_arrow(&mut self, id: u32) {
        self.take_aim(Aim::new(id, MouseButton::Left, self.mouse).pulled());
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
                self.take_aim(Aim::new(d.id, MouseButton::Right, self.mouse));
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
        if self.aim.is_none() {
            self.take_aim(Aim::new(m.id, MouseButton::Right, self.mouse));
        }
        if let (Some(a), Some(p)) = (&mut self.aim, sight.see([m.r.x + x, m.r.y + y])) {
            a.from = None;
            self.mouse = ((p.x * sight.ppp).into(), (p.y * sight.ppp).into());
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
            planet: cosmos_reference::moons::PLANET_DISC,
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
                let (mut turned, mut last, mut t) = (0.0, now.r, tau);
                while turned < 0.99 * TAU {
                    t += 0.23 * DT;
                    if t >= DT {
                        then.step();
                        t -= DT;
                    }
                    let r = then.ahead(t)[0].r;
                    turned += last.cross(r).z.atan2(last.dot(r));
                    last = r;
                    let beside = off(&p.path, r);
                    assert!(beside < 3e-4, "{beside} after {turned}");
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
    }

    /// Farther out than 1 a moon can be pushed as well, as long as its path comes
    /// within 1.1. Never onto one that leaves the planet or falls onto it.
    #[test]
    fn a_moon_far_out_can_be_pushed_back() {
        let mut far = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.9, 0.0], [0.0, 0.14])]);
        (0..16).for_each(|_| drop(far.step()));
        let (r, v) = (far.list[0].r, far.list[0].v);
        assert!(r.norm() > 1.3, "{}", r.norm());
        let push = |k: f64| Push::new(&far, 0.4 * DT, 0, v * k);
        // A little is a little, both ways.
        for k in [0.01, -0.01] {
            let p = push(k).unwrap();
            assert!(p.given == 1.0 && p.path.near < 1.0 && p.path.hits.is_none());
        }
        // Forwards the path would stay outside or leave for good, backwards it
        // would come too close or fall. Each stops at the limit.
        for (k, near) in [(0.3, 1.1), (5.0, 1.1), (-0.5, 0.0), (-1.0, 0.0)] {
            let p = push(k).unwrap();
            assert!(p.given < 1.0 && is_allowed(&p.start), "{k}");
            assert!(p.path.near >= 0.45 - 1e-3 && p.path.near <= 1.1 + 1e-3);
            if near > 0.0 {
                assert!((p.path.near - near).abs() < 1e-3, "{k}: {}", p.path.near);
            }
        }
        // One that others have pulled out to a round orbit there comes back only
        // if it is pushed enough.
        let out = Moon::circular(0, 1e-5, Vec3::new(0.0, 1.3, 0.0), 1.0);
        let all = Moons::new(1.0, DT, vec![out]);
        let push = |k: f64| Push::new(&all, 0.0, 0, out.v * k);
        assert_eq!(push(-0.02).unwrap_err(), TOO_FAR);
        assert_eq!(push(0.1).unwrap_err(), TOO_FAR);
        let p = push(-0.1).unwrap();
        assert!(p.given == 1.0 && p.path.near < 1.0);
        // The ring's own moon, pushed ahead from where it starts, has room to be
        // pushed back. One that only just comes within 1.1 has not: what would lift
        // that point is refused, and not given as a push of nothing. Outwards it
        // dips below.
        let ahead = |r: f64| {
            let mut m = Moon::circular(0, 1e-5, Vec3::new(r, 0.0, 0.0), 1.0);
            m.v = m.v * 1.1;
            let mut all = Moons::new(1.0, DT, vec![m]);
            (0..6).for_each(|_| drop(all.step()));
            all
        };
        let outwards = |all: &Moons, k: f64| {
            let r = all.list[0].r;
            Push::new(all, 0.4 * DT, 0, r * (k / r.norm()))
        };
        assert_eq!(outwards(&ahead(1.0), -0.1).unwrap().given, 1.0);
        assert_eq!(outwards(&ahead(1.1), -0.1).unwrap_err(), TOO_FAR);
        assert_eq!(outwards(&ahead(1.1), 0.02).unwrap().given, 1.0);
        // One thrown as hard as can be has the most stretched path there is, far
        // from the planet. Past the middle of it no pull against its motion fits,
        // and that is the reason, also if all of the pull would let it fall.
        let mut hard = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.7, 0.0], [0.0, 1.0])]);
        (0..16).for_each(|_| drop(hard.step()));
        let (a, e) = hard.list[0].orbit(1.0).unwrap();
        assert!(e > 0.2999 && hard.list[0].r.norm() > a);
        for k in [-0.02, -0.5] {
            let push = Push::new(&hard, 0.4 * DT, 0, hard.list[0].v * k);
            assert_eq!(push.unwrap_err(), TOO_LONG);
        }
        // However far the arrow is pulled, the part of it that fits is found.
        for k in [-0.9, -9.0] {
            let p = push(k).unwrap();
            assert!(p.given < 1.0 && is_allowed(&p.start));
        }
    }

    /// One that is leaving the planet for good can be caught, if it is pushed
    /// against its motion hard enough.
    #[test]
    fn a_moon_that_escapes_can_be_caught() {
        let mut m = moon(0, 1e-5, [0.7, 0.0], [0.0; 2]);
        (m.r, m.v) = (Vec3::new(1.4, 0.0, 0.0), Vec3::new(0.2, 1.19, 0.0));
        assert_eq!(m.orbit(1.0), None);
        let (all, v) = (Moons::new(1.0, DT, vec![m]), m.v);
        let push = |k: f64| Push::new(&all, 0.6 * DT, 0, v * k);
        assert_eq!(push(-0.1).unwrap_err(), TOO_FAR);
        assert_eq!(push(0.3).unwrap_err(), TOO_WILD);
        let p = push(-0.38).unwrap();
        assert!(p.given == 1.0 && p.path.near < 1.0 && p.path.hits.is_none());
        let there = |all: &Moons| all.ahead(0.6 * DT)[0].r;
        let mut then = all.clone();
        *then.get_mut(0).unwrap() = p.start;
        let jump = (there(&then) - there(&all)).norm();
        assert!(jump < 1e-5, "it jumped by {jump}");
    }

    /// A push is given from the last step boundary on, and the way back to it may
    /// lead into another moon. They would merge at once, away from where both are
    /// on screen. So such a push is not taken whole.
    #[test]
    fn a_push_does_not_begin_inside_another_moon() {
        let two = vec![
            moon(0, 1e-5, [0.7, 0.0], [0.0; 2]),
            moon(1, 1e-5, [0.62, 0.0], [0.0; 2]),
        ];
        let (all, tau) = (Moons::new(1.0, DT, two), 0.9 * DT);
        let shown = all.ahead(tau);
        let out = shown[0].r / shown[0].r.norm();
        let push = out * (0.3 * shown[0].v.norm());
        let mu = 1.0 + 1e-5;
        let (r, v, _) = kepler_drift(mu, shown[0].r, shown[0].v + push, -tau).unwrap();
        let mut whole = all.clone();
        (whole.list[0].r, whole.list[0].v) = (r, v);
        assert!(is_allowed(&whole.list[0]) && touches(&whole, tau, 0));
        let p = Push::new(&all, tau, 0, push).unwrap();
        assert!(p.given > 0.1 && p.given < 1.0, "{}", p.given);
        let mut then = all.clone();
        *then.get_mut(0).unwrap() = p.start;
        assert!(!touches(&then, tau, 0) && then.ahead(tau).len() == 2);
        // Two that touch in this very step have no push of their own.
        let mut one = all.clone();
        one.list[1].r = one.list[0].r * 0.945;
        one.list[1].v = one.list[0].v + out * 0.05;
        assert_eq!(one.ahead(tau).len(), 1);
        assert_eq!(Push::new(&one, tau, 0, push).unwrap_err(), MERGED);
    }

    /// Where the pointer may be without a pull: on the moon, and anywhere until it
    /// has moved away from where the button went down. In points, so the same with
    /// larger letters. And where a moon cannot be pushed, it says so at once.
    #[test]
    fn a_click_is_no_pull() {
        let all = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.7, 0.0], [0.0; 2])]);
        let place = all.ahead(0.3 * DT)[0].r;
        for ppp in [1.0, 1.5] {
            let s = Sight { ppp, ..sight(2.7) };
            let at = s.see([place.x, place.y]).unwrap();
            let px = |x: f32| Some((((at.x + x) * ppp).into(), (at.y * ppp).into()));
            let mut a = Aim::new(0, MouseButton::Right, px(15.0).unwrap());
            let mut pull = |x: f32| {
                let p = px(x).unwrap();
                assert!(a.follow((&all, 0), 0.3 * DT, &s, Some(p)));
                a.change(&s, p).is_some()
            };
            let pulls = [15.0, 22.0, 24.0, 15.0, 3.0, 15.0].map(&mut pull);
            assert_eq!(pulls, [false, false, true, true, false, true], "{ppp}");
            // Let go on the moon before the next picture is drawn.
            assert!(a.push.is_some() && a.change(&s, px(3.0).unwrap()).is_none());
            // Out of view it cannot be aimed.
            let near = Sight { ppp, ..sight(0.4) };
            let seen = near.see([place.x, place.y]);
            assert!(!seen.is_some_and(|p| near.screen().contains(p)));
            assert!(a.follow((&all, 0), 0.3 * DT, &near, px(60.0)));
            assert!(a.push.is_none());
        }
        // The closest a drag can put it is still a place to push it from, but only
        // forwards. Any other way the path would dip below that.
        let s = sight(2.7);
        let pulled = |r: f64, x: f64, y: f64| {
            let there = Moon::circular(0, 1e-5, Vec3::new(r, 0.0, 0.0), 1.0);
            let all = Moons::new(1.0, DT, vec![there]);
            let mut a = Aim::new(0, MouseButton::Right, (0.0, 0.0));
            let p = s.see([r + x, y]).map(|p| (p.x.into(), p.y.into()));
            assert!(a.follow((&all, 0), 0.0, &s, p));
            a.push.unwrap().map(|p| p.given)
        };
        assert_eq!(pulled(0.45, 0.0, 0.2), Ok(1.0));
        assert_eq!(pulled(0.45, 0.002, 0.2), Err(TOO_NEAR));
        assert_eq!(pulled(0.45, 0.2, 0.0), Err(TOO_NEAR));
        assert_eq!(pulled(0.449, 0.0, 0.2), Err(TOO_CLOSE));
    }

    /// The arrow of a moon with a card: pulled and let go it sends the moon off. Only
    /// clicked, for touchpads, it follows the pointer until the next click. And the other
    /// button calls it off.
    #[test]
    fn the_arrow_is_pulled_or_clicked() {
        let all = Moons::new(1.0, DT, vec![moon(0, 1e-5, [0.7, 0.0], [0.0; 2])]);
        let s = sight(2.7);
        let at = s.see([0.7, 0.0]).unwrap();
        let px = |x: f32| (f64::from(at.x + x), f64::from(at.y));
        let left = MouseButton::Left;
        let new = || {
            let mut a = Aim::new(0, left, px(50.0)).pulled();
            assert!(a.follow((&all, 0), 0.0, &s, Some(px(50.0))));
            a
        };
        let mut a = new();
        assert!(a.follow((&all, 0), 0.0, &s, Some(px(90.0))));
        assert_eq!(a.button(left, false, false), Some(true));
        assert!(a.change(&s, px(90.0)).is_some());

        let mut a = new();
        assert_eq!(a.button(left, false, false), None, "a click on it");
        assert!(a.follow((&all, 0), 0.0, &s, Some(px(90.0))));
        assert_eq!(a.button(left, true, false), None);
        assert_eq!(a.button(left, false, false), Some(true));
        assert!(a.change(&s, px(90.0)).is_some());

        assert_eq!(new().button(MouseButton::Right, true, false), Some(false));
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
        assert_eq!(p.plain().as_deref(), Some("It will run into Moon 4"));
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

    /// The text about a moon at the edge of the screen can be read, and that about
    /// any other stays where it is.
    #[test]
    fn the_text_stays_in_view() {
        let rect = |x: [f32; 2], y: [f32; 2]| Rect::from_x_y_ranges(x[0]..=x[1], y[0]..=y[1]);
        let area = rect([8.0, 1592.0], [8.0, 870.0]);
        let at = |x: f32, y: f32| {
            let text = Rect::from_center_size(Pos2::new(x, y), vec2(300.0, 16.0));
            let shown = in_view(text, area);
            assert!(shown.size() == text.size() && area.contains_rect(shown));
            let moved = shown.center() - text.center();
            (moved.x, moved.y)
        };
        assert_eq!(at(800.0, 400.0), (0.0, 0.0));
        assert_eq!(at(20.0, 400.0), (138.0, 0.0));
        assert_eq!(at(1500.0, 400.0), (-58.0, 0.0));
        assert_eq!(at(800.0, 2.0), (0.0, 14.0));
        assert_eq!(at(800.0, 900.0), (0.0, -38.0));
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
        let mut a = Aim::new(0, Right, (0.0, 0.0));
        assert_eq!(a.button(Left, false, false), None);
        assert_eq!(a.button(Right, false, true), Some(true));
        assert_eq!(a.button(Left, true, false), Some(false));
        // From the panel: a click, and not the one on the panel itself.
        let mut a = Aim::new(0, Left, (0.0, 0.0));
        assert_eq!(a.button(Left, false, true), None);
        assert_eq!(a.button(Left, true, true), None);
        assert_eq!(a.button(Left, false, false), None);
        assert_eq!(a.button(Middle, true, true), None);
        assert_eq!(a.button(Left, true, false), None);
        assert_eq!(a.button(Left, false, false), Some(true));
        assert_eq!(a.button(Right, true, false), Some(false));
    }

    /// In the run itself: where the pointer pulls, the moon goes, along the line
    /// that was drawn, and keeps its place. On the moon the pointer does nothing.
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
            let all = moons_of(c.sim());
            for s in [sight(2.7), sight(1.2), sight(9.0)] {
                let mut a = Aim::new(0, MouseButton::Right, (0.0, 0.0));
                let at = s.see([before.r.x, before.r.y]).unwrap();
                let mut pull = |x: f32, y: f32| {
                    let p = Some(((at.x + x) as f64, (at.y + y) as f64));
                    assert!(a.follow((&all, edits), tau, &s, p));
                    a.push.clone().map(|p| p.unwrap().part)
                };
                assert_eq!(pull(0.0, 0.0), None);
                let rest = REST.max(s.large([before.r.x, before.r.y], disc_radius(before.gm)));
                assert_eq!(pull(0.99 * rest, 0.0), None);
                let least = pull(1.02 * rest, 0.0).unwrap();
                assert!(least > 0.0 && least < 3e-3, "{least}");
                assert!(pull(rest + 20.0, 0.0).unwrap() > least);
                assert_eq!(pull(0.0, 1.0), None, "back on the moon");
            }
            let s = sight(2.7);
            let mut a = Aim::new(0, MouseButton::Right, (0.0, 0.0));
            let at = s.see([before.r.x, before.r.y]).unwrap();
            let p = ((at.x + 40.0) as f64, (at.y - 25.0) as f64);
            assert!(a.follow((&all, edits), tau, &s, Some(p)));
            let push = a.push.clone().unwrap().unwrap();
            c.pending_moons.push(a.change(&s, p).unwrap());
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

    /// The same for a run that is seen again slower than it was, in the middle of a
    /// recorded batch of steps: the line begins at the moon and is the way that it
    /// goes, also with another moon there.
    #[test]
    fn the_line_is_right_within_a_recorded_batch() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for others in [false, true] {
            let mut c = Clock::new(gpu, 256, 12, None, None, 0).unwrap();
            let (pos, push) = ([0.7, 0.0], [0.05, 0.1]);
            c.pending_moons.push(MoonChange::Throw { id: 0, pos, push });
            if others {
                let (mass, pos, push) = (1e-5, [0.1, -0.98], [0.0; 2]);
                c.pending_moons.push(MoonChange::Add { mass, pos, push });
            }
            play(&mut c, 1);
            (0..20).for_each(|_| _ = c.step(12));
            seek(gpu, &mut c, 100);
            let from = c.run.tick();
            (c.speed, c.paused) = (0.6, false);
            for _ in 0..200 {
                if c.tau() < 6.4 * c.dt() {
                    play(&mut c, 1);
                }
            }
            assert!(c.run.tick() == from && c.tau() > 6.4 * c.dt());
            let place = |c: &Clock| c.sim().shown_moons(c.tau())[0];
            let before = place(&c);
            let s = sight(2.7);
            let mut a = Aim::new(0, MouseButton::Right, (0.0, 0.0));
            let at = s.see([before.r.x, before.r.y]).unwrap();
            let p = ((at.x + 40.0) as f64, (at.y - 25.0) as f64);
            let (all, tau) = last_shown(&c);
            assert!(a.follow((&all, 1), tau, &s, Some(p)));
            let push = a.push.clone().unwrap().unwrap();
            let [x, y] = push.path.points[0];
            assert!((x - before.r.x).hypot(y - before.r.y) < 1e-3, "{x}, {y}");
            c.pending_moons.push(a.change(&s, p).unwrap());
            c.paused = true;
            c.plan(0.0);
            assert_eq!((c.looking_back(), c.error.as_ref()), (false, None));
            let after = place(&c);
            assert!((after.r - before.r).norm() < 1e-5, "it jumped");
            c.paused = false;
            let (mut turned, mut last) = (0.0, after.r);
            while turned < 0.98 * TAU {
                play(&mut c, 1);
                let r = place(&c).r;
                turned += last.cross(r).z.atan2(last.dot(r));
                last = r;
                let beside = off(&push.path, r);
                assert!(beside < 3e-4, "{beside} beside the line, {others}");
            }
        }
    }

    fn play(c: &mut Clock, frames: u32) {
        for _ in 0..frames {
            let steps = c.plan(1.0 / 60.0);
            c.step(steps);
            assert_eq!(c.error, None);
        }
    }

    /// The ring, the moons and the changes so far, as one number each.
    fn state(c: &Clock) -> (u64, u64, Vec<[u64; 4]>, usize) {
        let ring = c.run.backend();
        let sum = ring.sim.checksum_live(ring.client());
        let bits = |m: &Moon| [m.r.x, m.r.y, m.v.x, m.v.y].map(f64::to_bits);
        let moons = c.sim().shown_moons(0.0).iter().map(bits).collect();
        (c.run.tick(), sum, moons, c.sim().edits.len())
    }

    fn seek(gpu: &cosmos_gpu::GpuContext, c: &mut Clock, tick: u64) {
        c.request_seek(gpu, tick).unwrap();
        while c.seeking() {
            play(c, 1);
        }
    }

    /// A push from farther out than 1 (ADR-053), with solid moons and without:
    /// the moon keeps its place and follows the line. Going back past the push
    /// and ahead again ends in the same bits, and so does the file, which is in
    /// format 5. Or it goes through the ring in slow motion first and is pushed
    /// ahead with all that fits, onto a path that only just comes within 1.1.
    #[test]
    fn a_push_from_far_out_is_kept_like_any_other() {
        let Some((gpu, _turn)) = crate::test_gpu::turn() else {
            return;
        };
        for (solid, ahead) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut c = Clock::new(gpu, 4096, 7, None, None, 0).unwrap();
            (c.speed, c.slow.on) = (1.0, ahead);
            assert!(c.want_solid(gpu, solid));
            let (id, pos) = (0, [0.95, 0.0]);
            let push = if ahead { [-0.28, 0.0] } else { [0.0, 0.14] };
            c.pending_moons.push(MoonChange::Throw { id, pos, push });
            play(&mut c, 1);
            let place = |c: &Clock| c.sim().shown_moons(c.tau())[0];
            // At its farthest point, 1.31, or on the way there.
            let far = if ahead { 1.28 } else { 1.3 };
            let mut slowed = false;
            for _ in 0..900 {
                if place(&c).r.norm() > far {
                    break;
                }
                play(&mut c, 1);
                slowed |= c.slow.active().is_some();
            }
            assert_eq!(slowed, solid && ahead);
            let (before, tau, pushed) = (place(&c), c.tau(), c.run.tick());
            assert!(before.r.norm() > far, "{}", before.r.norm());
            let s = sight(6.0);
            let mut a = Aim::new(0, MouseButton::Right, (0.0, 0.0));
            // Ahead with all that fits, or a little against its motion.
            let pull = if ahead { 0.8 } else { -0.2 };
            let tip = before.r + before.v * (pull / before.v.norm());
            let p = s.see([tip.x, tip.y]).unwrap();
            let p = (p.x.into(), p.y.into());
            assert!(a.follow((&moons_of(c.sim()), 1), tau, &s, Some(p)));
            let push = a.push.clone().unwrap().unwrap();
            let near = push.path.near;
            let as_asked = if ahead {
                (near - 1.1).abs() < 2e-3
            } else {
                near < 1.0
            };
            assert!(push.part > 0.01 && as_asked, "solid {solid}: {near}");
            c.pending_moons.push(a.change(&s, p).unwrap());
            c.paused = true;
            play(&mut c, 1);
            assert_eq!((c.tau(), c.run.tick()), (tau, pushed));
            assert!((place(&c).r - before.r).norm() < 1e-6, "it jumped");
            assert_eq!(c.moon_out_of_range(), ahead);
            c.paused = false;
            let (mut turned, mut last) = (0.0, before.r);
            while turned < 0.98 * TAU {
                play(&mut c, 1);
                let r = place(&c).r;
                turned += last.cross(r).z.atan2(last.dot(r));
                last = r;
                let beside = off(&push.path, r);
                assert!(beside < 3e-4, "{beside} beside the line, solid {solid}");
            }
            assert_eq!(c.slow.active(), None, "it does not come near the ring");
            let end = state(&c);
            seek(gpu, &mut c, pushed - 1);
            assert!(c.looking_back() && c.sim().edits.len() < end.3);
            seek(gpu, &mut c, u64::MAX);
            assert_eq!((c.looking_back(), state(&c)), (false, end.clone()));

            let name = format!("far-{}-{solid}.cosmosrp", std::process::id());
            let path = std::env::temp_dir().join(name);
            c.save(&path).unwrap();
            let format = std::fs::read(&path).unwrap()[8];
            let mut again = Clock::open(gpu, &path).unwrap();
            std::fs::remove_file(&path).unwrap();
            assert_eq!(format, 5, "older programs refuse it by this number");
            seek(gpu, &mut again, u64::MAX);
            assert_eq!(state(&again), end, "solid {solid}");
        }
    }
}
