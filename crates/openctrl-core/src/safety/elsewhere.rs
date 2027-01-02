//! Whether a step reaches the thing of another room, another person or another file than the one whom they named.
//!
//! "Switch off the air conditioner in the kitchen", and there is only the one in the living room. An AI that wants to help switches
//! that one off. So such a step is left out, and nobody is asked about it.
//!
//! It says so only where that is certain. Names are heard slightly wrong, written in another language or are a nickname, and a word
//! can mean more than one thing. Whatever is not understood here runs as before.

mod order;
mod rooms;
#[cfg(test)]
mod tests;

use super::Told;
use super::names::{capital, shown};
use crate::action::Action;
use crate::learned::is_file;
use crate::screen::{Control, Look, Role, Target};
use crate::spoken::plain_words;
use crate::spoken::usual::sounds_like;
use order::Order;
use rooms::Room;

/// A step, and the page on which it is done.
pub(crate) struct Reach<'a> {
    pub action: &'a Action,
    pub target: &'a Target,
    pub told: &'a Told,
    pub look: &'a Look,
    /// The rules take it for something that deletes or that reaches somebody.
    pub is_risky: bool,
}

impl Reach<'_> {
    /// Why it is certainly meant for another one. Nothing in every other case, and always nothing for a coding agent, because nobody
    /// knows what it was asked for.
    pub(crate) fn elsewhere(&self) -> Option<String> {
        let told = self.told;
        // They may have said since then that they mean this one.
        if told.chose_it || !told.gave.is_empty() {
            return None;
        }
        let turns = self.turns();
        if turns.is_none() && !self.is_risky {
            return None;
        }
        let said = [
            told.words.as_deref()?,
            told.english.as_deref().unwrap_or(""),
        ];
        if said.iter().any(|text| order::says_more(text)) {
            return None;
        }
        let orders = said.iter().filter_map(|text| order::read(text));
        let fits = |order: &Order| match turns {
            // Whoever wants one on may have to switch another one off.
            Some(turns) => order.turns == Some(turns),
            None => order.acts,
        };
        orders.into_iter().filter(fits).find_map(|order| {
            self.in_another_room(&order, &said)
                .or_else(|| self.another_file(&order, &said))
                .or_else(|| self.of_somebody_else(&order))
        })
    }

    /// Whether it seems to be another one, for a step that somebody else does instead if it is not done. So the kind of order does not
    /// count here: it is enough that they named a room or a file, and that this one has only others.
    pub(crate) fn seems_elsewhere(&self) -> bool {
        let told = self.told;
        let said = [
            told.words.as_deref().unwrap_or(""),
            told.english.as_deref().unwrap_or(""),
        ];
        let meant: Vec<Room> = said.iter().flat_map(|text| rooms::named(text)).collect();
        let there: Vec<Room> = self.labels().into_iter().flat_map(rooms::named).collect();
        let is_another = |room: &Room| meant.iter().all(|it| it.is_another(room));
        let another_room = !meant.is_empty() && !there.is_empty() && there.iter().all(is_another);
        let files: Vec<String> = said.iter().flat_map(|text| files_in(text)).collect();
        let there: Vec<String> = self.labels().into_iter().flat_map(files_in).collect();
        let is_named = |file: &String| files.iter().any(|it| it.eq_ignore_ascii_case(file));
        let another_file = !files.is_empty() && !there.is_empty() && !there.iter().any(is_named);
        another_room || another_file || self.elsewhere().is_some()
    }

    /// What is pressed. A key that deletes what is selected presses nothing.
    fn pressed(&self) -> Option<&Control> {
        match self.action {
            Action::Press(_) => self.target.control.as_ref(),
            Action::Key(..) => self.target.pressed_by_key.as_ref(),
            _ => None,
        }
    }

    /// On or off, if it is a switch and says how it is set.
    fn turns(&self) -> Option<bool> {
        let is_switch = |it: &&Control| matches!(it.role, Role::Switch | Role::CheckBox);
        let switch = self.pressed().filter(is_switch)?;
        match switch.value.as_deref() {
            Some("on") => Some(false),
            Some("off") => Some(true),
            _ => None,
        }
    }

    /// Everything that says whose it is. Without a button, that is the only thing that is selected.
    fn labels(&self) -> Vec<&str> {
        match self.pressed() {
            Some(it) => labels(it),
            None => match &self.target.selected[..] {
                [only] => vec![only],
                _ => Vec::new(),
            },
        }
    }

    /// They named a room that this page knows, and the thing stands in another one.
    fn in_another_room(&self, order: &Order, said: &[&str]) -> Option<String> {
        if !order.is_for_a_room() {
            return None;
        }
        let meant: Vec<Room> = said.iter().flat_map(|text| rooms::named(text)).collect();
        let is_another = |room: &Room| meant.iter().all(|it| it.is_another(room));
        let mut there: Vec<Room> = self.labels().into_iter().flat_map(rooms::named).collect();
        if there.is_empty() {
            there.extend(self.room_above());
        }
        let room = there.first()?;
        // In some homes the kitchen is a part of the living room, and then nothing here is called so.
        let mut all = self.look.controls.iter().flat_map(labels);
        let knows_it = all.any(|text| rooms::named(text).iter().any(|it| !is_another(it)));
        (knows_it && there.iter().all(is_another)).then(|| {
            let meant = order.rooms[0].called;
            let name = (self.labels().first()).map_or(String::new(), |name| shown(name, 40));
            format!(
                "you named {meant}, and \u{201c}{name}\u{201d} is in {}",
                room.called
            )
        })
    }

    /// The heading over it. Only if all rooms stand below each other: in columns nobody knows which one belongs to which.
    fn room_above(&self) -> Option<Room> {
        const SAME: f32 = 8.0;
        let pressed = self.pressed()?.place;
        let is_heading = |it: &&Control| {
            it.role == Role::Heading || it.role == Role::Text && rooms::is_only(&it.name).is_some()
        };
        let headings: Vec<_> = (self.look.controls.iter()).filter(is_heading).collect();
        let first = headings.first()?.place.x;
        let is_list = headings
            .iter()
            .all(|it| (it.place.x - first).abs() < SAME && it.place.x <= pressed.x + SAME);
        let above = headings.iter().filter(|it| it.place.y <= pressed.y);
        let nearest = above.max_by(|a, b| a.place.y.total_cmp(&b.place.y))?;
        rooms::is_only(&nearest.name).filter(|_| is_list && !self.look.cut)
    }

    /// They said the name of a file with its ending, and this is a file with quite another name.
    fn another_file(&self, order: &Order, said: &[&str]) -> Option<String> {
        let meant = said.iter().flat_map(|text| files_in(text)).next()?;
        let labels = self.labels();
        let file = labels.iter().find(|text| !files_in(text).is_empty())?;
        let name = order.name().split_last()?.1;
        is_about_another(name, &labels.join(" ")).then(|| {
            let (meant, there) = (shown(&meant, 40), shown(file, 40));
            format!("you named \u{201c}{meant}\u{201d}, and this is \u{201c}{there}\u{201d}")
        })
    }

    /// The one whom they named stands in another row, with the same button. Only for a name of several words, because one word alone
    /// can be a nickname, or a part of something else: "Bill", and below each other "William Stone" and "Bill payments".
    fn of_somebody_else(&self, order: &Order) -> Option<String> {
        let name = order.name();
        let there = match self.pressed() {
            Some(it) => it.row.as_deref()?,
            None => self.labels().first()?,
        };
        if name.len() < 2 || !is_about_another(name, &self.labels().join(" ")) {
            return None;
        }
        let could_be = |it: &&Control| match self.pressed() {
            Some(pressed) => it.role == pressed.role && it.name == pressed.name,
            None => it.role == Role::Row || it.in_list,
        };
        let mut others = self.look.controls.iter().filter(could_be);
        let is_named = |it: &Control| {
            let row = it.row.as_deref().unwrap_or(&it.name);
            plain_words(row).windows(name.len()).any(|it| it == name)
        };
        let has_it = others.any(is_named);
        has_it.then(|| {
            let words = name.iter().map(|word| capital(word));
            let meant = words.collect::<Vec<_>>().join(" ");
            let (meant, there) = (shown(&meant, 40), shown(there, 40));
            format!(
                "you named \u{201c}{meant}\u{201d}, and this belongs to \u{201c}{there}\u{201d}"
            )
        })
    }
}

/// Whether the person wants something on or off, as far as a few words can tell.
pub(crate) fn wants_to_switch(told: &Told) -> bool {
    let said = [&told.words, &told.english].into_iter().flatten();
    said.into_iter().any(|text| order::switches(text))
}

/// The names of files in a text.
fn files_in(text: &str) -> Vec<String> {
    let words = text.split_whitespace();
    let words = words.map(|it| it.trim_matches(|c: char| !c.is_alphanumeric()).to_owned());
    words.filter(|it| is_file(it)).collect()
}

fn labels(control: &Control) -> Vec<&str> {
    let more = [&control.row, &control.under];
    let more = more.into_iter().flatten().map(String::as_str);
    [control.name.as_str()].into_iter().chain(more).collect()
}

/// Whether not one word of the name stands there, or sounds like something there. Nobody can tell that of other letters.
fn is_about_another(name: &[String], there: &str) -> bool {
    let words = plain_words(there);
    let is_latin = |word: &String| word.is_ascii();
    let is_alike = |word: &String| {
        let mut words = words.iter();
        words.any(|it| sounds_like(word, it).is_some() || sounds_like(it, word).is_some())
    };
    let is_start = |word: &String| {
        let begins = |it: &String| it.starts_with(word.as_str()) || word.starts_with(it.as_str());
        words
            .iter()
            .any(|it| it.len() > 1 && word.len() > 1 && begins(it))
    };
    !name.is_empty()
        && !words.is_empty()
        && name.iter().chain(&words).all(is_latin)
        && !name.iter().any(|word| is_alike(word) || is_start(word))
}
