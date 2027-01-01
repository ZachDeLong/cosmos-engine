//! What the windows show: a star at a black hole, a planet at its star.

use crate::card::Card;
use crate::dive::{RATE, Run};
use crate::pace::Pace;
use crate::planet::Dive;
use crate::show::Show;
use crate::window::{Now, Play};
use crate::{planet, throw};

const TODAY: &str = "Today's star, for comparison: the same pieces, but they feel only the hole. \
                     They pass through each other and nothing heats up.";
const REAL_STAR: &str = "Real: every piece of gas pushes on its neighbours, is heated by shocks and \
                    falls as Einstein says around a hole that does not turn. The warm light is \
                    the heat that shocks have made, by one rule for all gas. The hole bends all light.";
const STAR_MADE_UP: &str = "Made up or shortened: the star comes on a tight oval; a real one would come \
                       from far away and take far longer. Colours are of gas 30,000 times cooler than \
                       it is (really it would shine in X-rays), and bright and dim are closer together. \
                       The pale blue of cold gas is only there so that you see it. No light escapes to \
                       cool the gas. The Milky Way is painted; the stars are the real sky.";

/// The star at the black hole.
pub struct Torn(Show);

impl Play for Torn {
    const TITLE: &'static str = "Cosmos Engine: gas (a trial)";
    const NAME: &'static str = "cosmos-gas";
    const PIECES: usize = 100_000;
    const UNTIL: f64 = 3000.0;

    fn new(card: &Card, pieces: usize, out: wgpu::TextureFormat) -> Self {
        let mut show = Show::new(card, pieces, out);
        // For checks: other milliseconds of the card's work for a picture.
        let own = std::env::args().find_map(|a| a.strip_prefix("--budget=")?.parse().ok());
        if let Some(own) = own {
            show.pace.budget = own;
        }
        Self(show)
    }

    fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        self.0.frame(card, dt, out, size, then);
    }

    fn again(&mut self, card: &Card) {
        self.0.again(card);
    }

    fn other(&mut self, card: &Card) {
        self.0.pushes = !self.0.pushes;
        self.0.again(card);
    }

    fn paused(&mut self) -> &mut bool {
        &mut self.0.paused
    }

    fn fast(&mut self, fast: f64) {
        self.0.fast = fast;
    }

    fn is_fast(&self) -> f64 {
        self.0.fast
    }

    fn drag(&mut self, x: f64, y: f64) {
        let eye = &mut self.0.eye;
        eye.round -= 0.25 * x;
        eye.above = (eye.above + 0.25 * y).clamp(-88.0, 88.0);
    }

    fn wheel(&mut self, by: f64) {
        let eye = &mut self.0.eye;
        eye.far = (eye.far * 0.9f64.powf(by)).clamp(30.0, 600.0);
    }

    fn title(&self) -> (String, Vec<String>) {
        let show = &self.0;
        let title = if show.pushes {
            "A white dwarf torn apart, as gas"
        } else {
            "The same star without gas"
        };
        let seconds = show.time * throw::SECONDS * show.throw.hole;
        let all = f64::from(show.gas.count);
        let speed = if show.paused {
            "Paused".to_owned()
        } else {
            let slow = show.really < 0.93 * show.fast;
            let why = if slow { " (all the card can do)" } else { "" };
            format!("{:.1} times as fast as life{why}", show.really)
        };
        (
            title.to_owned(),
            vec![
                "0.6 Suns, a third larger than the Earth, at a black hole of 10,000 Suns"
                    .to_owned(),
                format!("{seconds:.0} s after the throw"),
                speed,
                format!(
                    "{:.0},000 pieces of gas, {:.1}% in the hole",
                    all / 1000.0,
                    100.0 * f64::from(show.eaten) / all
                ),
            ],
        )
    }

    fn button(&self) -> &'static str {
        if self.0.pushes {
            "Without gas"
        } else {
            "As gas"
        }
    }

    fn honest(&self) -> [&'static str; 2] {
        [if self.0.pushes { REAL_STAR } else { TODAY }, STAR_MADE_UP]
    }

    fn waits(&mut self, on: bool) {
        self.0.pace.waits = on;
    }

    fn row(&self) -> (&'static str, String) {
        (Pace::COLUMNS, self.0.pace.row())
    }

    fn now(&self) -> Now {
        let show = &self.0;
        Now {
            pieces: show.gas.count,
            time: show.time,
            worked: show.pace.last.gas + show.pace.last.picture,
            cost: show.pace.cost(),
            rounds: show.pace.last.rounds,
            really: show.really,
        }
    }
}

const REAL: &str = "Real: the planet and the outer layers of the star are gas that pushes on itself, \
                    is heated by shocks and falls towards the star. The planet holds itself together \
                    until the star's tide tears it. All masses, sizes and times fit each other. \
                    White gas glows from the heat that its shocks have made.";
const WITHOUT: &str = "For comparison: the same pieces, but they feel only the star. Nothing holds the \
                       planet together, nothing splashes and nothing heats up.";
const MADE_UP: &str = "Made up or shortened: something slows the planet down for the first hours, which \
                       really takes very long. Once it is torn, its gas no longer attracts itself, and the \
                       gas of the star never does. Deep down, below an eighth to a quarter of its radius, \
                       the star is a hard ball. Hot gas is shown far cooler and thinner than it is, the \
                       thinnest spray not at all, and no light cools it. The bands of the planet are a \
                       dye. The star's face with its spots and loops is painted, not simulated.";

/// The planet at its star.
pub struct Planet {
    run: Run,
    pieces: usize,
    out: wgpu::TextureFormat,
    heavy: bool,
}

impl Play for Planet {
    const TITLE: &'static str = "Cosmos Engine: a planet too close (a trial)";
    const NAME: &'static str = "cosmos-gas-planet";
    const PIECES: usize = 36_000;
    const UNTIL: f64 = 40.0;

    fn new(card: &Card, pieces: usize, out: wgpu::TextureFormat) -> Self {
        let heavy = std::env::args().any(|a| a == "--heavy" || a == "--case=heavy");
        let dive = if heavy {
            Dive::heavy()
        } else {
            Dive::default()
        };
        Self {
            run: Run::new(card, dive, pieces, out, false),
            pieces,
            out,
            heavy,
        }
    }

    fn next(&mut self, card: &Card) {
        self.heavy = !self.heavy;
        let dive = if self.heavy {
            Dive::heavy()
        } else {
            Dive::default()
        };
        let old = &self.run;
        let mut run = Run::new(card, dive, self.pieces, self.out, false);
        (run.eye, run.style, run.fast) = (old.eye, old.style, old.fast);
        self.run = run;
    }

    fn next_name(&self) -> Option<&'static str> {
        Some(if self.heavy {
            "The lighter planet, torn before it lands"
        } else {
            "A heavier planet, which dives in whole"
        })
    }

    fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        self.run.frame(card, dt, out, size, then);
    }

    fn again(&mut self, card: &Card) {
        self.run.again(card);
    }

    fn other(&mut self, card: &Card) {
        self.run.pushes = !self.run.pushes;
        self.run.again(card);
    }

    fn paused(&mut self) -> &mut bool {
        &mut self.run.paused
    }

    fn fast(&mut self, fast: f64) {
        self.run.fast = fast;
    }

    fn is_fast(&self) -> f64 {
        self.run.fast
    }

    fn drag(&mut self, x: f64, y: f64) {
        let eye = &mut self.run.eye;
        eye.round -= 0.25 * x;
        eye.above = (eye.above + 0.25 * y).clamp(-88.0, 88.0);
    }

    fn wheel(&mut self, by: f64) {
        let eye = &mut self.run.eye;
        eye.far = (eye.far * 0.9f64.powf(by)).clamp(1.6, 30.0);
    }

    fn title(&self) -> (String, Vec<String>) {
        let run = &self.run;
        let title = if run.pushes {
            "A giant planet too close to its star"
        } else {
            "The same planet without gas"
        };
        let hours = run.time * planet::SECONDS / 3600.0;
        let speed = if run.paused {
            "Paused".to_owned()
        } else {
            let slow = run.really < 0.93 * run.fast;
            let why = if slow { " (all the card can do)" } else { "" };
            format!(
                "{:.0} times as fast as life{why}",
                run.really * RATE * planet::SECONDS
            )
        };
        (
            title.to_owned(),
            vec![
                format!(
                    "{} times as heavy as Jupiter and as large, at a star like the Sun",
                    run.dive.mass
                ),
                format!("{hours:.1} hours"),
                speed,
                format!(
                    "{:.0},000 pieces of gas, {:.0},000 of them the planet",
                    f64::from(run.gas.count) / 1e3,
                    f64::from(run.of_planet) / 1e3
                ),
            ],
        )
    }

    fn button(&self) -> &'static str {
        if self.run.pushes {
            "Without gas"
        } else {
            "As gas"
        }
    }

    fn honest(&self) -> [&'static str; 2] {
        [if self.run.pushes { REAL } else { WITHOUT }, MADE_UP]
    }

    fn waits(&mut self, on: bool) {
        self.run.pace.waits = on;
    }

    fn row(&self) -> (&'static str, String) {
        (Pace::COLUMNS, self.run.pace.row())
    }

    fn now(&self) -> Now {
        let run = &self.run;
        Now {
            pieces: run.gas.count,
            time: run.time,
            worked: run.pace.last.gas + run.pace.last.picture,
            cost: run.pace.cost(),
            rounds: run.pace.last.rounds,
            really: run.really,
        }
    }
}

/// All of them in one window, one after the other.
pub enum Both {
    Star(Box<Torn>, Shared),
    Planet(Box<Planet>, Shared),
}

/// What the next one needs.
#[derive(Clone, Copy)]
pub struct Shared {
    pieces: usize,
    out: wgpu::TextureFormat,
}

macro_rules! either {
    ($own:expr, $one:ident => $what:expr) => {
        match $own {
            Both::Star($one, _) => $what,
            Both::Planet($one, _) => $what,
        }
    };
}

impl Both {
    fn planet(card: &Card, shared: Shared) -> Self {
        let own = Planet::new(card, shared.pieces * 3 / 25, shared.out);
        Self::Planet(Box::new(own), shared)
    }
}

impl Play for Both {
    const TITLE: &'static str = "Cosmos Engine: gas (a trial)";
    const NAME: &'static str = "cosmos-gas";
    /// Of the star. The planet has 36,000 then, and its star 58,000.
    const PIECES: usize = 300_000;
    const UNTIL: f64 = Torn::UNTIL;

    fn new(card: &Card, pieces: usize, out: wgpu::TextureFormat) -> Self {
        let shared = Shared { pieces, out };
        if std::env::args().any(|a| a == "--case=planet" || a == "--case=heavy") {
            Self::planet(card, shared)
        } else {
            Self::Star(Box::new(Torn::new(card, pieces, out)), shared)
        }
    }

    fn next(&mut self, card: &Card) {
        match self {
            Self::Star(_, shared) => *self = Self::planet(card, *shared),
            Self::Planet(own, _) if !own.heavy => own.next(card),
            Self::Planet(_, shared) => {
                let shared = *shared;
                let star = Torn::new(card, shared.pieces, shared.out);
                *self = Self::Star(Box::new(star), shared);
            }
        }
    }

    fn next_name(&self) -> Option<&'static str> {
        Some(match self {
            Self::Star(..) => "Next: a planet too close to its star",
            Self::Planet(own, _) if !own.heavy => "Next: a heavier planet, which dives in whole",
            Self::Planet(..) => "Next: a star at a black hole",
        })
    }

    fn frame(
        &mut self,
        card: &Card,
        dt: f64,
        out: &wgpu::TextureView,
        size: (u32, u32),
        then: impl FnOnce(&mut wgpu::CommandEncoder),
    ) {
        either!(self, own => own.frame(card, dt, out, size, then));
    }

    fn again(&mut self, card: &Card) {
        either!(self, own => own.again(card));
    }

    fn other(&mut self, card: &Card) {
        either!(self, own => own.other(card));
    }

    fn paused(&mut self) -> &mut bool {
        either!(self, own => own.paused())
    }

    fn fast(&mut self, fast: f64) {
        either!(self, own => own.fast(fast));
    }

    fn is_fast(&self) -> f64 {
        either!(self, own => own.is_fast())
    }

    fn drag(&mut self, x: f64, y: f64) {
        either!(self, own => own.drag(x, y));
    }

    fn wheel(&mut self, by: f64) {
        either!(self, own => own.wheel(by));
    }

    fn title(&self) -> (String, Vec<String>) {
        either!(self, own => own.title())
    }

    fn button(&self) -> &'static str {
        either!(self, own => own.button())
    }

    fn honest(&self) -> [&'static str; 2] {
        either!(self, own => own.honest())
    }

    fn waits(&mut self, on: bool) {
        either!(self, own => own.waits(on));
    }

    fn row(&self) -> (&'static str, String) {
        either!(self, own => own.row())
    }

    fn now(&self) -> Now {
        either!(self, own => own.now())
    }
}
