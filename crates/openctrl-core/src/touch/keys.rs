//! Keys and shortcuts by the names that people have for them. What to press for "go back" differs from system to system.

use crate::action::Keys;
use crate::answer;
use crate::task::System;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stroke {
    /// Exactly these keys.
    Keys(Printed),
    /// Whatever does this here.
    Wanted(Wanted),
}

/// What is printed on the keys, because Command does on the Mac what Control does elsewhere.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Printed {
    key: String,
    shift: bool,
    alt: bool,
    control: bool,
    /// Or the Windows key.
    command: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    Back,
    Forward,
    Reload,
    NewTab,
    NewWindow,
    CloseTab,
    NextTab,
    PreviousTab,
    ReopenTab,
    AddressField,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    SelectAll,
    Save,
    Find,
    Print,
    ZoomIn,
    ZoomOut,
    NormalSize,
    Top,
    Bottom,
    DeleteWord,
    NewLine,
    /// With an empty line before it.
    NewParagraph,
    CloseWindow,
    /// "Close this": the page where there are pages, and not the others beside it. Elsewhere the window.
    CloseThis,
    /// The button of a player. There is no key for it that is the same everywhere.
    FullScreenVideo,
    /// The Windows key alone. Only Windows has it.
    Start,
    /// Of a form or a document, and only without one the page from which they came.
    PreviousPage,
    /// Only where the page has a button for it.
    NextPage,
    NextSlide,
    PreviousSlide,
    NextPhoto,
    PreviousPhoto,
}

/// More than this is a mistake of the speech to text.
const MOST_TIMES: u32 = 20;

pub(super) fn read(words: &[&str]) -> Option<(Stroke, u8)> {
    // As openctrl itself asks for it: "Say print once more".
    let again = without_again(words).filter(|rest| wanted(rest) == Some(Wanted::Print));
    if let Some(wanted) = wanted(again.unwrap_or(words)) {
        let times = if wanted == Wanted::NewParagraph { 2 } else { 1 };
        return Some((Stroke::Wanted(wanted), times));
    }
    let (words, times) = times(words);
    let keys = match words {
        ["press" | "hit" | "push" | "tap", keys @ ..] => keys,
        // Nobody says these alone and means something else.
        ["enter" | "escape" | "backspace"] => words,
        _ => return None,
    };
    let keys = keys.strip_suffix(&["key"]).unwrap_or(keys);
    Some((Stroke::Keys(printed(keys)?), times))
}

/// Nothing if they do not say it.
pub(super) fn without_again<'a, 'b>(words: &'b [&'a str]) -> Option<&'b [&'a str]> {
    let once_more = || words.strip_suffix(&["once", "more"]);
    words.strip_suffix(&["again"]).or_else(once_more)
}

fn times<'a>(words: &'a [&'a str]) -> (&'a [&'a str], u8) {
    let (rest, times) = match words {
        [rest @ .., "once"] => (rest, Some(1)),
        [rest @ .., "twice"] => (rest, Some(2)),
        [rest @ .., number, "times"] => (rest, answer::only_number(&[number])),
        _ => (words, Some(1)),
    };
    let times = times.filter(|times| (1..=MOST_TIMES).contains(times));
    match times.and_then(|times| u8::try_from(times).ok()) {
        Some(times) => (rest, times),
        None => (words, 1),
    }
}

fn printed(words: &[&str]) -> Option<Printed> {
    let mut keys = Printed::default();
    let mut rest = words;
    while let [first, others @ ..] = rest
        && !others.is_empty()
    {
        match *first {
            "shift" => keys.shift = true,
            "alt" | "option" => keys.alt = true,
            "control" | "ctrl" => keys.control = true,
            "command" | "cmd" | "windows" | "win" => keys.command = true,
            "plus" | "and" => {}
            _ => break,
        }
        rest = others;
    }
    let key = match rest {
        ["enter" | "return"] => "return",
        ["escape" | "esc"] => "escape",
        ["tab"] => "tab",
        ["space" | "spacebar"] | ["space", "bar"] => "space",
        ["backspace"] | ["back", "space"] => "backspace",
        ["delete"] => "delete",
        ["forward", "delete"] => FORWARD_DELETE,
        ["up" | "down" | "left" | "right"] => rest[0],
        [way @ ("up" | "down" | "left" | "right"), "arrow"] => way,
        ["arrow", way @ ("up" | "down" | "left" | "right")] => way,
        ["page", "up"] => "page up",
        ["page", "down"] => "page down",
        ["home" | "end"] => rest[0],
        // A letter alone could be the name of a button.
        [letter] if is_letter(letter) && keys != Printed::default() => letter,
        [key] if is_function_key(key) => key,
        ["f", number] if is_function_key(&format!("f{number}")) => {
            return Some(Printed {
                key: format!("f{number}"),
                ..keys
            });
        }
        _ => return None,
    };
    Some(Printed {
        key: key.into(),
        ..keys
    })
}

/// A Mac calls the key "delete" that takes away what is before the caret.
const FORWARD_DELETE: &str = "forward delete";

fn is_letter(word: &str) -> bool {
    word.len() == 1 && word.bytes().all(|it| it.is_ascii_alphanumeric())
}

fn is_function_key(word: &str) -> bool {
    let number = word.strip_prefix('f').and_then(|it| it.parse::<u8>().ok());
    number.is_some_and(|number| (1..=12).contains(&number))
}

fn wanted(words: &[&str]) -> Option<Wanted> {
    use Wanted::*;
    const THIS: [&[&str]; 5] = [&[], &["it"], &["this"], &["that"], &["here"]];
    let is_this = |rest: &[&str]| THIS.contains(&rest);
    let is_page = |rest: &[&str]| {
        is_this(rest)
            || matches!(
                rest,
                ["page" | "tab"] | ["this" | "current", "page" | "tab"]
            )
    };
    Some(match words {
        ["back"] | ["go", "back"] | ["go", "back", "one", "page"] => Back,
        ["previous", "page"] => PreviousPage,
        ["go", "forward"] | ["go", "forward", "one", "page"] => Forward,
        ["reload" | "refresh", rest @ ..] if is_page(rest) => Reload,
        ["new", "tab"] | ["open", "new", "tab"] | ["open", "a", "new", "tab"] => NewTab,
        ["new", "window"] | ["open", "new", "window"] | ["open", "a", "new", "window"] => NewWindow,
        ["close", "tab"] | ["close", "this" | "current", "tab"] => CloseTab,
        ["next", "tab"] | ["go" | "switch", "to", "next", "tab"] => NextTab,
        ["previous", "tab"] | ["go" | "switch", "to", "previous", "tab"] => PreviousTab,
        ["reopen", "tab"] | ["reopen", "last" | "closed", "tab"] => ReopenTab,
        ["address", "bar" | "field"] | ["go", "to", "address", "bar" | "field"] => AddressField,
        ["copy", rest @ ..] if is_this(rest) => Copy,
        ["cut", rest @ ..] if is_this(rest) => Cut,
        ["paste", rest @ ..] if is_this(rest) => Paste,
        ["undo", rest @ ..] if is_this(rest) => Undo,
        ["redo", rest @ ..] if is_this(rest) => Redo,
        ["select", "all" | "everything"] => SelectAll,
        ["save"] | ["save", "it" | "this" | "file" | "document"] => Save,
        ["find", "on" | "in", "page"] | ["find", "on" | "in", "this", "page"] => Find,
        ["print"] | ["print", "it" | "this" | "page" | "document"] => Print,
        ["zoom", "in"] => ZoomIn,
        ["zoom", "out"] => ZoomOut,
        ["normal" | "actual", "size"] | ["reset", "zoom"] => NormalSize,
        ["go" | "scroll", to @ ..] if let Some(end) = an_end(to) => end,
        ["delete", "word"] | ["delete", "last" | "that", "word"] => DeleteWord,
        ["close", "window"] | ["close", "this" | "current", "window"] => CloseWindow,
        ["open", "start"] | ["open" | "show", "start", "menu"] => Start,
        [
            "press" | "hit" | "push" | "tap",
            "windows" | "win",
            "key" | "button",
        ] => Start,
        words => return turned(words).or_else(|| new_line(words)),
    })
}

/// "To the very top of this page", "all the way down". The end of a line is something else.
fn an_end(to: &[&str]) -> Option<Wanted> {
    let is_all = to.starts_with(&["all", "way"]);
    let to = if is_all { &to[2..] } else { to };
    match to {
        ["up"] if is_all => return Some(Wanted::Top),
        ["down"] if is_all => return Some(Wanted::Bottom),
        _ => {}
    }
    let to = to.strip_prefix(&["to"])?;
    let (end, of) = to.strip_prefix(&["very"]).unwrap_or(to).split_first()?;
    let is_here = match of {
        [] => true,
        ["of", what] | ["of", "this" | "current", what] => {
            ["page", "document", "list"].contains(what)
        }
        _ => false,
    };
    match *end {
        "top" if is_here => Some(Wanted::Top),
        "bottom" | "end" if is_here => Some(Wanted::Bottom),
        _ => None,
    }
}

/// "Go to the next slide", "show me the previous photo".
fn turned(words: &[&str]) -> Option<Wanted> {
    let words = match words {
        ["go", "to", words @ ..] | ["show", "me", words @ ..] | ["show", words @ ..] => words,
        words => words,
    };
    Some(match words {
        ["next", "page"] => Wanted::NextPage,
        ["next", "slide"] => Wanted::NextSlide,
        ["previous", "slide"] => Wanted::PreviousSlide,
        ["next", "photo" | "picture" | "image"] => Wanted::NextPhoto,
        ["previous", "photo" | "picture" | "image"] => Wanted::PreviousPhoto,
        _ => return None,
    })
}

/// "New line", "start a new paragraph", "type new line".
pub(super) fn new_line(words: &[&str]) -> Option<Wanted> {
    let words = match words {
        [
            "type" | "start" | "begin" | "insert" | "add" | "make",
            words @ ..,
        ] => words,
        words => words,
    };
    match words.strip_prefix(&["a"]).unwrap_or(words) {
        ["new", "line"] => Some(Wanted::NewLine),
        ["new", "paragraph"] => Some(Wanted::NewParagraph),
        _ => None,
    }
}

impl Stroke {
    /// The key with this letter or digit. "Five" is one, too.
    pub(super) fn of_letter(word: &str) -> Option<Stroke> {
        let digit = || answer::one_number(word).filter(|number| *number < 10);
        let key = match is_letter(word) {
            true => word.into(),
            false => digit()?.to_string(),
        };
        let only = Printed {
            key,
            ..Printed::default()
        };
        Some(Stroke::Keys(only))
    }

    pub(super) fn is_a_line(&self) -> bool {
        matches!(self, Stroke::Wanted(Wanted::NewLine | Wanted::NewParagraph))
    }

    /// Whether it makes sense only where there are pages. Elsewhere the same keys do something else, such as moving a line of
    /// a text or closing the window.
    pub(super) fn is_for_pages(&self) -> bool {
        use Wanted::*;
        matches!(
            self,
            Stroke::Wanted(
                Back | PreviousPage
                    | NextPage
                    | Forward
                    | Reload
                    | NewTab
                    | NewWindow
                    | CloseTab
                    | NextTab
                    | PreviousTab
                    | ReopenTab
                    | AddressField
            )
        )
    }

    pub(super) fn zooms(&self) -> bool {
        use Wanted::*;
        matches!(self, Stroke::Wanted(ZoomIn | ZoomOut | NormalSize))
    }

    /// After anything that changes no text, the undo keys would take back something else.
    pub(super) fn taken_back_by(&self) -> Option<Wanted> {
        use Wanted::*;
        const ON_TEXT: [&str; 7] = ["b", "i", "u", "x", "v", "z", "y"];
        const WRITES: [&str; 5] = ["backspace", "delete", FORWARD_DELETE, "return", "space"];
        let changes = match self {
            Stroke::Wanted(CloseTab) => return Some(ReopenTab),
            Stroke::Wanted(wanted) => matches!(
                wanted,
                Undo | Redo | Cut | Paste | DeleteWord | NewLine | NewParagraph
            ),
            Stroke::Keys(printed) => {
                let key = printed.key.as_str();
                match printed.command || printed.control {
                    true => ON_TEXT.contains(&key),
                    false => WRITES.contains(&key) || key.len() == 1 && !printed.alt,
                }
            }
        };
        changes.then_some(Undo)
    }

    pub(crate) fn opens_start(&self) -> bool {
        *self == Stroke::Wanted(Wanted::Start)
    }

    /// Nothing for a shortcut that was called by what it does.
    pub(super) fn named_key(&self) -> Option<&str> {
        match self {
            Stroke::Keys(printed) => Some(&printed.key),
            Stroke::Wanted(_) => None,
        }
    }

    /// Nothing if nobody knows which system this is.
    pub(super) fn keys(&self, system: Option<System>) -> Option<Keys> {
        let is_mac = system? == System::Mac;
        if *self == Stroke::Wanted(Wanted::Start) && system != Some(System::Windows) {
            return None;
        }
        Some(match self {
            Stroke::Keys(printed) => Keys {
                key: match printed.key.as_str() {
                    "delete" if is_mac => "backspace".into(),
                    FORWARD_DELETE => "delete".into(),
                    key => key.into(),
                },
                shift: printed.shift,
                alt: printed.alt,
                main: if is_mac {
                    printed.command
                } else {
                    printed.control
                },
                other: if is_mac {
                    printed.control
                } else {
                    printed.command
                },
            },
            // The signs are elsewhere on many keyboards, and there Control and 6 can be what these two press.
            Stroke::Wanted(Wanted::ZoomIn) if system == Some(System::Windows) => {
                spelled("main plus")
            }
            Stroke::Wanted(Wanted::ZoomOut) if system == Some(System::Windows) => {
                spelled("main minus")
            }
            Stroke::Wanted(wanted) => spelled(wanted.keys(is_mac)?),
        })
    }

    /// What "close this" means in this window.
    pub(super) fn here(&self, has_pages: bool) -> &Stroke {
        const TAB: &Stroke = &Stroke::Wanted(Wanted::CloseTab);
        const WINDOW: &Stroke = &Stroke::Wanted(Wanted::CloseWindow);
        match self {
            Stroke::Wanted(Wanted::CloseThis) if has_pages => TAB,
            Stroke::Wanted(Wanted::CloseThis) => WINDOW,
            stroke => stroke,
        }
    }

    /// The key that deletes, without any other one.
    pub(super) fn is_only_delete(&self) -> bool {
        let is_alone = |key: &str| {
            let only = Printed {
                key: key.into(),
                ..Printed::default()
            };
            *self == Stroke::Keys(only)
        };
        ["delete", "backspace", FORWARD_DELETE]
            .into_iter()
            .any(is_alone)
    }

    pub(super) fn copies(&self) -> bool {
        matches!(self, Stroke::Wanted(Wanted::Copy | Wanted::Cut))
    }

    /// Where to save it, or whether to leave the page.
    pub(super) fn may_be_asked_about(&self) -> bool {
        use Wanted::*;
        matches!(
            self,
            Stroke::Wanted(Save | CloseTab | CloseWindow | Back | PreviousPage | Forward | Reload)
        )
    }

    /// What comes next belongs to the same text.
    pub(super) fn begins_a_line(&self) -> bool {
        matches!(self, Stroke::Wanted(Wanted::NewLine | Wanted::NewParagraph))
    }

    /// It changes nothing in a text, so what comes next still belongs to it.
    pub(super) fn keeps_the_caret(&self) -> bool {
        use Wanted::*;
        matches!(
            self,
            Stroke::Wanted(Save | Copy | Print | ZoomIn | ZoomOut | NormalSize)
        )
    }

    /// Escape, which only closes what is open.
    pub(super) fn only_leaves(&self) -> bool {
        matches!(self, Stroke::Keys(printed) if printed.key == "escape")
    }

    pub(super) fn done(&self, system: Option<System>) -> String {
        match self {
            Stroke::Keys(printed) => format!("Pressed {}", printed.name(system)),
            Stroke::Wanted(wanted) => wanted.done().into(),
        }
    }
}

impl Wanted {
    pub(crate) fn changes_a_text(self) -> bool {
        use Wanted::*;
        matches!(self, Cut | DeleteWord | NewLine | NewParagraph)
    }

    #[cfg(test)]
    pub(super) const ALL: [Wanted; 28] = {
        use Wanted::*;
        [
            Back,
            Forward,
            Reload,
            NewTab,
            NewWindow,
            CloseTab,
            NextTab,
            PreviousTab,
            ReopenTab,
            AddressField,
            Copy,
            Cut,
            Paste,
            Undo,
            Redo,
            SelectAll,
            Save,
            Find,
            Print,
            ZoomIn,
            ZoomOut,
            NormalSize,
            Top,
            Bottom,
            DeleteWord,
            CloseWindow,
            Start,
            PreviousPage,
        ]
    };

    /// As in the rules for the AI: `main` is Command on the Mac and Control elsewhere. Nothing if no key does it.
    fn keys(self, is_mac: bool) -> Option<&'static str> {
        use Wanted::*;
        Some(match (self, is_mac) {
            (Back | PreviousPage, true) => "main [",
            (Back | PreviousPage, false) => "alt left",
            (Forward, true) => "main ]",
            (Forward, false) => "alt right",
            (Reload, _) => "main r",
            (NewTab, _) => "main t",
            (NewWindow, _) => "main n",
            (CloseTab, _) => "main w",
            (NextTab, true) => "other tab",
            (NextTab, false) => "main tab",
            (PreviousTab, true) => "other shift tab",
            (PreviousTab, false) => "main shift tab",
            (ReopenTab, _) => "main shift t",
            (AddressField, _) => "main l",
            (Copy, _) => "main c",
            (Cut, _) => "main x",
            (Paste, _) => "main v",
            (Undo, _) => "main z",
            (Redo, true) => "main shift z",
            (Redo, false) => "main y",
            (SelectAll, _) => "main a",
            (Save, _) => "main s",
            (Find, _) => "main f",
            (Print, _) => "main p",
            (ZoomIn, true) => "main +",
            (ZoomIn, false) => "main =",
            (ZoomOut, _) => "main -",
            (NormalSize, _) => "main 0",
            (Top, true) => "main up",
            (Top, false) => "main home",
            (Bottom, true) => "main down",
            (Bottom, false) => "main end",
            (DeleteWord, true) => "alt backspace",
            (DeleteWord, false) => "main backspace",
            (NewLine | NewParagraph, _) => "shift return",
            (CloseWindow, true) => "main w",
            (CloseWindow, false) => "alt f4",
            (Start, _) => "main escape",
            // What the button in the hand of a speaker sends. The arrows would move a box on the slide.
            (NextPage | NextSlide, _) => "page down",
            (PreviousSlide, _) => "page up",
            (NextPhoto, _) => "right",
            (PreviousPhoto, _) => "left",
            (CloseThis | FullScreenVideo, _) => return None,
        })
    }

    pub(super) fn done(self) -> &'static str {
        use Wanted::*;
        match self {
            Back | PreviousPage => "Went back",
            Forward => "Went forward",
            Reload => "Loaded again",
            NewTab => "Opened a new tab",
            NewWindow => "Opened a new window",
            CloseTab => "Closed the tab",
            NextTab => "This is the next tab",
            PreviousTab => "This is the tab before",
            ReopenTab => "Opened the tab again",
            AddressField => "Say \u{201c}type\u{201d} and the address, or what to search for",
            Copy => "Copied",
            Cut => "Cut",
            Paste => "Pasted",
            // Nobody knows whether there was something to undo.
            Undo => "Pressed undo",
            Redo => "Pressed redo",
            SelectAll => "Selected all",
            // While openctrl records, "save it" could be about that.
            Save => "Saved in the app in front",
            Find => "Say \u{201c}type\u{201d} and the word to find",
            Print => "Ready to print. Say \u{201c}print\u{201d} once more to print it",
            ZoomIn => "Zoomed in",
            ZoomOut => "Zoomed out",
            NormalSize => "Back to the normal size",
            Top => "This is the top",
            Bottom => "This is the end",
            DeleteWord => "Deleted the word",
            NewLine => "New line",
            NewParagraph => "New paragraph",
            CloseWindow | CloseThis => "Closed the window",
            FullScreenVideo => "The video is on the whole screen",
            Start => "Opened Start",
            // Nobody knows whether there was another one.
            NextPage | NextSlide => "Pressed Page down",
            PreviousSlide => "Pressed Page up",
            NextPhoto => "Pressed Right",
            PreviousPhoto => "Pressed Left",
        }
    }
}

impl Printed {
    /// "Control C"
    fn name(&self, system: Option<System>) -> String {
        let command = match system {
            Some(System::Mac) => "Command",
            _ => "Windows",
        };
        let held = [
            (self.control, "Control"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
            (self.command, command),
        ];
        let held = held.iter().filter(|it| it.0).map(|it| it.1.to_owned());
        let mut key = self.key.clone();
        if let Some(first) = key.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        held.chain([key]).collect::<Vec<_>>().join(" ")
    }
}

/// The name of a key can have two words, such as "page down".
fn spelled(text: &str) -> Keys {
    let mut keys = Keys::default();
    let mut key = text;
    while let Some((held, rest)) = key.split_once(' ') {
        match held {
            "main" => keys.main = true,
            "shift" => keys.shift = true,
            "alt" => keys.alt = true,
            "other" => keys.other = true,
            _ => break,
        }
        key = rest;
    }
    keys.key = key.into();
    keys
}
