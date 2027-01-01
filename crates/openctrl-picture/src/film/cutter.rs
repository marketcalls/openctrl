//! Changes a video by orders. Cutting happens at once, and everything can be taken back.

use openctrl_core::editor::{Amount, Area, At, Corner, Spot};
use openctrl_core::film::{
    Back, Changes, Cuts, Grow, Hidden, Loudness, Millis, Moment, Order, Part, Recorded, Speed,
    Stretch, Track, Use,
};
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
}

/// A video with everything that was changed in it.
pub struct Cutter {
    recorded: Arc<Recorded>,
    now: Moments,
    before: Vec<Moments>,
    /// The last one is the next to come again.
    after: Vec<Moments>,
    /// As it was when it was opened for the first time.
    first: Changes,
    kept: Changes,
    chosen: Option<Part>,
    speed: f32,
}

/// What a change can change. Small, so every state before a change is simply kept.
#[derive(Clone, Debug, PartialEq)]
struct Moments {
    changes: Changes,
    /// What was cut out, in the order in which it was said. For "bring it back".
    cut: Vec<Part>,
}

/// In percent, for one step of "louder".
const STEP: f32 = 20.0;
const SPEEDS: [f32; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0];
const NOTHING_LEFT: &str = "Then nothing would be left of the video.";

impl Cutter {
    /// `changes` are those that were kept with the recording, or its first ones.
    pub fn new(recorded: Arc<Recorded>, changes: Changes) -> Cutter {
        Cutter {
            first: Changes::first(&recorded),
            kept: changes.clone(),
            now: Moments {
                changes,
                cut: Vec::new(),
            },
            recorded,
            before: Vec::new(),
            after: Vec::new(),
            chosen: None,
            speed: 1.0,
        }
    }

    /// As the video is now. Playing, drawing and saving need nothing else.
    pub fn changes(&self) -> &Changes {
        &self.now.changes
    }

    pub fn recorded(&self) -> &Recorded {
        &self.recorded
    }

    /// What is left, and how the time of the finished video fits to that of the recording.
    pub fn cuts(&self) -> Cuts {
        self.now.changes.cuts(&self.recorded)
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

    /// The part that is chosen in the timeline.
    pub fn chosen(&self) -> Option<Part> {
        self.chosen
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.after.is_empty()
    }

    /// Whether the changes have to be written down beside the recording.
    pub fn is_kept(&self) -> bool {
        self.now.changes == self.kept
    }

    pub fn keep(&mut self) {
        self.kept = self.now.changes.clone();
    }

    /// One order by itself. `here` is where the person is in the recording.
    pub fn carry_out(&mut self, order: &Order, here: Millis) -> Done {
        let mut all = self.carry_out_all(std::slice::from_ref(order), here);
        all.pop().unwrap_or_else(|| Done::Not(String::new())) // one order always gives one answer
    }

    /// The orders of one sentence, one after the other. They are one step for undo. It ends at the first one that cannot be carried
    /// out, so a video is never saved if hiding something in it failed.
    pub fn carry_out_all(&mut self, orders: &[Order], here: Millis) -> Vec<Done> {
        let mut before = self.now.clone();
        let mut all = Vec::new();
        for order in orders {
            let done = match order {
                Order::Undo(steps) | Order::Redo(steps) => {
                    self.remember(before);
                    let done = self.step(matches!(order, Order::Undo(_)), (*steps).max(1));
                    before = self.now.clone();
                    Ok(done)
                }
                _ => self.one(order, here),
            };
            match done {
                Ok(done) => all.push(done),
                Err(why) => {
                    all.push(Done::Not(why));
                    break;
                }
            }
        }
        self.remember(before);
        all
    }

    fn remember(&mut self, before: Moments) {
        if before.changes != self.now.changes {
            self.before.push(before);
            self.after.clear();
        }
    }

    fn step(&mut self, goes_back: bool, steps: usize) -> Done {
        let (from, to, verb) = match goes_back {
            true => (&mut self.before, &mut self.after, "take back"),
            false => (&mut self.after, &mut self.before, "do again"),
        };
        let mut done = 0;
        while done < steps
            && let Some(other) = from.pop()
        {
            to.push(std::mem::replace(&mut self.now, other));
            done += 1;
        }
        match done {
            0 => Done::Not(format!("There is nothing to {verb}.")),
            _ => Done::Changed(format!("The video is {} long now.", self.length())),
        }
    }

    fn one(&mut self, order: &Order, here: Millis) -> Result<Done, String> {
        let done = match order {
            Order::Play => Done::Watch(Watch::Play),
            Order::Pause => Done::Watch(Watch::Pause),
            Order::GoTo(moment) => Done::Watch(Watch::GoTo(self.place(*moment, here)?)),
            Order::Listen(stretch) => Done::Watch(Watch::Listen(self.part(*stretch, here)?)),
            Order::Speed(speed) => Done::Watch(Watch::Speed(self.change_speed(*speed))),
            Order::Choose(from, to) => {
                let part = self.part(Stretch::Between(*from, *to), here)?;
                self.chosen = Some(part);
                Done::Watch(Watch::Chosen(part))
            }
            Order::TrimStart(_) | Order::TrimEnd(_) | Order::CutOut(_) | Order::BringBack(_) => {
                self.cut(order, here)?
            }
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
            Order::Camera(_) | Order::CameraIn(_) | Order::CameraSize(_) | Order::CameraForm(_) => {
                self.change_camera(order)?
            }
            Order::Pointer(_) if !self.recorded.tracks.pointer => {
                return Err("The pointer was not recorded in this video.".into());
            }
            Order::Pointer(is_on) => {
                self.now.changes.pointer = *is_on;
                Done::Changed(on_or_off("The pointer", *is_on))
            }
            Order::Hide(at, stretch) => self.hide(at, *stretch, here)?,
            Order::ShowAgain(number) => self.show_again(*number)?,
            Order::Original => {
                self.now = Moments {
                    changes: self.first.clone(),
                    cut: Vec::new(),
                };
                Done::Changed("The video is as it was recorded.".into())
            }
            Order::Picture(moment) => Done::Picture(self.place(*moment, here)?),
            Order::Use(what) => Done::ForTheApp(what.clone()),
            // `carry_out_all` does both, because they are steps and no changes.
            Order::Undo(_) | Order::Redo(_) => return Err("There is nothing to take back.".into()),
        };
        Ok(done)
    }

    /// Where a moment is in the recording.
    fn place(&self, moment: Moment, here: Millis) -> Result<Millis, String> {
        let length = self.recorded.length;
        let finished = self.length().0;
        let place = match moment {
            Moment::Here => here,
            Moment::At(time) if time > length => {
                return Err(format!("The recording is only {length} long."));
            }
            Moment::At(time) => time,
            Moment::AfterStart(time) => self.in_recording(time),
            Moment::BeforeEnd(time) => self.in_recording(Millis(finished.saturating_sub(time.0))),
            Moment::By(further) => {
                let place = self.finished(here).0.saturating_add_signed(further);
                self.in_recording(Millis(place.min(finished)))
            }
            Moment::Mark(number) => {
                let mark = number
                    .checked_sub(1)
                    .and_then(|it| self.recorded.marks.get(it));
                *mark.ok_or_else(|| match self.recorded.marks.len() {
                    0 => "No place was marked while this was recorded.".into(),
                    count => format!("There are only {count} marked places."),
                })?
            }
        };
        Ok(place.min(length))
    }

    fn part(&self, stretch: Stretch, here: Millis) -> Result<Part, String> {
        let part = match stretch {
            Stretch::Chosen => self
                .chosen
                .ok_or("Say from where to where, such as \u{201c}from 0:12 to 0:18\u{201d}.")?,
            Stretch::Between(from, to) => {
                Part::between(self.place(from, here)?, self.place(to, here)?)
            }
            Stretch::Everything => Part::between(Millis(0), self.recorded.length),
        };
        match part.is_empty() {
            true => Err("This part is empty. Say from where to where.".into()),
            false => Ok(part),
        }
    }

    fn cut(&mut self, order: &Order, here: Millis) -> Result<Done, String> {
        let mut next = self.now.clone();
        let words = match order {
            Order::TrimStart(moment) => {
                next.changes.start = self.place(*moment, here)?;
                format!("The video begins at {}.", next.changes.start)
            }
            Order::TrimEnd(moment) => {
                let end = self.place(*moment, here)?;
                next.changes.end = (end < self.recorded.length).then_some(end);
                format!("The video ends at {end}.")
            }
            Order::CutOut(stretch) => {
                let part = self.part(*stretch, here)?;
                next.changes.cut_out(part);
                next.cut.push(part);
                format!("Cut out from {} to {}.", part.from, part.to)
            }
            Order::BringBack(back) => {
                self.bring_back(*back, here, &mut next)?;
                "It is back.".into()
            }
            _ => return Err(String::new()), // nobody asks for anything else
        };
        let length = next.changes.cuts(&self.recorded).length();
        if length.is_zero() {
            return Err(NOTHING_LEFT.into());
        }
        if next.changes == self.now.changes {
            return Err("That changes nothing.".into());
        }
        self.now = next;
        let length = Millis::from(length);
        Ok(Done::Changed(format!("{words} It is {length} long now.")))
    }

    fn bring_back(&self, back: Back, here: Millis, next: &mut Moments) -> Result<(), String> {
        match back {
            Back::Last => {
                let last = next.cut.pop().or(match next.changes.cuts[..] {
                    [only] => Some(only),
                    _ => None,
                });
                let why = "Say what to bring back, such as \u{201c}from 0:12 to 0:18\u{201d}.";
                next.changes.bring_back(last.ok_or(why)?);
            }
            Back::Part(stretch) => next.changes.bring_back(self.part(stretch, here)?),
            Back::OwnCommands => {
                for command in &self.recorded.own_commands {
                    next.changes.bring_back(*command);
                }
            }
            Back::Everything => {
                next.changes.cuts.clear();
                (next.changes.start, next.changes.end) = (Millis(0), None);
                next.cut.clear();
            }
        }
        Ok(())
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
            let loudness = self.now.changes.loudness_mut(track);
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
        let camera = &mut self.now.changes.camera;
        match order {
            Order::Camera(is_on) => camera.is_on = *is_on,
            Order::CameraIn(Corner::Middle) => {
                return Err("The camera goes into a corner.".into());
            }
            Order::CameraIn(corner) => (camera.corner, camera.is_on) = (*corner, true),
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
        let whole = Area {
            x: 0.0,
            y: 0.0,
            width: self.recorded.width as f32,
            height: self.recorded.height as f32,
        };
        let area = match at {
            At::Everything => Some(whole),
            At::Spot(spot) => Some(ninth(*spot, whole)),
            At::Area(area) => area.shared_with(&whole),
            _ => None,
        };
        let why = "Draw the area that is to be hidden, or say where it is, such as \u{201c}top right\u{201d}.";
        let area = area.ok_or(why)?;
        let during = self.part(stretch, here)?;
        self.now.changes.hidden.push(Hidden { area, during });
        Ok(Done::Changed(format!(
            "Hidden from {} to {}.",
            during.from, during.to
        )))
    }

    fn show_again(&mut self, number: Option<usize>) -> Result<Done, String> {
        let hidden = &mut self.now.changes.hidden;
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

    fn change_speed(&mut self, speed: Speed) -> f32 {
        let (slowest, fastest) = (SPEEDS[0], SPEEDS[SPEEDS.len() - 1]);
        self.speed = match speed {
            Speed::Times(times) if times.is_finite() => times.clamp(slowest, fastest),
            Speed::Times(_) => self.speed,
            Speed::Faster => {
                let mut faster = SPEEDS.into_iter().filter(|it| *it > self.speed);
                faster.next().unwrap_or(fastest)
            }
            Speed::Slower => {
                let mut slower = SPEEDS.into_iter().filter(|it| *it < self.speed);
                slower.next_back().unwrap_or(slowest)
            }
        };
        self.speed
    }
}

fn on_or_off(what: &str, is_on: bool) -> String {
    match is_on {
        true => format!("{what} is in the video."),
        false => format!("{what} is not in the video."),
    }
}

/// One of the nine parts of the picture.
fn ninth(spot: Spot, whole: Area) -> Area {
    let (column, row) = match spot {
        Spot::TopLeft => (0.0, 0.0),
        Spot::Top => (1.0, 0.0),
        Spot::TopRight => (2.0, 0.0),
        Spot::Left => (0.0, 1.0),
        Spot::Middle => (1.0, 1.0),
        Spot::Right => (2.0, 1.0),
        Spot::BottomLeft => (0.0, 2.0),
        Spot::Bottom => (1.0, 2.0),
        Spot::BottomRight => (2.0, 2.0),
    };
    let (width, height) = (whole.width / 3.0, whole.height / 3.0);
    Area {
        x: column * width,
        y: row * height,
        width,
        height,
    }
}
