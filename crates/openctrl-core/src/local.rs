//! Commands for the computer itself that are certain without any AI, such as "mute" or "put this window on the left". English
//! only, and only if all the words fit.

use crate::action::{Action, Dial, Direction, Position};
use crate::address::Address;
use crate::answer::only_number;
use crate::command::App;
use crate::folder::{self, Folder};
use crate::safety::{Question, Told, Unasked, Verdict, asked_anyway};
use crate::screen::{Control, Desktop, Look, Role, Target, Trouble};
use crate::spoken::plain_words;
use crate::task::{Consent, Hands, Outcome, can_commit, read_after_question, written_for};
use crate::touch::HOW_TO_ANSWER;
use std::ops::ControlFlow;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Local {
    Adjust(Dial),
    /// Whoever carries it out looks first whether something plays, see [`Playing`].
    Playing(Playing),
    Open(Folder),
    /// A page that does something by being opened, such as signing out. So it goes through the rules like a button. All others are opened by
    /// the system at once.
    Visit(Address),
    /// The window in front.
    Arrange(Position),
    /// The two windows that were used last.
    SideBySide,
    /// Most of a page, in the window in front.
    Scroll(Direction),
    Close(App),
    /// Without asking it, because it hangs.
    End(App),
    /// Of one window, and nothing else on the screen. Without an app, of the one in front.
    Photograph(Option<App>),
}

/// What shall become of a song or a film. One key does both, so it is only right if it is not so yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playing {
    Stops,
    GoesOn,
}

/// Why there is nothing to do, in words for the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    Window,
    SecondWindow,
}

impl Local {
    /// What it does to the screen that the person sees now.
    pub fn actions(&self, look: &Look) -> Result<Vec<Action>, Missing> {
        // A dialog cannot be half of a screen, and the person does not see a minimized window.
        let mut windows = look
            .window
            .iter()
            .chain(&look.others)
            .filter(|window| !window.dialog && !window.minimized)
            .map(|window| window.id);
        Ok(match self {
            Local::Adjust(dial) => vec![Action::Adjust(*dial)],
            Local::Playing(_) => vec![Action::Adjust(Dial::PlayOrPause)],
            Local::Open(folder) => vec![Action::OpenFolder(*folder)],
            Local::Visit(address) => vec![Action::OpenUrl(address.clone())],
            Local::Close(app) => vec![Action::CloseApp(app.name.clone())],
            Local::End(app) => vec![Action::EndApp(app.name.clone())],
            Local::Photograph(Some(app)) => vec![Action::Photograph(app.name.clone(), None)],
            Local::Photograph(None) => {
                let window = look.window.as_ref().ok_or(Missing::Window)?;
                let app = look.front.name.clone();
                vec![Action::Photograph(app, Some(window.id))]
            }
            Local::Arrange(position) => {
                // Also a dialog: what is behind it can belong to another app.
                let front = look.window.as_ref().filter(|window| !window.minimized);
                let front = front.map(|window| window.id);
                let window = front.or_else(|| windows.next()).ok_or(Missing::Window)?;
                vec![Action::Arrange(window, *position)]
            }
            Local::SideBySide => {
                let left = windows.next().ok_or(Missing::Window)?;
                let right = windows.next().ok_or(Missing::SecondWindow)?;
                vec![
                    Action::Arrange(left, Position::Left),
                    Action::Arrange(right, Position::RightOf(left)),
                ]
            }
            Local::Scroll(direction) => {
                look.window.as_ref().ok_or(Missing::Window)?;
                vec![Action::Scroll {
                    control: None,
                    direction: *direction,
                    pages: 0.8,
                }]
            }
        })
    }

    /// Whether it depends on what is on the screen.
    pub fn needs_look(&self) -> bool {
        !matches!(
            self,
            Local::Adjust(_)
                | Local::Playing(_)
                | Local::Visit(_)
                | Local::Close(_)
                | Local::End(_)
                | Local::Photograph(Some(_))
        )
    }

    /// Does it, by the same rules as everything else. Blocks, so never on the UI thread.
    pub fn carry_out(&self, told: &Told, hands: &mut Hands) -> Outcome {
        match (self, self.try_to(told, hands)) {
            (_, Err(end)) => end,
            // It has not closed yet, and the person may not look at it.
            (Local::Close(app), Ok(Some(_))) => Outcome::Said(format!(
                "{} asks something before it closes.\n{HOW_TO_ANSWER}",
                app.name
            )),
            (_, Ok(place)) => Outcome::Done(place.map_or_else(|| self.done(), saved_in)),
        }
    }

    /// Gives back where something was saved, or whether something is asked.
    fn try_to(&self, told: &Told, hands: &mut Hands) -> Result<Option<String>, Outcome> {
        let done = self.try_once(told, hands);
        // The page was still being built up. The AI would look again, but here nobody does, and too far does no harm.
        if matches!(self, Local::Scroll(_)) && may_work_in_a_moment(&done) {
            hands.desktop.settle(AT_REST);
            return self.try_once(told, hands);
        }
        done
    }

    fn try_once(&self, told: &Told, hands: &mut Hands) -> Result<Option<String>, Outcome> {
        let look = if self.needs_look() {
            let look = match self {
                Local::Scroll(_) => hands.desktop.look_at_front(false),
                _ => hands.desktop.look(false),
            };
            without_menu(look.map_err(stuck)?, told, hands)?
        } else {
            Look::default()
        };
        let actions = self.actions(&look).map_err(|missing| {
            let words = match missing {
                Missing::Window => "There is no window in front that I could use.",
                Missing::SecondWindow => "There is only one window. Open a second one first.",
            };
            Outcome::Said(words.into())
        })?;
        let mut place = None;
        for action in &actions {
            place = step(action, &look, told, hands)?;
        }
        Ok(place)
    }

    /// What to say afterwards.
    pub fn done(&self) -> String {
        match self {
            Local::Close(app) => return format!("Closed {}", app.name),
            Local::End(app) => return format!("Ended {}", app.name),
            Local::Visit(address) => return format!("Opened {}", address.host()),
            Local::Adjust(dial) => match dial {
                Dial::Volume(percent) => return format!("The volume is at {percent} percent"),
                Dial::Brightness(percent) => {
                    return format!("The brightness is at {percent} percent");
                }
                Dial::Louder => "Louder",
                Dial::Quieter => "Quieter",
                Dial::SoundOff => "The sound is off",
                Dial::SoundOn => "The sound is on",
                Dial::Brighter => "The display is brighter",
                Dial::Darker => "The display is darker",
                Dial::PlayOrPause => "Pressed play or pause",
                Dial::NextTrack => "Next song",
                Dial::PreviousTrack => "Previous song",
                Dial::DarkMode => "Dark mode is on",
                Dial::LightMode => "Light mode is on",
                Dial::Screenshot => "The screenshot is saved",
                Dial::OpenScreenshot => "The screenshot is open",
            },
            // Nobody knows what came of it.
            Local::Playing(Playing::Stops) => "Pressed pause",
            Local::Playing(Playing::GoesOn) => "Pressed play",
            Local::Open(Folder::Trash) => "The trash is open",
            Local::Open(_) => "The folder is open",
            Local::Photograph(_) => "The screenshot is saved",
            Local::Arrange(Position::Left) => "The window is on the left",
            Local::Arrange(Position::Right | Position::RightOf(_)) => "The window is on the right",
            Local::Arrange(Position::Full) => "The window fills the screen",
            Local::Arrange(Position::Minimized) => "The window is minimized",
            Local::Arrange(Position::FullScreen) => "The window is in full screen",
            Local::Arrange(Position::NoFullScreen) => "The window is out of full screen",
            Local::Arrange(Position::NextDisplay) => "The window is on the other display",
            Local::SideBySide => "The windows are side by side",
            Local::Scroll(Direction::Up) => "Scrolled up",
            Local::Scroll(Direction::Down) => "Scrolled down",
            Local::Scroll(Direction::Left) => "Scrolled left",
            Local::Scroll(Direction::Right) => "Scrolled right",
        }
        .into()
    }
}

/// At most this long for a page to come to rest.
const AT_REST: Duration = Duration::from_secs(2);

fn saved_in(folder: String) -> String {
    format!("The screenshot is in {folder}")
}

pub(crate) fn step(
    action: &Action,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Result<Option<String>, Outcome> {
    loop {
        let done = once(action, look, told, hands, |_| Ok(()))?;
        if let ControlFlow::Break(place) = done {
            return Ok(place);
        }
    }
}

/// One try of it. If the person said "wait" before anything was sent, this waits for them, and then it can begin anew. `still` is
/// asked directly before the input, after everything that takes a while, and can call it off.
pub(crate) fn once(
    action: &Action,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
    still: impl FnOnce(&mut dyn Desktop) -> Result<(), Outcome>,
) -> Result<ControlFlow<Option<String>>, Outcome> {
    let target = hands.desktop.find(action, look).map_err(stuck)?;
    let asks = !hands.person.wants_no_questions();
    let mut verdict = (hands.judge)(action, &target, told);
    let enters = enters(action, &target, &verdict);
    let mut nobody_said = None;
    if asks && can_commit(action) && matches!(verdict, Verdict::Go(_)) {
        let judge = |told: &Told| (hands.judge)(action, &target, told);
        if let Some(question) = asked_anyway(judge, told) {
            verdict = Verdict::Ask(question);
            nobody_said = Some(told.without_the_order());
        }
    }
    let approved = match verdict {
        Verdict::Go(approved) => approved,
        Verdict::Never(why) => return Err(Outcome::Said(why)),
        Verdict::Ask(question) => match question.settled(asks, told) {
            Some(Unasked::Goes) => question.person_said_yes(),
            Some(Unasked::LeftOut(why)) => return Err(Outcome::Said(why)),
            None => match hands.person.allows(&question, false, hands.signal) {
                Consent::Yes => {
                    let told = nobody_said.as_ref().unwrap_or(told);
                    if !still_asks(&question, action, &target, look, told, hands)? {
                        return Err(Outcome::Said(CHANGED.into()));
                    }
                    question.person_said_yes()
                }
                _ if hands.signal.check() == Err(Trouble::Stopped) => return Err(Outcome::Stopped),
                _ => return Err(Outcome::Refused),
            },
        },
    };
    still(&mut *hands.desktop)?;
    let done = hands.desktop.act(approved, hands.signal);
    // Whatever comes of it, a second time would be one too many.
    let is_done = matches!(done, Ok(_) | Err(Trouble::Unclear));
    hands.did |= can_commit(action) && is_done;
    hands.entered |= enters && is_done;
    match done {
        Ok(place) => Ok(ControlFlow::Break(place)),
        // Nothing was sent yet, so a new try is no second time.
        Err(Trouble::Paused) => {
            let desktop = &mut *hands.desktop;
            let left = &mut || desktop.person_left();
            hands.person.wait_until_back(hands.signal, None, left);
            Ok(ControlFlow::Continue(()))
        }
        Err(trouble) => Err(stuck(trouble)),
    }
}

/// Whether this is a Return key that does more than begin a new line. In a text of which nobody knows whether it is a message, it
/// most often only does that.
fn enters(action: &Action, target: &Target, verdict: &Verdict) -> bool {
    let is_return = matches!(action, Action::Key(_, keys) if keys.key == "return");
    let is_no_text = |it: &Control| it.focused && it.role != Role::TextArea;
    let sends = matches!(verdict, Verdict::Ask(question) if question.counts());
    let goes_elsewhere =
        target.pressed_by_key.is_some() || target.control.as_ref().is_some_and(is_no_text);
    is_return && (sends || goes_elsewhere)
}

const CHANGED: &str =
    "It changed while openctrl asked you, so nothing was done. Look again, and say it once more.";

/// Whether the picture still shows what the person said yes to. Everything else is looked at again directly before the input.
fn still_asks(
    question: &Question,
    action: &Action,
    target: &Target,
    look: &Look,
    told: &Told,
    hands: &mut Hands,
) -> Result<bool, Outcome> {
    if told.written_there.is_none() {
        return Ok(true);
    }
    let now = hands.desktop.look(true).map_err(stuck)?;
    let lines = read_after_question(hands.desktop, action, target, look, &now);
    let Some(written) = lines.and_then(|lines| written_for(action, &lines, &now)) else {
        return Ok(false);
    };
    let mut told = told.clone();
    told.written_there = Some(written);
    let again = (hands.judge)(action, target, &told);
    Ok(matches!(again, Verdict::Ask(again)
        if (&again.title, &again.about) == (&question.title, &question.about)))
}

/// At most this long for a menu to close.
const CLOSES: Duration = Duration::from_millis(500);

/// Closes the menu of the menu bar that is still open. What comes next would go to it, and nobody could tell what is selected in
/// the window.
pub(crate) fn without_menu(look: Look, told: &Told, hands: &mut Hands) -> Result<Look, Outcome> {
    if look.menu.is_empty() {
        return Ok(look);
    }
    step(&Action::ShowMenu(vec![]), &look, told, hands)?;
    hands.desktop.settle(CLOSES);
    hands.desktop.look(false).map_err(stuck)
}

/// Nothing was done, because the page was still being built up, or the app was busy.
pub(crate) fn may_work_in_a_moment<T>(done: &Result<T, Outcome>) -> bool {
    matches!(done, Err(Outcome::Stuck(Trouble::Gone | Trouble::Slow)))
}

pub(crate) fn stuck(trouble: Trouble) -> Outcome {
    match trouble {
        Trouble::Stopped => Outcome::Stopped,
        trouble => Outcome::Stuck(trouble),
    }
}

fn plain(text: &str) -> String {
    text.trim().trim_end_matches(['.', '!', '?']).to_lowercase()
}

/// Without those that change nothing about what is meant.
fn words(text: &str) -> Vec<&str> {
    let mut words: Vec<_> = text
        .split_whitespace()
        .filter(|word| !matches!(*word, "please" | "the" | "my"))
        .collect();
    if let ["could" | "can" | "would", "you", ..] = words[..] {
        words.drain(..2);
    }
    words
}

pub fn read(text: &str) -> Option<Local> {
    let text = plain(text);
    let words = words(&text);
    let is_step = |local: &Local| {
        let dial =
            |dial| [Dial::Louder, Dial::Quieter, Dial::Brighter, Dial::Darker].contains(dial);
        matches!(local, Local::Scroll(_)) || matches!(local, Local::Adjust(it) if dial(it))
    };
    exactly(&words).or_else(|| exactly(&without_amount(&words)?).filter(is_step))
}

/// Something that can be brighter itself. Whoever watches a film means the display.
pub fn speaks_of_a_photo(text: &str) -> bool {
    const PHOTOS: [&str; 12] = [
        "photo",
        "photos",
        "photograph",
        "photographs",
        "picture",
        "pictures",
        "image",
        "images",
        "drawing",
        "painting",
        "logo",
        "icon",
    ];
    let words = plain_words(text);
    words.iter().any(|word| PHOTOS.contains(&word.as_str()))
}

/// "Make it a bit brighter" is about the display, or about a photo that is spoken of. These words alone do not tell.
pub fn says_it_is_brighter(text: &str) -> bool {
    let words = plain_words(text);
    let has = |word: &str| words.iter().any(|it| it == word);
    has("it") && (has("brighter") || has("darker"))
}

/// "Scroll down a bit" and "louder again" are one more step, because there is only one size of them.
pub fn without_amount<'a>(words: &[&'a str]) -> Option<Vec<&'a str>> {
    const AMOUNTS: [&[&str]; 16] = [
        &["a", "little", "bit", "more"],
        &["a", "little", "bit"],
        &["a", "little", "more"],
        &["a", "bit", "more"],
        &["a", "little"],
        &["a", "bit"],
        &["a", "tiny", "bit"],
        &["a", "tad"],
        &["little", "bit", "more"],
        &["little", "bit"],
        &["slightly"],
        &["some", "more"],
        &["one", "more", "time"],
        &["once", "more"],
        &["more"],
        &["again"],
    ];
    AMOUNTS.iter().find_map(|amount| {
        let at = words
            .windows(amount.len())
            .position(|part| part == *amount)?;
        Some([&words[..at], &words[at + amount.len()..]].concat())
    })
}

fn exactly(words: &[&str]) -> Option<Local> {
    let front = || photographed(words).is_some_and(|it| it == Pictured::Front);
    adjust(words)
        .map(Local::Adjust)
        .or_else(|| arrange(words))
        .or_else(|| folder::read(words).map(Local::Open))
        .or_else(|| front().then_some(Local::Photograph(None)))
}

/// The name of the app that a screenshot is wanted of. Whether there is such an app is for the caller to find out.
pub fn read_pictured(text: &str) -> Option<String> {
    let text = plain(text);
    match photographed(&words(&text))? {
        Pictured::App(name) => Some(name),
        Pictured::Front => None,
    }
}

#[derive(PartialEq)]
enum Pictured {
    Front,
    App(String),
}

/// A screenshot of one app or window, such as "take only a screenshot of the mail app".
fn photographed(words: &[&str]) -> Option<Pictured> {
    let is_filler = |word: &&str| matches!(*word, "only" | "just" | "now");
    let words: Vec<_> = words
        .iter()
        .copied()
        .filter(|word| !is_filler(word))
        .collect();
    let (verb, thing) = match &words[..] {
        [
            verb @ ("take" | "make" | "save" | "grab" | "capture"),
            thing @ ..,
        ] => (Some(*verb), thing),
        thing => (None, thing),
    };
    let thing = match thing {
        ["a" | "an" | "one", thing @ ..] => thing,
        thing => thing,
    };
    let name = match thing {
        ["screenshot", "of" | "from", name @ ..]
        | ["screen", "shot", "of" | "from", name @ ..]
        | [name @ .., "screenshot"] => name,
        ["screenshot", name @ ..] if verb.is_none() => name,
        ["picture", "of", name @ .., "window"] if verb.is_some() => name,
        [name @ .., "window"] if verb == Some("capture") => name,
        _ => return None,
    };
    // Said without any of these, it could be anything.
    let is_window = |word: &&str| matches!(*word, "window" | "app");
    let is_named = thing.iter().any(is_window);
    let end = name.iter().rposition(|word| !is_window(word));
    match &name[..end.map_or(0, |end| end + 1)] {
        [] | ["this" | "current" | "active" | "front"] if is_named => Some(Pictured::Front),
        [] => None,
        name => Some(Pictured::App(name.join(" "))),
    }
}

fn adjust(words: &[&str]) -> Option<Dial> {
    let dial = match words {
        ["mute"] | ["mute", "it"] => Dial::SoundOff,
        ["unmute"] | ["unmute", "it"] => Dial::SoundOn,
        ["mute", rest @ ..] if sound(rest) || computer(rest) => Dial::SoundOff,
        ["unmute", rest @ ..] if sound(rest) || computer(rest) => Dial::SoundOn,
        ["louder"] => Dial::Louder,
        ["quieter"] => Dial::Quieter,
        ["brighter"] => Dial::Brighter,
        ["darker" | "dim"] | ["dim", "screen" | "display"] => Dial::Darker,
        ["make", "it" | "sound" | "volume" | "music", "louder"] => Dial::Louder,
        ["make", "it" | "sound" | "volume" | "music", "quieter"] => Dial::Quieter,
        ["make", "it" | "screen" | "display", "brighter"] => Dial::Brighter,
        ["make", "it" | "screen" | "display", "darker"] => Dial::Darker,
        ["play" | "pause"]
        | ["play" | "pause", "music" | "song" | "track"]
        | ["play", "or", "pause", "music"] => Dial::PlayOrPause,
        ["next", "song" | "track"]
        | ["play", "next", "song" | "track"]
        | ["skip", "song" | "track"]
        | ["skip", "this", "song" | "track"] => Dial::NextTrack,
        ["previous", "song" | "track"] | ["play", "previous", "song" | "track"] => {
            Dial::PreviousTrack
        }
        _ if screenshot(words) => Dial::Screenshot,
        _ if opens_screenshot(words) => Dial::OpenScreenshot,
        _ => return level(words).or_else(|| turn(words)),
    };
    Some(dial)
}

/// "Set the volume to 40 percent".
fn level(words: &[&str]) -> Option<Dial> {
    const VERBS: [&str; 11] = [
        "set", "turn", "put", "bring", "make", "change", "raise", "increase", "lower", "reduce",
        "decrease",
    ];
    let (verb, rest) = match words {
        [verb, rest @ ..] if VERBS.contains(verb) => (Some(*verb), rest),
        rest => (None, rest),
    };
    let way = |word: &&str| matches!(*word, "up" | "down");
    let is_way = |word: Option<&&str>| word.is_some_and(way);
    let before = is_way(rest.first());
    let rest = &rest[usize::from(before)..];
    let long = rest.starts_with(&["screen", "brightness"]);
    let (thing, rest) = rest.split_at_checked(1 + usize::from(long))?;
    let after = is_way(rest.first());
    let rest = &rest[usize::from(after)..];
    let (says_to, number) = match rest {
        ["to" | "at", number @ ..] => (true, number),
        number => (false, number),
    };
    let (says_percent, number) = percent(number)?;
    // "Up 10" and "raise it 10" are a step, and nobody has said how loud it is now.
    let is_step = before || after || !matches!(verb, None | Some("set" | "put" | "make"));
    let (volume, bright) = (thing == ["volume"], brightness(thing));
    // "Sound 40" can be the name of anything.
    let is_clear = volume || bright || verb.is_some() || says_percent || says_to;
    let is_level = (sound(thing) || bright) && is_clear && (says_to || !is_step);
    is_level.then_some(match bright {
        true => Dial::Brightness(number),
        false => Dial::Volume(number),
    })
}

/// Whether the words say "percent", and the number.
fn percent(words: &[&str]) -> Option<(bool, u8)> {
    let bare = match words {
        [bare @ .., "percent" | "%"] | [bare @ .., "per", "cent"] => bare,
        bare => bare,
    };
    let mut number = bare.to_vec();
    let sign = number.last().and_then(|it| it.strip_suffix('%'));
    if let (Some(plain), Some(last)) = (sign, number.last_mut()) {
        *last = plain;
    }
    let found = match number[..] {
        ["hundred"] | ["a" | "one", "hundred"] => 100,
        // They only sound like a number.
        ["to" | "too" | "for" | "tree" | "ate"] => return None,
        _ => only_number(&number)?,
    };
    let found = u8::try_from(found).ok().filter(|it| *it <= 100)?;
    Some((sign.is_some() || bare.len() < words.len(), found))
}

/// All of the screen. Of one part is for the AI.
fn screenshot(words: &[&str]) -> bool {
    let words = words.strip_suffix(&["now"]).unwrap_or(words);
    let (takes, thing) = match words {
        [
            "take" | "make" | "save" | "grab" | "capture",
            "a" | "an" | "one",
            thing @ ..,
        ]
        | ["take" | "make" | "save" | "grab" | "capture", thing @ ..] => (true, thing),
        thing => (false, thing),
    };
    let thing = match thing {
        [thing @ .., "of", "this" | "it" | "screen"]
        | [thing @ .., "of", "this" | "entire" | "whole", "screen"] => thing,
        ["screen"] => return words[0] == "capture",
        thing => thing,
    };
    match thing {
        ["screenshot" | "screenshots"] | ["screen", "shot" | "capture"] => true,
        ["picture"] => takes && words.last() == Some(&"screen"),
        _ => false,
    }
}

/// The one that openctrl has just saved. With any other word, such as "folder", it is about something else.
fn opens_screenshot(words: &[&str]) -> bool {
    let words = words.strip_suffix(&["now"]).unwrap_or(words);
    let thing = match words {
        ["open" | "show", "me", thing @ ..] | ["open" | "show" | "display", thing @ ..] => thing,
        _ => return false,
    };
    let thing = match thing {
        ["this" | "that" | "last" | "latest" | "newest", thing @ ..] => thing,
        thing => thing,
    };
    let more = match thing {
        ["screenshot", more @ ..] | ["screen", "shot", more @ ..] => more,
        _ => return false,
    };
    let more: Vec<_> = more
        .iter()
        .copied()
        .filter(|word| !matches!(*word, "that" | "just" | "have"))
        .collect();
    matches!(&more[..], [] | ["you", "took" | "taken" | "made" | "saved"])
}

/// "Turn the volume up", "turn up the volume", "volume up" and "increase the volume" are the same.
fn turn(words: &[&str]) -> Option<Dial> {
    let (way, thing) = match words {
        ["switch" | "change" | "go", "to", thing @ ..] if mode(thing).is_some() => ("on", thing),
        [
            "turn" | "switch",
            way @ ("on" | "off" | "up" | "down"),
            thing @ ..,
        ] => (*way, thing),
        ["turn" | "switch", thing @ .., way] => (*way, thing),
        ["enable", thing @ ..] => ("on", thing),
        ["disable", thing @ ..] => ("off", thing),
        ["increase" | "raise", thing @ ..] => ("up", thing),
        ["decrease" | "lower" | "reduce", thing @ ..] => ("down", thing),
        ["it", ..] => return None,
        [thing @ .., way] if !thing.is_empty() && mode(words).is_none() => (*way, thing),
        thing => ("on", thing),
    };
    let dial = match (way, mode(thing)) {
        ("on", Some(dial)) => dial,
        ("off", Some(Dial::DarkMode)) => Dial::LightMode,
        ("off", Some(_)) => Dial::DarkMode,
        ("up", None) if sound(thing) || matches!(thing, ["it" | "music"]) => Dial::Louder,
        ("down", None) if sound(thing) || matches!(thing, ["it" | "music"]) => Dial::Quieter,
        // The word alone does not say what to do with it.
        ("on", None) if sound(thing) && words.len() > 1 => Dial::SoundOn,
        ("off", None) if sound(thing) => Dial::SoundOff,
        ("up", None) if brightness(thing) => Dial::Brighter,
        ("down", None) if brightness(thing) => Dial::Darker,
        _ => return None,
    };
    Some(dial)
}

fn sound(thing: &[&str]) -> bool {
    matches!(thing, ["sound" | "volume" | "audio"])
}

fn computer(thing: &[&str]) -> bool {
    matches!(thing, ["computer" | "mac" | "pc" | "laptop"])
}

fn brightness(thing: &[&str]) -> bool {
    matches!(thing, ["brightness"] | ["screen", "brightness"])
}

fn mode(thing: &[&str]) -> Option<Dial> {
    match thing {
        ["dark", "mode"] => Some(Dial::DarkMode),
        ["light", "mode"] => Some(Dial::LightMode),
        _ => None,
    }
}

fn arrange(words: &[&str]) -> Option<Local> {
    if let Some(position) = full_screen(words).or_else(|| other_display(words)) {
        return Some(Local::Arrange(position));
    }
    let local = match words {
        ["scroll" | "page", "up"] => Local::Scroll(Direction::Up),
        ["scroll" | "page", "down"] => Local::Scroll(Direction::Down),
        ["scroll", "left"] => Local::Scroll(Direction::Left),
        ["scroll", "right"] => Local::Scroll(Direction::Right),
        ["maximize" | "maximise"] | ["fill", "screen"] => Local::Arrange(Position::Full),
        ["maximize" | "maximise", window @ ..] if this(window) => Local::Arrange(Position::Full),
        ["minimize" | "minimise"] => Local::Arrange(Position::Minimized),
        ["minimize" | "minimise" | "hide", window @ ..] if this(window) => {
            Local::Arrange(Position::Minimized)
        }
        ["side", "by", "side"] => Local::SideBySide,
        // "Show them side by side" can be about two products.
        [
            does @ ("put" | "place" | "show" | "arrange"),
            windows @ ..,
            "side",
            "by",
            "side",
        ] if two(windows) || *does != "show" && them(windows) => Local::SideBySide,
        [side, "half"] | ["snap", side] => Local::Arrange(half(side)?),
        ["put" | "move" | "place" | "snap", rest @ ..] => {
            let rest = rest.strip_suffix(&["side"]).unwrap_or(rest);
            let rest = rest.strip_suffix(&["half"]).unwrap_or(rest);
            let (side, window) = rest.split_last()?;
            let window = match window {
                [window @ .., "on" | "to"] => window,
                window => window,
            };
            if !this(window) {
                return None;
            }
            Local::Arrange(half(side)?)
        }
        _ => return None,
    };
    Some(local)
}

/// "Leave full screen", "make this window full screen".
fn full_screen(words: &[&str]) -> Option<Position> {
    let words = words.strip_suffix(&["mode"]).unwrap_or(words);
    let ([before @ .., "fullscreen" | "full-screen"] | [before @ .., "full", "screen"]) = words
    else {
        return None;
    };
    match before {
        [] | ["go" | "enter"] | ["go", "to" | "into"] | ["turn" | "switch", "on"] => {
            Some(Position::FullScreen)
        }
        ["leave" | "exit" | "end" | "stop" | "quit" | "no"]
        | ["turn" | "switch", "off"]
        | ["go" | "get", "out", "of"] => Some(Position::NoFullScreen),
        ["make" | "put" | "show", window @ ..] => {
            let window = window.strip_suffix(&["in"]).unwrap_or(window);
            this(window).then_some(Position::FullScreen)
        }
        _ => None,
    }
}

/// "Move this window to the other screen".
fn other_display(words: &[&str]) -> Option<Position> {
    let [
        "move" | "put" | "send" | "show",
        window @ ..,
        "to" | "on",
        "other" | "next" | "another",
        "screen" | "display" | "monitor",
    ] = words
    else {
        return None;
    };
    this(window).then_some(Position::NextDisplay)
}

fn half(side: &str) -> Option<Position> {
    match side {
        "left" => Some(Position::Left),
        "right" => Some(Position::Right),
        _ => None,
    }
}

/// The window in front.
fn this(window: &[&str]) -> bool {
    matches!(window, ["this" | "it" | "window"] | ["this", "window"])
}

fn two(windows: &[&str]) -> bool {
    matches!(
        windows,
        ["windows"] | ["these" | "both" | "two", "windows"] | ["these", "two", "windows"]
    )
}

fn them(windows: &[&str]) -> bool {
    matches!(
        windows,
        ["them" | "these" | "both"] | ["them", "both"] | ["both", "of", "them" | "these"]
    )
}

const SUGGESTED: [&str; 23] = [
    "Mute the sound",
    "Turn on the sound",
    "Turn up the volume",
    "Turn down the volume",
    "Set the volume to 40 percent",
    "Turn on dark mode",
    "Turn on light mode",
    "Put this window on the left",
    "Put this window on the right",
    "Put two windows side by side",
    "Maximize this window",
    "Minimize this window",
    "Full screen",
    "Leave full screen",
    "Move this window to the other screen",
    "Make the screen brighter",
    "Dim the screen",
    "Play or pause the music",
    "Next song",
    "Previous song",
    "Scroll down",
    "Scroll up",
    "Take a screenshot",
];

/// Up to three commands that the person may be about to type. Each of them is also understood.
pub fn suggest(text: &str) -> Vec<&'static str> {
    let words: Vec<_> = text.split_whitespace().collect();
    let begun = words.join(" ").to_lowercase();
    if begun.chars().count() < 2 {
        return Vec::new();
    }
    let starts = |label: &&str| label.to_lowercase().starts_with(&begun);
    // Also "dark", but not "the".
    let inside = |label: &&str| {
        let label = label.to_lowercase();
        let mut later = label.match_indices(' ').map(|(at, _)| &label[at + 1..]);
        begun.len() > 3 && later.any(|words| words.starts_with(&begun))
    };
    let first = SUGGESTED.into_iter().filter(starts);
    let then = SUGGESTED
        .into_iter()
        .filter(|label| !starts(label) && inside(label));
    first.chain(then).take(3).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::{Approved, Question, fake};
    use crate::scene::Scene;
    use crate::screen::{Desktop, Running, Settled, Signal, Target, Window, WindowId};
    use crate::task::{End, Person};
    use std::time::{Duration, Instant};

    /// Two windows, and what happened.
    #[derive(Default)]
    struct Desk {
        did: Vec<Action>,
        looked: usize,
        /// How often it was asked for all windows.
        looked_around: usize,
        windows: usize,
        /// What the next steps run into.
        troubles: Vec<Trouble>,
        /// Where something is saved.
        place: Option<String>,
        /// Somebody told it that the person may have left.
        left: bool,
    }

    impl Desktop for Desk {
        fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
            self.looked_around += 1;
            let windows = (1..=self.windows as u64).map(|id| window(id, false));
            Ok(Look {
                others: windows.skip(1).collect(),
                ..self.look_at_front(picture)?
            })
        }

        fn look_at_front(&mut self, _: bool) -> Result<Look, Trouble> {
            self.looked += 1;
            Ok(Look {
                front: Running {
                    name: "Notes".into(),
                    ..Running::default()
                },
                window: (self.windows > 0).then(|| window(1, false)),
                ..Look::default()
            })
        }

        fn find(&mut self, _: &Action, _: &Look) -> Result<Target, Trouble> {
            Ok(Target::default())
        }

        fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            if let Some(trouble) = self.troubles.pop() {
                return Err(trouble);
            }
            self.did.push(approved.action().clone());
            Ok(self.place.clone())
        }

        fn settle(&mut self, _: Duration) -> Settled {
            Settled::Quiet
        }

        fn person_left(&mut self) {
            self.left = true;
        }
    }

    #[derive(Default)]
    struct Someone {
        wants_no_questions: bool,
        yes: bool,
        asked: usize,
        resumed: usize,
    }

    impl Person for Someone {
        fn show(&mut self, _: Scene) {}

        fn wants_no_questions(&self) -> bool {
            self.wants_no_questions
        }

        fn allows(&mut self, _: &Question, _: bool, _: &Signal) -> Consent {
            self.asked += 1;
            if self.yes { Consent::Yes } else { Consent::No }
        }

        fn answers(&mut self, _: &str, _: &str, _: &[String], _: &Signal) -> Option<crate::Wish> {
            None
        }

        fn wait_for_resume(&mut self, signal: &Signal) {
            self.resumed += 1;
            signal.resume();
        }

        fn wait_until_back(&mut self, signal: &Signal, _: Option<Instant>, left: &mut dyn FnMut()) {
            left();
            self.wait_for_resume(signal);
        }

        fn added(&mut self) -> Vec<crate::Wish> {
            vec![]
        }
    }

    #[test]
    fn an_app_that_asks_before_it_closes_is_not_closed() {
        let app = App {
            name: "Notes".into(),
            path: "Notes".into(),
        };
        let mut desk = Desk {
            place: Some("asks".into()),
            ..Desk::default()
        };
        let mut hands = Hands {
            desktop: &mut desk,
            person: &mut Someone::default(),
            judge: &|action, target, _| fake::go(action, target),
            signal: &Signal::default(),
            presenter: None,
            did: false,
            entered: false,
        };
        let outcome = Local::Close(app).carry_out(&Told::default(), &mut hands);
        let asks = "Notes asks something before it closes.\nSay \u{201c}click\u{201d} and the name of the button.";
        assert_eq!(outcome, Outcome::Said(asks.into()));
        assert!(End::Answered(asks.into()).app_asks());
        let about =
            "Say \u{201c}click\u{201d} and the name of the button. That works in every app.";
        assert!(!End::Answered(about.into()).app_asks(), "nothing waits");
    }

    /// They can scroll as often as they like, also if nobody knows whether anything moved.
    #[test]
    fn what_only_shows_something_is_never_one_too_many() {
        let unclear = Outcome::Stuck(Trouble::Unclear);
        for (troubles, expected) in [
            (vec![], Outcome::Done("Scrolled down".into())),
            (vec![Trouble::Unclear], unclear),
        ] {
            let mut desk = Desk {
                troubles,
                windows: 1,
                ..Desk::default()
            };
            let mut hands = Hands {
                desktop: &mut desk,
                person: &mut Someone::default(),
                judge: &|action, target, _| fake::go(action, target),
                signal: &Signal::default(),
                presenter: None,
                did: false,
                entered: false,
            };
            let scroll = read("scroll down").unwrap();
            let outcome = scroll.carry_out(&Told::default(), &mut hands);
            assert_eq!(outcome, expected);
            assert!(!hands.did, "{expected:?}");
        }
    }

    fn carry_out(
        text: &str,
        desk: &mut Desk,
        person: &mut Someone,
        judge: &dyn Fn(&Action, &Target, &Told) -> Verdict,
    ) -> Outcome {
        carry_out_this(&read(text).unwrap(), text, desk, person, judge)
    }

    fn carry_out_this(
        local: &Local,
        text: &str,
        desk: &mut Desk,
        person: &mut Someone,
        judge: &dyn Fn(&Action, &Target, &Told) -> Verdict,
    ) -> Outcome {
        let told = Told {
            words: Some(text.into()),
            ..Told::default()
        };
        let mut hands = Hands {
            desktop: desk,
            person,
            judge,
            signal: &Signal::default(),
            presenter: None,
            did: false,
            entered: false,
        };
        local.carry_out(&told, &mut hands)
    }

    fn go(action: &Action, target: &Target, told: &Told) -> Verdict {
        assert!(told.words.is_some());
        fake::go(action, target)
    }

    /// Every other app would have to say which windows it has.
    #[test]
    fn only_whoever_moves_windows_asks_all_apps_about_them() {
        for (text, around) in [
            ("scroll down", 0),
            ("set the volume to 40 percent", 0),
            ("put two windows side by side", 1),
            ("put this window on the left", 1),
        ] {
            let mut desk = Desk {
                windows: 2,
                ..Desk::default()
            };
            carry_out(text, &mut desk, &mut Someone::default(), &go);
            assert!(!desk.did.is_empty(), "{text}");
            assert_eq!(desk.looked_around, around, "{text}");
        }
    }

    #[test]
    fn does_it_and_says_so() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        let outcome = carry_out("mute", &mut desk, &mut person, &go);
        assert_eq!(outcome, Outcome::Done("The sound is off".into()));
        assert_eq!(desk.did, [Action::Adjust(Dial::SoundOff)]);
        // Reading the screen would only take time.
        assert_eq!(desk.looked, 0);

        desk.windows = 2;
        carry_out("side by side", &mut desk, &mut person, &go);
        assert_eq!((desk.did.len(), desk.looked), (3, 1));
    }

    /// A page that has just opened is made anew while somebody looks at it.
    #[test]
    fn scrolling_looks_once_more_when_the_page_has_changed() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        desk.windows = 2;
        for trouble in [Trouble::Gone, Trouble::Slow] {
            (desk.did, desk.looked) = (Vec::new(), 0);
            desk.troubles = vec![trouble.clone()];
            let outcome = carry_out("scroll down", &mut desk, &mut person, &go);
            assert_eq!(outcome, Outcome::Done("Scrolled down".into()));
            assert_eq!((desk.did.len(), desk.looked), (1, 2));
            // Not for ever, and not for anything else.
            let stuck = Outcome::Stuck(trouble.clone());
            for (text, troubles) in [("scroll down", 2), ("side by side", 1)] {
                desk.troubles = vec![trouble.clone(); troubles];
                assert_eq!(carry_out(text, &mut desk, &mut person, &go), stuck);
            }
        }
        desk.troubles = vec![Trouble::NoAnswer];
        carry_out("scroll down", &mut desk, &mut person, &go);
        assert_eq!(desk.did.len(), 1);
    }

    #[test]
    fn a_picture_of_the_window_in_front_is_of_its_app() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        desk.windows = 1;
        desk.place = Some("Desktop".into());
        let text = "take a screenshot of this window";
        let outcome = carry_out(text, &mut desk, &mut person, &go);
        assert_eq!(
            outcome,
            Outcome::Done("The screenshot is in Desktop".into())
        );
        // An app can show a message in front of its window, and the person means the message.
        assert_eq!(desk.did.len(), 1);
        let Action::Photograph(app, Some(_)) = &desk.did[0] else {
            panic!("{:?}", desk.did)
        };
        assert_eq!(app, "Notes");

        desk.windows = 0;
        let outcome = carry_out(text, &mut desk, &mut person, &go);
        assert!(matches!(outcome, Outcome::Said(_)), "{outcome:?}");
        assert_eq!(desk.did.len(), 1, "never the whole screen instead");
    }

    #[test]
    fn says_what_is_missing() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        for (windows, text, expected) in [
            (0, "left half", "There is no window in front"),
            (1, "side by side", "There is only one window"),
        ] {
            desk.windows = windows;
            let outcome = carry_out(text, &mut desk, &mut person, &go);
            let Outcome::Said(words) = outcome else {
                panic!("{outcome:?}")
            };
            assert!(words.starts_with(expected), "{words}");
        }
        assert!(desk.did.is_empty());
    }

    #[test]
    fn no_way_around_the_rules() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        let never = |_: &Action, _: &Target, _: &Told| Verdict::Never("You hid this app.".into());
        let outcome = carry_out("mute", &mut desk, &mut person, &never);
        assert_eq!(outcome, Outcome::Said("You hid this app.".into()));

        let ask =
            |action: &Action, target: &Target, _: &Told| fake::ask(action, target, "Delete it?");
        assert_eq!(
            carry_out("mute", &mut desk, &mut person, &ask),
            Outcome::Refused
        );
        assert!(desk.did.is_empty());
        person.yes = true;
        let outcome = carry_out("mute", &mut desk, &mut person, &ask);
        assert!(matches!(outcome, Outcome::Done(_)));
        assert_eq!((desk.did.len(), person.asked), (1, 2));
    }

    /// The order is what the question is about. Whoever gave it says yes once.
    #[test]
    fn safe_mode_asks_about_what_was_ordered_and_only_if_it_is_sensitive() {
        for (title, asked) in [("Delete it?", 1), ("Sure?", 0)] {
            let judge = |action: &Action, target: &Target, told: &Told| match &told.words {
                Some(words) if words.contains("quit") => fake::go(action, target),
                _ => fake::ask(action, target, title),
            };
            for wants_no_questions in [false, true] {
                let mut desk = Desk::default();
                let mut person = Someone {
                    yes: true,
                    wants_no_questions,
                    ..Someone::default()
                };
                let notes = App {
                    name: "Notes".into(),
                    path: "/Apps/Notes.app".into(),
                };
                let outcome = carry_out_this(
                    &Local::End(notes),
                    "force quit the notes",
                    &mut desk,
                    &mut person,
                    &judge,
                );
                assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
                let expected = if wants_no_questions { 0 } else { asked };
                assert_eq!((desk.did.len(), person.asked), (1, expected), "{title}");
            }
        }
    }

    #[test]
    fn whoever_wants_no_questions_gets_what_they_ordered_and_nothing_else() {
        let mut desk = Desk::default();
        let mut person = Someone {
            wants_no_questions: true,
            ..Someone::default()
        };
        let ask = |action: &Action, target: &Target, _: &Told| fake::ask(action, target, "Sure?");
        let outcome = carry_out("mute", &mut desk, &mut person, &ask);
        assert!(matches!(outcome, Outcome::Done(_)), "{outcome:?}");
        assert_eq!((desk.did.len(), person.asked), (1, 0));

        let deletes = |_: &Action, _: &Target, told: &Told| {
            let button = crate::screen::Control {
                role: crate::screen::Role::Button,
                name: "Delete".into(),
                enabled: true,
                ..Default::default()
            };
            let target = Target {
                language: Some("en".into()),
                control: Some(button),
                ..Target::default()
            };
            let press = Action::Press(crate::screen::ControlId(1));
            crate::safety::Rules::default().judge(&press, &target, told)
        };
        let outcome = carry_out("mute", &mut desk, &mut person, &deletes);
        let Outcome::Said(why) = outcome else {
            panic!("{outcome:?}")
        };
        assert!(why.contains("you did not ask for it"), "{why}");
        assert_eq!((desk.did.len(), person.asked), (1, 0));
    }

    #[test]
    fn waits_while_the_person_speaks_and_never_repeats_what_may_have_worked() {
        let (mut desk, mut person) = (Desk::default(), Someone::default());
        desk.troubles = vec![Trouble::Paused];
        let outcome = carry_out("mute", &mut desk, &mut person, &go);
        assert!(matches!(outcome, Outcome::Done(_)));
        assert_eq!((desk.did.len(), person.resumed), (1, 1));
        assert!(
            desk.left,
            "the computer may lock itself if they do not come back"
        );

        desk.troubles = vec![Trouble::Unclear];
        let outcome = carry_out("next song", &mut desk, &mut person, &go);
        assert_eq!(outcome, Outcome::Stuck(Trouble::Unclear));
        assert_eq!(desk.did.len(), 1);

        desk.troubles = vec![Trouble::Locked];
        let outcome = carry_out("next song", &mut desk, &mut person, &go);
        assert_eq!(outcome, Outcome::Stuck(Trouble::Locked));

        desk.troubles = vec![Trouble::Stopped];
        let outcome = carry_out("next song", &mut desk, &mut person, &go);
        assert_eq!(outcome, Outcome::Stopped);
    }

    fn window(id: u64, dialog: bool) -> Window {
        Window {
            id: WindowId(id),
            dialog,
            ..Window::default()
        }
    }

    #[test]
    #[expect(clippy::too_many_lines, reason = "a list of cases")]
    fn understands_what_people_say() {
        use Dial::*;
        let all = [
            (
                Local::Adjust(SoundOff),
                "mute, Mute the sound!, please mute my computer, turn off the sound, turn the volume off",
            ),
            (
                Local::Adjust(SoundOn),
                "unmute, turn the sound on, unmute my mac",
            ),
            (
                Local::Adjust(Louder),
                "louder, volume up, turn it up, turn up the volume, could you turn the volume up?",
            ),
            (
                Local::Adjust(Quieter),
                "quieter, volume down, turn it down, lower the volume, make it quieter",
            ),
            (
                Local::Adjust(Brighter),
                "brighter, increase the brightness, make the screen brighter",
            ),
            (
                Local::Adjust(Darker),
                "dim the screen, brightness down, make the screen darker",
            ),
            (
                Local::Adjust(PlayOrPause),
                "play, pause, pause the music, play music",
            ),
            (
                Local::Adjust(NextTrack),
                "next song, skip this song, next track",
            ),
            (
                Local::Adjust(PreviousTrack),
                "previous song, previous track",
            ),
            (
                Local::Adjust(DarkMode),
                "dark mode, turn on dark mode, Switch to dark mode., turn light mode off, enable dark mode",
            ),
            (
                Local::Adjust(LightMode),
                "light mode, turn dark mode off, switch to light mode",
            ),
            (
                Local::Arrange(Position::Left),
                "put this on the left, move this window to the left, left half, snap left, put it on the left side, put this window left",
            ),
            (
                Local::Arrange(Position::Right),
                "put this window on the right, move it right, right half",
            ),
            (
                Local::Arrange(Position::Full),
                "maximize, maximise this window, fill the screen",
            ),
            (
                Local::Arrange(Position::Minimized),
                "minimize, minimise this window, hide this window",
            ),
            (
                Local::Adjust(Dial::Volume(40)),
                "volume 40, Volume 40%., volume to 40, volume at forty percent, set the volume to 40, set volume 40 percent, \
                 set the volume to forty percent, turn the volume to 40 %, turn down the volume to 40, \
                 turn the volume down to 40, lower the volume to 40, make the volume 40 percent, sound to 40, \
                 can you set the sound to 40 percent please",
            ),
            (
                Local::Adjust(Dial::Volume(4)),
                "volume 4, volume to 4, set the volume to four percent",
            ),
            (
                Local::Adjust(Dial::Volume(0)),
                "volume zero, set the volume to 0",
            ),
            (
                Local::Adjust(Dial::Volume(100)),
                "volume 100, volume to one hundred, set the volume to a hundred percent",
            ),
            (
                Local::Adjust(Dial::Brightness(40)),
                "brightness 40, set brightness to 40, set the screen brightness to forty percent, \
                 turn the brightness up to 40",
            ),
            (
                Local::Arrange(Position::FullScreen),
                "full screen, Fullscreen., go full screen, enter full screen mode, make this window full screen, \
                 put it in full screen, turn on full screen",
            ),
            (
                Local::Arrange(Position::NoFullScreen),
                "leave full screen, exit full screen, exit fullscreen, please leave the full screen mode, \
                 turn off full screen, get out of full screen",
            ),
            (
                Local::Arrange(Position::NextDisplay),
                "move this window to the other screen, put it on the other display, move the window to the next monitor, \
                 send this to another screen",
            ),
            (
                Local::SideBySide,
                "side by side, put these two windows side by side, put my windows side by side, Put them side by side., \
                 put these side by side, place both side by side, arrange them both side by side, \
                 put both of them side by side",
            ),
            (
                Local::Adjust(Screenshot),
                "screenshot, take a screenshot, Take a screenshot., take screenshot, take screenshots, make a screen shot, \
                 could you take a screenshot now?, capture the screen, take a picture of the screen, \
                 take a screenshot of my screen, save a screenshot of this",
            ),
            (
                Local::Adjust(OpenScreenshot),
                "open the screenshot, Open screenshot., open that screenshot, can you open the screenshot?, show me the screenshot, \
                 show the last screenshot, open the latest screen shot, open the screenshot now, \
                 open the screenshot you took, open the screenshot that you just took, open the screenshot that you just saved",
            ),
            (
                Local::Open(Folder::Downloads),
                "open downloads, Open Downloads., open my downloads, open the downloads folder, please open my downloads folder, \
                 open the download folder, show my downloads, show me my downloads, can you open the downloads folder?, \
                 open the folder downloads, open up my downloads, open downloads now, open downloads in finder, \
                 open the downloads folder in file explorer",
            ),
            (
                Local::Open(Folder::Documents),
                "open documents, open my documents, show me the documents folder, open the document folder",
            ),
            (
                Local::Open(Folder::Desktop),
                "open the desktop folder, show the folder desktop",
            ),
            (
                Local::Open(Folder::Pictures),
                "open the pictures folder, open my picture folder",
            ),
            (Local::Open(Folder::Music), "open the music folder"),
            (
                Local::Open(Folder::Videos),
                "open the videos folder, open my video folder, open the movies folder",
            ),
            (
                Local::Open(Folder::Home),
                "open my home folder, show the user folder",
            ),
            (
                Local::Open(Folder::Trash),
                "open the trash, open the trash can, show me the trash, open the recycle bin, open the bin, open the trash folder",
            ),
            (Local::Scroll(Direction::Down), "scroll down, page down"),
            (Local::Scroll(Direction::Up), "scroll up"),
        ];
        for (local, texts) in all {
            for text in texts.split(", ") {
                assert_eq!(read(text), Some(local.clone()), "{text}");
            }
        }
    }

    #[test]
    fn anything_more_is_left_to_the_ai() {
        for text in [
            "open the screenshot folder",
            "open the screenshot app",
            "open the screenshot in the mail",
            "open the screenshot from yesterday",
            "open the screenshot that Kim sent",
            "open the screenshots",
            "open both screenshots",
            // An app can be called so, or a page of the program in front.
            "open music",
            "open pictures",
            "open the desktop",
            "show the desktop",
            "open home",
            "open the downloads page",
            "open downloads in the browser",
            // In a window for choosing a file it means that one.
            "go to downloads",
            "downloads",
            "downloads folder",
            "open the folder",
            "open the last download",
            "open the documents folder on the server",
            "open the downloads folder and sort it",
            "empty the trash",
            "do not open the downloads",
            "open the first screenshot",
            "do not open the screenshot",
            "show me how to take a screenshot",
            "",
            "please",
            "the",
            "left",
            "right",
            "sound",
            "volume",
            "mode",
            "put this in the trash",
            "move this to the left folder",
            "mute Sam",
            "mute the call and leave",
            "turn off dark mode in the editor",
            "do not mute",
            "play chess",
            "scroll down to the comments",
            "put mail left and notes right",
            "minimize costs",
            "turn off",
            "turn on",
            "go dark on social media",
            "take a picture",
            "take the screen",
            "take a screenshot and send it to Sam",
            "do not take a screenshot",
            "make the video full screen",
            "show them side by side",
            "show both side by side",
            "put the photos side by side",
            "why is this full screen",
            "move this file to the other screen",
            "move this to the other folder",
            "the other screen",
            "volume 140",
            "volume -10",
            "volume to",
            "volume too",
            "volume for",
            "turn up the volume by 10",
            "turn the volume up 10",
            "raise the volume 10",
            "volume 40 and play music",
            "volume 4 of the lexicon",
            "sound 40",
            "audio 12",
            "set the volume of the call to 40",
            "set 40",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn works_on_the_windows_that_the_person_sees() {
        let mut look = Look {
            window: Some(window(1, false)),
            others: vec![window(2, true), window(3, false), window(4, false)],
            ..Look::default()
        };
        let left = Local::Arrange(Position::Left);
        let arrange = |id, position| Action::Arrange(WindowId(id), position);
        assert_eq!(left.actions(&look), Ok(vec![arrange(1, Position::Left)]));
        // A dialog cannot be half of a screen.
        assert_eq!(
            Local::SideBySide.actions(&look),
            Ok(vec![
                arrange(1, Position::Left),
                arrange(3, Position::RightOf(WindowId(1)))
            ])
        );
        look.others[1].minimized = true;
        let right = arrange(4, Position::RightOf(WindowId(1)));
        assert_eq!(Local::SideBySide.actions(&look).unwrap()[1], right);
        // One window is another matter. What is behind a dialog can belong to another app.
        look.window = Some(window(5, true));
        assert_eq!(left.actions(&look), Ok(vec![arrange(5, Position::Left)]));
        // Windows can call one the front window that nobody sees any more.
        look.window.as_mut().unwrap().minimized = true;
        assert_eq!(left.actions(&look), Ok(vec![arrange(4, Position::Left)]));
        look.window = Some(window(1, false));
        look.others.truncate(1);
        assert_eq!(Local::SideBySide.actions(&look), Err(Missing::SecondWindow));
        look.window = None;
        assert_eq!(left.actions(&look), Err(Missing::Window));
        let scroll = Local::Scroll(Direction::Down);
        assert_eq!(scroll.actions(&look), Err(Missing::Window));
        let mute = Local::Adjust(Dial::SoundOff);
        assert_eq!(
            mute.actions(&look),
            Ok(vec![Action::Adjust(Dial::SoundOff)])
        );
        assert!(!mute.needs_look() && scroll.needs_look());
        let notes = App {
            name: "Notes".into(),
            path: "/Apps/Notes.app".into(),
        };
        let end = Local::End(notes);
        assert!(!end.needs_look(), "what hangs gives no answer");
    }

    #[test]
    fn suggests_only_what_it_understands() {
        assert_eq!(suggest("dark"), ["Turn on dark mode"]);
        assert_eq!(
            suggest("Turn on"),
            [
                "Turn on the sound",
                "Turn on dark mode",
                "Turn on light mode"
            ]
        );
        assert_eq!(
            suggest("put"),
            [
                "Put this window on the left",
                "Put this window on the right",
                "Put two windows side by side"
            ]
        );
        assert_eq!(suggest("mu"), ["Mute the sound"]);
        for text in ["", " ", "m", "xyz", "mute the sound for Sam"] {
            assert!(suggest(text).is_empty(), "{text}");
        }
        for letter in 'a'..='z' {
            for second in 'a'..='z' {
                for label in suggest(&format!("{letter}{second}")) {
                    let local = read(label).unwrap_or_else(|| panic!("{label}"));
                    assert!(!local.done().is_empty(), "{label}");
                }
            }
        }
    }

    #[test]
    fn says_where_the_screenshot_is() {
        let mut desk = Desk {
            place: Some("Desktop".into()),
            ..Desk::default()
        };
        let outcome = carry_out("take a screenshot", &mut desk, &mut Someone::default(), &go);
        assert_eq!(
            outcome,
            Outcome::Done("The screenshot is in Desktop".into())
        );
        assert_eq!(desk.looked, 0, "it does not matter what is in front");
    }

    #[test]
    fn says_what_was_done() {
        let app = App {
            name: "Notes".into(),
            path: "/Apps/Notes.app".into(),
        };
        assert_eq!(Local::Close(app.clone()).done(), "Closed Notes");
        assert_eq!(Local::End(app).done(), "Ended Notes");
        assert_eq!(Local::Adjust(Dial::DarkMode).done(), "Dark mode is on");
    }
}
