//! Changes a video by orders. Cutting happens at once, and everything can be taken back.

mod cuts;

use super::hide::Seen;
use crate::Thing;
use cuts::Gone;
use openctrl_core::editor::{Amount, Area, At, Corner, Side};
use openctrl_core::film::{
    self, By, Changes, Cuts, Grow, Loudness, Millis, NextId, Order, Part, Recorded, Speed, Steps,
    Stretch, Track, Use,
};
use std::fmt;
use std::sync::Arc;

/// What came of an order.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    /// The video is different now. In words for the person.
    Changed(String),
    /// Nothing was changed, and why.
    Not(String),
    /// Only the window has to do something.
    Watch(Watch),
    /// The app opens the finished picture of this moment in the editor for pictures.
    Picture(Millis),
    /// The app does this with the finished video.
    ForTheApp(Use),
}

/// What the window does that plays the video. All times are those of the recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Watch {
    Play,
    Pause,
    GoTo(Millis),
    /// Plays only this part, also if it is cut out.
    Listen(Part),
    /// 1 is as usual.
    Speed(f32),
    /// The part that is chosen now, for the timeline.
    Chosen(Part),
    /// Nothing is chosen any more.
    LetGo,
    /// See [`Order::Zoom`].
    Zoom(Option<f32>),
}

/// Why a list of orders was not carried out. Nothing of it was, so the video is as it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotDone {
    /// Its place in the list, from 0.
    pub index: usize,
    /// The order in words, if the list had more than this one.
    pub order: Option<String>,
    pub why: String,
}

impl fmt::Display for NotDone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let why = &self.why;
        match &self.order {
            Some(order) => write!(
                f,
                "I changed nothing, because \u{201c}{order}\u{201d} did not work. {why}"
            ),
            None => f.write_str(why),
        }
    }
}

impl std::error::Error for NotDone {}

/// A video with everything that was changed in it.
pub struct Cutter {
    recorded: Arc<Recorded>,
    state: State,
    /// As it was when it was opened for the first time.
    first: Changes,
    kept: Changes,
    /// What can be read in the picture that the person sees.
    things: Vec<Thing>,
    /// The same of other pictures, for a sentence that goes to them first.
    read: Vec<(Millis, Vec<Thing>)>,
}

/// Everything that orders can change.
#[derive(Clone)]
struct State {
    now: Arc<Moments>,
    before: Vec<Arc<Moments>>,
    /// The last one is the next to come again.
    after: Vec<Arc<Moments>>,
    chosen: Option<Part>,
    speed: f32,
}

/// What a change can change. Small, so every state before a change is simply kept.
#[derive(Clone, Debug, PartialEq)]
struct Moments {
    changes: Changes,
    /// What was taken away, in the order in which it was said. For "bring it back".
    gone: Vec<Gone>,
}

/// In percent, for one step of "louder".
const STEP: f32 = 20.0;
/// The steps of "faster" and "slower". All of them lie within [`Speed::PLAYED`], and the first and the last one are its borders.
const SPEEDS: [f32; 9] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0];

impl Moments {
    /// Of a video that is opened again.
    fn of(changes: Changes) -> Arc<Moments> {
        Arc::new(Moments {
            gone: cuts::gone(&changes),
            changes,
        })
    }
}

impl Cutter {
    /// `changes` are those that were kept with the recording, or its first ones, and `steps` are what was kept with them.
    pub fn new(recorded: Arc<Recorded>, changes: Changes, steps: Steps) -> Cutter {
        let all = |steps: Vec<Changes>| steps.into_iter().map(Moments::of).collect();
        Cutter {
            first: Changes::first(&recorded),
            kept: changes.clone(),
            state: State {
                now: Moments::of(changes),
                before: all(steps.before),
                after: all(steps.after),
                chosen: None,
                speed: 1.0,
            },
            recorded,
            things: Vec::new(),
            read: Vec::new(),
        }
    }

    fn now(&self) -> &Moments {
        &self.state.now
    }

    fn set_now(&mut self, now: Moments) {
        self.state.now = Arc::new(now);
    }

    fn changes_mut(&mut self) -> &mut Changes {
        &mut Arc::make_mut(&mut self.state.now).changes
    }

    /// As the video is now. Playing, drawing and saving need nothing else.
    pub fn changes(&self) -> &Changes {
        &self.now().changes
    }

    pub fn recorded(&self) -> &Recorded {
        &self.recorded
    }

    /// What is left, and how the time of the finished video fits to that of the recording.
    pub fn cuts(&self) -> Cuts {
        self.now().changes.cuts(&self.recorded)
    }

    /// How long the finished video is.
    pub fn length(&self) -> Millis {
        self.cuts().length().into()
    }

    /// Where something of the recording is in the finished video. In something that is cut out, it is where the cut is.
    pub fn finished(&self, recorded: Millis) -> Millis {
        self.cuts().seen_at(recorded.into()).into()
    }

    /// Which place of the recording one sees at this time of the finished video.
    pub fn in_recording(&self, finished: Millis) -> Millis {
        self.cuts().in_file(finished.into()).into()
    }

    /// What can be read in the picture that the person sees now, in pixels of the recording. Without it nothing can be hidden by its
    /// name. Nothing for another picture, as long as nobody has read that one.
    pub fn sees(&mut self, things: Vec<Thing>) {
        self.things = things;
        self.read.clear();
    }

    /// The same for the picture of this moment, which counts more until somebody sees another one.
    pub fn sees_at(&mut self, at: Millis, things: Vec<Thing>) {
        self.read.push((at, things));
    }

    /// The pictures that somebody has to read before these orders hide something by its name. Otherwise it is looked for in another
    /// picture, and stands at another place there. Nothing is carried out yet.
    pub fn has_to_read(&mut self, orders: &[Order], here: Millis) -> Vec<Millis> {
        let hides = |order: &&Order| matches!(order, Order::Hide(at, _) if is_by_name(at));
        let as_it_was = self.state.clone();
        let mut pictures = Vec::new();
        for (index, _) in orders.iter().enumerate().filter(|(_, it)| hides(it)) {
            let before = orders[..index].iter().filter(|it| !hides(it)).cloned();
            let before: Vec<_> = before.collect();
            let done = self.carry_out_all(&before, here, By::Person);
            self.state = as_it_was.clone();
            // Then none of them is carried out, and the person hears why.
            let Ok(done) = done else { continue };
            let place = done.iter().rev().find_map(|done| match done {
                Done::Watch(Watch::GoTo(place)) => Some(*place),
                _ => None,
            });
            pictures.push(place.unwrap_or(here));
        }
        pictures.dedup();
        pictures
    }

    /// The part that is chosen in the timeline.
    pub fn chosen(&self) -> Option<Part> {
        self.state.chosen
    }

    /// Nothing is chosen any more. It changes nothing in the video.
    pub fn choose_nothing(&mut self) {
        self.state.chosen = None;
    }

    /// What [`film::understand`] and an AI have to know about the video. `here` is where the person is in the recording.
    pub fn seen(&self, here: Millis, plays: bool) -> film::Seen {
        let changes = self.changes();
        film::Seen {
            length: self.recorded.length,
            here,
            plays,
            is_chosen: self.chosen().is_some(),
            marks: self.recorded.marks.len(),
            hidden: changes.hidden.len(),
            cuts: changes.cuts.to_vec(),
            can_redo: self.can_redo(),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.state.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.state.after.is_empty()
    }

    /// What has to be written down with the changes, so that "undo" works also after the window was closed.
    pub fn steps(&self) -> Steps {
        let all = |steps: &[Arc<Moments>]| {
            let newest = &steps[steps.len().saturating_sub(Steps::MOST)..];
            newest.iter().map(|it| it.changes.clone()).collect()
        };
        Steps {
            before: all(&self.state.before),
            after: all(&self.state.after),
        }
    }

    /// Whether the changes have to be written down beside the recording.
    pub fn is_kept(&self) -> bool {
        self.now().changes == self.kept
    }

    pub fn keep(&mut self) {
        self.kept = self.now().changes.clone();
    }

    /// One order of the person by itself. `here` is where they are in the recording.
    pub fn carry_out(&mut self, order: &Order, here: Millis) -> Done {
        let all = self.carry_out_all(std::slice::from_ref(order), here, By::Person);
        let only = all.map(|mut all| all.pop());
        match only {
            Ok(done) => done.unwrap_or_else(|| Done::Not(String::new())), // one order always gives one answer
            Err(not) => Done::Not(not.to_string()),
        }
    }

    /// The orders of one sentence or of one answer of an AI, one after the other. They are one step for undo. If one of them cannot be
    /// carried out, none is: a video is never half cut, and never saved if hiding something in it failed.
    pub fn carry_out_all(
        &mut self,
        orders: &[Order],
        mut here: Millis,
        by: By,
    ) -> Result<Vec<Done>, NotDone> {
        let as_it_was = self.state.clone();
        let mut before = as_it_was.now.clone();
        let mut all = Vec::new();
        for (index, order) in orders.iter().enumerate() {
            let done = match order {
                Order::Undo(steps) | Order::Redo(steps) => {
                    self.remember(before);
                    let done = self.step(matches!(order, Order::Undo(_)), (*steps).max(1));
                    before = self.state.now.clone();
                    done
                }
                _ => self.one(order, here, &by),
            };
            match done {
                Ok(done) => {
                    // "Go to 0:30 and cut off the end".
                    if let Done::Watch(Watch::GoTo(place)) = done
                        && place != here
                    {
                        here = place;
                        self.things.clear(); // they stand in the picture from before
                    }
                    all.push(done);
                }
                Err(why) => {
                    self.state = as_it_was;
                    let order = (orders.len() > 1).then(|| order.in_words());
                    return Err(NotDone { index, order, why });
                }
            }
        }
        self.remember(before);
        Ok(all)
    }

    fn remember(&mut self, before: Arc<Moments>) {
        if before.changes != self.now().changes {
            self.state.before.push(before);
            self.state.after.clear();
        }
    }

    fn step(&mut self, goes_back: bool, steps: usize) -> Result<Done, String> {
        let state = &mut self.state;
        let (from, to, verb) = match goes_back {
            true => (&mut state.before, &mut state.after, "take back"),
            false => (&mut state.after, &mut state.before, "do again"),
        };
        let given = state.now.changes.next_id;
        let mut done = 0;
        while done < steps
            && let Some(other) = from.pop()
        {
            to.push(std::mem::replace(&mut state.now, other));
            done += 1;
        }
        if done == 0 {
            return Err(format!("There is nothing to {verb}."));
        }
        self.never_again(given);
        Ok(Done::Changed(format!(
            "The video is {} long now.",
            self.length()
        )))
    }

    /// An id that was given once is not given again, also if what had it was taken back.
    fn never_again(&mut self, given: NextId) {
        let next = &mut self.changes_mut().next_id;
        next.0 = next.0.max(given.0);
    }

    fn one(&mut self, order: &Order, here: Millis, by: &By) -> Result<Done, String> {
        let done = match order {
            Order::Play => Done::Watch(Watch::Play),
            Order::Pause => Done::Watch(Watch::Pause),
            Order::GoTo(moment) => Done::Watch(Watch::GoTo(self.place(*moment, here)?)),
            Order::Listen(stretch) => Done::Watch(Watch::Listen(self.part(*stretch, here)?)),
            Order::Speed(speed) => Done::Watch(Watch::Speed(self.change_speed(*speed)?)),
            Order::Choose(from, to) => {
                let part = self.part(Stretch::Between(*from, *to), here)?;
                self.state.chosen = Some(part);
                Done::Watch(Watch::Chosen(part))
            }
            Order::LetGo => {
                self.choose_nothing();
                Done::Watch(Watch::LetGo)
            }
            Order::Zoom(steps) => Done::Watch(Watch::Zoom(*steps)),
            Order::TrimStart(_)
            | Order::TrimEnd(_)
            | Order::KeepOnly(_)
            | Order::CutOut(_)
            | Order::CutOwnCommands
            | Order::BringBack(_) => self.cut(order, here, by)?,
            Order::Loudness(track, amount) => self.change_loudness(*track, |loudness| {
                let percent = match amount {
                    Amount::To(percent) => *percent,
                    Amount::Steps(steps) => f32::from(loudness.percent) + steps * STEP,
                };
                // Something that is no number becomes 0 here.
                loudness.percent = percent.round().clamp(0.0, f32::from(Loudness::MOST)) as u16;
                loudness.is_on = true;
            })?,
            Order::Sound(track, is_on) => {
                self.change_loudness(*track, |loudness| loudness.is_on = *is_on)?
            }
            Order::Camera(_)
            | Order::CameraIn(_)
            | Order::CameraTo(_)
            | Order::CameraSize(_)
            | Order::CameraForm(_) => self.change_camera(order)?,
            Order::Pointer(_) if !self.recorded.tracks.pointer => {
                return Err("The pointer was not recorded in this video.".into());
            }
            Order::Pointer(is_on) => {
                self.changes_mut().pointer = *is_on;
                Done::Changed(on_or_off("The pointer", *is_on))
            }
            Order::Hide(at, stretch) => self.hide(at, *stretch, here)?,
            Order::ShowAgain(number) => self.show_again(*number)?,
            Order::Original => {
                self.original();
                Done::Changed("The video is as it was recorded.".into())
            }
            Order::Picture(moment) => {
                self.understood()?;
                Done::Picture(self.place(*moment, here)?)
            }
            Order::Use(what) => {
                if *what != Use::Close {
                    self.understood()?;
                }
                Done::ForTheApp(what.clone())
            }
            // `carry_out_all` does both, because they are steps and no changes.
            Order::Undo(_) | Order::Redo(_) => return Err("There is nothing to take back.".into()),
        };
        Ok(done)
    }

    /// What a newer openctrl changed stays, because nobody here knows what it is. It may hide something.
    fn original(&mut self) {
        let now = self.changes();
        let mut first = self.first.clone();
        first.keep_unknown_of(now);
        let given = now.next_id;
        self.set_now(Moments {
            changes: first,
            gone: Vec::new(),
        });
        self.never_again(given);
    }

    /// Whether something finished may be made of it.
    fn understood(&self) -> Result<(), String> {
        let understood = self.changes().understood(&self.recorded);
        understood.map_err(|why| format!("{why}."))
    }

    fn change_loudness(
        &mut self,
        track: Option<Track>,
        change: impl Fn(&mut Loudness),
    ) -> Result<Done, String> {
        let tracks = self.recorded.tracks;
        let wanted = [Track::Voice, Track::Computer].into_iter();
        let wanted = wanted.filter(|it| track.is_none_or(|track| track == *it));
        let there: Vec<Track> = wanted.filter(|it| tracks.number(*it).is_some()).collect();
        if there.is_empty() {
            return Err("This sound is not in the recording.".into());
        }
        let mut words = Vec::new();
        for track in there {
            let loudness = self.changes_mut().loudness_mut(track);
            change(loudness);
            let name = match track {
                Track::Voice => "My voice",
                Track::Computer => "Computer",
            };
            words.push(match loudness.is_on {
                true => format!("{name}: {} percent.", loudness.percent),
                false => format!("{name}: off."),
            });
        }
        Ok(Done::Changed(words.join(" ")))
    }

    fn change_camera(&mut self, order: &Order) -> Result<Done, String> {
        if !self.recorded.tracks.camera {
            return Err("The camera was not recorded in this video.".into());
        }
        let camera = &mut self.changes_mut().camera;
        match order {
            Order::Camera(is_on) => camera.is_on = *is_on,
            Order::CameraIn(Corner::Middle) => {
                return Err("The camera goes into a corner.".into());
            }
            Order::CameraIn(corner) => (camera.corner, camera.is_on) = (*corner, true),
            Order::CameraTo(side) => {
                (camera.corner, camera.is_on) = (beside(camera.corner, *side), true);
            }
            Order::CameraSize(grow) => {
                camera.is_on = true;
                camera.size = match grow {
                    Grow::Bigger => camera.size.bigger(),
                    Grow::Smaller => camera.size.smaller(),
                    Grow::To(size) => *size,
                };
            }
            Order::CameraForm(form) => (camera.form, camera.is_on) = (*form, true),
            _ => {}
        }
        Ok(Done::Changed(on_or_off("The camera", camera.is_on)))
    }

    fn hide(&mut self, at: &At, stretch: Stretch, here: Millis) -> Result<Done, String> {
        let read = self.read.iter().rfind(|(at, _)| *at == here);
        let seen = Seen {
            things: read.map_or(&self.things, |(_, things)| things),
            whole: Area {
                x: 0.0,
                y: 0.0,
                width: self.recorded.width as f32,
                height: self.recorded.height as f32,
            },
            scale: self.recorded.scale,
        };
        let areas = seen.places(at)?;
        let during = self.part(stretch, here)?;
        for area in areas {
            self.changes_mut().hide(area, during);
        }
        // Nobody follows what moves, so nobody may think so.
        Ok(Done::Changed(format!(
            "This place is black from {} to {}.",
            during.from, during.to
        )))
    }

    fn show_again(&mut self, number: Option<usize>) -> Result<Done, String> {
        let hidden = &mut self.changes_mut().hidden;
        let index = match number {
            Some(number) => number.checked_sub(1),
            None => hidden.len().checked_sub(1),
        };
        match index.filter(|it| *it < hidden.len()) {
            Some(index) => {
                hidden.remove(index);
                Ok(Done::Changed("It can be seen again.".into()))
            }
            None => Err("Nothing with this number is hidden.".into()),
        }
    }

    fn change_speed(&mut self, speed: Speed) -> Result<f32, String> {
        let now = self.state.speed;
        let mut steps = SPEEDS.into_iter();
        self.state.speed = match speed {
            Speed::Times(times) if Speed::PLAYED.contains(&times) => times,
            Speed::Times(_) => return Err(format!("{}.", Speed::BEYOND)),
            Speed::Faster => steps
                .find(|it| *it > now)
                .ok_or("It does not play faster than this.")?,
            Speed::Slower => steps
                .rfind(|it| *it < now)
                .ok_or("It does not play slower than this.")?,
        };
        Ok(self.state.speed)
    }
}

/// Whether nobody knows where it is without reading the picture.
fn is_by_name(at: &At) -> bool {
    match at {
        At::Named(_) | At::Private => true,
        At::Each(all) => all.iter().any(is_by_name),
        At::Beyond(at, _) => is_by_name(at),
        _ => false,
    }
}

fn on_or_off(what: &str, is_on: bool) -> String {
    match is_on {
        true => format!("{what} is in the video."),
        false => format!("{what} is not in the video."),
    }
}

/// The corner that one comes to from this one.
fn beside(corner: Corner, side: Side) -> Corner {
    let is_left = matches!(corner, Corner::TopLeft | Corner::BottomLeft);
    let is_top = matches!(corner, Corner::TopLeft | Corner::TopRight);
    let (is_left, is_top) = match side {
        Side::Left => (true, is_top),
        Side::Right => (false, is_top),
        Side::Above => (is_left, true),
        Side::Below => (is_left, false),
    };
    match (is_top, is_left) {
        (true, true) => Corner::TopLeft,
        (true, false) => Corner::TopRight,
        (false, true) => Corner::BottomLeft,
        (false, false) => Corner::BottomRight,
    }
}
