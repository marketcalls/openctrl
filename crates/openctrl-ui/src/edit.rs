//! A text being written: caret, selection, unfinished input method text, undo. Knows nothing about windows or drawing.

use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Back,
    Forward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// What a person sees as one character, also if it consists of several.
    Character,
    Word,
    Everything,
}

/// All positions are bytes and never inside a character.
#[derive(Debug, Default)]
pub struct Edit {
    now: Snapshot,
    /// The part that an input method may still change.
    unfinished: Option<Range<usize>>,
    past: Vec<Snapshot>,
    future: Vec<Snapshot>,
    /// The last change was typing, so the next letter belongs to the same undo.
    typing: bool,
}

#[derive(Clone, Debug, Default)]
struct Snapshot {
    text: String,
    /// Where the selection began. Equal to `caret` if nothing is selected.
    anchor: usize,
    caret: usize,
}

/// How often a person can undo.
const PAST: usize = 100;

impl Edit {
    pub fn text(&self) -> &str {
        &self.now.text
    }

    pub fn caret(&self) -> usize {
        self.now.caret
    }

    pub fn selection(&self) -> Range<usize> {
        let (anchor, caret) = (self.now.anchor, self.now.caret);
        anchor.min(caret)..anchor.max(caret)
    }

    pub fn unfinished(&self) -> Option<Range<usize>> {
        self.unfinished.clone()
    }

    /// Puts `new` in place of `range`, or of the unfinished part, or of the selection.
    pub fn insert(&mut self, range: Option<Range<usize>>, new: &str) {
        let new = clean(new);
        let range = self.target(range);
        if self.unfinished.take().is_none() {
            let word_goes_on = !self.text()[..range.start].ends_with(char::is_whitespace)
                || new.starts_with(char::is_whitespace);
            let same_undo = self.typing && word_goes_on && range.is_empty();
            if !same_undo {
                self.remember();
            }
        }
        self.typing = true;
        self.replace(range, &new);
    }

    /// Like `insert`, but the input method may still change it. `selected` counts from the start of `new`.
    pub fn insert_unfinished(
        &mut self,
        range: Option<Range<usize>>,
        new: &str,
        selected: Option<Range<usize>>,
    ) {
        let new = clean(new);
        let range = self.target(range);
        if self.unfinished.is_none() {
            self.remember();
        }
        let start = range.start;
        self.replace(range, &new);
        let end = start + new.len();
        self.unfinished = (start < end).then_some(start..end);
        if let Some(selected) = selected {
            let place = |inside: usize| self.snap((start + inside).min(end)).max(start);
            (self.now.anchor, self.now.caret) = (place(selected.start), place(selected.end));
        }
    }

    /// The input method is done, and its text stays as it is.
    pub fn finish(&mut self) {
        self.unfinished = None;
        self.typing = false;
    }

    /// Deletes the selection, or from the caret on.
    pub fn delete(&mut self, way: Way, by: By) {
        if let Some(unfinished) = self.unfinished.take() {
            // The rest is still unfinished: the input method decides about it.
            let kept = match (way, by) {
                (Way::Back, By::Character) => {
                    self.next(unfinished.end, way, by).max(unfinished.start)
                }
                (Way::Back, _) => unfinished.start,
                (Way::Forward, _) => unfinished.end,
            };
            self.replace(kept..unfinished.end, "");
            self.unfinished = (unfinished.start < kept).then_some(unfinished.start..kept);
            return;
        }
        let mut range = self.selection();
        if range.is_empty() {
            let other = self.next(self.caret(), way, by);
            range = range.start.min(other)..range.end.max(other);
        }
        if !range.is_empty() {
            self.remember();
            self.typing = false;
            self.replace(range, "");
        }
    }

    pub fn go(&mut self, way: Way, by: By, select: bool) {
        let selection = self.selection();
        let to = if !select && !selection.is_empty() && by == By::Character {
            match way {
                Way::Back => selection.start,
                Way::Forward => selection.end,
            }
        } else {
            self.next(self.caret(), way, by)
        };
        self.go_to(to, select);
    }

    pub fn go_to(&mut self, position: usize, select: bool) {
        self.finish();
        self.now.caret = self.snap(position);
        if !select {
            self.now.anchor = self.now.caret;
        }
    }

    pub fn select(&mut self, range: Range<usize>) {
        self.go_to(range.start, false);
        self.go_to(range.end, true);
    }

    /// The word at this position, for a double click.
    pub fn word_at(&self, position: usize) -> Range<usize> {
        let position = position.min(self.text().len());
        let mut words = self.text().split_word_bound_indices();
        let word = words.find(|(start, word)| position < start + word.len());
        let last = || self.text().split_word_bound_indices().next_back();
        let (start, word) = word.or_else(last).unwrap_or_default();
        start..start + word.len()
    }

    pub fn undo(&mut self) {
        self.finish();
        if let Some(before) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.now, before));
        }
    }

    pub fn redo(&mut self) {
        self.finish();
        if let Some(after) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.now, after));
        }
    }

    /// Empties everything, the past too, so that nothing of it can come back.
    pub fn take(&mut self) -> String {
        std::mem::take(self).now.text
    }

    fn target(&self, range: Option<Range<usize>>) -> Range<usize> {
        let range = range.map(|range| {
            let start = self.snap(range.start);
            // The end moves outwards, or half a character would stay.
            let end = range.end.min(self.text().len());
            let mut boundaries = boundaries(self.text());
            start..boundaries.find(|place| *place >= end).unwrap_or(start)
        });
        range
            .or(self.unfinished.clone())
            .unwrap_or(self.selection())
    }

    fn replace(&mut self, range: Range<usize>, new: &str) {
        let end = range.start + new.len();
        self.now.text.replace_range(range, new);
        (self.now.anchor, self.now.caret) = (end, end);
    }

    fn remember(&mut self) {
        self.future.clear();
        if self.past.len() == PAST {
            self.past.remove(0);
        }
        self.past.push(self.now.clone());
    }

    /// The next stop from `position` on.
    fn next(&self, position: usize, way: Way, by: By) -> usize {
        let (before, after) = self.text().split_at(position);
        match (way, by) {
            (Way::Back, By::Everything) => 0,
            (Way::Forward, By::Everything) => self.text().len(),
            (Way::Back, By::Character) => {
                let last = before.grapheme_indices(true).next_back();
                last.map_or(0, |(start, _)| start)
            }
            (Way::Forward, By::Character) => {
                position + after.graphemes(true).next().map_or(0, str::len)
            }
            (Way::Back, By::Word) => {
                let mut words = before.split_word_bound_indices().rev();
                let word = words.find(|(_, word)| is_word(word));
                word.map_or(0, |(start, _)| start)
            }
            (Way::Forward, By::Word) => {
                let mut words = after.split_word_bound_indices();
                let word = words.find(|(_, word)| is_word(word));
                word.map_or(self.text().len(), |(start, word)| {
                    position + start + word.len()
                })
            }
        }
    }

    /// The nearest place before `position` that is not inside a character.
    fn snap(&self, position: usize) -> usize {
        let before = boundaries(self.text()).take_while(|place| *place <= position);
        before.last().unwrap_or(0)
    }
}

fn boundaries(text: &str) -> impl Iterator<Item = usize> {
    let starts = text.grapheme_indices(true).map(|(start, _)| start);
    starts.chain([text.len()])
}

/// Not a space or a mark between words. Emoji and scripts without spaces count as words.
fn is_word(piece: &str) -> bool {
    piece.chars().any(|c| c.is_alphanumeric() || c > '\u{2fff}')
}

/// Lines stay lines. All other control characters go, because nobody can see them.
fn clean(new: &str) -> String {
    let new = new
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', " ");
    new.chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use Way::{Back, Forward};

    fn written(text: &str) -> Edit {
        let mut edit = Edit::default();
        edit.insert(None, text);
        edit
    }

    /// The text with `[` and `]` around the selection, or `|` at the caret.
    fn shown(edit: &Edit) -> String {
        let range = edit.selection();
        let (before, rest) = edit.text().split_at(range.start);
        let (selected, after) = rest.split_at(range.len());
        if selected.is_empty() {
            format!("{before}|{after}")
        } else {
            format!("{before}[{selected}]{after}")
        }
    }

    #[test]
    fn typing_goes_where_the_caret_is() {
        let mut edit = written("open mail");
        edit.go(Back, By::Word, false);
        edit.insert(None, "big ");
        assert_eq!(shown(&edit), "open big |mail");
    }

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut edit = written("open mail");
        edit.go(Back, By::Word, true);
        assert_eq!(shown(&edit), "open [mail]");
        edit.insert(None, "notes");
        assert_eq!(shown(&edit), "open notes|");
    }

    #[test]
    fn moves_by_what_a_person_sees_as_a_character() {
        let mut edit = written("a👍🏽e\u{301}");
        edit.go(Back, By::Character, false);
        assert_eq!(shown(&edit), "a👍🏽|e\u{301}");
        edit.go(Back, By::Character, false);
        assert_eq!(shown(&edit), "a|👍🏽e\u{301}");
        edit.go(Forward, By::Character, true);
        assert_eq!(shown(&edit), "a[👍🏽]e\u{301}");
        // Without selecting, an arrow key first ends the selection on its side.
        edit.go(Back, By::Character, false);
        assert_eq!(shown(&edit), "a|👍🏽e\u{301}");
    }

    #[test]
    fn moves_by_words_over_spaces_and_marks() {
        let mut edit = written("tell Sam: it’s 3.5, thanks");
        let mut stops = Vec::new();
        while edit.caret() > 0 {
            edit.go(Back, By::Word, false);
            stops.push(shown(&edit));
        }
        assert_eq!(
            stops,
            [
                "tell Sam: it’s 3.5, |thanks",
                "tell Sam: it’s |3.5, thanks",
                "tell Sam: |it’s 3.5, thanks",
                "tell |Sam: it’s 3.5, thanks",
                "|tell Sam: it’s 3.5, thanks",
            ]
        );
        edit.go(Forward, By::Word, false);
        assert_eq!(shown(&edit), "tell| Sam: it’s 3.5, thanks");
        edit.go(Forward, By::Everything, true);
        assert_eq!(shown(&edit), "tell[ Sam: it’s 3.5, thanks]");
    }

    #[test]
    fn deletes_a_character_a_word_or_everything_on_one_side() {
        let mut edit = written("open the mail 👍🏽");
        edit.delete(Back, By::Character);
        assert_eq!(shown(&edit), "open the mail |");
        edit.delete(Back, By::Word);
        assert_eq!(shown(&edit), "open the |");
        edit.go(Back, By::Word, false);
        edit.delete(Forward, By::Character);
        assert_eq!(shown(&edit), "open |he ");
        edit.delete(Back, By::Everything);
        assert_eq!(shown(&edit), "|he ");
        edit.delete(Back, By::Character);
        assert_eq!(shown(&edit), "|he ");
    }

    #[test]
    fn deleting_a_selection_takes_only_the_selection() {
        let mut edit = written("open mail");
        edit.select(0..4);
        edit.delete(Back, By::Word);
        assert_eq!(shown(&edit), "| mail");
    }

    #[test]
    fn a_click_or_a_range_from_the_system_never_lands_inside_a_character() {
        let mut edit = written("👍🏽b");
        edit.go_to(3, false);
        assert_eq!(edit.caret(), 0);
        edit.go_to(99, false);
        assert_eq!(edit.caret(), 9);
        edit.insert(Some(2..99), "x");
        assert_eq!(shown(&edit), "x|");
    }

    #[test]
    fn finds_the_word_for_a_double_click() {
        let edit = written("open the mail");
        assert_eq!(edit.word_at(6), 5..8);
        assert_eq!(edit.word_at(13), 9..13);
        assert_eq!(written("").word_at(0), 0..0);
    }

    #[test]
    fn unfinished_text_is_replaced_and_not_added() {
        let mut edit = written("a");
        edit.insert_unfinished(None, "n", None);
        edit.insert_unfinished(None, "ni", None);
        assert_eq!(edit.text(), "ani");
        assert_eq!(edit.unfinished(), Some(1..3));
        edit.insert(None, "你");
        assert_eq!(edit.text(), "a你");
        assert_eq!(edit.unfinished(), None);
        edit.insert(None, "b");
        assert_eq!(shown(&edit), "a你b|");
    }

    #[test]
    fn an_input_method_can_select_a_part_of_its_text() {
        let mut edit = written("a");
        edit.insert_unfinished(None, "nihao", Some(0..2));
        assert_eq!(shown(&edit), "a[ni]hao");
        edit.insert(None, "你好");
        assert_eq!(shown(&edit), "a你好|");
    }

    #[test]
    fn backspace_shortens_unfinished_text_and_then_ends_it() {
        let mut edit = written("a");
        edit.insert_unfinished(None, "´x", None);
        edit.delete(Back, By::Character);
        assert_eq!((edit.text(), edit.unfinished()), ("a´", Some(1..3)));
        edit.delete(Back, By::Character);
        assert_eq!((edit.text(), edit.unfinished()), ("a", None));
    }

    #[test]
    fn finished_text_stays() {
        let mut edit = written("a");
        edit.insert_unfinished(None, "´", None);
        edit.finish();
        edit.insert(None, "b");
        assert_eq!(shown(&edit), "a´b|");
    }

    #[test]
    fn pasted_lines_stay_lines_and_other_control_characters_go() {
        let edit = written("one\r\ntwo\rthree\tfour\u{0}\u{1b}");
        assert_eq!(edit.text(), "one\ntwo\nthree four");
    }

    #[test]
    fn undo_goes_back_word_by_word_and_redo_forward() {
        let mut edit = Edit::default();
        for letter in "open mail".chars() {
            edit.insert(None, letter.encode_utf8(&mut [0; 4]));
        }
        edit.delete(Back, By::Everything);
        edit.undo();
        assert_eq!(shown(&edit), "open mail|");
        edit.undo();
        assert_eq!(shown(&edit), "open |");
        edit.undo();
        assert_eq!(shown(&edit), "|");
        edit.undo();
        assert_eq!(shown(&edit), "|");
        edit.redo();
        edit.redo();
        assert_eq!(shown(&edit), "open mail|");
        edit.insert(None, "s");
        edit.redo();
        assert_eq!(shown(&edit), "open mails|");
    }

    #[test]
    fn nothing_comes_back_after_it_was_taken() {
        let mut edit = written("a secret");
        assert_eq!(edit.take(), "a secret");
        assert_eq!(edit.text(), "");
        edit.undo();
        assert_eq!(edit.text(), "");
    }

    /// Any order of keys: no crash, and never a position inside a character.
    #[test]
    fn survives_any_order_of_keys() {
        let mut number: u64 = 0x2026_1228;
        let mut edit = Edit::default();
        for _ in 0..100_000 {
            number ^= number << 13;
            number ^= number >> 7;
            number ^= number << 17;
            let place = (number >> 32) as usize % 30;
            let way = if number & 16 == 0 { Back } else { Forward };
            let by = [By::Character, By::Word, By::Everything][place % 3];
            match number % 11 {
                0..=2 => edit.insert(None, ["a", " ", "👍🏽", "é", "\n", "你好"][place % 6]),
                3 => edit.insert(Some(place..place + 3), "x"),
                4 => edit.insert_unfinished(None, "ni", Some(0..place)),
                5 => edit.finish(),
                6 => edit.delete(way, by),
                7 => edit.go(way, by, number & 32 == 0),
                8 => edit.go_to(place, number & 32 == 0),
                9 => edit.undo(),
                _ => edit.redo(),
            }
            let range = edit.selection();
            assert!(edit.text().is_char_boundary(range.start));
            assert!(edit.text().is_char_boundary(range.end));
            if let Some(range) = edit.unfinished() {
                assert!(edit.text().get(range).is_some());
            }
            edit.word_at(place);
        }
    }
}
