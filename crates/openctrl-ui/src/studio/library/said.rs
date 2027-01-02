//! What people say to the library while it is in front. What is about the pictures, `album::read` understands. Here is what is
//! about the window, and what is short because the library can be seen: "delete" alone, "next page", "two".

use crate::studio::sending::Sending;
use crate::studio::{SaveAs, SaveFilm};
use openctrl_core::action::Direction;
use openctrl_core::album::{self, Does, Search, Which};
use openctrl_core::editor::{self, Order, Seen, Use};
use openctrl_core::indian::library;
use openctrl_core::local::{self, Local};
use openctrl_core::slides::surely_goes_back;
use openctrl_core::spoken::plain_words;
use openctrl_core::touch::takes_back;
use openctrl_core::{Wish, bare};

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Does(Does),
    /// Only chooses them: "select the second one".
    Choose(Which),
    /// "No, the other one". There are many here, and a wrong guess could delete one.
    TheOther,
    LetGo,
    Turn(Turn),
    Save(Which, SaveAs),
    /// In a way that only a video knows: "as a GIF".
    SaveFilm(Which, SaveFilm),
    /// To somebody, or into the app that was used before if nobody is named.
    Send(Option<Wish>, Which),
    /// What the library did last: "undo", "bring it back".
    Undo,
    /// What openctrl did last, wherever that was.
    UndoThat,
    OpenFile,
    Close,
}

/// Where to look next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turn {
    Back,
    On,
    First,
    Last,
}

/// Nothing if it is about something else. Their own words count first, and then what those mean in English.
pub fn read(wish: &Wish) -> Option<Said> {
    texts(wish)
        .find_map(|text| {
            let reads = |text: &str| of_window(text).or_else(|| of_pictures(text));
            reads(&text).or_else(|| reads(&library::in_english(&text)?))
        })
        .or_else(|| sends(wish))
        .or_else(|| texts(wish).find_map(|text| alone_in_indian(&text)))
        .or_else(|| {
            let which = texts(wish).find_map(|text| album::deletes_something(&text))?;
            Some(Said::Does(Does::Delete(which)))
        })
}

/// "हटाओ" and "திற" alone are about the chosen one, as "delete" and "open" are.
fn alone_in_indian(text: &str) -> Option<Said> {
    if text.split_whitespace().count() > 2 {
        return None;
    }
    let does = album::read(&format!("इसे {text}"))?.does;
    let is_short = matches!(
        does,
        Does::Open(Which::It) | Does::Delete(Which::It) | Does::Use(_, Which::It)
    );
    is_short.then_some(Said::Does(does))
}

/// "Send it to Mara". Here it can also be "number 2", and whoever sends it only hears of the one that is then on the clipboard.
fn sends(wish: &Wish) -> Option<Said> {
    let named = texts(wish).find_map(|text| {
        let (which, words) = names_it(&text)?;
        let wish = Wish {
            english: wish.english.as_ref().map(|_| words.clone()),
            words,
            ..wish.clone()
        };
        Some(Said::Send(Some(wish), which))
    });
    let named = named.or_else(|| texts(wish).find_map(|text| sends_to_nobody(&text)));
    named.or_else(|| {
        // "This video" is the chosen one, too: "put this video on slide 2".
        let sending = Sending::read(wish).or_else(|| Sending::of_video(wish))?;
        sending
            .before
            .is_none()
            .then_some(Said::Send(sending.to, Which::It))
    })
}

/// "Send number 2", into the app from before. Only by number, because "send the invoice" may be for an app.
fn sends_to_nobody(text: &str) -> Option<Said> {
    let text = text.trim_end_matches(['.', '!', ' ']);
    let (verb, rest) = text.split_once(char::is_whitespace)?;
    let rest = rest.strip_suffix(" now").unwrap_or(rest);
    let which = named(rest).filter(|_| verb.eq_ignore_ascii_case("send"))?;
    matches!(which, Which::Numbers(_)).then_some(Said::Send(None, which))
}

/// "Send number 2 to Mara", as the pictures that it means and "send it to Mara". Nothing if it is only "it" or "the picture".
fn names_it(text: &str) -> Option<(Which, String)> {
    let words: Vec<_> = text.split_whitespace().collect();
    let is = |word: &str, other: &str| word.eq_ignore_ascii_case(other);
    let (verb, rest) = words.split_first()?;
    if !is(verb, "send") {
        return None;
    }
    // The last one that fits, because there may be another in what they look for: "the picture with the way to the lake".
    (1..rest.len())
        .rev()
        .filter(|at| is(rest[*at], "to"))
        .find_map(|at| {
            let which = named(&rest[..at].join(" "))?;
            let sentence = format!("send it {}", rest[at..].join(" "));
            let goes = editor::sends(&sentence).is_some_and(|it| it.to_somebody);
            (says_which(&which) && goes).then_some((which, sentence))
        })
}

/// What answers "Which one?": "two", "the second one", "all of them", "the one from yesterday".
pub fn which(wish: &Wish) -> Option<Which> {
    texts(wish).find_map(|text| {
        let words = plain_words(&text);
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        if let ["both" | "all"] | ["both" | "all", "of", "them"] = words[..] {
            return Some(Which::Shown);
        }
        // "Number two" is understood where somebody says what to do with it.
        let asked = |before: &str| match album::read(&format!("{before} {text}"))?.does {
            Does::Delete(which) => Some(which),
            _ => None,
        };
        let alone = || match album::read(&text)?.does {
            Does::Open(which @ Which::Numbers(_)) => Some(which),
            _ => None,
        };
        asked("delete")
            .or_else(|| asked("delete number"))
            .or_else(alone)
    })
}

/// As it was said, and without what is only polite.
fn texts(wish: &Wish) -> impl Iterator<Item = String> {
    let texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.flat_map(|text| [text.clone(), bare(text)])
}

fn of_window(text: &str) -> Option<Said> {
    const IT: [&str; 9] = [
        "it", "this", "that", "the", "window", "library", "my", "pictures", "album",
    ];
    let words = plain_words(text);
    let words: Vec<_> = words
        .iter()
        .map(String::as_str)
        .filter(|word| *word != "please")
        .collect();
    let without_the: Vec<_> = words.iter().copied().filter(|it| *it != "the").collect();
    Some(match without_the[..] {
        ["undo"] | ["bring" | "put", "it" | "them" | "that", "back"] | ["take", "them", "back"] => {
            Said::Undo
        }
        ["close", ref what @ ..] if what.iter().all(|word| IT.contains(word)) => Said::Close,
        ["open", "a", "file"] | ["open", "file"] | ["open", "another", "file"] => Said::OpenFile,
        ["select" | "choose", "everything" | "all"]
        | ["select" | "choose", "all", "pictures"]
        | ["select" | "choose", "all", "of", "them" | "these"] => Said::Choose(Which::Shown),
        ["select" | "choose", "nothing" | "none"] | ["let", "go"] => Said::LetGo,
        ["save"] => Said::Save(Which::It, SaveAs::default()),
        _ if takes_back(text) || surely_goes_back(&text.into()) => Said::UndoThat,
        _ if editor::wants_the_other(text) => Said::TheOther,
        _ => Said::Turn(turn(&without_the).or_else(|| scrolls(text))?),
    })
}

fn turn(words: &[&str]) -> Option<Turn> {
    let words = match words {
        ["go" | "scroll" | "back", "to", rest @ ..] => rest,
        ["show", "me", rest @ ..] | ["show", rest @ ..] => rest,
        words => words,
    };
    Some(match words {
        ["next", "page" | "ones" | "pictures"] | ["page", "down"] | ["more"] => Turn::On,
        ["further", "down"] | ["go", "on"] => Turn::On,
        ["previous", "page"] | ["page", "up"] | ["further", "up"] => Turn::Back,
        ["page", "back"] | ["previous", "ones" | "pictures"] => Turn::Back,
        ["top" | "beginning" | "start"] | ["first", "page"] => Turn::First,
        ["bottom" | "end"] | ["last", "page"] => Turn::Last,
        _ => return None,
    })
}

/// "Scroll down a bit", in all the ways in which it works everywhere.
fn scrolls(text: &str) -> Option<Turn> {
    match local::read(text)? {
        Local::Scroll(Direction::Down) => Some(Turn::On),
        Local::Scroll(Direction::Up) => Some(Turn::Back),
        _ => None,
    }
}

fn of_pictures(text: &str) -> Option<Said> {
    /// Alone, they are about the chosen one.
    const VERBS: [&str; 7] = [
        "open", "delete", "remove", "copy", "print", "insert", "paste",
    ];
    let words = plain_words(text);
    let (verb, rest) = words.split_first()?;
    if rest.is_empty() && VERBS.contains(&verb.as_str()) {
        let does = album::read(&format!("{verb} it"))?.does;
        return Some(Said::Does(does));
    }
    // As it was said, because "1, 2" are two numbers and "1 2" is one.
    let (_, rest) = text.trim().split_once(char::is_whitespace)?;
    match verb.as_str() {
        "select" | "choose" | "pick" | "mark" => named(rest).map(Said::Choose),
        "save" => saves(rest),
        _ => album::read(text).map(|find| Said::Does(find.does)),
    }
}

/// The pictures that these words mean.
fn named(words: &str) -> Option<Which> {
    match album::read(&format!("delete {words}"))?.does {
        Does::Delete(which) => Some(which),
        _ => None,
    }
}

/// Not only "it" or "the picture".
fn says_which(which: &Which) -> bool {
    match which {
        Which::It => false,
        Which::Numbers(_) | Which::Shown => true,
        Which::Found(search) => {
            let without_kind = Search {
                kind: None,
                ..search.clone()
            };
            !without_kind.is_everything()
        }
    }
}

/// "Number 2 as invoice", "it as a PDF". The editor knows how somebody says the name and the kind of a file, and the window for cutting
/// what there is only for videos.
fn saves(words: &str) -> Option<Said> {
    let all: Vec<_> = words.split_whitespace().collect();
    let which = |at: usize| match all[..at].join(" ") {
        none if none.is_empty() => Some(Which::It),
        some => named(&some),
    };
    let as_film = (0..all.len()).find_map(|at| {
        let how = saves_film(&format!("save it {}", all[at..].join(" ")))?;
        Some(Said::SaveFilm(which(at)?, how))
    });
    if as_film.is_some() {
        return as_film;
    }
    let ends = (0..all.len()).find_map(|at| {
        let how = format!("save it {}", all[at..].join(" "));
        let editor::Said::Orders(orders) = editor::understand(&how, &Seen::default()) else {
            return None;
        };
        let how = match orders.as_slice() {
            [Order::Use(Use::Save(format))] => SaveAs {
                name: None,
                format: Some((*format)?),
            },
            [Order::Use(Use::SaveAs(name, format))] => SaveAs {
                name: Some(name.clone()),
                format: *format,
            },
            _ => return None,
        };
        Some(Said::Save(which(at)?, how))
    });
    ends.or_else(|| named(words).map(|which| Said::Save(which, SaveAs::default())))
}

/// Nothing if a picture could be saved like that as well.
fn saves_film(words: &str) -> Option<SaveFilm> {
    SaveFilm::read(words).filter(|how| (how.format, how.size) != Default::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::album::Kind;
    use openctrl_core::editor::Format;
    use openctrl_core::film;

    fn said(text: &str) -> Option<Said> {
        read(&Wish::spoken(text, None))
    }

    fn two() -> Which {
        Which::Numbers(vec![2])
    }

    #[test]
    fn what_is_about_the_window_is_understood() {
        for (text, means) in [
            ("Next page.", Said::Turn(Turn::On)),
            ("go to the next page", Said::Turn(Turn::On)),
            ("show me the next page please", Said::Turn(Turn::On)),
            ("scroll down", Said::Turn(Turn::On)),
            ("page down", Said::Turn(Turn::On)),
            ("previous page", Said::Turn(Turn::Back)),
            ("scroll up", Said::Turn(Turn::Back)),
            ("go to the top", Said::Turn(Turn::First)),
            ("back to the beginning", Said::Turn(Turn::First)),
            ("scroll to the bottom", Said::Turn(Turn::Last)),
            ("last page", Said::Turn(Turn::Last)),
            ("close it", Said::Close),
            ("Close.", Said::Close),
            ("close the library please", Said::Close),
            ("close my pictures", Said::Close),
            ("undo", Said::Undo),
            ("undo that", Said::UndoThat),
            ("take that back", Said::UndoThat),
            ("take it back", Said::UndoThat),
            ("इसे वापस लो", Said::UndoThat),
            ("அதை திரும்ப எடு", Said::UndoThat),
            ("அதை undo பண்ணு", Said::UndoThat),
            ("bring it back", Said::Undo),
            ("take them back", Said::Undo),
            ("open a file", Said::OpenFile),
        ] {
            assert_eq!(said(text), Some(means), "{text}");
        }
    }

    #[test]
    fn short_words_are_about_the_chosen_one() {
        for (text, means) in [
            ("Delete.", Said::Does(Does::Delete(Which::It))),
            ("open", Said::Does(Does::Open(Which::It))),
            ("copy", Said::Does(Does::Use(Use::Copy, Which::It))),
            ("copy it", Said::Does(Does::Use(Use::Copy, Which::It))),
            ("print please", Said::Does(Does::Use(Use::Print, Which::It))),
            ("open the second one", Said::Does(Does::Open(two()))),
            ("number two", Said::Does(Does::Open(two()))),
            (
                "show it in the folder",
                Said::Does(Does::ShowFile(Which::It)),
            ),
            ("select the second one", Said::Choose(two())),
            ("choose number two", Said::Choose(two())),
            ("select everything", Said::Choose(Which::Shown)),
            ("select nothing", Said::LetGo),
            ("save it", Said::Save(Which::It, SaveAs::default())),
            ("save number 2", Said::Save(two(), SaveAs::default())),
        ] {
            assert_eq!(said(text), Some(means), "{text}");
        }
    }

    /// The words behind it mean the same as in the editor.
    #[test]
    fn a_picture_gets_its_name_and_kind_from_here_too() {
        let (all, three) = (Which::Shown, Which::Numbers(vec![1, 2, 3]));
        let how = |name: Option<&str>, format| SaveAs {
            name: name.map(str::to_owned),
            format,
        };
        let pdf = Some(Format::Pdf);
        for (text, which, as_it) in [
            ("save it as a PDF", Which::It, how(None, pdf)),
            ("Save as invoice.", Which::It, how(Some("invoice"), None)),
            (
                "please save it as Our cabin",
                Which::It,
                how(Some("Our cabin"), None),
            ),
            (
                "save number 2 as invoice",
                two(),
                how(Some("invoice"), None),
            ),
            (
                "save the second one as invoice march as a pdf",
                two(),
                how(Some("invoice march"), pdf),
            ),
            (
                "save all of them as jpeg",
                all,
                how(None, Some(Format::Jpeg)),
            ),
            ("save numbers 1, 2 and 3", three, how(None, None)),
        ] {
            assert_eq!(said(text), Some(Said::Save(which, as_it)), "{text}");
        }
        let Some(Said::Save(Which::Found(search), how)) =
            said("save the picture with the giraffe under the name holiday")
        else {
            panic!("it says which one and how");
        };
        assert_eq!(
            (search.words, how.name),
            (vec!["giraffe".into()], Some("holiday".into()))
        );
    }

    #[test]
    fn a_video_can_be_saved_in_its_own_ways() {
        let gif = |name: Option<&str>| SaveFilm {
            name: name.map(str::to_owned),
            format: film::Format::Gif,
            size: film::Size::Usual,
        };
        for (text, which, how) in [
            ("save it as a GIF", Which::It, gif(None)),
            ("save number 2 as a moving GIF", two(), gif(None)),
            (
                "save number 2 as my lesson as a GIF",
                two(),
                gif(Some("my lesson")),
            ),
        ] {
            assert_eq!(said(text), Some(Said::SaveFilm(which, how)), "{text}");
        }
    }

    #[test]
    fn a_picture_can_be_sent_from_here() {
        for (text, to, which) in [
            ("send it to Mara", "send it to Mara", Which::It),
            (
                "Send this to Mara Lind.",
                "Send this to Mara Lind",
                Which::It,
            ),
            (
                "send the picture to Mara",
                "send the picture to Mara",
                Which::It,
            ),
            ("please send number 2 to Mara", "send it to Mara", two()),
            (
                "Send the second one to Mara by mail",
                "send it to Mara by mail",
                two(),
            ),
        ] {
            let Some(Said::Send(Some(wish), found)) = said(text) else {
                panic!("{text}: {:?}", said(text));
            };
            let words = wish.words.trim_end_matches('.');
            assert_eq!((words, found), (to, which), "{text}");
        }
        let Some(Said::Send(Some(wish), Which::Found(search))) =
            said("send the picture with the invoice to Mara")
        else {
            panic!("it says which one");
        };
        assert_eq!(wish.words, "send it to Mara");
        assert_eq!(search.words, ["invoice"]);
        for text in ["send it", "send it now", "Send."] {
            assert_eq!(said(text), Some(Said::Send(None, Which::It)), "{text}");
        }
        for text in ["send number 2", "Send the second one now."] {
            assert_eq!(said(text), Some(Said::Send(None, two())), "{text}");
        }
        // Nobody gets it, and it goes onto a slide.
        for slide in ["put this picture on slide 2", "put this video on slide 2"] {
            let sent = said(slide);
            assert!(
                matches!(&sent, Some(Said::Send(Some(wish), Which::It)) if wish.words == slide),
                "{sent:?}"
            );
        }
        assert_eq!(said("make a presentation about tea"), None);
        // Their own words say who gets it, whatever they mean in English.
        let wish = Wish::spoken("isko Mara ko bhejo", Some("send it to Mara"));
        assert_eq!(read(&wish), Some(Said::Send(Some(wish), Which::It)));
        for text in [
            "send a message to Mara",
            "send it to the back",
            "send an email to Mara",
            "write to Mara",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
    }

    /// Those are for the bar, for an app or for an AI.
    #[test]
    fn everything_else_goes_on_as_always() {
        for text in [
            "open the calculator",
            "take a picture",
            "take a screenshot",
            "write to Mara",
            "close the browser",
            "close your settings",
            "open your settings",
            "save the document in Notes",
            "louder",
            "thanks",
            "stop",
            "two",
            "",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
    }

    #[test]
    fn which_one_is_answered_in_a_word_or_two() {
        let answers = |text: &str| which(&Wish::spoken(text, None));
        for text in [
            "two",
            "2",
            "Number two.",
            "the second one",
            "second",
            "the second picture",
            "number 2 please",
        ] {
            assert_eq!(answers(text), Some(two()), "{text}");
        }
        for text in ["all of them", "both", "everything", "All."] {
            assert_eq!(answers(text), Some(Which::Shown), "{text}");
        }
        assert_eq!(answers("one and three"), Some(Which::Numbers(vec![1, 3])));
        for text in ["open the calculator", "never mind", "no", "next page", ""] {
            assert_eq!(answers(text), None, "{text}");
        }
    }

    #[test]
    fn what_it_means_in_english_counts_too() {
        let wish = Wish::spoken("అది తొలగించు", Some("delete it"));
        assert_eq!(read(&wish), Some(Said::Does(Does::Delete(Which::It))));
        let wish = Wish::spoken("दूसरी वाली खोलो", None);
        assert_eq!(read(&wish), Some(Said::Does(Does::Open(two()))));
    }

    /// Nobody has to say which one if one is chosen, and the AI would look for something to delete in the app behind the library.
    #[test]
    fn what_deletes_and_names_nothing_is_never_for_another_app() {
        let delete = |which| Some(Said::Does(Does::Delete(which)));
        for text in [
            "हटाओ",
            "हटा दो",
            "उसे हटाओ",
            "நீக்கு",
            "அழி",
            "அதை நீக்கு",
            "hatao",
            "get rid of it",
        ] {
            assert_eq!(said(text), delete(Which::It), "{text}");
        }
        for text in [
            "सब हटाओ",
            "सब हटा दो",
            "सब कुछ हटाओ",
            "सारे हटाओ",
            "सभी को हटाओ",
            "सबको डिलीट करो",
            "sab hatao",
            "எல்லாம் நீக்கு",
            "எல்லாத்தையும் அழி",
            "get rid of them",
            "delete those",
            "delete all of it",
        ] {
            assert_eq!(said(text), delete(Which::Shown), "{text}");
        }
        for (text, kind) in [
            ("delete the pictures", Kind::Picture),
            ("delete all my pictures", Kind::Picture),
            ("delete every video", Kind::Video),
            ("सारी तस्वीरें हटाओ", Kind::Picture),
            ("எல்லா படத்தையும் நீக்கு", Kind::Picture),
        ] {
            let search = Search {
                kind: Some(kind),
                ..Search::default()
            };
            assert_eq!(said(text), delete(Which::Found(search)), "{text}");
        }
        for text in [
            "delete the text",
            "delete the last line",
            "delete all mails",
            "चिट्ठी हटाओ",
        ] {
            assert_eq!(said(text), None, "{text}");
        }
    }

    #[test]
    fn a_verb_alone_is_about_the_chosen_one_in_every_language() {
        for (text, means) in [
            ("खोलो", Does::Open(Which::It)),
            ("उसे खोलो", Does::Open(Which::It)),
            ("திற", Does::Open(Which::It)),
            ("அதை திற", Does::Open(Which::It)),
            ("कॉपी करो", Does::Use(Use::Copy, Which::It)),
        ] {
            assert_eq!(said(text), Some(Said::Does(means)), "{text}");
        }
        assert_eq!(said("show"), None);
    }
}
