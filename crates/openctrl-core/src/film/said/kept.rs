//! What somebody wants with a video that has just been recorded, before they have opened it. openctrl has spoken of nothing else since then,
//! so "it" is this video, and "cut" and "delete" are about it also without that word.
//!
//! Most of it the library and the window for cutting know. Here stands only which of their sentences count although neither of them is open.

use super::{Said, Seen, during, understand};
use crate::album::{self, Does, Kind, Search, Which};
use crate::command::bare;
use crate::editor::{self, At};
use crate::film::{During, Format, Order, Size, Stretch, Use};
use crate::indian;
use crate::short::short;
use crate::spoken::plain_words;

#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    ThrowAway,
    /// To look at it, and to cut it.
    Open,
    Use(Use),
    /// To somebody, or into the app from before. Who gets it, and what has to be done before, stand in the sentence.
    Send,
    /// Something that the library does with one that is not open.
    InLibrary(Does),
    /// An order that only the window for cutting can carry out.
    InItsWindow,
    /// Nothing was changed on it yet, so nothing can be taken back.
    Undo,
}

const IT: &[&str] = &["it", "this", "that", "video", "recording", "film", "clip"];
const NAMES: &[&str] = &["video", "recording", "film", "clip"];

/// Nothing if it is about something else.
pub fn wanted(text: &str) -> Option<Wanted> {
    if text.trim().is_empty() || short(text).is_some() {
        return None;
    }
    if during(text) == Some(During::ThrowAway) {
        return Some(Wanted::ThrowAway);
    }
    let orders = match understand(text, &Seen::default()) {
        Said::Orders(orders) => orders,
        said => {
            let asks =
                said == Said::ForTheAi && names(text, NAMES) || hides_something_of_theirs(text);
            return without_order(text).or_else(|| asks.then_some(Wanted::InItsWindow));
        }
    };
    if let [Order::Use(used)] = &orders[..] {
        return (*used != Use::Close).then(|| Wanted::Use(used.clone()));
    }
    // "Delete it" and "हटाओ" cut something out only where it can be seen what.
    without_order(text).or_else(|| in_its_window(text, &orders))
}

/// The same in one sentence with the end of the recording. Then "hide the sidebar" is about the video as well, which alone could be for the
/// app in front.
pub fn wanted_with_its_end(text: &str) -> Option<Wanted> {
    let hides = || {
        let said = understand(text, &Seen::default());
        let hides = |order: &Order| matches!(order, Order::Hide(..));
        matches!(said, Said::Orders(orders) if orders.iter().any(hides))
    };
    wanted(text).or_else(|| hides().then_some(Wanted::InItsWindow))
}

fn in_its_window(text: &str, orders: &[Order]) -> Option<Wanted> {
    match orders {
        [Order::CutOut(Stretch::Chosen | Stretch::Everything)] => Some(Wanted::Open),
        [Order::Undo(_) | Order::Redo(_) | Order::BringBack(_) | Order::Original] => {
            Some(Wanted::Undo)
        }
        orders => {
            let cuts = |order: &Order| {
                matches!(
                    order,
                    Order::TrimStart(_)
                        | Order::TrimEnd(_)
                        | Order::KeepOnly(_)
                        | Order::CutOut(_)
                        | Order::CutOwnCommands
                )
            };
            // "Go back" and "louder" are for the app in front, as always.
            let is_named = names(text, IT) || indian::film::names_it(text);
            let is_picture = |order: &Order| matches!(order, Order::Picture(_));
            let counts = orders.iter().any(cuts)
                || is_named && !orders.iter().any(is_picture)
                || orders.iter().any(hides_for_others);
            counts.then_some(Wanted::InItsWindow)
        }
    }
}

/// An app hides its bar or its bookmarks. A time, or what strangers may not read, is only in the video. If it counted for the app in front,
/// the video would go out with it.
fn hides_for_others(order: &Order) -> bool {
    match order {
        Order::Hide(_, Stretch::Between(..)) => true,
        Order::Hide(at, _) => names_something_private(at),
        _ => false,
    }
}

/// Which name "my name" is, only an AI finds out. That one sits in the window as well.
fn hides_something_of_theirs(text: &str) -> bool {
    const WHOSE: &[&str] = &[
        "my",
        "our",
        "his",
        "her",
        "their",
        "मेरा",
        "मेरी",
        "मेरे",
        "हमारा",
        "हमारी",
        "हमारे",
        "mera",
        "meri",
        "mere",
        "என்",
        "என்னோட",
        "எங்க",
        "எங்கள்",
    ];
    let is_whose = |word: &&str| WHOSE.contains(&word.to_lowercase().as_str());
    let (whose, rest): (Vec<&str>, Vec<&str>) = text.split_whitespace().partition(is_whose);
    let said = || understand(&rest.join(" "), &Seen::default());
    !whose.is_empty()
        && matches!(said(), Said::Orders(orders) if orders.iter().any(hides_for_others))
}

fn names_something_private(at: &At) -> bool {
    const PRIVATE: &[&str] = &[
        "address",
        "addresses",
        "name",
        "names",
        "password",
        "passwords",
        "phone",
        "number",
        "numbers",
        "account",
        "price",
        "prices",
        "amount",
        "amounts",
        "balance",
        "face",
        "faces",
        "key",
        "keys",
        "पता",
        "पते",
        "एड्रेस",
        "नाम",
        "पासवर्ड",
        "नंबर",
        "कीमत",
        "दाम",
        "चेहरा",
        "முகவரி",
        "முகவரியை",
        "அட்ரஸ்",
        "அட்ரஸை",
        "பெயர்",
        "பெயரை",
        "பேர்",
        "பேரை",
        "பாஸ்வேர்ட்",
        "பாஸ்வேர்டை",
        "நம்பர்",
        "நம்பரை",
        "எண்",
        "எண்ணை",
        "விலை",
        "விலையை",
        "முகம்",
        "முகத்தை",
    ];
    match at {
        At::Private => true,
        At::Named(name) => name
            .split_whitespace()
            .any(|word| PRIVATE.contains(&word.to_lowercase().as_str())),
        At::Each(all) => all.iter().any(names_something_private),
        _ => false,
    }
}

/// What the library understands, or what opens it.
fn without_order(text: &str) -> Option<Wanted> {
    if let Some(does) = does_to_it(text) {
        return Some(match does {
            Does::Delete(_) => Wanted::ThrowAway,
            Does::Open(_) | Does::Show(_) => Wanted::Open,
            Does::Use(editor::Use::Copy, _) => Wanted::Use(Use::Copy),
            Does::Use(editor::Use::Insert, _) => Wanted::Use(Use::Insert),
            Does::Use(editor::Use::Save(None), _) => {
                Wanted::Use(Use::Save(Format::Mp4, Size::Usual))
            }
            does => Wanted::InLibrary(does),
        });
    }
    if is_to_open(text) {
        return Some(Wanted::Open);
    }
    if indian::library::in_english(text).as_deref() == Some("undo") {
        return Some(Wanted::Undo);
    }
    editor::sends_video(text).map(|_| Wanted::Send)
}

/// "Delete" alone is no sentence for the library, so it is asked for "delete it" as well.
fn does_to_it(text: &str) -> Option<Does> {
    let is_short = text.split_whitespace().count() <= 2;
    let more = [
        format!("{text} it"),
        format!("इसे {text}"),
        format!("இதை {text}"),
    ];
    let more = more.iter().filter(|_| is_short).map(String::as_str);
    std::iter::once(text).chain(more).find_map(|text| {
        let does = album::read(text)?.does;
        let which = match &does {
            Does::Open(which)
            | Does::Delete(which)
            | Does::ShowFile(which)
            | Does::Add(_, which)
            | Does::TakeOff(_, which)
            | Does::Use(_, which) => which,
            Does::Show(_) | Does::Narrow(_) | Does::ForgetOriginal(_) => return None,
        };
        let is_this = match which {
            Which::It => true,
            Which::Found(search) => *search == only_videos(),
            Which::Numbers(_) | Which::Shown => false,
        };
        let closes = matches!(does, Does::Use(editor::Use::Close, _));
        (is_this && !closes).then_some(does)
    })
}

fn only_videos() -> Search {
    Search {
        kind: Some(Kind::Video),
        ..Search::default()
    }
}

/// "Edit it", "trim the video", "show it to me", and the same in Hindi and Tamil.
fn is_to_open(text: &str) -> bool {
    const OPENS: &[&str] = &["open", "cut", "trim", "edit", "show"];
    const BETWEEN: &[&str] = &["the", "my", "me", "to"];
    let words = plain_words(&bare(text));
    let is = |known: &[&str], word: &String| known.contains(&word.as_str());
    let english = words.split_first().is_some_and(|(verb, rest)| {
        let of_it = |word: &String| is(IT, word) || is(BETWEEN, word);
        is(OPENS, verb) && rest.iter().all(of_it) && rest.iter().any(|word| is(IT, word))
    });
    english || indian::film::is_to_open(text)
}

fn names(text: &str, known: &[&str]) -> bool {
    plain_words(text)
        .iter()
        .any(|word| known.contains(&word.as_str()))
}
