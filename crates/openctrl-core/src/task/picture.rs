//! The picture that the AI gets beside the list of controls, and what a place in it means on the screen.

use super::Outcome;
use super::memory::Last;
use super::page::{self, Seen};
use super::run::Run;
use super::words::is_about_pictures;
use crate::action::Action;
use crate::drawing::{Drawing, Spot};
use crate::pixels::differ;
use crate::privacy::Masker;
use crate::safety::{Canvas, Told, Written};
use crate::screen::{
    Control, ControlId, Desktop, Look, Place, Role, Target, Trouble, Word, visible,
};
use std::ops::ControlFlow;

pub(super) const NONE: &str = "There is no picture for you, so work with the list of controls.";
const NOT_TAKEN: &str = "There is no picture, because openctrl could not take one of this window. Work with the list of controls.";
const STILL_NOT_TAKEN: &str = "There was no picture the last time either. Do not use look again in this window. Work with the list of \
    controls, or tell the person what you cannot see.";
const NOT_CERTAIN: &str = "There is no picture, because openctrl could not make certain that everything private in it is covered. \
    Work with the list of controls.";
const IS_THERE: &str = "The newest picture of this window came with the last message already. Scroll or open something to see more. If \
    something needs time that only the picture will show, use look again: every look takes a new one, and wait_for sees only the \
    list of controls.";
const NOTHING_TO_KEEP: &str = "There is no picture that could be kept. Use look first.";
const KEPT: &str = "The picture is kept. It comes with every message from now on.";
const ONLY_KEPT: &str = "The picture that comes with this message is the one that you kept. It does not show this window.";
const WITH_KEPT: &str = "Two pictures come with this message. The first one is the one that you kept, and the second one shows this \
    window. What follows is about the second one.";
const WITHOUT: &str =
    "There was no picture that this place could be in. Look at the picture that comes now.";
const OUTSIDE: &str = "This place is outside the picture.";
const MOVED: &str = "The window has moved since the picture was taken, or another one is in front now. Look at the new picture.";
const CHANGED: &str = "The window looks different after the last step, and openctrl could not read it. Look at the new picture.";
pub(super) const REFUSED: &str =
    "The picture could not be used. From now on there is none, so work with the list of controls.";

/// The part of the screen that a picture shows, and the size of the picture in pixels.
#[derive(Clone, Copy)]
pub(super) struct Part {
    place: Place,
    width: f32,
    height: f32,
}

impl Part {
    /// On the screen, from a point in the picture.
    pub(super) fn there(&self, (x, y): Spot) -> Spot {
        let part = self.place;
        let x = part.x + x / self.width * part.width;
        (x, part.y + y / self.height * part.height)
    }
}

impl Run<'_, '_> {
    /// The front window, with a picture of it if the AI will need one.
    pub(super) fn look_for_ai(&mut self) -> Result<Seen, Outcome> {
        if !self.worker.ai.sees() {
            return self.look(false);
        }
        let memory = &self.memory;
        let needs_one = memory.look_closer
            || matches!(
                memory.last,
                Last::Failed | Last::Unchanged | Last::Repainted
            )
            || wants_to_see(&memory.told);
        let seen = self.look(needs_one)?;
        match !needs_one && shows_little(&seen) {
            true => self.look(true),
            false => Ok(seen),
        }
    }

    /// Covers what is private, and says for the AI what it has to know about its pictures. After the list of controls, because
    /// then the masker knows what is private in this window.
    pub(super) fn cover(&mut self, seen: &Seen) -> Option<String> {
        let about = self.cover_newest(seen);
        if self.memory.kept.is_none() || !self.worker.ai.sees() {
            return about;
        }
        let which = if self.picture.is_some() {
            WITH_KEPT
        } else {
            ONLY_KEPT
        };
        Some(about.map_or(which.into(), |about| format!("{which}\n{about}")))
    }

    fn cover_newest(&mut self, seen: &Seen) -> Option<String> {
        let asked = std::mem::take(&mut self.memory.look_closer);
        self.picture = None;
        if seen.hidden.is_some() || !self.worker.ai.sees() {
            return None;
        }
        self.memory.sees_none = asked && seen.look.picture.is_none();
        let Some(picture) = &seen.look.picture else {
            return asked.then(|| NOT_TAKEN.into());
        };
        let masker = &mut self.memory.masker;
        let words = match self.worker.desktop.words(picture) {
            // After an update the system first gets its recognizer ready. It goes on with that, so the second try is quick.
            Err(Trouble::NoAnswer) => self.worker.desktop.words(picture),
            words => words,
        };
        if let Ok(words) = words {
            let private = private(&seen.look, picture.place, masker);
            self.picture = masker.cover(picture, &words, &private);
            self.words = words;
        }
        Some(match &self.picture {
            Some(covered) => about(covered.size(), picture.place, &seen.look),
            None => NOT_CERTAIN.into(),
        })
    }

    /// The AI wants to see the window itself.
    pub(super) fn look_closer(&mut self) {
        if !self.worker.ai.sees() {
            return self.note(NONE.into());
        }
        self.memory.look_closer = true;
        // Nothing new comes of it, so whoever only looks comes to an end.
        if self.picture.is_some() && !self.reply.ran {
            return self.note(IS_THERE.into());
        }
        if self.memory.sees_none && !self.reply.ran {
            return self.note(STILL_NOT_TAKEN.into());
        }
        self.memory.learned = true;
    }

    /// The AI wants to go on seeing this picture when another window is in front.
    pub(super) fn keep_picture(&mut self) -> ControlFlow<()> {
        let Some(picture) = &self.picture else {
            let why = if self.worker.ai.sees() {
                NOTHING_TO_KEEP
            } else {
                NONE
            };
            self.note(why.into());
            // The steps after it count on the picture.
            return ControlFlow::Break(());
        };
        // Whoever only keeps pictures comes to an end.
        self.memory.learned |= self.memory.kept.is_none();
        self.memory.kept = Some(picture.clone());
        self.note(KEPT.into());
        ControlFlow::Continue(())
    }

    /// The same step with a place on the screen instead of one in the picture. Says for the AI why there is none.
    pub(super) fn on_screen(&mut self, action: Action) -> Result<Action, &'static str> {
        self.memory.told.written_there = None;
        if let Action::Draw(area, drawing) = &action {
            self.memory.told.written_there = self.written_under(*area, drawing);
        }
        let ends = points(&action);
        if ends.is_empty() {
            return Ok(action);
        }
        self.memory.look_closer = true;
        let part = self.part_of_picture(&ends)?;
        let there = |spot| part.there(spot);
        self.read_again().ok_or(CHANGED)?;
        let action = match action {
            Action::ClickAt { x, y, how } => {
                let (x, y) = there((x, y));
                Action::ClickAt { x, y, how }
            }
            Action::DragAt { from, to } => Action::DragAt {
                from: there(from),
                to: there(to),
            },
            other => other,
        };
        let now = &self.memory.newest.look;
        self.memory.told.written_there = written_for(&action, &self.words, now);
        Ok(action)
    }

    /// What the picture shows that the AI has, if these points are in it and the window is still there.
    pub(super) fn part_of_picture(&self, ends: &[Spot]) -> Result<Part, &'static str> {
        let (shown, now) = (&self.shown.look, &self.memory.newest.look);
        let (Some(sent), Some(picture)) = (&self.picture, &shown.picture) else {
            return Err(if self.worker.ai.sees() { WITHOUT } else { NONE });
        };
        let (width, height) = sent.size();
        let (width, height) = (width as f32, height as f32);
        let is_inside = |(x, y): &Spot| (0.0..width).contains(x) && (0.0..height).contains(y);
        if !ends.iter().all(is_inside) {
            return Err(OUTSIDE);
        }
        let place = |look: &Look| look.window.as_ref().map(|window| (window.id, window.place));
        if place(shown) != place(now) {
            return Err(MOVED);
        }
        Ok(Part {
            place: picture.place,
            width,
            height,
        })
    }

    /// After a yes to a step in the picture. Gives back whether that yes can still count, and tells the rules what stands there
    /// now.
    pub(super) fn sees_the_same(
        &mut self,
        action: &Action,
        target: &Target,
    ) -> Result<bool, Outcome> {
        if self.memory.told.written_there.is_none() || points(action).is_empty() {
            return Ok(true);
        }
        let seen = self.look(true)?;
        let before = &self.memory.newest.look;
        let words = read_after_question(self.worker.desktop, action, target, before, &seen.look);
        self.memory.is_shown(seen);
        let Some(words) = words else {
            return Ok(false);
        };
        self.words = words;
        let now = &self.memory.newest.look;
        self.memory.told.written_there = written_for(action, &self.words, now);
        Ok(true)
    }

    /// A step before this one may have changed what is painted there.
    fn read_again(&mut self) -> Option<()> {
        let (shown, now) = (&self.shown.look, &self.memory.newest.look);
        if now.picture != shown.picture {
            self.words = self.worker.desktop.words(now.picture.as_ref()?).ok()?;
        }
        Some(())
    }

    /// Where the lines begin and end. Nothing if nobody knows.
    fn written_under(&mut self, area: ControlId, drawing: &Drawing) -> Option<Written> {
        self.picture.as_ref()?;
        let mut controls = self.shown.look.controls.iter();
        let free = controls.find(|control| control.id == area)?.free?;
        // In a drawing only a signature matters, and that place was there before it. To read again after every line takes long.
        if self.memory.told.canvas() != Some(Canvas::Drawing) {
            self.read_again()?;
        }
        let ends = drawing
            .lines()
            .iter()
            .flat_map(|line| [line.first(), line.last()]);
        let ends = ends.flatten();
        let look = &self.memory.newest.look;
        let written = ends.map(|(x, y)| written_at(&self.words, free.x + x, free.y + y, look));
        written.reduce(Written::and)
    }
}

fn wants_to_see(told: &Told) -> bool {
    let mut texts = [&told.words, &told.english].into_iter().flatten();
    told.canvas().is_some() || !told.painted.is_empty() || texts.any(|text| is_about_pictures(text))
}

/// An app that paints everything itself. A question of the system says all it has to say in its texts.
fn shows_little(seen: &Seen) -> bool {
    const FEW: usize = 3;
    let asks = |look: &Look| look.window.as_ref().is_none_or(|window| window.dialog);
    let is_text = |control: &&Control| matches!(control.role, Role::Text | Role::Heading);
    seen.hidden.is_none()
        && !asks(&seen.look)
        && seen.look.controls.iter().filter(|it| !is_text(it)).count() < FEW
}

/// Where a step goes to, if it is a place and no control.
fn points(action: &Action) -> Vec<Spot> {
    match action {
        Action::ClickAt { x, y, .. } => vec![(*x, *y)],
        Action::DragAt { from, to } => vec![*from, *to],
        _ => vec![],
    }
}

/// What stands where this step goes to in this window.
pub(crate) fn written_for(action: &Action, lines: &[Vec<Word>], look: &Look) -> Option<Written> {
    let written = points(action).into_iter();
    let written = written.map(|(x, y)| written_at(lines, x, y, look));
    written.reduce(Written::and)
}

/// Seconds go by while a person is asked, and a game may show another button or another price by now. Gives back what stands in
/// the picture. Nothing if it looks different where the step goes to, or if nobody can tell.
pub(crate) fn read_after_question(
    desktop: &mut dyn Desktop,
    action: &Action,
    target: &Target,
    before: &Look,
    now: &Look,
) -> Option<Vec<Vec<Word>>> {
    let (then, picture) = (before.picture.as_ref()?, now.picture.as_ref()?);
    if differ(then, picture, &page::painted(action, target, before)) {
        return None;
    }
    desktop.words(picture).ok()
}

/// What stands at this point and around it. A button is a little larger than its words.
fn written_at(lines: &[Vec<Word>], x: f32, y: f32, look: &Look) -> Written {
    // The list says where these end, so what they are called says nothing about a point beside them.
    let beside: Vec<_> = (look.controls.iter())
        .filter(|control| has_an_edge(control) && !control.place.has(x, y))
        .map(|control| control.place)
        .collect();
    let mut written = Written::default();
    let mut next: Option<(f32, String)> = None;
    for part in lines.iter().flat_map(|line| apart(line)) {
        let Some(place) = around(part) else {
            continue;
        };
        let height = part.iter().map(|word| word.place.height);
        let height = height.fold(0.0, f32::max);
        // How far the point is outside of it, to both sides.
        let across = (place.x - x).max(x - place.x - place.width).max(0.0);
        let below = y - place.y - place.height;
        let down = (place.y - y).max(below).max(0.0);
        let list = if across <= height && down <= height {
            &mut written.there
        } else if down <= height / 2.0 {
            &mut written.beside
        } else if below > 0.0 && down <= CLOSE * height && across <= CLOSE * height {
            &mut written.above
        } else {
            &mut written.elsewhere
        };
        let words: Vec<_> = part.iter().map(|word| visible(&word.text)).collect();
        let words = words.join(" ");
        let (middle, line) = (place.x + place.width / 2.0, place.y + place.height / 2.0);
        let is_listed = beside.iter().any(|button| button.has(middle, line));
        let in_row = down <= height / 2.0 && across <= CLOSE * height && !is_listed;
        if in_row && next.as_ref().is_none_or(|(closest, _)| across < *closest) {
            next = Some((across, words.clone()));
        }
        list.push(words);
    }
    if written.there.is_empty() {
        written.near.extend(next.map(|(_, words)| words));
    }
    written
}

/// A text can stand on something larger that the page paints. These are the whole button.
fn has_an_edge(control: &Control) -> bool {
    matches!(
        control.role,
        Role::Button
            | Role::Link
            | Role::Tab
            | Role::MenuItem
            | Role::PopUpButton
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
    )
}

/// So many times the height of its letters, a text still belongs to the button below it or beside it.
const CLOSE: f32 = 10.0;

/// "Fold", "Call" and "Raise" stand in one line, and are three buttons.
fn apart(line: &[Word]) -> impl Iterator<Item = &[Word]> {
    line.chunk_by(|one, next| {
        let gap = next.place.x - one.place.x - one.place.width;
        gap <= 1.2 * one.place.height.max(next.place.height)
    })
}

fn around(words: &[Word]) -> Option<Place> {
    words.iter().map(|word| word.place).reduce(|one, other| {
        let (x, y) = (one.x.min(other.x), one.y.min(other.y));
        let right = (one.x + one.width).max(other.x + other.width);
        let bottom = (one.y + one.height).max(other.y + other.height);
        Place {
            x,
            y,
            width: right - x,
            height: bottom - y,
        }
    })
}

/// Where the list of controls has something private. The recognizer may have missed it.
fn private(look: &Look, whole: Place, masker: &mut Masker) -> Vec<Place> {
    let mut hides = |text: &str| {
        let text = visible(text);
        masker.mask(&text).as_str() != text
    };
    let (mut places, mut rows) = (Vec::new(), Vec::new());
    for control in &look.controls {
        let value = control.value.as_deref().unwrap_or_default();
        if control.role == Role::PasswordField || hides(&control.name) || hides(value) {
            places.push(control.place);
            rows.push(&control.row);
        }
    }
    for control in &look.controls {
        let row = control.row.as_deref().unwrap_or_default();
        // Nobody knows where in the row it stands.
        if hides(row) && !rows.contains(&&control.row) {
            places.push(Place {
                x: whole.x,
                width: whole.width,
                ..control.place
            });
        }
    }
    places
}

fn about((width, height): (u32, u32), part: Place, look: &Look) -> String {
    let mut lines = vec![format!(
        "A picture of this window comes with this message. It is {width} by {height} pixels large, and click_at counts them from \
         its top left corner. What is private in it is black."
    )];
    let scale = width as f32 / part.width.max(1.0);
    for control in look.controls.iter().take(page::CONTROLS) {
        if let Some(free) = control.free {
            let pixel = |at: f32, from: f32| ((at - from) * scale).round() as i64;
            lines.push(format!(
                "The part of [{}] that can be drawn in begins at {}, {} in the picture. There, {} pixels are 1 point for draw.",
                control.id.0,
                pixel(free.x, part.x),
                pixel(free.y, part.y),
                (scale * 100.0).round() / 100.0,
            ));
        }
    }
    lines.join("\n")
}
