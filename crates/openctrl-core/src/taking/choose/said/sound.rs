//! What somebody says who wants no picture at all: "only sound", "just my voice", "without a picture".
//!
//! Which words name a sound is known where a recording begins, so the same sentence means the same with the bar and without it. Here it
//! can also mean the switches that are on already, and not every sentence begins the recording.

use super::video::what_it_becomes;
use super::{Kind, Order, is_a_thing};
use crate::film::{self, Source, records_sounds_alone, sounds_alone};

const ONLY_SOUND: Order = Order::Kind(Kind::OnlySound);

/// "Only" has to be among the words, and "my" and "the" not.
pub(super) fn alone(words: &[&str]) -> Option<Vec<Order>> {
    let (sounds, begins) = named(words).or_else(|| {
        let rest = without_no_picture(words)?;
        let only = [&["only"], rest].concat();
        // "Without a picture" and "record without a picture" name none.
        let any = [rest, &["only", "sound"]].concat();
        named(rest).or_else(|| named(&only)).or_else(|| named(&any))
    })?;
    let mut all = vec![ONLY_SOUND];
    if !sounds.is_empty() {
        let switch = |source| Order::With(source, Some(sounds.contains(&source)));
        all.extend([Source::Voice, Source::Computer].map(switch));
    }
    if begins {
        all.push(Order::Take);
    }
    Some(all)
}

/// The sounds by their names, and whether the recording begins now. Without a name it is whatever is on.
fn named(words: &[&str]) -> Option<(Vec<Source>, bool)> {
    let words = match words {
        ["i", "only", "want" | "need", rest @ ..] => [&["only"], rest].concat(),
        ["i", "want" | "need", rest @ ..] | ["take", rest @ ..] => rest.to_vec(),
        ["only", "record", rest @ ..] => [&["record", "only"], rest].concat(),
        words => words.to_vec(),
    };
    let begins = records_sounds_alone(&words).map(|sounds| (sounds, true));
    begins.or_else(|| Some((sounds_alone(what_it_becomes(&words))?, false)))
}

/// The other words, if it begins or ends with "no picture". Alone, that means to leave, and only "without a picture" means a sound.
fn without_no_picture<'a, 'b>(words: &'b [&'a str]) -> Option<&'b [&'a str]> {
    if words.first() != Some(&"without") && says_no_picture(words) {
        return None;
    }
    [2, 3].into_iter().find_map(|count| {
        let (first, behind) = words.split_at_checked(count)?;
        let (before, last) = words.split_at(words.len() - count);
        match (says_no_picture(first), says_no_picture(last)) {
            (true, _) => Some(behind.strip_prefix(&["but"]).unwrap_or(behind)),
            (_, true) => Some(before),
            _ => None,
        }
    })
}

/// All of these words, and no other.
pub(super) fn says_no_picture(words: &[&str]) -> bool {
    let thing = match words {
        ["no" | "not" | "without", "a" | "any", thing] => thing,
        ["no" | "not" | "without", thing] => thing,
        _ => return false,
    };
    matches!(*thing, "picture" | "video" | "screen")
}

pub(super) fn is_alone(all: &[Order]) -> bool {
    all.contains(&ONLY_SOUND)
}

/// "Only" says much about a sound, and nothing about a window, which is never called "only browser".
pub(super) fn is_meant_by_only(all: &[Order]) -> bool {
    let is_off = |source| all.contains(&Order::With(source, Some(false)));
    let is_in_a_name = |order: &Order| matches!(order, Order::Named(name) if name.contains("only"));
    let says_sound = is_off(Source::Voice) || is_off(Source::Computer);
    is_alone(all) || says_sound && !all.iter().any(is_in_a_name)
}

/// "Just" is often only a small word. So it begins what the same sentence begins without the bar, and nothing that is less clear: "just
/// record the computer" can mean its screen.
pub(super) fn is_clear(words: &[&str], all: &[Order]) -> bool {
    let begins = || film::read(&words.join(" ")).is_some_and(|it| it.what == film::What::OnlySound);
    !words.contains(&"just") || !all.contains(&Order::Take) || begins()
}

/// "Window one, only my voice" is a picture of the window with only this sound, as behind "record".
pub(super) fn belongs_to_its_picture(all: &mut Vec<Order>) {
    let mut pairs = all.iter().zip(all.iter().skip(1));
    let names_sounds = pairs.any(|(first, next)| {
        let is_sound = matches!(next, Order::With(Source::Voice | Source::Computer, _));
        *first == ONLY_SOUND && is_sound
    });
    let is_seen = |order: &Order| match order {
        Order::With(Source::Camera, on) | Order::Pointer(on) => *on == Some(true),
        order => is_a_thing(order) && *order != ONLY_SOUND,
    };
    if names_sounds && all.iter().any(is_seen) {
        all.retain(|order| *order != ONLY_SOUND);
    }
}
