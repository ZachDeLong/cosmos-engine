//! A world that hits another breaks (research/notes/handover.md), unless the program
//! was started with `--no-break-worlds` or the run is from before there was that.
//!
//! The run goes on as ever and joins the two at their touch. Until a day after that the
//! pieces of `cosmos-crash` are shown around their common middle and set how fast time runs;
//! then what is left is told to the run as changes, which a file, a replay and undo know
//! like any other.

use super::*;
use crate::patch_pace::Fineness;
use crate::render::flight_draw::Pieces;
use crate::render::glare::Glare;
use crate::render::planet_draw::Face;
use crate::render::planet_draw::burnt::hidden;
use crate::render::planet_map::Body as Body2;
use crate::render::{DEPTH_FORMAT, HDR_FORMAT};
use cosmos_core::belt_run::Event;
use cosmos_crash::handover::{self, Blow, LEAST, Settled, Void};
use cosmos_crash::live::{Run, rate};
use cosmos_crash::remnants::{Remnants, turned};
use cosmos_crash::scene::{At as Stands, Inside, Map};
use cosmos_gas::card::Card;
use cosmos_reference::planets::UNIT_KM;
use cosmos_reference::satellites;
use cosmos_reference::whole::Late;
use std::sync::mpsc::channel;

/// Rounds that the card does in one go while the two come to rest beside the picture. Built-in
/// graphics do two: a picture waits for those that are under way.
const EACH: u32 = 4;
const EACH_BUILT_IN: u32 = 2;
/// So many of the usual pieces there are on built-in graphics.
const PART_BUILT_IN: f64 = 0.3;
/// Days that are looked ahead for a hit, and at least so many seconds as time runs.
const AHEAD: f64 = 3.0;
const SECONDS: f64 = 4.0;
/// Smaller than so many pixels across the two are dots, and the picture is that of the run.
const SEEN: f64 = 6.0;
/// The picture nobody sees, for pieces that are too far away.
const UNSEEN: (u32, u32) = (64, 36);

/// Frame the expanding ice curtain with room for its outer wisps. Flight
/// still caps the retreat and gives up as soon as the player zooms.
fn cloud_distance(radius: f64, speed: f64, since: f64) -> f64 {
    let reach = speed * since.max(0.0);
    (3.0 * radius).hypot(1.15 * reach / (0.5 * crate::render::flight::FOV_Y).tan())
}

#[test]
fn ice_camera_frames_the_expanding_curtain() {
    assert_eq!(cloud_distance(1.0, 3.0, -1.0), 3.0);
    assert_eq!(cloud_distance(1.0, 3.0, 0.0), 3.0);
    let far = cloud_distance(1.0, 3.0, 1.0);
    assert!(far > 9.0 && far < 11.0);
    assert_eq!(far, cloud_distance(1.0, 1.5, 2.0));
}

/// Built-in graphics draw the pieces with this share of the window's pixels along each side
/// at first, with fewer if a picture of them takes longer than so many ms, and then with as
/// many as should take the other.
const FIRST: f64 = 0.5;
const MOST: f64 = 45.0;
const AIM: f64 = 30.0;
/// Seconds in which the pieces give way to the globes of what is left.
const FADES: f64 = 0.8;
/// Time can be made so many times twice as fast while they are shown, or as slow.
const HASTE: i32 = 3;
const FAILED: &str = "The pieces of the two could not be made, so they join.";
/// Said while time waits for them.
pub const WAITS: &str = "They are about to hit. Getting the pieces ready…";
/// And if they have hit already.
const WAITS_AGAIN: &str = "Getting the pieces of the last hit ready again…";
const AGAIN: &str = "This hit was not over, so it is shown again from the start. Everything else \
                     waits until it has caught up.";
/// Said of a file that is saved in the middle of a hit.
pub const NOT_OVER: &str = "A hit is not over yet. It is worked out again when you open this, and \
                            may come out a little differently";
/// How bright the Sun is on the pieces: as on the globes.
const SUN: f64 = 3.2;

/// Which hit: how many deeds there were, and who is lost.
type Of = (usize, u32);

struct Counted {
    settled: Settled,
    /// The clock of the pieces, and how fast their middle goes.
    done: f64,
    slip: DVec3,
}

enum Does {
    /// The pieces are made and come to rest, on a thread.
    Making(Receiver<(Box<Run>, Glare, f64)>),
    Ready(Box<Run>),
    /// They are shown.
    Breaks(Box<Run>),
    /// Time waits until it is counted what hangs together.
    Counts(Box<Run>, Receiver<Counted>),
}

struct Hit {
    of: Of,
    blow: Blow,
    does: Does,
    /// When the pieces begin and when they are bodies again: time since the start of the
    /// run, the second at a tick.
    begins: f64,
    ends: u64,
    /// When they touch.
    at: f64,
    /// They have touched already, and the pieces make up for it while time waits.
    again: bool,
    /// The run has made one of the two, and the camera knows.
    joined: bool,
    /// When it was seen coming, and since when time waits for the pieces to be ready.
    seen: Instant,
    waits: Option<Instant>,
}

/// The pieces after they are bodies again, for as long as their picture fades.
struct Leaves {
    run: Box<Run>,
    blow: Blow,
    /// The middle of the two as seen from the largest that is left.
    id: u32,
    middle: DVec3,
    /// How much of it there is still, 1 to 0.
    share: f64,
}

/// What the globes are drawn into before the pieces take their light from there.
struct Globes {
    size: (u32, u32),
    light: wgpu::TextureView,
    depth: wgpu::TextureView,
}

#[derive(Default)]
pub struct Broken {
    pub on: bool,
    hit: Option<Hit>,
    leaves: Option<Leaves>,
    /// The first of what is left, once the pieces are gone from the picture.
    left: Option<u32>,
    /// Hits that cannot be shown to their end, by who is lost in them. They count as joined.
    given_up: Vec<u32>,
    /// What came of the last one that was told.
    last: Option<last::Last>,
    globes: Option<Globes>,
    /// For the renderer, made beside the pictures.
    pub glare: Option<Glare>,
    /// How the two stood when their pieces began, as they were last seen whole.
    stood: std::cell::RefCell<[Option<Face>; 2]>,
    /// The last frame has them as a layer, over a picture of this size.
    layer: bool,
    /// How much faster or slower than by itself time runs while they are shown, as a power of
    /// two.
    haste: i32,
    onto: (u32, u32),
    /// How finely they are drawn on graphics that are built in.
    fine: Option<Fineness>,
    /// Always so finely, for tests.
    #[cfg(test)]
    pub finely: Option<f64>,
    /// Without the globes' light on them, for tests.
    #[cfg(test)]
    pub alone: bool,
    /// The picture is as if there were none, for tests.
    #[cfg(test)]
    pub hides: bool,
    /// How many pieces, for tests.
    #[cfg(test)]
    pub many: Option<usize>,
    /// Without friction in rock and ice, for tests.
    #[cfg(test)]
    pub liquid: bool,
    unseen: Option<wgpu::TextureView>,
    /// The window's card and format, from the first picture on.
    pub(super) card: Option<(Card, wgpu::TextureFormat)>,
    /// Seconds since the last picture.
    pub(super) dt: f64,
    /// Milliseconds of the main thread for the two handovers, for tests.
    #[cfg(test)]
    pub took: [f64; 2],
    /// So long after the touch they are bodies again, if not after [`handover::lasts`].
    #[cfg(test)]
    after: Option<f64>,
}

impl Broken {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            ..Self::default()
        }
    }

    /// How many there are: a film may have more, and a test.
    fn pieces(&self, gm: f64) -> usize {
        #[cfg(test)]
        {
            let film = std::env::var("COSMOS_PIECES").ok();
            let film = film.and_then(|n| n.parse().ok());
            if let Some(n) = self.many.or(film) {
                return n;
            }
        }
        let part = if self.fine.is_some() {
            PART_BUILT_IN
        } else {
            1.0
        };
        (handover::pieces(gm) as f64 * part) as usize
    }

    fn after(&self, gm: f64) -> f64 {
        #[cfg(test)]
        if let Some(after) = self.after {
            return after;
        }
        handover::lasts(gm)
    }

    fn ticks_after(&self, gm: f64) -> u64 {
        whole::ticks(self.after(gm) * handover::Units::new().time)
    }

    fn run(&self) -> Option<&Run> {
        match &self.hit.as_ref()?.does {
            Does::Breaks(run) | Does::Counts(run, _) => Some(run),
            _ => None,
        }
    }

    /// Whether `who` is only the middle of two that have broken: small ones fly apart from
    /// it, and nothing may be there.
    pub fn is_only_a_middle(&self, who: Who) -> bool {
        let apart = |h: &Hit| {
            h.joined && handover::is_strong(h.blow.gm()) && who == Who::Run(h.blow.bodies[0].id)
        };
        self.shows() && self.hit.as_ref().is_some_and(apart)
    }

    /// Whether pieces set the time.
    pub fn shows(&self) -> bool {
        self.run().is_some()
    }

    /// Whether the pieces that are shown are of the hit in which `lost` ends.
    pub fn is_of(&self, lost: u32) -> bool {
        self.shows() && self.hit.as_ref().is_some_and(|h| h.of.1 == lost)
    }

    /// Whether a hit is known that will be shown, or is shown.
    pub fn is_near(&self) -> bool {
        self.hit.is_some()
    }

    /// Whether time waits because they are not ready yet.
    pub fn waits(&self) -> bool {
        self.hit.as_ref().is_some_and(|h| h.waits.is_some())
    }

    /// What is said meanwhile.
    pub fn waits_for(&self) -> &'static str {
        match &self.hit {
            Some(h) if h.again => WAITS_AGAIN,
            _ => WAITS,
        }
    }

    /// Whether time can run faster still, or slower, while they are shown.
    pub fn can(&self, faster: bool) -> bool {
        self.haste != if faster { HASTE } else { -HASTE }
    }

    pub fn hurry(&mut self, faster: bool) {
        if self.can(faster) {
            self.haste += if faster { 1 } else { -1 };
        }
    }

    /// For the log of frames: how far it is, and what the card needs for it.
    pub fn tells(&self) -> Option<String> {
        let (pace, words) = (&self.run()?.pace, self.words()?);
        let (last, size) = (&pace.last, self.run()?.scene.size());
        Some(format!(
            "{words}; pieces {:.1} ms, {} rounds, picture {:.1} ms at {size:?}, {:.2} of the speed",
            last.gas,
            last.rounds,
            last.picture,
            self.run()?.really,
        ))
    }

    /// What is said while it lasts.
    pub fn words(&self) -> Option<String> {
        let hit = self.hit.as_ref()?;
        let run = self.run()?;
        let hours = run.touched() * hit.blow.units.time * unit_hours();
        Some(match hours {
            h if h < 0.0 => "They come down".into(),
            h if h < 1.0 => match (h * 60.0).round() {
                1.0 => "1 minute after the hit".into(),
                m => format!("{m} minutes after the hit"),
            },
            h if h < 1.5 => "1 hour after the hit".into(),
            h => format!("{h:.0} hours after the hit"),
        })
    }

    /// Years a second.
    pub fn pace(&self) -> Option<f64> {
        let (hit, run) = (self.hit.as_ref()?, self.run()?);
        let units = rate(run.touched()) * run.really;
        Some(units * hit.blow.units.time * unit_hours() / 24.0 / 365.25)
    }

    /// The pieces over the picture of everything else, in its pass.
    pub fn lay(&self, pass: &mut wgpu::RenderPass) {
        let share = self.leaves.as_ref().map_or(1.0, |l| l.share);
        let run = self.run().or(self.leaves.as_ref().map(|l| &*l.run));
        if let (Some(run), Some((card, _)), true) = (run, &self.card, self.layer) {
            let share = share * share * (3.0 - 2.0 * share);
            run.scene.lay(card, pass, share, self.onto);
        }
    }

    /// Whether [`BeltMode::paint_pieces`] has something to do.
    pub fn has_pieces(&self) -> bool {
        #[cfg(test)]
        if self.hides {
            return false;
        }
        self.shows() || self.leaves.is_some()
    }

    /// Whether the last frame has pieces in it.
    pub fn is_layer(&self) -> bool {
        self.layer
    }

    /// The window's card and format.
    pub(super) fn draws_on(&mut self, card: Card, format: wgpu::TextureFormat) {
        self.fine = card.is_built_in().then(|| Fineness::new(FIRST, MOST, AIM));
        self.card = Some((card, format));
    }

    /// How large the pieces are drawn for a picture of this size.
    fn drawn(&self, size: (u32, u32)) -> (u32, u32) {
        let share = self.fine.as_ref().map_or(1.0, Fineness::share);
        #[cfg(test)]
        let share = self.finely.unwrap_or(share);
        let part = |n: u32| ((f64::from(n) * share).round() as u32).clamp(1, n.max(1));
        (part(size.0), part(size.1))
    }

    pub fn drop_it(&mut self) {
        self.leaves = None;
        self.hit = None;
        self.haste = 0;
    }

    /// The run goes on from another place, where nothing has been tried yet.
    pub fn begin_anew(&mut self) {
        self.drop_it();
        self.given_up.clear();
    }
}

fn unit_hours() -> f64 {
    cosmos_reference::planets::unit_days() * 24.0
}

pub fn card(ctx: &GpuContext) -> Card {
    Card {
        instance: ctx.instance.clone(),
        adapter: ctx.adapter.clone(),
        device: ctx.device.clone(),
        queue: ctx.queue.clone(),
    }
}

impl BeltMode {
    /// Time since the start of the run.
    fn moment(&self) -> f64 {
        whole::time(self.run.place().tick) + self.left
    }

    /// Why nothing that comes of `hit` can be told to the run any more, if that is so. Only once
    /// the two have touched: what is done before that changes how they do.
    fn is_void(&self, hit: &Hit) -> Option<String> {
        let [kept, lost] = hit.blow.bodies.map(|b| b.id);
        let all = self.system();
        if all.get(lost).is_some() {
            return None;
        }
        let who = self.called(kept);
        let of = |e: &Event| changed(e) == Some(kept);
        let events = self.run.record().events().iter().rev();
        if events.take_while(|e| whole::time(e.tick) > hit.at).any(of) {
            return Some(format!(
                "You changed {who} before the hit was over, so the two count as one world."
            ));
        }
        match hit.blow.holds(all.get(kept)) {
            Ok(()) => None,
            Err(Void::OtherMass) => Some(format!(
                "Something else fell into {who} before the hit was over, so all of them count \
                 as one world."
            )),
            Err(Void::Gone) => Some(format!(
                "{who} was swallowed before the hit was over, so nothing breaks off."
            )),
        }
    }

    /// Whether somebody has changed one of the two since `hit` was seen, at a tick before they
    /// touched. A tick is 23 minutes, so that can be done while the first pieces fly. The run
    /// has them meet otherwise then, or not at all.
    fn began_otherwise(&self, hit: &Hit) -> bool {
        let ids = hit.blow.bodies.map(|b| b.id);
        let events = self.run.record().events().iter();
        let new = events.filter(|e| e.deed.is_change()).skip(hit.of.0);
        new.filter(|e| whole::time(e.tick) <= hit.at)
            .any(|e| changed(e).is_some_and(|id| ids.contains(&id)))
    }

    /// Whether two have hit each other and what is left of them is not told yet.
    pub(super) fn hit_is_open(&self) -> bool {
        let joined = |h: &Hit| self.system().get(h.blow.bodies[1].id).is_none();
        match &self.broken.hit {
            Some(hit) if joined(hit) => self.is_void(hit).is_none(),
            _ => self.worlds_break() && !self.run.is_behind() && self.open_hit().is_some(),
        }
    }

    /// The first hit in the past that is not over and that nobody is showing: after a file was
    /// opened, after a way back, or because another one was shown. When its pieces begin, when
    /// the two touched, and how. The run itself says so, and nothing about it is in a file.
    fn open_hit(&self) -> Option<(f64, f64, Blow)> {
        let past = self.run.belt().heavies().past(self.tau());
        let now = self.moment();
        let units = handover::Units::new().time;
        // Most frames end here.
        let longest = handover::AFTER.max(handover::AFTER_STRONG) * units;
        if past.last().is_none_or(|l| l.at + longest < now) {
            return None;
        }
        (0..past.len()).find_map(|k| {
            let Late { at, met, .. } = &past[k];
            let kept = met.kept?;
            let gm = kept.gm + met.lost.gm;
            let ends = self.ends(*at, gm);
            let given_up = self.broken.given_up.contains(&met.lost.id);
            if given_up || now >= whole::time(ends) || self.run.place().tick >= ends {
                return None;
            }
            let left = self.remnants_before(met.lost.id, *at);
            let many = self.broken.pieces(gm);
            let made = |b: &Body| left.recipe(b);
            let (begins, at, blow) = handover::once_more(&past, k, many, made)?;
            let hit = Hit {
                of: (0, met.lost.id),
                blow,
                does: Does::Making(channel().1),
                begins,
                ends,
                at,
                again: true,
                joined: true,
                seen: Instant::now(),
                waits: None,
            };
            if self.is_void(&hit).is_some() {
                return None;
            }
            let day = self.date().unwrap_or_else(|| self.day_drawn());
            let all = self.system();
            let turns = blow
                .bodies
                .map(|b| left.turns(&b, self.host(&all, &b), day));
            Some((begins, at, blow.turning(turns)))
        })
    }

    /// Whether two that have met just now break once another hit is over, which is shown.
    pub(super) fn breaks_later(&self, met: &cosmos_reference::system::Met) -> bool {
        let Some(kept) = met.kept else { return false };
        let gm = kept.gm + met.lost.gm;
        let left = self.remnants();
        let can = Blow::of(met, self.broken.pieces(gm), |b| left.recipe(b)).is_some();
        let ends = self.ends(self.moment(), gm);
        self.broken.shows()
            && can
            && self
                .broken
                .hit
                .as_ref()
                .is_some_and(|h| h.ends < ends && !h.blow.bodies.iter().any(|b| b.id == kept.id))
    }

    /// The tick at which two that touch at `at` are bodies again.
    fn ends(&self, at: f64, gm: f64) -> u64 {
        whole::ticks(at + self.broken.after(gm) * handover::Units::new().time) + 1
    }

    fn deeds_done(&self) -> usize {
        let own = |e: &&cosmos_core::belt_run::Event| e.deed.is_change();
        self.run.record().events().iter().filter(own).count()
    }

    /// The next hit in the time to come: when its pieces begin, when it is, and how.
    fn next_hit(&self, days: f64) -> Option<(f64, f64, Blow)> {
        let units = days / cosmos_reference::planets::unit_days();
        let tau = self.tau();
        let heavies = self.run.belt().heavies();
        // Only what is known already, or little more.
        let by = Instant::now() + Duration::from_millis(2);
        let (known, _) = heavies.reach(tau + units, by);
        let met = heavies.all_at(known)?.1;
        let next = met.iter().find(|m| m.at > tau)?;
        let left = self.remnants();
        let blow = Blow::of(
            &next.met,
            self.broken.pieces(next.met.kept?.gm + next.met.lost.gm),
            |b| left.recipe(b),
        )?;
        // Thrown from near by it begins at once.
        let from = (next.at - blow.before * blow.units.time).max(tau);
        let there = heavies.all_at(from)?.0;
        let blow = blow.from_there(&there)?;
        // They turn as they are drawn: a moon keeps the same side to its planet.
        let day = self.date().unwrap_or_else(|| self.day_drawn());
        let turns = blow.bodies.map(|b| {
            let b = there.get(b.id).copied().unwrap_or(b);
            left.turns(&b, self.host(&there, &b), day)
        });
        let blow = blow.turning(turns);
        let begun = whole::time(self.run.place().tick);
        Some((begun + from, begun + next.at, blow))
    }

    /// Whether worlds that hit each other break here. In a run from before 0.5 they join, as
    /// they did in what is recorded of it.
    pub(super) fn worlds_break(&self) -> bool {
        self.broken.on && self.run.record().breaks()
    }

    /// Before time goes on by `by`: whether two are about to break. True if the pieces set
    /// the time now, or if it has to wait for them.
    pub(super) fn breaks(&mut self, by: f64) -> bool {
        if !self.worlds_break() || self.run.is_behind() || !self.is_calm() {
            self.broken.drop_it();
            return false;
        }
        if let Some(hit) = &self.broken.hit {
            let joined = self.system().get(hit.blow.bodies[1].id).is_none();
            if !joined && hit.of.0 != self.deeds_done() {
                // Somebody has done something else meanwhile, and they may meet otherwise.
                self.broken.drop_it();
            } else if joined && self.began_otherwise(hit) {
                // It is found again as it is now.
                self.broken.drop_it();
            } else if joined && let Some(why) = self.is_void(hit) {
                self.broken.drop_it();
                self.say_for_a_while(why);
            } else if joined && let Some(why) = self.is_overtaken(hit) {
                // Or it would be found again at once, and overtaken again.
                let lost = hit.of.1;
                self.broken.drop_it();
                self.broken.given_up.push(lost);
                self.say_for_a_while(why);
            }
        }
        if self.broken.shows() {
            return true;
        }
        let pace = self.pace() * 365.25;
        if self.broken.hit.is_none() {
            let past = self.open_hit().map(|h| (h, true));
            let next = || Some((self.next_hit((SECONDS * pace).max(AHEAD))?, false));
            let Some(((begins, at, blow), again)) = past.or_else(next) else {
                return false;
            };
            let ends = self.ends(at, blow.gm());
            let Some((card, format)) = self.broken.card.clone() else {
                return false;
            };
            let (send, get) = channel();
            let own = blow;
            let pieces = self.broken.pieces(blow.gm());
            let each = match card.is_built_in() {
                true => EACH_BUILT_IN,
                false => EACH,
            };
            #[cfg(test)]
            let liquid = self.broken.liquid;
            #[cfg(not(test))]
            let liquid = false;
            let thread = std::thread::Builder::new().name(crate::fatal::TWO_WORLDS.into());
            let made = thread.spawn(move || {
                let begun = Instant::now();
                let run = match liquid {
                    true => Run::of_blow_as(&card, &own, pieces, format, each, false),
                    false => Run::of_blow(&card, &own, pieces, format, each),
                };
                let glare = Glare::new(&card.device);
                let _ = send.send((Box::new(run), glare, begun.elapsed().as_secs_f64()));
            });
            if made.is_err() {
                return false;
            }
            // In case nobody looks there until they touch.
            let until = begins - self.moment();
            let day = self.date().unwrap_or_else(|| self.day_drawn());
            let face = |k: usize| {
                let who = Who::Run(blow.bodies[k].id);
                let own = match self.things.iter().find(|t| t.who == who) {
                    Some(own) => own.face,
                    // It is gone already.
                    None => World::of(blow.bodies[k].look).map(|w| Face::new(w, day, 0.0, false)),
                };
                own.map(|f| turned_on(f, blow.turns[k], until))
            };
            self.broken.stood = [face(0), face(1)].into();
            self.broken.hit = Some(Hit {
                of: (self.deeds_done(), blow.bodies[1].id),
                blow,
                does: Does::Making(get),
                begins,
                ends,
                at,
                again,
                // Nothing leaps in the picture any more.
                joined: again,
                seen: Instant::now(),
                waits: None,
            });
            self.broken.haste = 0;
            if again {
                self.say_for_a_while(AGAIN.into());
            }
        }
        let now = self.moment();
        let hit = self.broken.hit.as_mut().expect("made above");
        if let Does::Making(get) = &hit.does {
            match get.try_recv() {
                Ok((run, glare, rest)) => {
                    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
                    let waited = hit.waits.take().map_or(0.0, ms);
                    let took = ms(hit.seen);
                    let many = run.many;
                    eprintln!(
                        "two worlds in {took:.0} ms, {many} pieces came to rest in {rest:.1} s, time waited {waited:.0} ms"
                    );
                    hit.does = Does::Ready(run);
                    self.broken.glare = Some(glare);
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => {
                    // It cannot be shown; the two join, now and from now on.
                    self.broken.drop_it();
                    self.broken.on = false;
                    self.said = Some(FAILED.into());
                    return false;
                }
            }
        }
        if now + by < hit.begins {
            return false;
        }
        // Exactly there.
        self.left += (hit.begins - now).max(0.0);
        let hit = self.broken.hit.as_mut().expect("made above");
        hit.does = match std::mem::replace(&mut hit.does, Does::Making(channel().1)) {
            Does::Ready(mut run) => {
                #[cfg(test)]
                let begun = Instant::now();
                let units = hit.blow.units.time;
                run.ends = (whole::time(hit.ends) - hit.begins) / units;
                #[cfg(test)]
                {
                    self.broken.took[0] = begun.elapsed().as_secs_f64() * 1e3;
                }
                Does::Breaks(run)
            }
            making => {
                hit.waits.get_or_insert_with(Instant::now);
                making
            }
        };
        true
    }

    /// Whether something else that breaks is about to hit what the two have become. Its own
    /// pieces begin now, with all that has met so far as one world.
    fn is_overtaken(&self, hit: &Hit) -> Option<String> {
        let kept = hit.blow.bodies[0].id;
        let (begins, at, blow) = self.next_hit(AHEAD)?;
        let [a, b] = blow.bodies.map(|b| b.id);
        if begins > self.moment() || whole::time(hit.ends) <= at || (a != kept && b != kept) {
            return None;
        }
        let other = self.called(if a == kept { b } else { a });
        let who = self.called(kept);
        Some(format!(
            "{other} comes down on {who} before the last hit was over. What that one broke \
             counts as one world."
        ))
    }

    /// Time as the pieces have it. False if it waits.
    pub(super) fn time_of_pieces(&mut self) -> bool {
        let tick = whole::time(self.run.place().tick);
        let Some(hit) = &self.broken.hit else {
            return false;
        };
        let Some(run) = self.broken.run() else {
            return false;
        };
        let now = hit.begins + run.time * hit.blow.units.time;
        self.left = (now.min(whole::time(hit.ends)) - tick).max(self.left);
        self.steps_out_of_the_cloud();
        true
    }

    /// At their touch the run puts the larger one in the middle of the two. In the picture
    /// it is still beside that, and so is a camera at it.
    pub(super) fn stay_beside_the_middle(&mut self) {
        let Some(hit) = self.broken.hit.as_mut().filter(|h| !h.joined) else {
            return;
        };
        let [a, b] = hit.blow.bodies;
        let shown = matches!(hit.does, Does::Breaks(_) | Does::Counts(..));
        if !shown || self.things.iter().any(|t| t.who == Who::Run(b.id)) {
            return;
        }
        hit.joined = true;
        let by = d(b.r - a.r) * (b.gm / (a.gm + b.gm));
        self.flight.carried(Who::Run(a.id), by);
        self.flight.is_hit();
    }

    /// Nobody is left looking at the empty middle once all has flown apart.
    pub(super) fn turn_to_what_is_left(&mut self) {
        if self.broken.left.take().map(Who::Run) == Some(self.flight.at()) {
            self.flight.finds_again(&self.things);
        }
    }

    /// Broken ice is a thick white cloud, and after an hour a camera that stays is inside of
    /// it. So it goes back a little ahead of the edge.
    fn steps_out_of_the_cloud(&mut self) {
        let (Some(hit), Some(run)) = (&self.broken.hit, self.broken.run()) else {
            return;
        };
        if !hit.joined || !hit.blow.recipes[0].is_icy() {
            return;
        }
        let [a, b] = hit.blow.bodies;
        let fast = (d(b.v - a.v)).length();
        let far = cloud_distance(a.radius, fast, run.touched() * hit.blow.units.time);
        self.flight.steps_back(Who::Run(a.id), far);
    }

    /// The two as they met, and where their middle is in the run.
    fn middle_of_hit(&self) -> Option<(Blow, DVec3)> {
        let all = self.system();
        if let Some(l) = &self.broken.leaves {
            return Some((l.blow, d(all.get(l.id)?.r) + l.middle));
        }
        let hit = self.broken.hit.as_ref()?;
        let [a, b] = hit.blow.bodies.map(|b| all.get(b.id).copied());
        let a = a?;
        let middle = match b {
            Some(b) => d(a.r + (b.r - a.r) * (b.gm / (a.gm + b.gm))),
            None => d(a.r),
        };
        Some((hit.blow, middle))
    }

    /// The eye and the Sun as the pieces have them. `None`: they are too small to be seen,
    /// or behind the eye.
    fn eye_at_pieces(
        &self,
        view: &View,
        (blow, middle): &(Blow, DVec3),
    ) -> Option<(cosmos_crash::scene::Eye, (f64, f64))> {
        let away = view.eye - *middle;
        let far = away.length();
        let wide = blow.bodies[0].radius / far / view.pixel();
        if wide < SEEN || view.seen(*middle).z < -4.0 * blow.bodies[0].radius {
            return None;
        }
        let turned = |x: DVec3| blow.turn * x;
        let light = match self.is_own() {
            true => flight_draw::light(&self.things, *middle),
            false => -*middle,
        };
        let sun = turned(light.normalize_or_zero());
        let eye = cosmos_crash::scene::Eye {
            far: far / blow.units.length,
            exact: Some(cosmos_crash::scene::View {
                eye: turned(away) / blow.units.length,
                right: turned(view.right),
                up: turned(view.up),
                ahead: turned(view.ahead),
                tan: view.tan[1],
            }),
            ..Default::default()
        };
        let sun = (sun.y.atan2(sun.x).to_degrees(), sun.z.asin().to_degrees());
        Some((eye, sun))
    }

    /// The globes of the two for the pieces, instead of those in `scene`, and how both go
    /// together: before the touch one sees the globes, then more and more of the pieces.
    fn globes_that_break(
        &self,
        (blow, middle): &(Blow, DVec3),
        scene: &mut Vec<Thing>,
    ) -> (Vec<Thing>, Stands) {
        let turn = blow.turn;
        let home = [DVec3::X, DVec3::Y, DVec3::Z].map(|a| turn * a);
        let mut at = Stands {
            home,
            shows: 1.0,
            hit: turn * d(blow.bodies[1].r - blow.bodies[0].r).normalize_or(DVec3::X),
            kelvin: burnt::heat_of(
                blow.bodies[0].gm + blow.bodies[1].gm,
                blow.bodies[0].radius + blow.bodies[1].radius,
            ),
            from_sun: middle.length() * UNIT_KM,
            ..Default::default()
        };
        let ease = |a: f64, b: f64, x: f64| {
            let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        at.axes = [home; 2];
        // The game may have joined them a moment before the clock of the pieces says so.
        let joined = !(scene.iter()).any(|t| t.who == Who::Run(blow.bodies[1].id));
        let whole = !joined && self.broken.run().is_some_and(|r| r.touched() < 0.0);
        // The pieces carry the map from where they lay at first, and turn since then.
        let gone = self.broken.run().map_or(0.0, |r| r.time) * blow.units.time;
        for k in 0..2 {
            // As it is seen until they touch. Then its way is another.
            let there = scene.iter().find(|t| t.who == Who::Run(blow.bodies[k].id));
            if let Some(face) = there.and_then(|t| t.face).filter(|_| whole) {
                self.broken.stood.borrow_mut()[k] = Some(turned_on(face, blow.turns[k], -gone));
            }
            if let Some(face) = self.broken.stood.borrow()[k] {
                at.axes[k] = face.axes.map(|a| turn * a);
            }
        }
        let run = self
            .broken
            .run()
            .or(self.broken.leaves.as_ref().map(|l| &*l.run));
        let since = run.map_or(0.0, |r| r.touched());
        let hours = since * blow.units.time * unit_hours();
        (at.hidden, at.days) = (hidden(hours), (hours / 24.0).max(0.0));
        if at.kelvin <= 0.0 {
            // No clouds of rock without rock that has boiled.
            at.hidden = 0.0;
        }
        if self.broken.leaves.is_some() {
            return (vec![], at);
        }
        let ids = blow.bodies.map(|b| Who::Run(b.id));
        let there = ids.map(|id| scene.iter().find(|t| t.who == id).copied());
        scene.retain(|t| !ids.contains(&t.who));
        // How far the larger one is pushed in the first hour, and so how long its globe is
        // of use.
        let [a, b] = blow.bodies;
        let part = b.gm / (a.gm + b.gm);
        let push = d(a.v - b.v) * part;
        let fast = push.length() / blow.units.speed;
        let helps = (0.03 / fast.max(1e-6)).clamp(0.2, 1.5);
        // While the tide has not yet stretched it: later its globe would look out behind the egg.
        at.shows = ease(-1.3, -0.95, since);
        at.under = 1.0 - ease(0.0, 0.8 * helps, since);
        let share = [
            1.0 - ease(0.0, helps, since),
            f64::from(u8::from(since < -0.95)),
        ];
        let again = self.broken.hit.as_ref().is_some_and(|h| h.again);
        if again {
            // The two are one long since, and only the pieces know the way they came.
            (at.shows, at.under) = (1.0, 0.0);
        }
        let mut globes = vec![];
        for k in 0..2 {
            let Some(mut t) = there[k].filter(|_| share[k] > 0.0 && !again) else {
                continue;
            };
            if since > 0.0 || joined {
                // The run has joined them, in their middle. The larger one still goes on
                // from beside it, slower and slower.
                let since = since.max(0.0);
                let from = d(a.r - b.r) * part;
                let slows = 0.5 * (1.0 - (-2.0 * since).exp()) * blow.units.time;
                t.r = *middle + from + push * slows;
                t.radius = blow.bodies[k].radius;
                // On its new way it would be turned otherwise.
                let stood = self.broken.stood.borrow()[k];
                t.face = stood.map(|f| turned_on(f, blow.turns[k], gone)).or(t.face);
            }
            if let Some(face) = &mut t.face {
                face.burnt = None;
            }
            at.globe[k] = (turn * (t.r - *middle) / blow.units.length, share[k]);
            if k == 1 {
                at.wide = t.radius / blow.units.length;
            }
            globes.push(t);
        }
        if globes.is_empty() {
            // Only to know where the pieces are among the others.
            scene.extend(there[0]);
        }
        #[cfg(test)]
        if self.broken.alone {
            (at.shows, at.under) = (1.0, 0.0);
            at.globe.iter_mut().for_each(|g| g.1 = 0.0);
        }
        (globes, at)
    }

    /// The pieces go on. They are a layer for [`Broken::lay`] if they can be seen, and then
    /// `pieces` has a place for it. `scene` is what else there is.
    pub(super) fn paint_pieces(
        &mut self,
        renderer: &mut Renderer,
        frame: &FrameUniform,
        view: &View,
        scene: &mut Vec<Thing>,
        size: (u32, u32),
    ) -> Option<Pieces> {
        self.broken.layer = false;
        let (card, format) = self.broken.card.clone()?;
        let (onto, size) = (size, self.broken.drawn(size));
        self.broken.onto = onto;
        let dt = self.broken.dt;
        if let Some(l) = &mut self.broken.leaves {
            l.share -= dt / FADES;
            if l.share <= 0.0 {
                self.broken.left = Some(l.id);
                self.broken.leaves = None;
            }
        }
        let stands = self.middle_of_hit().filter(|_| self.broken.has_pieces())?;
        let eye = self.eye_at_pieces(view, &stands);
        let mut all = None;
        let mut inside = None;
        let mut some = vec![];
        if eye.is_some() {
            let (globes, at) = self.globes_that_break(&stands, scene);
            let own: Vec<DVec3> = match globes.is_empty() {
                // After the last globes of the two: where what is left is or will be.
                true => scene
                    .iter()
                    .filter(|t| t.who == Who::Run(stands.0.bodies[0].id))
                    .map(|t| t.r)
                    .collect(),
                false => globes.iter().map(|t| t.r).collect(),
            };
            let stays = globes.is_empty();
            scene.extend(globes);
            let mut pieces =
                flight_draw::pieces(view, scene, &self.flight.ring, self.plane.mist, false);
            some = own
                .iter()
                .filter_map(|r| pieces.ball_at(view, *r))
                .collect();
            match some.is_empty() {
                true => pieces.order.push(Piece::Broken),
                false => pieces.broken(&some, stays && self.broken.leaves.is_some()),
            }
            let gpu = (&card.device, &card.queue);
            renderer.tell_flight(gpu, frame, size, &pieces);
            all = Some(pieces);
            let day = self.day;
            let maps = stands.0.bodies.map(|b| {
                let world = World::of(b.look).map(|w| Face::new(w, day, 0.0, false));
                let moon = satellites::of(b.look).and_then(|m| Body2::named(m.name));
                let moon = moon.map(|m| Face::moon(m, [DVec3::X; 3], 0.0, Default::default()));
                let face = world.or(moon)?;
                let (colours, clouds, texels, bright) = renderer.planets().maps(&face)?;
                Some(Map {
                    colours,
                    clouds,
                    slopes: renderer.planets().slopes(&face),
                    face: texels as f64,
                    bright: bright as f64,
                })
            });
            if self.broken.globes.as_ref().is_none_or(|g| g.size != size) {
                let one = |format, usage| target(&card.device, size, format, usage);
                let reads = wgpu::TextureUsages::TEXTURE_BINDING;
                self.broken.globes = Some(Globes {
                    size,
                    light: one(HDR_FORMAT, reads),
                    depth: one(DEPTH_FORMAT, wgpu::TextureUsages::empty()),
                });
            }
            let globes = self.broken.globes.as_ref().expect("made above");
            inside = Some(Inside {
                globes: globes.light.clone(),
                maps,
                at,
            });
            if stays {
                some.clear();
            }
        }
        let waits = self.paused || self.held.is_some() || self.broken.leaves.is_some();
        let dark = self.is_own() && !self.things.iter().any(|t| t.star);
        let bright = if dark { 0.0 } else { SUN };
        let Broken {
            hit,
            leaves,
            globes,
            unseen,
            layer,
            haste,
            fine,
            ..
        } = &mut self.broken;
        let unseen = unseen.get_or_insert_with(|| {
            let none = wgpu::TextureUsages::empty();
            target(&card.device, UNSEEN, format, none)
        });
        let run = match (hit.as_mut().map(|h| &mut h.does), leaves) {
            (Some(Does::Breaks(run) | Does::Counts(run, _)), _) => run,
            (_, Some(l)) => &mut l.run,
            _ => return None,
        };
        run.paused = waits;
        run.fast = f64::from(*haste).exp2();
        *layer = eye.is_some();
        run.scene.inside = inside;
        if let (Some((eye, sun)), Some(g)) = (eye, globes) {
            (run.eye, run.style.sun, run.style.bright_sun) = (eye, sun, bright);
            let first = |enc: &mut wgpu::CommandEncoder| {
                renderer.globes_alone(enc, &g.light, &g.depth, &some);
            };
            run.frame_after(&card, dt, unseen, size, first, |_| {});
            let took = run.pace.last.picture;
            if let Some(fine) = fine.as_mut().filter(|_| took > 0.0) {
                fine.took(took);
            }
        } else {
            run.eye = Default::default();
            run.frame(&card, dt, unseen, UNSEEN, |_| {});
        }
        all
    }

    /// When the day is over: what hangs together is counted beside the picture, and then the
    /// run is told.
    pub(super) fn bodies_again(&mut self) {
        let Some((card, _)) = self.broken.card.clone() else {
            return;
        };
        let Some(hit) = self.broken.hit.as_mut() else {
            return;
        };
        match &mut hit.does {
            Does::Breaks(run) if run.is_over() => {
                #[cfg(test)]
                let begun = Instant::now();
                let (heap, done) = run.state(&card);
                let (send, get) = channel();
                let (beside, before) = (run.beside, hit.blow.before);
                let (blow, first) = (hit.blow, run.first.clone());
                let thread = std::thread::Builder::new().name(crate::fatal::WHAT_IS_LEFT.into());
                // If there is no thread the other end hears that nobody is there.
                let _ = thread.spawn(move || {
                    let outcome = Run::outcome(beside, &heap, done, LEAST);
                    let pulled = beside.map(|b| b.moves(&heap, before, done));
                    let slip = heap.middle(|_| true).1 - pulled.unwrap_or_default();
                    let settled = Settled::of(&blow, &first.0, &heap, &outcome);
                    let _ = send.send(Counted {
                        settled,
                        done,
                        slip,
                    });
                });
                #[cfg(test)]
                {
                    self.broken.took[1] = begun.elapsed().as_secs_f64() * 1e3;
                }
                let old = std::mem::replace(&mut hit.does, Does::Making(channel().1));
                if let Does::Breaks(run) = old {
                    hit.does = Does::Counts(run, get);
                }
            }
            Does::Counts(run, get) => {
                let ends = run.ends;
                match get.try_recv() {
                    Ok(counted) => self.tell_what_is_left(&counted, ends),
                    Err(TryRecvError::Empty) => {}
                    Err(TryRecvError::Disconnected) => {
                        // Or it would begin again and again.
                        let lost = hit.of.1;
                        self.broken.drop_it();
                        self.broken.given_up.push(lost);
                        self.say_for_a_while(FAILED.into());
                    }
                }
            }
            _ => {}
        }
    }

    fn tell_what_is_left(&mut self, counted: &Counted, ends: f64) {
        let Some(hit) = self.broken.hit.take() else {
            return;
        };
        let tick = hit.ends;
        self.left = whole::time(tick - self.run.place().tick);
        let id = hit.blow.bodies[0].id;
        if let Some(why) = self.is_void(&hit) {
            return self.say_for_a_while(why);
        }
        let Some(now) = self.system().get(id).copied() else {
            return;
        };
        let room = MOST_BODIES.saturating_sub(self.bodies_now().len().max(1));
        let since = ends - counted.done;
        let next = self.run.next_id();
        let maps = self.broken.stood.borrow().map(|f| {
            let [x, y, z] = f.map_or(DVec3::AXES, |f| f.axes);
            glam::DQuat::from_mat3(&glam::DMat3::from_cols(x, y, z))
        });
        let lost = hit.of.1;
        let told = handover::after(
            &hit.blow,
            &counted.settled,
            &now,
            since,
            counted.slip,
            maps,
            next,
            room,
        );
        // In the middle of a step, where the picture is: all of it or nothing. The way back
        // leads to before the throw, so there is nothing new to take back.
        let done = told
            .map_err(|_| "something else fell in".to_string())
            .and_then(|told| Ok((self.run.act_all_at(tick, &told.deeds)?, told)));
        let (met, told) = match done {
            Ok(done) => done,
            Err(e) => {
                self.broken.given_up.push(lost);
                let text =
                    format!("What is left of the two has no place here ({e}), so they join.");
                return self.say_for_a_while(text);
            }
        };
        self.left = 0.0;
        met.iter().for_each(|d| self.tell(d));
        self.news.begin();
        if let Some(first) = told.bodies.first() {
            // Nobody is moved along with what only changed its middle.
            self.flight.carried(Who::Run(id), d(first.r - now.r));
        }
        if let (Some(first), Does::Counts(run, _)) = (told.bodies.first(), hit.does) {
            self.broken.leaves = Some(Leaves {
                run,
                blow: hit.blow,
                id,
                middle: d(now.r - first.r),
                share: 1.0,
            });
        }
        let pair = hit.blow.bodies[0].gm + hit.blow.bodies[1].gm;
        let who = hit.blow.bodies.map(|b| self.called(b.id));
        self.broken.last = Some(last::Last::new(tick, who, &hit.blow, &told));
        self.say_for_a_while(self.left_text(&told, pair));
    }

    fn left_text(&self, told: &handover::After, pair: f64) -> String {
        let (many, out) = told.no_room;
        let gone = 100.0 * (told.gone - out) / pair;
        let gone = match gone {
            g if g < 0.05 => String::new(),
            g if g < 10.0 => format!(" {g:.1}% of it all is gone for good or dust."),
            g => format!(" {g:.0}% of it all is gone for good or dust."),
        };
        let when = match handover::is_strong(pair) {
            true => "Half a day later",
            false => "A day later",
        };
        let left = match told.bodies.len() {
            0 => format!("{when} nothing hangs together any more."),
            1 => format!("{when} one world is left."),
            n => format!("{when} {n} worlds are left."),
        };
        let out = match many {
            0 => String::new(),
            n => format!(
                " {n} more, {:.1}% of it all, had no room: there can be {MOST_BODIES} at most.",
                100.0 * out / pair
            ),
        };
        // What the run says about them now.
        let years = (self.scars(self.run.place().tick).iter())
            .filter(|s| told.bodies.first().is_some_and(|b| b.id == s.id))
            .map(|s| s.years)
            .fold(0.0, f64::max);
        let glows = match years {
            y if y < 2.0 => String::new(),
            y => {
                let it = match told.bodies.len() {
                    1 => "It",
                    _ => "The largest",
                };
                format!(" {it} glows for about {} years.", rounded(y))
            }
        };
        format!("{left}{out}{gone}{glows}")
    }
}

/// Who is changed by `e`, if the player or what is left of a hit did it.
fn changed(e: &Event) -> Option<u32> {
    match e.deed {
        Deed::Add(b) => Some(b.id),
        Deed::Move { id, .. }
        | Deed::Mass { id, .. }
        | Deed::Remove { id }
        | Deed::Look { id, .. }
        | Deed::Remnant { id, .. } => Some(id),
        Deed::Ended { .. } => None,
    }
}

/// `face` after it has turned for `time` more.
fn turned_on(face: Face, turns: DVec3, time: f64) -> Face {
    let by = turned(turns, time);
    Face {
        axes: face.axes.map(|a| by * a),
        ..face
    }
}

/// To two digits: more is not known.
fn rounded(x: f64) -> f64 {
    let step = 10f64.powf(x.log10().floor() - 1.0).max(1.0);
    (x / step).round() * step
}

fn target(
    device: &wgpu::Device,
    size: (u32, u32),
    format: wgpu::TextureFormat,
    also: wgpu::TextureUsages,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("worlds that break"),
        size: wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | also,
        view_formats: &[],
    });
    texture.create_view(&Default::default())
}

mod burnt;
#[cfg(test)]
mod cut_in;
mod last;
mod left;
pub mod shown;
#[cfg(test)]
mod tests;
mod words;
