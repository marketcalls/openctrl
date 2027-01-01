//! What can be read in a picture, for whoever looks for it later or passes it on. What a mark hides is never in it.

use super::{Sheet, Thing, ThingKind};
use crate::mark::{Kind, Mark};
use openctrl_core::editor::{Area, Symbol};
use std::collections::HashSet;

impl Sheet {
    /// What can be named, without what a mark hides.
    pub fn readable(&self) -> Vec<Thing> {
        let (_, readable): (Vec<_>, Vec<_>) = self.sorted();
        readable.into_iter().cloned().collect()
    }

    /// The hidden things, and those that can be seen.
    fn sorted(&self) -> (Vec<&Thing>, Vec<&Thing>) {
        let hidden: Vec<Area> = self.marks.iter().flat_map(|mark| hides(mark)).collect();
        // The lines of a text lie close together, so a hair of a neighbor does not count.
        let is_hidden = |thing: &&Thing| {
            let shared = hidden
                .iter()
                .filter_map(|area| area.shared_with(&thing.area));
            shared
                .into_iter()
                .any(|it| it.width >= 1.0 && it.height > 0.25 * thing.area.height)
        };
        self.things.iter().partition(is_hidden)
    }

    /// All words of the finished picture, line by line: those of the screen, and those that the person wrote on it.
    pub fn words(&self) -> String {
        let mut words = in_words(self.sorted().1);
        // What lies below a cover is hidden, and only the fonts could tell where exactly a text ends.
        let on_top = self.marks.iter().rposition(|mark| !hides(mark).is_empty());
        for mark in self.marks.iter().skip(on_top.map_or(0, |it| it + 1)) {
            if matches!(mark.kind, Kind::Text { .. } | Kind::Bubble { .. }) {
                add(&mut words, '\n', &mark.style.words);
            }
        }
        if let Some(caption) = &self.whole.caption {
            add(&mut words, '\n', &caption.words);
        }
        words
    }

    /// Of the window, or nothing if it has a word in it that is hidden in the picture. Who hides a name does not want it in the
    /// title below the picture either.
    pub fn title(&self) -> &str {
        let (hidden, readable) = self.sorted();
        let readable = words_of(readable);
        let hidden: HashSet<_> = &words_of(hidden) - &readable;
        let title = &self.about.title;
        match split(title).any(|word| hidden.contains(&word)) {
            true => "",
            false => title,
        }
    }

    /// The names of the pictures of the person that are symbols here. Their pixels are not in the sheet.
    pub fn own_symbols(&self) -> Vec<&str> {
        let mut names = Vec::new();
        for mark in &self.marks {
            if let Symbol::Own(name) = &mark.style.symbol
                && !names.contains(&name.as_str())
            {
                names.push(name);
            }
        }
        names
    }
}

/// As somebody would write them down: the words of a line beside each other, and everything else below.
pub fn in_words<'a>(things: impl IntoIterator<Item = &'a Thing>) -> String {
    let mut words = String::new();
    for thing in things {
        let goes_on = matches!(thing.kind, ThingKind::Word { first: false });
        add(&mut words, if goes_on { ' ' } else { '\n' }, &thing.name);
    }
    words
}

fn add(words: &mut String, between: char, more: &str) {
    if more.trim().is_empty() {
        return;
    }
    if !words.is_empty() {
        words.push(between);
    }
    words.push_str(more);
}

fn words_of(things: Vec<&Thing>) -> HashSet<String> {
    things.into_iter().flat_map(|it| split(&it.name)).collect()
}

/// One letter alone says nothing.
fn split(text: &str) -> impl Iterator<Item = String> {
    let words = text.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    words
        .filter(|word| word.chars().nth(1).is_some())
        .map(str::to_lowercase)
}

/// The places that nobody may see any more because of this mark.
fn hides(mark: &Mark) -> Vec<Area> {
    match &mark.kind {
        Kind::Hide(areas) => areas.clone(),
        Kind::Simplify { words, pictures } => [&words[..], pictures].concat(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::samples::{area, at, mark, paper, styled};
    use crate::sheet::{About, Caption, Whole};
    use openctrl_core::editor::Color;
    use std::sync::Arc;

    fn thing(name: &str, kind: ThingKind, x: f32, y: f32) -> Thing {
        Thing {
            name: name.into(),
            kind,
            area: area(x, y, 40.0, 10.0),
        }
    }

    fn mail() -> Sheet {
        let word = |first| ThingKind::Word { first };
        Sheet {
            ground: Arc::new(paper(200, 100, Color::WHITE)),
            scale: 1.0,
            things: Arc::new([
                thing("Reply", ThingKind::Control, 0.0, 0.0),
                thing("Dear", word(true), 0.0, 20.0),
                thing("Mara", word(false), 50.0, 20.0),
                thing("The", word(true), 0.0, 40.0),
                thing("cabin", word(false), 50.0, 40.0),
            ]),
            marks: Vec::new(),
            whole: Whole::default(),
            about: Arc::new(About {
                app: "Mail".into(),
                title: "To Mara: the cabin".into(),
                taken: [2027, 1, 1, 10, 42, 7],
            }),
        }
    }

    fn text(id: u32, words: &str) -> Arc<Mark> {
        let kind = Kind::Text {
            at: at(5.0, 60.0),
            width: None,
        };
        Arc::new(styled(id, kind, |style| style.words = words.into()))
    }

    #[test]
    fn the_words_stand_as_they_do_in_the_picture() {
        let mut sheet = mail();
        assert_eq!(sheet.words(), "Reply\nDear Mara\nThe cabin");
        assert_eq!(sheet.title(), "To Mara: the cabin");
        sheet.marks = vec![text(1, "Here it is"), text(2, " ")];
        sheet.whole.caption = Some(Caption {
            words: "In June".into(),
            ..Caption::default()
        });
        assert!(sheet.words().ends_with("The cabin\nHere it is\nIn June"));
    }

    #[test]
    fn what_is_hidden_is_in_no_words_and_in_no_title() {
        let covers = |x| [area(x, 18.0, 44.0, 14.0)];
        let simple = Kind::Simplify {
            words: covers(48.0).into(),
            pictures: [].into(),
        };
        for kind in [Kind::Hide(covers(48.0).into()), simple] {
            let mut sheet = mail();
            sheet.marks = vec![
                text(1, "For Mara"),
                Arc::new(mark(2, kind)),
                text(3, "See you"),
            ];
            assert_eq!(sheet.words(), "Reply\nDear\nThe cabin\nSee you");
            assert_eq!(sheet.title(), "");
        }
        // "Dear" is not in the title.
        let mut sheet = mail();
        sheet.marks = vec![Arc::new(mark(1, Kind::Hide(covers(0.0).into())))];
        assert_eq!(sheet.title(), "To Mara: the cabin");
    }

    #[test]
    fn each_own_symbol_is_named_once() {
        let mut sheet = mail();
        let own = |id, name: &str| {
            let symbol = Symbol::Own(name.into());
            Arc::new(styled(
                id,
                Kind::Symbol(area(1.0, 1.0, 9.0, 9.0)),
                |style| style.symbol = symbol,
            ))
        };
        sheet.marks = vec![
            own(1, "Our sign"),
            text(2, "x"),
            own(3, "Star"),
            own(4, "Our sign"),
        ];
        assert_eq!(sheet.own_symbols(), ["Our sign", "Star"]);
    }
}
