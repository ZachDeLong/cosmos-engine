//! The belt while somebody is in Saturn's ring (docs/FLIGHT.md, step 4; `door.rs`).
//!
//! **The belt waits, and the planets do not.** There is one date, and only its pace
//! changes. Asteroids stay where they are, on the card or in ordinary memory, and the
//! bodies that pull go on by themselves, in the same steps that the belt will take
//! after them. So everything stands where it should on every day in the ring, and when
//! the belt goes on it finds the bodies where they are.

use super::*;
use crate::door::{Knock, Sign};
use crate::render::SaturnRing;
use crate::render::ring_draw::{Grains, RingNow};
use crate::render::thrown::{Line, Middle, Own};
use crate::room::Books;
use crate::saturn::{Frame, LONG};
use cosmos_core::saturn::{FROM_KM, KM, TO_KM};
use cosmos_gpu::asleep::has_room;
use cosmos_gpu::belt_run::{BYTES_EACH, keeps_for};
use cosmos_reference::belt::Heavies;
use cosmos_reference::planets::unit_days;

/// Most steps of the bodies for one frame. A step is 65 days, or two if a star is near.
const MOST_STEPS: usize = 20_000;

/// What is said to whoever wants something of a belt that sleeps.
pub const ASLEEP: &str = "The asteroids wait in ordinary memory while the ring has the \
                          graphics card. Fly away from Saturn, and they come back.";

/// The bodies while the belt waits.
#[derive(Clone)]
pub struct Sky {
    /// When the belt stopped: the bodies, and how far into the next step.
    from: (Heavies, f64),
    now: Heavies,
    /// How long after `from.0` the step `now` is, and how far beyond that it is now.
    at: f64,
    tau: f64,
    /// The belt is on its way to here again.
    pub(super) ends: bool,
}

impl Sky {
    fn new(from: &Heavies, tau: f64) -> Self {
        Self {
            from: (from.clone(), tau),
            now: from.clone(),
            at: 0.0,
            tau,
            ends: false,
        }
    }

    /// `days` after the belt stopped. Going back in the ring goes back here too.
    fn go(&mut self, days: f64) {
        let time = (self.from.1 + days / unit_days()).max(0.0);
        if time < self.at {
            (self.now, self.at) = (self.from.0.clone(), 0.0);
        }
        for _ in 0..MOST_STEPS {
            let dt = self.now.dt();
            if self.at + dt > time || self.now.moons.stuck {
                break;
            }
            self.now.step();
            self.at += dt;
        }
        self.tau = (time - self.at).min(self.now.dt());
    }

    /// Days since the belt stopped.
    fn days(&self) -> f64 {
        (self.whole() - self.from.1) * unit_days()
    }

    /// Time that the belt has to go on by, from the step it stopped at.
    fn whole(&self) -> f64 {
        self.at + self.tau
    }

    pub(super) fn shown(&self) -> System {
        hand::all_of(&self.now, self.tau)
    }

    pub(super) fn tick(&self) -> (u64, f64) {
        (self.now.tick, self.tau)
    }
}

impl BeltMode {
    /// Saturn, where it is in the picture.
    pub fn saturn(&self) -> Option<&Thing> {
        self.things
            .iter()
            .find(|t| crate::render::ring_draw::has_ring(t))
    }

    /// The way to the Sun from there, along the ring's axes.
    pub fn sun_at_saturn(&self) -> Option<glam::Vec3> {
        let frame = Frame::of(self.saturn()?)?;
        let way = DVec3::from(frame.axes.map(|a| a.dot(-frame.r)));
        Some(way.normalize().as_vec3())
    }

    /// Whether the camera is at Saturn, or on its way there.
    /// In a system of one's own there is no way into the ring: it is that of a real day.
    pub fn is_for_saturn(&self) -> bool {
        !self.is_own() && self.saturn().is_some_and(|t| t.who == self.flight.at())
    }

    pub fn flies(&self) -> bool {
        self.flight.flies()
    }

    /// Whether the run is back in time and has more to come.
    pub fn is_behind(&self) -> bool {
        self.run.is_behind()
    }

    /// Whether the calendar is at the end of the run, and the belt with it.
    pub fn is_live(&self) -> bool {
        !self.run.is_behind() && self.sky.is_none() && self.maker.is_none()
    }

    /// Whether nothing is under way that the ring would interrupt.
    pub fn is_calm(&self) -> bool {
        self.maker.is_none() && self.seek.is_none() && self.held.is_none() && self.sky.is_none()
    }

    /// Whether one can go into the ring now.
    pub fn may_wait(&self) -> bool {
        let steady = self.sky.is_none() || self.asleep.is_some();
        // The ring's days would go by over a hit that is not over.
        let broken = !self.broken.shows();
        self.maker.is_none() && self.seek.is_none() && self.held.is_none() && steady && broken
    }

    /// Kilometres between the camera and Saturn's middle.
    pub fn saturn_km(&self) -> Option<f64> {
        let far = (self.saturn()?.r - self.flight.eye()).length();
        Some(far * cosmos_reference::planets::UNIT_KM)
    }

    /// Pace of the ring, in its own units of time a second, at which it is as fast as
    /// time runs here.
    pub fn ring_pace(&self) -> f64 {
        self.pace() * 365.25 / cosmos_core::saturn::unit_days()
    }

    /// Somebody goes into the ring: the belt waits from now on.
    pub fn wait(&mut self) {
        self.let_go(false);
        if self.sky.is_none() {
            self.sky = Some(Sky::new(self.run.belt().heavies(), self.tau()));
        }
        self.said = None;
    }

    /// Another run begins: what was in the ring at Saturn belongs to the last one.
    pub(super) fn begins(&mut self) {
        self.journeys += 1;
        (self.brought, self.ahead) = (None, 0.0);
        (self.sky, self.asleep) = (None, None);
        self.moons.clear();
        self.marks.clear();
        self.set_ring(RingNow::default());
    }

    /// The calendar is so many days ahead of the belt, which makes up for them.
    pub(super) fn go_ahead_by(&mut self, days: f64) {
        let mut sky = Sky::new(self.run.belt().heavies(), 0.0);
        sky.go(days);
        self.left = sky.whole();
        sky.ends = true;
        self.sky = Some(sky);
    }

    /// The belt's own file, and days that the calendar is ahead of its end.
    pub fn for_a_journey(&mut self) -> Result<(Vec<u8>, f64), String> {
        let bytes = self.run.encode()?;
        let ahead = match (&self.sky, self.run.is_behind()) {
            (_, true) => 0.0,
            (Some(sky), _) => sky.whole() * unit_days(),
            (None, _) => self.tau() * unit_days(),
        };
        Ok((bytes, ahead))
    }

    /// The day at which the belt's record ends.
    pub fn end_date(&self) -> Option<f64> {
        let record = self.run.record();
        let start = record.start().date?;
        Some(cosmos_reference::planets::date_at(start, record.end(), 0.0))
    }

    /// Where the panel says that files go, with the name of a journey.
    pub fn journey_path(&self) -> PathBuf {
        let path = PathBuf::from(self.path.trim());
        match path.file_name() == Some(FILE.as_ref()) {
            true => path.with_file_name(JOURNEY),
            false => path.with_extension("cosmosjourney"),
        }
    }

    /// What came of saving there.
    pub fn was_saved(&mut self, path: &Path, done: Result<String, String>) {
        if done.is_ok() {
            self.path = path.display().to_string();
        }
        self.file_status = Some(match done {
            Ok(text) => (true, text),
            Err(e) => (false, e),
        });
    }

    /// Days that it has waited already.
    pub fn waited(&self) -> f64 {
        self.sky.as_ref().map_or(0.0, Sky::days)
    }

    /// Time goes on for a belt that sleeps, while somebody flies about.
    pub(super) fn pass(&mut self, dt: f64) {
        let days = dt * self.pace() * 365.25;
        if let Some(sky) = self.sky.as_mut().filter(|_| !self.paused) {
            sky.go(sky.days() + days);
        }
    }

    pub fn is_asleep(&self) -> bool {
        self.asleep.is_some()
    }

    /// What it has on the card.
    pub fn books(&self, free: Option<u64>) -> Books {
        Books {
            free,
            asteroids: self.asteroids() as u64,
            moments: self.run.held(),
            asleep: self.is_asleep(),
        }
    }

    /// Bytes of the card that it needs to wake up.
    pub fn needs(&self) -> u64 {
        let asleep = self.asleep.as_ref().map_or(0, Asleep::bytes);
        asleep / BYTES_EACH * TAKEN_EACH + (256 << 20)
    }

    /// Say something to the player.
    pub fn note(&mut self, text: &str) {
        self.said = Some(text.into());
    }

    /// There is no room for it anywhere but where it sleeps.
    pub fn stay_asleep(&mut self) {
        let text = "The asteroids stay asleep: there is too little memory for them and your ring.";
        self.said = Some(text.into());
    }

    /// Keep no more than so many moments from now on.
    pub fn give_moments(&mut self, keep: usize) {
        self.run.allow(keep);
    }

    /// Take the next part of the asteroids to ordinary memory. True: there are more.
    /// Refused, and nothing done, if there is no room for them there.
    pub fn sleep_some(&mut self) -> Result<bool, String> {
        if self.asleep.is_none() {
            if !has_room(self.run.belt().belt().bytes()) {
                return Err("There is too little ordinary memory for the asteroids too.".into());
            }
            // To be saved, a run has to know how it ends, and asleep it cannot tell.
            self.run.note_the_end();
            self.give_moments(0);
            self.wait();
            // They are not to be seen meanwhile.
            self.note(ASLEEP);
        }
        let asleep = self.asleep.get_or_insert_default();
        Ok(self.run.belt_mut().sleep(asleep))
    }

    /// Bring some of them back. True: there are more.
    pub fn wake_some(&mut self, ctx: &GpuContext) -> bool {
        let Some(asleep) = &mut self.asleep else {
            return false;
        };
        if self.run.belt_mut().wake(asleep) {
            return true;
        }
        self.asleep = None;
        self.said.take_if(|said| said == ASLEEP);
        let free = crate::room::free(ctx);
        self.run.allow(keeps_for(self.asteroids() as u64, free));
        self.wait_no_more();
        false
    }

    /// While it waits: it is `days` later than when it began to, and the camera in the
    /// ring sees `eye` once it is told where Saturn is.
    pub fn wait_on(&mut self, days: f64, paused: bool, eye: impl FnOnce(&Frame) -> View) {
        if let Some(sky) = &mut self.sky {
            sky.go(days);
        }
        self.paused = paused;
        self.things = self.everything();
        let Some(saturn) = self.saturn().copied() else {
            return;
        };
        let Some(frame) = Frame::of(&saturn) else {
            return;
        };
        self.flight.led(&eye(&frame), saturn.who, saturn.r);
        // As far as it is in the picture: names come and go by where the eye is.
        self.things = self.everything();
    }

    /// Somebody has left the ring. The belt takes the steps that it is behind, and until
    /// it has, the bodies are shown where they have got to.
    pub fn wait_no_more(&mut self) {
        // One that sleeps has to wake up first.
        if let Some(sky) = self.sky.as_mut().filter(|_| self.asleep.is_none()) {
            sky.ends = true;
            self.left = sky.whole();
        }
    }

    /// Take some of these steps. True: there are more.
    pub(super) fn catch_up(&mut self) -> bool {
        if self.sky.as_ref().is_none_or(|s| !s.ends) {
            return false;
        }
        match self.run.go(Goal::ON, Some(self.left), self.steps(SEEK)) {
            Ok(went) => {
                self.left = went.left;
                went.deeds.iter().for_each(|d| self.tell(d));
                if went.stuck {
                    self.stop(format!("{TOO_CLOSE}. Go back a little, or start again."));
                } else if self.left >= self.run.belt().heavies().dt() && !went.reached {
                    return true;
                }
            }
            Err(e) => self.stop(say(&e)),
        }
        self.sky = None;
        true
    }

    /// The player's moons in the ring, in its own units: number, place and radius.
    pub fn put_moons(&mut self, all: Vec<(u32, DVec3, f64)>) {
        self.moons = all;
    }

    /// The line around the one that is held or pointed at.
    pub fn put_line(&mut self, line: Line) {
        self.line = line;
    }

    /// What hits have left on them.
    pub fn put_marks(&mut self, marks: Vec<Mark>) {
        self.marks = marks;
    }

    /// Saturn's ring as it is in the picture.
    pub fn ring(&self) -> &RingNow {
        &self.flight.ring
    }

    /// Another ring from now on: that of a map which particles have filled, or today's.
    pub fn set_ring(&mut self, ring: RingNow) {
        self.flight.ring = ring;
    }

    /// These as things to be drawn, about Saturn as it is in `all`.
    pub(super) fn own_moons(&self, all: &[Thing]) -> Vec<Thing> {
        let saturn = all.iter().find(|t| crate::render::ring_draw::has_ring(t));
        let Some(frame) = saturn.and_then(Frame::of) else {
            return vec![];
        };
        let middle = Middle {
            r: frame.r,
            axes: frame.axes,
            long: LONG,
            planet: saturn.map_or(0.0, |t| t.radius) / LONG,
            ring: [FROM_KM as f64, TO_KM as f64].map(|km| km / KM),
            tint: super::flying::SATURN_LIGHT,
            shade: 0.6,
            dim: 0.002,
        };
        let own = |&(id, at, radius): &(u32, DVec3, f64)| Own {
            id,
            at,
            radius,
            face: radius,
        };
        let own: Vec<Own> = self.moons.iter().map(own).collect();
        middle.things(&own, &self.marks, self.line)
    }

    /// Paint what is around the ring, and the ring from its particles. `frame` and
    /// `ring`: see [`Renderer::encode_saturn`]. `belt`: how much of the asteroids' light
    /// is left. What it returns has to live until `onto`'s encoder is submitted.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_saturn(
        &mut self,
        ctx: &GpuContext,
        renderer: &mut Renderer,
        onto: Onto<'_>,
        mut frame: FrameUniform,
        (grains, image): (Grains, wgpu::BufferBinding<'_>),
        show_orbit: bool,
        belt: f64,
    ) -> Option<SharedAllocation> {
        let size = onto.size;
        let eye = self.view(size);
        let Some(Frame { r: at, axes }) = self.saturn().and_then(Frame::of) else {
            // Gone in this very frame. The next one is among the planets.
            clear(onto.encoder, onto.view);
            return None;
        };
        let dust = (belt > 0.0 && self.asleep.is_none()).then(|| {
            self.aim(size);
            self.draw();
            let (image, words) = self.run.belt().belt().image().expect("drawn");
            (SharedAllocation::of_handle(ctx, &image), words as u64 * 4)
        });
        frame.light = (self.shine(&eye).0 * belt) as f32;
        frame.exposure *= self.exposure;
        let scene = self.scene();
        // Until a moon has been there, nothing lies outside the ring, and built-in graphics
        // need a third longer for the whole picture.
        let thrown = grains.as_measured < 1.0;
        let (now, mist) = (&self.flight.ring, self.plane.mist);
        let pieces = flight_draw::pieces(&eye, &scene, now, mist, thrown);
        let from_saturn = eye.eye - at;
        let camera = DVec3::from(axes.map(|a| from_saturn.dot(a))) / LONG;
        let pieces = pieces.within(&axes, LONG, camera);
        self.suns.prepare(
            onto.device,
            onto.queue,
            onto.encoder,
            &eye,
            &scene,
            self.lived,
        );
        let ring = SaturnRing {
            grains,
            image,
            dust: dust.as_ref().map(|(a, bytes)| a.binding(*bytes)),
            axes,
            show_orbit,
        };
        let solid = |flight: &FlightPass, pass: &mut wgpu::RenderPass| {
            for piece in &pieces.order {
                match piece {
                    Piece::Balls(some) => flight.draw_balls(pass, some),
                    Piece::Star(who) => self.suns.draw(*who, size, pass),
                    Piece::Ring => flight.planets.draw_ring(pass),
                    Piece::Broken => {}
                }
            }
        };
        renderer.encode_saturn(onto, &frame, &eye, ring, &pieces, solid);
        dust.map(|d| d.0)
    }

    /// After [`Self::paint_saturn`], with the same encoder: and once that is submitted.
    pub fn painted_saturn(&mut self, enc: Option<&mut wgpu::CommandEncoder>) {
        match enc {
            Some(enc) => self.suns.end(enc),
            None => drop(self.suns.after_submit()),
        }
    }

    /// Seconds that the Sun's surface lives on, and the mist about the ring's plane, for a
    /// frame that lasted `dt`.
    pub fn live(&mut self, dt: f64) {
        self.lived += dt.min(0.1);
        let saturn = self
            .things
            .iter()
            .find(|t| crate::render::ring_draw::has_ring(t));
        self.plane
            .update(dt, &self.flight.ring, saturn, self.flight.eye());
    }

    /// The way into the ring, below the picture. Says how high that is, in points.
    pub(super) fn show_door(&mut self, ctx: &egui::Context, up: f32) -> f32 {
        if self.door == Sign::None {
            return 0.0;
        }
        // Each has its own size.
        let what = std::mem::discriminant(&self.door);
        let left = matches!(self.door, Sign::Open { left: Some(_) });
        let area = egui::Area::new(egui::Id::unique(("the door", what, left)))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -up - 4.0]);
        let shown = area.show(ctx, |ui| {
            // Or a longer text would break.
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            let shade = egui::Color32::from_black_alpha(225);
            let frame = egui::Frame::new().fill(shade).corner_radius(4.0);
            frame.inner_margin(egui::vec2(10.0, 6.0)).show(ui, |ui| {
                ui.vertical_centered(|ui| self.at_the_door(ui));
            });
        });
        shown.response.rect.height() + 8.0
    }

    fn at_the_door(&mut self, ui: &mut egui::Ui) {
        let button = |ui: &mut egui::Ui, text: &str| {
            let text = RichText::new(text)
                .size(16.0)
                .strong()
                .color(egui::Color32::BLACK);
            ui.add(egui::Button::new(text).fill(ACCENT)).clicked()
        };
        let small = |ui: &mut egui::Ui, text: String, color| {
            ui.label(RichText::new(text).size(13.0).color(color));
        };
        match self.door.clone() {
            Sign::None => {}
            Sign::Loading(share) => {
                let text = format!(
                    "The ring's particles are on their way: {:.0}%",
                    100.0 * share
                );
                small(ui, text, DIM);
            }
            Sign::Open { left } => {
                if button(ui, "Into the ring (Enter)") {
                    self.knocks = Some(Knock::Enter);
                }
                if let Some(day) = left {
                    small(ui, format!("It is as you left it on {day}."), DIM);
                }
            }
            Sign::Shut { why, fewer } => {
                // A line for each sentence.
                for line in why.split_inclusive(". ") {
                    small(ui, line.trim_end().into(), WARN);
                }
                if let Some(n) = fewer
                    && button(ui, &format!("With {} particles", count_text(n)))
                {
                    self.knocks = Some(Knock::Fewer(n));
                }
            }
            Sign::Behind => {
                small(
                    ui,
                    "You are back in time. The ring opens at the end.".into(),
                    DIM,
                );
                if button(ui, "Go to the end") {
                    self.knocks = Some(Knock::ToTheEnd);
                }
            }
        }
    }

    /// The names beside the bodies, which stay while one is in the ring.
    pub fn show_names_at_saturn(&mut self, ui: &egui::Context, size: (u32, u32)) {
        let view = self.view(size);
        self.names.numbered = true;
        self.show_names(ui, &view);
        self.names.numbered = false;
    }
}

/// Nothing but black.
fn clear(encoder: &mut wgpu::CommandEncoder, view: &wgpu::TextureView) {
    let _ = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("nothing"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}
