//! The name of the presentation at the bottom of a slide. It is small already, so it rather ends early than that nobody can read it.

use super::{Words, is_at_most, set};
use crate::measure::Measure;
use crate::role::Role;
use crate::script::Script;
use openctrl_core::slides::look::STEPS_TO_FIT;

/// On one line of this width. Nothing if there is no name, or not even its first word has room.
pub(super) fn name(measure: &Measure, name: &str, width: f32) -> Option<Words> {
    let at = |text: &str, step: i32| {
        let words = set(measure, Role::Name, &[text.to_owned()], step, width);
        let is_on_one_line = is_at_most(words.height, words.letters.line) && words.keeps_words;
        is_on_one_line.then_some(words)
    };
    if name.is_empty() {
        return None;
    }
    let whole = (-STEPS_TO_FIT..=0).rev().find_map(|step| at(name, step));
    whole.or_else(|| {
        let cut = |end: usize| at(&format!("{}…", &name[..end]), -STEPS_TO_FIT);
        ends(name).into_iter().rev().find_map(cut)
    })
}

/// Where it can end: behind every word, without the marks there, and behind every sign of a script that has no blanks.
fn ends(name: &str) -> Vec<usize> {
    let letters = || name.char_indices();
    let two = letters().zip(letters().skip(1));
    let can_end = |((_, last), (_, next)): &((usize, char), (usize, char))| {
        let has_no_blanks = Script::of(*last).is_some_and(Script::has_no_blanks);
        !is_mark(*last) && (is_mark(*next) || has_no_blanks)
    };
    two.filter(can_end).map(|(_, (end, _))| end).collect()
}

/// A word ends there. Not at the sign in the middle of "don't".
fn is_mark(letter: char) -> bool {
    let is_sign = letter.is_ascii_punctuation() && !"'%".contains(letter);
    letter.is_whitespace() || is_sign || "–—、。，".contains(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_ends_behind_a_word_and_without_its_marks() {
        let cut = |name: &str| -> Vec<String> {
            ends(name)
                .into_iter()
                .map(|end| name[..end].to_owned())
                .collect()
        };
        assert_eq!(cut("Wells, rivers – and"), ["Wells", "Wells, rivers"]);
        assert_eq!(cut("हर गाँव का पानी"), ["हर", "हर गाँव", "हर गाँव का"]);
        assert_eq!(cut("நீர் 40% நல்லது"), ["நீர்", "நீர் 40%"]);
        assert_eq!(cut("水、川と"), ["水", "水、川"]);
        assert_eq!(cut("Water"), Vec::<String>::new());
    }
}
