//! A page that is longer than its window: goes to its top, scrolls down step by step, and puts together what it sees. Each step
//! goes through the safety rules like any other, and afterwards the page is where it was. If the person clicks into another window
//! meanwhile, it waits for their hands and goes on.

use super::join::{Added, Frame, Joined, Joiner, Moved, is_at_rest, moved};
use super::seen;
use super::shoot::{Front, Taker};
use super::shot::{shared, size};
use super::{NotTaken, Of, Seen, Shot, Subject, Taken};
use crate::action::{Action, Direction};
use crate::own_window::OwnWindow;
use crate::screen::{Control, ControlId, InFront, Look, Place, Trouble};
use crate::task::Outcome;
use std::thread;
use std::time::{Duration, Instant};

/// Of what the window shows. The rest is in both parts and tells how far it went.
const STEP: f32 = 0.6;
/// At most this long until nothing moves any more.
const AT_REST: Duration = Duration::from_millis(1500);
/// At the end, a page can begin to load more. The made-up ones of the tests do that at once.
const LOADS: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 1200 });
/// Between two pictures that are compared.
const BETWEEN: Duration = Duration::from_millis(60);
/// A page that goes on for ever ends here, if it does not become too high before.
const MOST_STEPS: usize = 300;
/// So often it goes back and takes a smaller step if two parts do not fit together.
const MOST_RETRIES: usize = 3;
/// The person can click into another window just before a look.
const MOST_LOOKS: usize = 3;
/// In points. The bar for scrolling is not wider on any system.
const BAR: f32 = 20.0;
/// As far as one step can go, in what the window shows.
const FAR: f32 = 50.0;
const WAYS_BACK: usize = 40;

/// Why the picture ends before the page does, in words for the person.
type Why = String;

const STOPPED: &str = "You stopped it, so the rest of the page is missing.";
const TOO_LONG: &str = "The page is longer than a picture can be, so its end is missing.";
const APART: &str =
    "Too much moves on this page while it scrolls, so I could not put the rest of it together.";

const ANOTHER: &str = "Another window came to the front, so the rest of the page is missing.";
const DOING: &str = "Taking the picture of the whole page";

/// The page that is scrolled.
struct Page<'t, 'a, 'b> {
    taker: &'t mut Taker<'a, 'b>,
    window: InFront,
    /// Where the page is on the screen, and how many pixels of it are in a picture.
    place: Place,
    scale: f32,
    look: Look,
    own: OwnWindow,
}

/// What the picture of one step had in it, by its number.
struct Found {
    part: usize,
    seen: Vec<Seen>,
    secrets: Vec<Place>,
}

pub(super) fn take(taker: &mut Taker) -> Result<Taken, NotTaken> {
    let since = Instant::now();
    // A pointer would be in every part.
    let Front { window, look, shot } = taker.front(false)?;
    let within = look.window.as_ref().map_or(shot.place(), |it| it.place);
    let place = page_in(&look).and_then(|it| shared(it.place, within));
    let view = place.and_then(|it| shot.cut_to(it)).unwrap_or(shot);
    let mut page = Page {
        taker,
        window,
        place: view.place(),
        scale: view.scale(),
        own: OwnWindow::new(&look, since, DOING),
        look,
    };
    let begin = frame(view)?;
    let (joined, found, why) = page.all(&begin);
    let Page {
        taker,
        place,
        scale,
        look,
        ..
    } = page;
    let whole = picture(joined, place, scale)?;
    let (seen, secrets) = found;
    let tells = seen::tells_names(&look);
    // The names come from the steps, because each of them showed another part.
    let mut taken = Taken {
        seen,
        secrets,
        incomplete: why,
        app: look.front.name.clone(),
        title: look.window.map(|it| it.title).unwrap_or_default(),
        ..taker.finish(whole, None, false)?
    };
    if !tells || taken.seen.is_empty() {
        taker.recognize(&mut taken);
    }
    Ok(taken)
}

fn frame(shot: Shot) -> Result<Frame, Trouble> {
    Frame::new(shot.width as usize, shot.height as usize, shot.rgba)
        .ok_or_else(|| Trouble::Failed("The picture could not be taken. Try it again.".into()))
}

fn picture(joined: Joined, place: Place, scale: f32) -> Result<Shot, Trouble> {
    let broken = || Trouble::Failed("The picture could not be put together.".into());
    let width = u32::try_from(joined.width).map_err(|_| broken())?;
    let height = u32::try_from(joined.height).map_err(|_| broken())?;
    let place = Place {
        height: height as f32 / scale,
        ..place
    };
    Shot::of_one((width, height), joined.rgba, place, scale).ok_or_else(broken)
}

/// The largest thing that goes on out of view, if it is a good part of the window. Everything else is a list at the side.
fn page_in(look: &Look) -> Option<&Control> {
    let window = look.window.as_ref()?.place;
    let seen = |it: &&Control| shared(it.place, window).map_or(0.0, size);
    let goes_on = look.controls.iter().filter(|it| it.beyond.is_any());
    let largest = goes_on.max_by(|a, b| seen(a).total_cmp(&seen(b)))?;
    (seen(&largest) * 4.0 > size(window)).then_some(largest)
}

impl Page<'_, '_, '_> {
    /// Everything from the top to the end, what was seen in it, and why it is not all.
    fn all(&mut self, begin: &Frame) -> (Joined, (Vec<Seen>, Vec<Place>), Option<Why>) {
        let edge = (BAR * self.scale) as usize;
        let top = match self.go_to_the_top(begin) {
            Ok(top) => top,
            Err(why) => {
                // What can be seen now is better than nothing.
                let found = vec![self.found(0)];
                let joined = Joiner::new(begin.clone(), edge).finish();
                let found = self.in_the_whole(found, &joined);
                return (joined, found, Some(why));
            }
        };
        let mut joiner = Joiner::new(top.clone(), edge);
        let mut found = vec![self.found(0)];
        let mut way = Way::new(begin);
        way.stands_at(&top, 0);
        let why = self.down(&mut joiner, &mut found, &mut way).err();
        let joined = joiner.finish();
        let found = self.in_the_whole(found, &joined);
        if why.as_deref() != Some(STOPPED) {
            // The picture is there. If this fails, the page stands somewhere else, and nothing is lost.
            let _ = self.back(begin, &way);
        }
        (joined, found, why)
    }

    fn go_to_the_top(&mut self, begin: &Frame) -> Result<Frame, Why> {
        let mut before = begin.clone();
        for _ in 0..MOST_STEPS {
            self.scroll(Direction::Up, FAR)?;
            let now = self.at_rest()?;
            if is_at_rest(&before, &now) {
                return Ok(now);
            }
            before = now;
        }
        Ok(before)
    }

    /// Step by step to the end. An error if the end is missing.
    fn down(
        &mut self,
        joiner: &mut Joiner,
        found: &mut Vec<Found>,
        way: &mut Way,
    ) -> Result<(), Why> {
        let (mut pages, mut retries, mut is_waiting) = (STEP, 0, false);
        let mut last = joiner.last().clone();
        for part in 1.. {
            if part > MOST_STEPS {
                return Err(TOO_LONG.into());
            }
            if !is_waiting {
                self.scroll(Direction::Down, pages)?;
            }
            let now = self.at_rest()?;
            let about = (pages * way.a_page(last.height)) as usize;
            match joiner.add(now.clone(), Some(about)) {
                Added::New(rows) => {
                    way.went(rows, pages);
                    way.stands_at(&now, joiner.at());
                    found.push(self.found(part));
                    (last, is_waiting, retries) = (now, false, 0);
                }
                Added::Full => {
                    found.push(self.found(part));
                    way.stands_at(&now, joiner.at());
                    return Err(TOO_LONG.into());
                }
                // It did not move after it had waited already.
                Added::Still if is_waiting => return Ok(()),
                Added::Still => {
                    self.wait_for_more(&last)?;
                    self.scroll(Direction::Down, pages)?;
                    is_waiting = true;
                }
                Added::Apart if retries < MOST_RETRIES => {
                    self.scroll(Direction::Up, pages)?;
                    self.at_rest()?;
                    (pages, retries, is_waiting) = (pages / 2.0, retries + 1, false);
                }
                Added::Apart => return Err(APART.into()),
            }
        }
        Ok(())
    }

    /// One step of the wheel, by the same rules as everything else.
    fn scroll(&mut self, direction: Direction, pages: f32) -> Result<(), Why> {
        if self.taker.hands.signal.check() == Err(Trouble::Stopped) {
            return Err(STOPPED.into());
        }
        self.comes_back()?;
        let action = Action::Scroll {
            control: self.control(),
            direction,
            pages,
        };
        let (told, hands) = (self.taker.told, &mut *self.taker.hands);
        let done = self.own.step(&action, &self.look, told, hands);
        done.map(|_| ()).map_err(why)
    }

    /// The window of the page is in front, also after the person was in another one.
    fn comes_back(&mut self) -> Result<(), Why> {
        let (told, hands) = (self.taker.told, &mut *self.taker.hands);
        if hands.desktop.in_front() == Some(self.window) {
            return Ok(());
        }
        let is_there = self.own.comes_back(told, hands).map_err(why)?;
        let is_there = is_there && hands.desktop.in_front() == Some(self.window);
        is_there.then_some(()).ok_or_else(|| ANOTHER.into())
    }

    /// The same page in the newest look. Without it, the middle of the window is scrolled.
    fn control(&self) -> Option<ControlId> {
        page_in(&self.look).map(|it| it.id)
    }

    fn frame(&mut self) -> Result<Frame, Why> {
        let subject = Subject {
            of: Of::Window(self.window.window),
            pointer: false,
            without: Vec::new(),
        };
        let shot = self.taker.camera.shoot(&subject);
        let view = shot.ok().and_then(|it| it.cut_to(self.place));
        view.and_then(|it| frame(it).ok()).ok_or_else(|| {
            "I can no longer see this window, so the rest of the page is missing.".into()
        })
    }

    /// As soon as nothing moves any more, and what is in the window then.
    fn at_rest(&mut self) -> Result<Frame, Why> {
        let until = Instant::now() + AT_REST;
        let mut before = self.frame()?;
        let now = loop {
            thread::sleep(BETWEEN);
            if self.taker.hands.signal.check() == Err(Trouble::Stopped) {
                return Err(STOPPED.into());
            }
            let now = self.frame()?;
            if is_at_rest(&before, &now) || Instant::now() > until {
                break now;
            }
            before = now;
        };
        self.look_again()?;
        Ok(now)
    }

    /// What is in the page now. What another window has in it says nothing about that.
    fn look_again(&mut self) -> Result<(), Why> {
        let id = |look: &Look| look.window.as_ref().map(|it| it.id);
        for _ in 0..MOST_LOOKS {
            self.comes_back()?;
            let Ok(look) = self.taker.hands.desktop.look_at_front(false) else {
                return Ok(());
            };
            if id(&look) != id(&self.look) {
                continue;
            }
            // Somebody can follow a link meanwhile.
            if let Some(why) = self.taker.rules.hides(&look.front, look.window.as_ref()) {
                return Err(why);
            }
            self.look = look;
            return Ok(());
        }
        Err(ANOTHER.into())
    }

    fn wait_for_more(&mut self, last: &Frame) -> Result<(), Why> {
        let until = Instant::now() + LOADS;
        while Instant::now() < until {
            thread::sleep(BETWEEN);
            if self.taker.hands.signal.check() == Err(Trouble::Stopped) {
                return Err(STOPPED.into());
            }
            if !is_at_rest(last, &self.frame()?) {
                break;
            }
        }
        Ok(())
    }

    fn found(&self, part: usize) -> Found {
        let in_page = |it: &&Control| !it.frame && !it.in_menu;
        let has_middle = |it: &&Control| {
            let (x, y) = middle(it.place);
            self.place.has(x, y)
        };
        let controls = || self.look.controls.iter().filter(in_page).filter(has_middle);
        Found {
            part,
            seen: controls()
                .flat_map(|it| seen::named(it, it.place))
                .collect(),
            secrets: controls()
                .filter(|it| seen::is_secret(it))
                .map(|it| it.place)
                .collect(),
        }
    }

    /// Everything once, and where it is in the whole page.
    fn in_the_whole(&self, found: Vec<Found>, joined: &Joined) -> (Vec<Seen>, Vec<Place>) {
        let whole = Place {
            height: joined.height as f32 / self.scale,
            ..self.place
        };
        let in_whole = |part: usize, place: Place| {
            let (x, y) = middle(place);
            let pixel = |points: f32| (points * self.scale).max(0.0) as usize;
            let row = pixel(y - self.place.y);
            let at = joined.row_of(part, pixel(x - self.place.x), row)?;
            let down = (at as f32 - row as f32) / self.scale;
            let place = Place {
                y: place.y + down,
                ..place
            };
            shared(whole, place)
        };
        let (mut all, mut secrets) = (Vec::new(), Vec::new());
        for it in found {
            for seen in it.seen {
                if let Some(place) = in_whole(it.part, seen.place) {
                    all.push(Seen { place, ..seen });
                }
            }
            secrets.extend(it.secrets.iter().filter_map(|at| in_whole(it.part, *at)));
        }
        (all, secrets)
    }

    /// To where the page was at the beginning.
    fn back(&mut self, begin: &Frame, way: &Way) -> Result<(), Why> {
        let a_page = way.a_page(begin.height);
        let pages = |rows: usize| (rows as f32 / a_page).clamp(0.02, FAR);
        if let Some(rows) = way.below_the_begin() {
            let mut left = rows as f32 / a_page;
            while left > 0.0 {
                self.scroll(Direction::Up, left.clamp(0.02, FAR))?;
                left -= FAR;
            }
        }
        let (mut is_at_top, mut nearest) = (false, usize::MAX);
        for _ in 0..WAYS_BACK {
            let now = self.at_rest()?;
            let (direction, rows) = match moved(&now, begin, None) {
                Moved::Still => return Ok(()),
                Moved::Down(rows) => (Direction::Down, rows),
                Moved::Up(rows) => (Direction::Up, rows),
                Moved::Apart if is_at_top => {
                    self.scroll(Direction::Down, STEP)?;
                    continue;
                }
                Moved::Apart => {
                    self.scroll(Direction::Up, FAR)?;
                    is_at_top = true;
                    continue;
                }
            };
            // A wheel cannot go as far as one likes. Once it gets no nearer, this is as good as it can be.
            if rows >= nearest {
                return Ok(());
            }
            nearest = rows;
            self.scroll(direction, pages(rows))?;
        }
        Ok(())
    }
}

fn why(end: Outcome) -> Why {
    match end {
        Outcome::Stopped => STOPPED.into(),
        Outcome::Said(why) => why,
        Outcome::Stuck(Trouble::LostFocus(_)) => ANOTHER.into(),
        _ => "I could not scroll this page any further, so the rest of it is missing.".into(),
    }
}

fn middle(place: Place) -> (f32, f32) {
    (place.x + place.width / 2.0, place.y + place.height / 2.0)
}

/// How far the page went, and where it was when the person asked.
struct Way {
    begin: Frame,
    begins_at: Option<usize>,
    at: usize,
    /// So many rows one step went that was as long as what the window shows.
    a_page: Option<f32>,
}

impl Way {
    fn new(begin: &Frame) -> Way {
        Way {
            begin: begin.clone(),
            begins_at: None,
            at: 0,
            a_page: None,
        }
    }

    /// The page shows this now, so many rows below its top.
    fn stands_at(&mut self, now: &Frame, at: usize) {
        self.at = at;
        if self.begins_at.is_none() {
            self.begins_at = match moved(&self.begin, now, None) {
                Moved::Still => Some(at),
                Moved::Down(rows) => at.checked_sub(rows),
                Moved::Up(rows) => Some(at + rows),
                Moved::Apart => None,
            };
        }
    }

    fn went(&mut self, rows: usize, pages: f32) {
        // The last step before the end is shorter.
        let a_page = rows as f32 / pages;
        self.a_page = Some(self.a_page.map_or(a_page, |it| it.max(a_page)));
    }

    fn a_page(&self, height: usize) -> f32 {
        self.a_page.unwrap_or(height as f32).max(1.0)
    }

    /// How many rows it is below the place where it began.
    fn below_the_begin(&self) -> Option<usize> {
        self.at.checked_sub(self.begins_at?)
    }
}

#[cfg(test)]
mod tests;
