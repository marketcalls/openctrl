//! What can be read in a picture, for whoever looks for it later or passes it on. What a mark hides is never in it.

use super::{Sheet, Thing, ThingKind, only};
use crate::draw::layout;
use crate::editor::{around_all, box_of, corners, turned};
use crate::mark::{Kind, Mark};
use openctrl_core::editor::{Area, Symbol};
use std::collections::HashSet;
use std::sync::Arc;

impl Sheet {
    /// What can be named, without what a mark hides.
    pub fn readable(&self) -> Vec<Thing> {
        self.sorted().1
    }

    /// The hidden things, and those that can be seen. What stands on a part is hidden only by a mark that lies above it.
    fn sorted(&self) -> (Vec<Thing>, Vec<Thing>) {
        let (mut hidden, mut readable) = (Vec::new(), Vec::new());
        let mut sort = |things: &[Thing], above: &[Arc<Mark>]| {
            let is_hidden = hidden_by(above);
            let some = |which: bool| only(things, |it| (is_hidden(it) == which).then_some(it.area));
            hidden.extend(some(true));
            readable.extend(some(false));
        };
        sort(&self.things, &self.marks);
        for (at, mark) in self.marks.iter().enumerate() {
            sort(&self.on_part(mark), &self.marks[at + 1..]);
        }
        (hidden, readable)
    }

    /// All words of the finished picture, line by line: those of the screen, and those that the person wrote on it.
    pub fn words(&self) -> String {
        let mut words = in_words(&self.sorted().1);
        for mark in self.marks.iter().skip(self.above_all_covers()) {
            if matches!(mark.kind, Kind::Text { .. } | Kind::Bubble { .. }) {
                add(&mut words, '\n', &mark.style.words);
            }
        }
        if let Some(caption) = &self.whole.caption {
            add(&mut words, '\n', &caption.words);
        }
        words
    }

    /// The place of the first mark above everything that hides something. What lies below a cover is hidden, and only the fonts could
    /// tell where exactly a text ends.
    pub(crate) fn above_all_covers(&self) -> usize {
        let highest = self.marks.iter().rposition(|mark| !mark.hides().is_empty());
        highest.map_or(0, |it| it + 1)
    }

    /// Where something is hidden, in the finished picture. Whoever reads that leaves these places out, because a blur can let words
    /// through that the person does not want to have read.
    pub fn hidden_places(&self) -> Vec<Area> {
        let layout = layout(self);
        let of_one = |mark: &Arc<Mark>| {
            let areas = mark.hides();
            let center = around_all(&areas).center();
            let seen = |corner| layout.from_sheet(turned(corner, center, mark.turned));
            let areas = areas.iter().map(|it| box_of(&corners(it, 0.0).map(seen)));
            areas.collect::<Vec<_>>()
        };
        self.marks.iter().flat_map(of_one).collect()
    }

    /// Of the window, or nothing if it has a word in it that is hidden in the picture. Who hides a name does not want it in the
    /// title below the picture either.
    pub fn title(&self) -> &str {
        let (hidden, readable) = self.sorted();
        let readable = words_of(&readable);
        let hidden: HashSet<_> = &words_of(&hidden) - &readable;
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

/// Whether one of these marks hides a thing.
pub(crate) fn hidden_by(marks: &[Arc<Mark>]) -> impl Fn(&Thing) -> bool + use<> {
    let hidden: Vec<Area> = marks.iter().flat_map(|mark| mark.hides()).collect();
    move |thing| {
        let mut shared = hidden
            .iter()
            .filter_map(|area| area.shared_with(&thing.area));
        // The lines of a text lie close together, so a hair of a neighbor does not count.
        shared.any(|it| it.width >= 1.0 && it.height > 0.25 * thing.area.height)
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

fn words_of(things: &[Thing]) -> HashSet<String> {
    things.iter().flat_map(|it| split(&it.name)).collect()
}

/// One letter alone says nothing.
fn split(text: &str) -> impl Iterator<Item = String> {
    let words = text.split(|c: char| c.is_whitespace() || c.is_ascii_punctuation());
    words
        .filter(|word| word.chars().nth(1).is_some())
        .map(str::to_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::samples::{area, at, mark, paper, styled};
    use crate::sheet::{About, Border, Caption, Whole};
    use openctrl_core::editor::Color;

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
                unread: None,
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
    fn what_is_hidden_has_its_place_in_the_finished_picture() {
        let mut sheet = mail();
        sheet.scale = 2.0;
        let place = area(50.0, 20.0, 40.0, 10.0);
        let mut cover = mark(1, Kind::Hide(vec![place]));
        sheet.marks = vec![Arc::new(cover.clone())];
        assert_eq!(sheet.hidden_places(), [place]);
        sheet.whole.border = Some(Border {
            color: Color::WHITE,
            width: 5.0,
        });
        cover.turned = 90.0;
        sheet.marks.push(Arc::new(cover));
        let [straight, upright] = sheet.hidden_places()[..] else {
            panic!("two covers");
        };
        assert_eq!(straight, area(60.0, 30.0, 40.0, 10.0));
        assert!((upright.width - 10.0).abs() < 0.1 && (upright.height - 40.0).abs() < 0.1);
        assert!((upright.center().x - straight.center().x).abs() < 0.1);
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
