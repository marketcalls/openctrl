//! What the app has to know about the window to understand a sentence, and all that anybody else may hear of the picture.

use crate::photo::PhotoWindow;
use openctrl_core::editor::Seen;
use openctrl_picture::{Thing, ThingKind};

impl PhotoWindow {
    /// For `openctrl_core::editor::understand`, as it is at this moment.
    pub fn seen(&self) -> Seen {
        let styles = self.work.own_styles().iter();
        Seen {
            marks: self.work.sheet().marks.len(),
            is_chosen: !self.work.chosen().is_empty(),
            has_part: !self.work.chosen_part().is_empty(),
            tool: self.work.tool(),
            numbers: self.asked.as_ref().map_or(0, |asked| asked.places.len()),
            styles: styles.map(|style| style.name.clone()).collect(),
        }
    }

    /// What can be named in the picture, without what a mark hides. Nothing else may go to an AI, into the library or anywhere else.
    pub fn readable(&self) -> Vec<Thing> {
        self.work.readable()
    }

    /// The words that can be read in the chosen part, or in all of the picture.
    pub fn words(&self) -> String {
        let mut things = self.work.readable();
        if let Some(part) = self.chosen_area() {
            things.retain(|thing| part.has(thing.area.center()));
        }
        in_words(&things)
    }

    /// "Text Click here", in the order of their numbers. This is for others, too, so nobody reads in it what a mark hides.
    pub fn marks_in_words(&self) -> Vec<String> {
        let marks = self.work.readable_list().into_iter();
        let in_words = marks.map(|mark| format!("{} {}", mark.tool.name(), mark.name));
        in_words.map(|words| words.trim_end().to_owned()).collect()
    }
}

/// As somebody would write them down: the words of a line beside each other, and everything else below.
pub fn in_words(things: &[Thing]) -> String {
    let mut words = String::new();
    for thing in things {
        let goes_on = matches!(thing.kind, ThingKind::Word { first: false });
        if !words.is_empty() {
            words.push(if goes_on { ' ' } else { '\n' });
        }
        words.push_str(&thing.name);
    }
    words
}
