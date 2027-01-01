//! What came of the last hit, to be read again once its sentence is gone from the picture.

use super::*;
use crate::belt_mode::hand::speed_text;
use egui::RichText;

/// Said for as long as the run has it: gone after undo, and there again if one goes on to it.
pub struct Last {
    /// When it was told to the run, and the larger one of the two.
    tick: u64,
    id: u32,
    lines: Vec<String>,
}

fn percent(share: f64) -> String {
    match 100.0 * share {
        p if p < 0.05 => "Less than 0.1%".into(),
        p if (10.0..99.95).contains(&p) => format!("{p:.0}%"),
        p => format!("{p:.1}%"),
    }
}

impl Last {
    /// `who`: what the two are called, the larger one first.
    pub fn new(tick: u64, who: [String; 2], blow: &Blow, told: &handover::After) -> Self {
        let [a, b] = blow.bodies;
        let pair = blow.gm();
        let [big, small] = who;
        let fast = speed_text((b.v - a.v).norm());
        let mut lines = vec![say(&format!("{small} hit {big} at {fast}"))];
        let shares: Vec<f64> = told.bodies.iter().map(|b| b.gm / pair).collect();
        lines.push(match shares[..] {
            [] => "Nothing hangs together any more.".into(),
            [one] => format!("One world is left, with {} of the mass.", percent(one)),
            [first, second, ..] => format!(
                "{} worlds are left. The largest has {} of the mass, the next {}.",
                shares.len(),
                percent(first),
                percent(second).to_lowercase()
            ),
        });
        let (many, out) = told.no_room;
        let gone = (told.gone - out).max(0.0) / pair;
        if gone > 1e-6 {
            lines.push(format!(
                "{} flew off or is dust. It is not followed any more.",
                percent(gone)
            ));
        }
        if many > 0 {
            lines.push(format!(
                "{many} more worlds, {} of the mass, are left out: only {MOST_BODIES} fit here. \
                 That is a limit of this program.",
                percent(out / pair).to_lowercase()
            ));
        }
        Self {
            tick,
            id: a.id,
            lines,
        }
    }
}

impl BeltMode {
    /// What came of the last hit, if the run is past it.
    pub(in crate::belt_mode) fn last_hit(&self) -> Option<&Last> {
        let last = self.broken.last.as_ref()?;
        let told = |e: &Event| e.tick == last.tick && changed(e) == Some(last.id);
        self.deeds_until_now().iter().any(told).then_some(last)
    }

    /// In the panel, with a way to what is left.
    pub(in crate::belt_mode) fn last_hit_controls(&mut self, ui: &mut egui::Ui) {
        let Some(last) = self.last_hit() else { return };
        let who = Who::Run(last.id);
        let there = self.things.iter().any(|t| t.who == who);
        let mut goes = false;
        ui.collapsing("The last hit", |ui| {
            for text in &last.lines {
                ui.label(RichText::new(text).small());
            }
            let button = ui.add_enabled(there, egui::Button::new("Go to what is left"));
            goes = button
                .on_hover_text("The view goes to the largest and stays with it.")
                .clicked();
        });
        if goes {
            self.flight.fly(who, &self.things);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What flew off is told apart from what only had no room.
    #[test]
    fn what_is_gone_and_what_has_no_room_are_two_things() {
        let [earth, moon] = [World::Earth, World::Moon].map(|w| Body {
            id: w.id(),
            look: w.look(),
            gm: w.gm(),
            radius: w.radius(),
            r: Vec3::ZERO,
            v: Vec3::ZERO,
        });
        let touch = Body {
            r: Vec3::new(earth.radius + moon.radius, 0.0, 0.0),
            v: Vec3::new(-10.0 / crate::belt_mode::hand::km_s(), 0.0, 0.0),
            ..moon
        };
        let met = cosmos_reference::system::Met {
            lost: touch,
            kept: Some(earth),
            speed: touch.v.norm(),
            sun: 1.0,
            at: 0.0,
            push: None,
        };
        let blow = Blow::of(&met, 100_000, handover::recipe).expect("they break");
        let pair = blow.gm();
        let told = |shares: &[f64], many: usize, out: f64| {
            let bodies: Vec<Body> = shares
                .iter()
                .map(|s| Body {
                    gm: s * pair,
                    ..earth
                })
                .collect();
            handover::After {
                deeds: vec![],
                gone: pair * (1.0 - shares.iter().sum::<f64>()),
                push: Vec3::ZERO,
                no_room: (many, out * pair),
                bodies,
                remnants: vec![],
            }
        };
        let lines = |t| {
            let who = ["the Earth", "the Moon"].map(String::from);
            Last::new(7, who, &blow, &t).lines
        };
        let own = lines(told(&[0.9, 0.05], 2, 0.03));
        assert_eq!(own[0], "The Moon hit the Earth at 10 km/s.");
        assert!(own[1].contains("90% of the mass, the next 5.0%"), "{own:?}");
        assert!(own[2].starts_with("2.0% flew off"), "{own:?}");
        assert!(own[3].contains("2 more worlds, 3.0%"), "{own:?}");
        assert_eq!(lines(told(&[1.0], 0, 0.0)).len(), 2);
        assert!(lines(told(&[], 0, 0.0))[1].starts_with("Nothing"));
    }
}
