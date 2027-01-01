//! The timeline of the belt along the bottom of the screen, as the ring has one
//! (`rewind`): drag it back to just before a throw, and throw another way.
//!
//! Unlike the ring, playing on after going back shows again what came after.
//! Only something new drops that.

use crate::belt_mode::{Ask, BeltMode, is_world};
use crate::frame::{self, FAINT, INK, PRESS, PRESS_HOVER, Places};
use crate::rewind::{JUMP_SECONDS, Line, Mark};
use cosmos_core::belt_run::Deed;
use cosmos_reference::belt::{TICKS, years};
use cosmos_reference::belt_run::Goal;

/// What a mark on the bar stands for.
fn deed_text(deed: &Deed, name: impl Fn(u32) -> &'static str) -> String {
    match *deed {
        Deed::Add(b) if is_world(b.look) => "a world thrown".into(),
        Deed::Add(b) => format!("a star of {:.2} Suns thrown", b.gm),
        Deed::Move { id, .. } => format!("{} taken and let go", name(id)),
        Deed::Mass { id, after, .. } => format!("{} made {after:.2} Suns", name(id)),
        Deed::Remove { id } => format!("{} taken away", name(id)),
        Deed::Look { id, .. } => format!("{} looks different", name(id)),
        Deed::Remnant { id, .. } => format!("{} broke", name(id)),
        Deed::Ended { id, .. } => format!("{} gone", name(id)),
    }
}

impl BeltMode {
    /// Where the run is, or will be once it has got to where it is going.
    fn heading(&self) -> u64 {
        let (now, end) = (self.run.place().tick, self.run.record().end());
        self.seek.map_or(now, |s| s.goal.tick.min(end))
    }

    /// Where an arrow key goes: [`JUMP_SECONDS`] back or `ahead` at the present
    /// speed, and at least one step.
    pub fn jump(&self, ahead: bool) -> Option<Goal> {
        let (from, end) = (self.heading(), self.run.record().end());
        let ticks = (JUMP_SECONDS * self.pace() / years(1)).max(1.0) as u64;
        if !ahead {
            return (from > 0).then(|| Goal::before(from.saturating_sub(ticks)));
        }
        // The longest step.
        let to = from + ticks.max(TICKS);
        let behind = self.run.is_behind();
        behind.then(|| {
            if to >= end {
                Goal::ON
            } else {
                Goal::before(to)
            }
        })
    }

    /// The place on the line that a pointer let go at. At a mark that is just
    /// before what was done there.
    fn goal_at(&self, tick: u64) -> Goal {
        let r = self.run.record();
        let done = |t| r.events().iter().any(|e| e.tick == t && e.deed.is_change());
        if tick >= r.end() && !done(r.end()) {
            return Goal::ON;
        }
        Goal::before(tick)
    }

    /// Undo and time at the bottom left, as in the ring, and the line of time below. Returns
    /// where that line is.
    pub fn bar(&mut self, ctx: &egui::Context) -> egui::Rect {
        let at = Places::on(ctx.content_rect());
        frame::darken(ctx, &at);
        self.line_of_time(ctx, &at);
        self.time_buttons(ctx, &at);
        at.line
    }

    /// What can be done now about where the run is, over the bottom. How high that is.
    pub fn way_on(&mut self, ctx: &egui::Context) -> f32 {
        let at = Places::on(ctx.content_rect());
        let again = self.done_words()[1].map(str::to_string);
        if self.holds() {
            return 0.0;
        }
        if self.seek.is_some() {
            let text = "Nothing is lost until you do something new.";
            if frame::says(ctx, &at, text, Some("Stop")) {
                self.asked = Some(Ask::Stop);
            }
        } else if self.run.is_behind() {
            let what = match self.paused {
                true => "You went back. Play shows it again.",
                false => "You see again what happened.",
            };
            let text = format!("{what} Do something new, and it goes on from here.");
            if frame::says(ctx, &at, &text, Some("Back to the end")) {
                self.asked = Some(Ask::Go(Goal::ON));
            }
        } else if let Some(what) = again.filter(|_| self.paused) {
            let text = format!("Taken back: {what}. Play goes on without it.");
            if frame::says(ctx, &at, &text, Some("Do it again")) {
                self.asked = Some(Ask::Undo { again: true });
            }
        } else {
            return 0.0;
        }
        56.0
    }

    fn time_buttons(&mut self, ctx: &egui::Context, at: &Places) {
        let wide = 240.0;
        let words = at.words.with_max_x(at.words.left() + wide);
        let rect = at.undo.union(at.play).union(words);
        frame::area(ctx, "time", rect, |ui| {
            let undo = self.done_words()[0].map(|what| format!("Take back {what} (Ctrl + Z)"));
            let button = frame::round(ui, at.undo, undo.is_some(), "Undo", frame::turns_back);
            let hint = undo.unwrap_or("Nothing to take back yet".into());
            if button.on_hover_text(hint).clicked() {
                self.asked = Some(Ask::Undo { again: false });
            }
            // It is not broken, only slow: Faster is what helps.
            let lit = self.is_slow_far_away() && !self.paused;
            for (rect, up, name) in [(at.slower, false, "Slower"), (at.faster, true, "Faster")] {
                if up && lit {
                    let pen = egui::Stroke::new(2.5, PRESS);
                    ui.painter().circle_stroke(rect.center(), 26.0, pen);
                }
                let icon = |p: &egui::Painter, at: egui::Pos2, color| {
                    let color = if up && lit { PRESS_HOVER } else { color };
                    frame::arrows(p, at, if up { 1.0 } else { -1.0 }, color);
                };
                let can = self.can_change_pace(up);
                let button = frame::round(ui, rect, can, name, icon);
                let key = if up { "Up arrow" } else { "Down arrow" };
                if button.on_hover_text(format!("{name} ({key})")).clicked() {
                    self.change_pace(up);
                }
            }
            let waits = self.holds();
            if frame::play(ui, at.play, self.paused && !waits) {
                self.toggle_pause();
            }
            let (pace, why) = self.pace_words();
            let arrives = self.waits_to_arrive() && !self.paused;
            let arrives = arrives || self.broken.waits();
            let main = match (waits || arrives, self.paused) {
                (true, _) => "Time waits".into(),
                (_, true) => "Paused".into(),
                _ => pace,
            };
            let mut why = if waits || arrives || self.paused {
                String::new()
            } else {
                why
            };
            if let Some(first) = why.get(..1).map(str::to_uppercase) {
                why.replace_range(..1, &first);
            }
            let p = ui.painter();
            let from = words.left_center() + egui::vec2(4.0, 0.0);
            let y = if why.is_empty() { 0.0 } else { -9.0 };
            let text = |y: f32, text: &str, size: f32, color| {
                let at = from + egui::vec2(0.0, y);
                let font = egui::FontId::proportional(size);
                p.text(at, egui::Align2::LEFT_CENTER, text, font, color)
            };
            let color = if self.is_roused() || lit {
                PRESS_HOVER
            } else {
                INK
            };
            text(
                y,
                &main,
                16.5,
                if waits || self.paused { INK } else { color },
            );
            text(10.0, &why, 13.0, FAINT);
            let slow = "Time slows by itself where you come to a planet, and stays so until you \
                        want it faster or throw something. With a world that will hit something \
                        it runs fast at first and slower towards the end.";
            let id = ui.scope_id().with("pace");
            ui.interact(words, id, egui::Sense::hover())
                .on_hover_text(slow);
        });
    }

    fn line_of_time(&mut self, ctx: &egui::Context, at: &Places) {
        let r = self.run.record();
        let (now, end) = (self.run.place().tick, r.end());
        let mark = |tick, text| Mark {
            tick,
            before: tick,
            text,
            ended: false,
        };
        let marks = match r.is_own() {
            true => self.own_told().into_iter(),
            false => vec![].into_iter(),
        };
        let marks = marks.map(|t| mark(t.tick, t.text));
        let events = r.events().iter().filter(|_| !r.is_own());
        let events = events.filter(|e| e.deed.is_change());
        let events = events.map(|e| mark(e.tick, deed_text(&e.deed, |id| self.short_name(id))));
        let marks = marks.chain(events).collect();
        let line = Line { now, end, marks };
        let date = self.date_words();
        // As wide as the longest, so that the line keeps its length.
        let wide = if self.run.is_behind() { 320.0 } else { 170.0 };
        frame::area(ctx, "line", at.line, |ui| {
            let track = at.line.with_max_x(at.line.right() - wide);
            let sense = egui::Sense::click_and_drag();
            let resp = ui.interact(track, ui.scope_id().with("line"), sense);
            let mut scrub = self.scrub;
            let to = line.show(ui, track, resp, &mut scrub, |tick| self.when(tick));
            self.scrub = scrub;
            if let Some(tick) = to {
                self.asked = Some(Ask::Go(self.goal_at(tick)));
            }
            let right = egui::pos2(at.line.right(), at.line.center().y + 1.0);
            let font = egui::FontId::proportional(14.0);
            let p = ui.painter();
            p.text(right, egui::Align2::RIGHT_CENTER, date, font, INK);
        });
    }
}
