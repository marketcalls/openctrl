//! Decides how large a text becomes, and on how many slides it goes: the usual size, then a few sizes smaller, and then a second
//! slide.

use openctrl_core::slides::look::STEPS_TO_KEEP_WORDS;
use openctrl_core::slides::{Form, Setting, Size, Slide};
use std::ops::{Range, RangeInclusive};

/// So small that the longest text that the core allows still fits. Nobody gets to see it with words that a person would write.
const SMALLEST: i32 = -14;

/// How something can become smaller.
pub struct Ways {
    /// At most so many steps, before it goes onto a second slide.
    pub steps: i32,
    /// The ways to set it at these sizes, the best one first. The last one needs the least room.
    pub at: fn(&[i32]) -> Vec<Setting>,
}

/// For what has nothing but its size to change.
pub fn by_size(steps: &[i32]) -> Vec<Setting> {
    in_form(steps, Form::Usual)
}

/// The last of these sizes once more, and with less room around its parts.
pub fn tight(steps: &[i32]) -> Vec<Setting> {
    in_form(steps.last().map_or(&[], std::slice::from_ref), Form::Tight)
}

pub fn in_form(steps: &[i32], form: Form) -> Vec<Setting> {
    let set = |step: &i32| Setting { step: *step, form };
    steps.iter().map(set).collect()
}

/// Whether something fits into the room that it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    No,
    /// But a word is so long that it goes on in the next line.
    TearsWords,
    Well,
}

impl Fit {
    pub fn of(fits: bool, keeps_words: bool) -> Fit {
        match (fits, keeps_words) {
            (false, _) => Fit::No,
            (true, false) => Fit::TearsWords,
            (true, true) => Fit::Well,
        }
    }
}

/// The parts of a slide with `many` things, such as points. One that came from a longer slide is set as it was found then, as long as it
/// has room like that.
pub fn parts_of(
    slide: &Slide,
    many: usize,
    ways: &Ways,
    fits: impl Fn(Range<usize>, Setting) -> Fit,
) -> Vec<(Range<usize>, Setting)> {
    let taken = slide.taken.as_ref().and_then(|it| it.text);
    match taken.filter(|setting| fits(0..many, *setting) > Fit::No) {
        Some(setting) => vec![(0..many, setting)],
        None => divide(many, slide.text_size, ways, fits),
    }
}

/// Divides `many` things in their order among as few slides as they need. Each part is as large as it can be and as long as the others.
/// `fits` says whether a part has room on one slide.
///
/// "Larger" means larger than it would be without that word, or nobody would see a difference on a slide that is full. So it can need
/// one slide more.
fn divide(
    many: usize,
    wish: Size,
    ways: &Ways,
    fits: impl Fn(Range<usize>, Setting) -> Fit,
) -> Vec<(Range<usize>, Setting)> {
    let usual = at_sizes(many, ways, -ways.steps..=0, -STEPS_TO_KEEP_WORDS, &fits);
    let now = usual.iter().map(|(_, setting)| setting.step).min();
    match wish.steps() + now.unwrap_or(0) {
        _ if wish == Size::Normal => usual,
        step => at_sizes(many, ways, step..=step, step, &fits),
    }
}

/// Only a word that is torn otherwise brings it below `steps`, and never below `for_words`.
fn at_sizes(
    many: usize,
    ways: &Ways,
    steps: RangeInclusive<i32>,
    for_words: i32,
    fits: &impl Fn(Range<usize>, Setting) -> Fit,
) -> Vec<(Range<usize>, Setting)> {
    let smallest = *steps.start();
    let settings = |steps: &mut dyn Iterator<Item = i32>| (ways.at)(&steps.collect::<Vec<i32>>());
    let usual = settings(&mut steps.rev());
    let smaller = settings(&mut (for_words..smallest).rev());
    let best = |parts: &[Range<usize>]| -> Option<Setting> {
        let find = |settings: &[Setting], enough: Fit| {
            let all = |it: &&Setting| parts.iter().all(|part| fits(part.clone(), **it) >= enough);
            settings.iter().find(all).copied()
        };
        find(&usual, Fit::Well).or_else(|| {
            let torn = find(&usual, Fit::TearsWords)?;
            find(&smaller, Fit::Well).or(Some(torn))
        })
    };
    let whole = 0..many;
    if let Some(setting) = best(std::slice::from_ref(&whole)) {
        return vec![(whole, setting)];
    }
    let Some(tightest) = usual.last().copied() else {
        return Vec::new();
    };
    let parts = as_few(many, |part| fits(part, tightest) > Fit::No);
    let even = evenly(many, parts.len());
    if let Some(setting) = best(&even) {
        return even.into_iter().map(|part| (part, setting)).collect();
    }
    // One thing alone can be too long, and nothing of it may be lost. So it becomes as small as it has to.
    let smaller: Vec<i32> = (SMALLEST..smallest).rev().collect();
    let smaller: Vec<Setting> = smaller
        .iter()
        .filter_map(|it| (ways.at)(&[*it]).pop())
        .collect();
    let set = |part: Range<usize>| {
        let mut all = [tightest].into_iter().chain(smaller.iter().copied());
        let last = smaller.last().copied().unwrap_or(tightest);
        let setting = all.find(|it| fits(part.clone(), *it) > Fit::No);
        (part, setting.unwrap_or(last))
    };
    parts.into_iter().map(set).collect()
}

/// Puts as many into each part as fit, and at least one.
fn as_few(many: usize, fits: impl Fn(Range<usize>) -> bool) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut begin = 0;
    while begin < many {
        let mut end = begin + 1;
        while end < many && fits(begin..end + 1) {
            end += 1;
        }
        parts.push(begin..end);
        begin = end;
    }
    if parts.is_empty() {
        parts.push(0..0);
    }
    parts
}

/// So that no single point is left for the last slide.
fn evenly(many: usize, parts: usize) -> Vec<Range<usize>> {
    let (each, more) = (many / parts.max(1), many % parts.max(1));
    let mut begin = 0;
    (0..parts)
        .map(|nth| {
            let end = begin + each + usize::from(nth < more);
            let part = begin..end;
            begin = end;
            part
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAYS: Ways = Ways {
        steps: 2,
        at: by_size,
    };

    /// Things of these heights in a room of 100. A step makes them a tenth smaller or larger.
    fn divided(heights: &[f32], wish: Size) -> Vec<(Range<usize>, i32)> {
        let fits = |part: Range<usize>, setting: Setting| {
            let height: f32 = heights[part].iter().sum();
            Fit::of(height * (1.0 + 0.1 * setting.step as f32) <= 100.0, true)
        };
        let parts = divide(heights.len(), wish, &WAYS, fits);
        let parts = parts.into_iter();
        parts.map(|(part, setting)| (part, setting.step)).collect()
    }

    #[test]
    fn it_becomes_smaller_first_and_then_goes_onto_a_second_slide() {
        let normal = |heights: &[f32]| divided(heights, Size::Normal);
        assert_eq!(normal(&[50.0, 50.0]), [(0..2, 0)]);
        assert_eq!(normal(&[55.0, 55.0]), [(0..2, -1)]);
        assert_eq!(normal(&[60.0, 60.0]), [(0..2, -2)]);
        // On two slides there is room for the usual size again.
        assert_eq!(normal(&[40.0; 4]), [(0..2, 0), (2..4, 0)]);
        // No slide with a single point at the end.
        assert_eq!(normal(&[30.0; 5]), [(0..3, 0), (3..5, 0)]);
        // Where the halves do not fit, each slide gets what has room.
        assert_eq!(normal(&[5.0, 5.0, 100.0, 40.0]), [(0..3, -2), (3..4, -2)]);
    }

    #[test]
    fn one_thing_that_is_too_long_becomes_as_small_as_it_has_to() {
        assert_eq!(divided(&[190.0], Size::Normal), [(0..1, -5)]);
        assert_eq!(
            divided(&[20.0, 190.0, 20.0], Size::Normal),
            [(0..1, -2), (1..2, -5), (2..3, -2)]
        );
        assert_eq!(divided(&[], Size::Normal), [(0..0, 0)]);
    }

    #[test]
    fn larger_is_always_larger_than_without_the_word() {
        assert_eq!(divided(&[80.0], Size::Larger), [(0..1, 1)]);
        // Full at two sizes smaller, so one size smaller needs a second slide.
        assert_eq!(
            divided(&[60.0, 60.0], Size::Larger),
            [(0..1, -1), (1..2, -1)]
        );
        assert_eq!(divided(&[55.0, 55.0], Size::Smaller), [(0..2, -2)]);
        assert_eq!(divided(&[50.0], Size::Smaller), [(0..1, -1)]);
    }

    #[test]
    fn words_stay_in_one_piece_if_a_smaller_size_can_do_it() {
        let torn_until = |step: i32| {
            let fits = move |_, setting: Setting| Fit::of(true, setting.step <= step);
            divide(1, Size::Normal, &WAYS, fits)[0].1.step
        };
        assert_eq!(torn_until(-1), -1);
        // For a word it can be smaller than for a long text.
        assert_eq!(torn_until(-4), -4);
        // No size that one can read well helps, so at least it is large.
        assert_eq!(torn_until(-5), 0);
    }

    #[test]
    fn a_long_word_makes_no_long_text_smaller_than_usual() {
        // Two halves that only fit alone, and words that are whole at three steps smaller. At that size both would have room together.
        let fits = |part: Range<usize>, setting: Setting| {
            let height = 70.0 * part.len() as f32 * (1.0 + 0.1 * setting.step as f32);
            Fit::of(height <= 100.0, setting.step <= -3)
        };
        let parts = divide(2, Size::Normal, &WAYS, fits);
        let parts: Vec<_> = parts
            .iter()
            .map(|(part, it)| (part.len(), it.step))
            .collect();
        assert_eq!(parts, [(1, -3), (1, -3)]);
        // Whoever wants it larger gets it larger, also with such a word.
        let torn = |_, setting: Setting| Fit::of(true, setting.step <= -3);
        assert_eq!(divide(1, Size::Larger, &WAYS, torn)[0].1.step, -2);
    }
}
