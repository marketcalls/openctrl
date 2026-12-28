//! What a step does, in plain words for the person, and why it did not work, for the AI.

use crate::action::{Action, Dial, Direction};
use crate::ai::AiTrouble;
use crate::screen::{Control, Target, Trouble, visible};
use crate::spoken::plain_words;
use std::time::Duration;

/// Such as "Pressing Reply". The names come from the control that would really be reached, not from the AI.
pub(super) fn doing(action: &Action, target: &Target) -> String {
    let control = name(target.control.as_ref());
    match action {
        Action::OpenApp(name) => format!("Opening {}", app(target, name)),
        Action::CloseApp(name) => format!("Closing {}", app(target, name)),
        Action::OpenUrl(address) => format!("Opening {}", address.host()),
        Action::FocusWindow(_) => format!("Going to {}", window(target)),
        Action::Arrange(..) => format!("Moving {}", window(target)),
        Action::Adjust(dial) => adjusting(*dial).into(),
        Action::Photograph(name) => format!("Taking a screenshot of {}", app(target, name)),
        Action::Press(_) => format!("Pressing {control}"),
        Action::DoubleClick(_) => format!("Double-clicking {control}"),
        Action::RightClick(_) => format!("Right-clicking {control}"),
        Action::Hover(_) => format!("Pointing at {control}"),
        Action::SetValue(..) => format!("Filling in {control}"),
        Action::Type(..) => format!("Typing in {control}"),
        Action::ReadText(_) => format!("Reading {control}"),
        Action::Menu(names) => match &target.control {
            Some(item) => format!("Choosing {}", name(Some(item))),
            None => format!("Choosing {}", short(&names.join(", "), NAME)),
        },
        Action::Drag { .. } => format!("Dragging {control} to {}", name(target.drop.as_ref())),
        Action::Draw(..) => format!("Drawing in {}", window(target)),
        Action::Scroll { direction, .. } => format!("Scrolling {}", way(*direction)),
        Action::Key(_, keys) => match (&target.pressed_by_key, target.menu_item.last()) {
            (Some(button), _) => format!("Pressing {}", name(Some(button))),
            (None, Some(item)) => format!("Choosing {}", short(item, NAME)),
            (None, None) if keys.main || keys.alt || keys.other => {
                format!("Using a shortcut in {control}")
            }
            (None, None) => format!("Pressing the {} key in {control}", short(&keys.key, NAME)),
        },
        Action::ClickAt { .. } => match &target.control {
            Some(_) => format!("Clicking {control}"),
            None => format!("Clicking in {}", window(target)),
        },
        Action::WaitFor(..) => format!("Waiting for {}", window(target)),
    }
}

const NAME: usize = 40;
const TITLE: usize = 80;

fn name(control: Option<&Control>) -> String {
    match control.map(|control| short(&control.name, NAME)) {
        Some(name) if !name.is_empty() => name,
        _ => "something without a name".into(),
    }
}

fn app(target: &Target, called: &str) -> String {
    match target.app.name.is_empty() {
        true => short(called, NAME),
        false => short(&target.app.name, NAME),
    }
}

fn window(target: &Target) -> String {
    let title = target.window.as_ref().map(|w| short(&w.title, NAME));
    let title = title.filter(|title| !title.is_empty());
    title.unwrap_or_else(|| app(target, "the app"))
}

fn adjusting(dial: Dial) -> &'static str {
    match dial {
        Dial::Louder => "Turning the sound up",
        Dial::Quieter => "Turning the sound down",
        Dial::SoundOff => "Turning the sound off",
        Dial::SoundOn => "Turning the sound on",
        Dial::Brighter => "Making the display brighter",
        Dial::Darker => "Making the display darker",
        Dial::PlayOrPause => "Playing or pausing",
        Dial::NextTrack => "Going to the next track",
        Dial::PreviousTrack => "Going to the previous track",
        Dial::DarkMode => "Turning on dark mode",
        Dial::LightMode => "Turning on light mode",
        Dial::Screenshot => "Taking a screenshot",
    }
}

fn way(direction: Direction) -> &'static str {
    match direction {
        Direction::Up => "up",
        Direction::Down => "down",
        Direction::Left => "left",
        Direction::Right => "right",
    }
}

/// Whether an AI only says what it is about to do. It never asks more than one request too much, so it may be wrong at times.
pub(super) fn announces(said: &str) -> bool {
    const COMES_NEXT: [&str; 12] = [
        "i will",
        "ill",
        "let me",
        "im going to",
        "i am going to",
        "im about to",
        "now i",
        "next i",
        "first i",
        "then i",
        "lets",
        "proceeding to",
    ];
    let end = said.trim_end();
    if end.ends_with([':', '…']) || end.ends_with("...") {
        return true;
    }
    let mut sentences = end.split_inclusive(['.', '!', '?', '\n']);
    let last = sentences.rfind(|it| !it.trim().is_empty());
    let words = plain_words(last.unwrap_or_default());
    let all = words.join(" ");
    let order = ["now", "next", "first", "then", "so", "ok", "okay"];
    let rest = words
        .iter()
        .skip_while(|word| order.contains(&word.as_str()));
    let rest = rest.cloned().collect::<Vec<_>>().join(" ");
    COMES_NEXT.iter().any(|begins| {
        let begins = format!("{begins} ");
        all.starts_with(&begins) || rest.starts_with(&begins)
    })
}

/// The task in a few words.
pub(super) fn title(words: &str) -> String {
    short(words, TITLE)
}

fn short(text: &str, limit: usize) -> String {
    let text = visible(text);
    if text.chars().nth(limit).is_none() {
        return text;
    }
    let start: String = text.chars().take(limit - 1).collect();
    format!("{}…", start.trim_end())
}

/// What the bar says while openctrl waits for the AI service.
pub(super) fn waiting(trouble: &AiTrouble, time: Duration) -> String {
    let time = match time.as_secs_f32().ceil() {
        1.0 => "1 second".into(),
        seconds => format!("{seconds} seconds"),
    };
    match trouble {
        AiTrouble::NoInternet => format!("No internet connection. I try again in {time}"),
        AiTrouble::Unreachable(_) => {
            format!("Your AI service does not answer. I try again in {time}")
        }
        _ => format!("Your AI service needs {time}"),
    }
}

pub(super) fn why(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Gone => GONE.into(),
        Trouble::Several => "More than one control fits. Find another way to the right one.".into(),
        // Without its name, because it may be private.
        Trouble::LostFocus(_) => "Something else came to the front.".into(),
        Trouble::NoAnswer => "The app did not answer in time.".into(),
        Trouble::NotPermitted(what) => format!("The system does not allow it: {what}"),
        Trouble::OutOfReach(why) => format!("This window is out of reach for openctrl. {why}"),
        Trouble::Unclear => "Nobody knows whether it worked.".into(),
        Trouble::Stopped | Trouble::Paused => "The person interrupted it.".into(),
        Trouble::Failed(why) => why.clone(),
    }
}

const GONE: &str =
    "The control is not there any more, or it changed, or the newest list has no such number.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Keys;
    use crate::screen::{ControlId, Running, Window};

    fn called(name: &str) -> Option<Control> {
        Some(Control {
            name: name.into(),
            ..Control::default()
        })
    }

    #[test]
    fn a_key_is_named_after_what_it_does() {
        let id = ControlId(0);
        let paste = |key: &str, main| {
            let key = key.into();
            let keys = Keys {
                key,
                main,
                ..Keys::default()
            };
            Action::Key(id, keys)
        };
        let mut target = Target {
            control: called("Message"),
            ..Target::default()
        };
        assert_eq!(
            doing(&paste("return", false), &target),
            "Pressing the return key in Message"
        );
        assert_eq!(
            doing(&paste("k", true), &target),
            "Using a shortcut in Message"
        );
        target.menu_item = vec!["Edit".into(), "Paste".into()];
        assert_eq!(doing(&paste("v", true), &target), "Choosing Paste");
        target.pressed_by_key = called("Send");
        assert_eq!(doing(&paste("return", false), &target), "Pressing Send");
    }

    #[test]
    fn the_app_that_really_opens_is_named() {
        let open = Action::OpenApp("Notes".into());
        let app = Running {
            name: "Fake Notes".into(),
            ..Running::default()
        };
        let target = Target {
            app,
            ..Target::default()
        };
        assert_eq!(doing(&open, &target), "Opening Fake Notes");
        assert_eq!(doing(&open, &Target::default()), "Opening Notes");
    }

    #[test]
    fn a_name_from_the_screen_stays_short_and_on_one_line() {
        let mut target = Target {
            control: called("Reply\nand then a very long story that nobody wants to read"),
            ..Target::default()
        };
        let press = Action::Press(ControlId(0));
        assert_eq!(
            doing(&press, &target),
            "Pressing Reply and then a very long story that n…"
        );
        target.control = called(" ");
        assert_eq!(doing(&press, &target), "Pressing something without a name");
        let title = "Inbox".into();
        target.control = None;
        target.window = Some(Window {
            title,
            ..Window::default()
        });
        let click = Action::ClickAt { x: 0.0, y: 0.0 };
        assert_eq!(doing(&click, &target), "Clicking in Inbox");
    }
}
