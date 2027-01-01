//! What a person says about the windows of openctrl itself. Whatever else they say is for the app behind those.

use crate::film::FilmWindow;
use crate::panel::Panel;
use crate::photo::PhotoWindow;
use crate::place::{Edge, Over};
use crate::settings::SettingsWindow;
use crate::setup::SetupWindow;
use crate::studio::{AreaWindow, LibraryWindow};
use gpui::{AnyWindowHandle, App, Render, WindowHandle};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Own {
    /// The one in front. Without one, the words are for an app.
    Close,
    Minimize,
    Settings,
    /// The bar goes to these edges, or back to where it was at first.
    Move(Vec<Edge>),
    /// The bar goes to another display.
    Over(Over),
}

/// `words` are in small letters, without signs and without "please" and "the".
pub fn read(words: &[String]) -> Option<Own> {
    // "openctrl's" comes as two words.
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let words: Vec<_> = words.into_iter().filter(|word| *word != "s").collect();
    match words[..] {
        ["openctrl", "settings"] => Some(Own::Settings),
        ["close", ref what @ ..] if is_window(what) => Some(Own::Close),
        ["minimize" | "minimise", ref what @ ..] if is_window(what) => Some(Own::Minimize),
        ["open", "up", ref what @ ..]
        | ["show", "me", ref what @ ..]
        | ["open" | "show", ref what @ ..]
            if are_own_settings(what) =>
        {
            Some(Own::Settings)
        }
        ["move" | "put", "bar", ref to @ ..] => {
            let over = over(to).map(Own::Over);
            over.or_else(|| edges(to).map(Own::Move))
        }
        ["send" | "bring", "bar", ref to @ ..] => over(to).map(Own::Over),
        _ => None,
    }
}

/// Whether they want to be rid of what openctrl drew on the screen. The same words as for `read`, and only while there is something.
pub fn clears_the_sketch(words: &[String]) -> bool {
    const DRAWN: [&str; 14] = [
        "drawing", "drawings", "sketch", "sketches", "board", "mark", "marks", "arrow", "arrows",
        "box", "boxes", "circle", "circles", "frame",
    ];
    const IT: [&str; 6] = ["it", "that", "this", "everything", "all", "screen"];
    const BETWEEN: [&str; 7] = ["your", "those", "these", "from", "off", "on", "up"];
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let (what, is_clear) = match words[..] {
        ["clear" | "erase" | "wipe", ref what @ ..]
        | ["take", "away", ref what @ ..]
        | ["take", ref what @ .., "away"] => (what, true),
        // "Delete that" can be meant for what is chosen in the app.
        ["remove" | "delete" | "hide" | "close", ref what @ ..]
        | ["get", "rid", "of", ref what @ ..] => (what, false),
        _ => return false,
    };
    let is_drawn = |word: &&str| DRAWN.contains(word);
    let is_it = |word: &&str| IT.contains(word);
    let is_known = |word: &&str| is_drawn(word) || is_it(word) || BETWEEN.contains(word);
    what.iter().all(is_known)
        && what
            .iter()
            .any(|word| is_drawn(word) || is_clear && is_it(word))
}

/// Only of the window that is in front.
fn is_window(what: &[&str]) -> bool {
    const IT: [&str; 7] = [
        "it", "this", "that", "window", "settings", "your", "openctrl",
    ];
    what.iter().all(|word| IT.contains(word))
}

/// Any others are those of the computer or of an app.
fn are_own_settings(what: &[&str]) -> bool {
    matches!(
        what,
        ["your" | "openctrl", "settings"]
            | ["your", "own", "settings"]
            | ["settings", "of", "openctrl"]
            | ["open", "control", "settings"] // how it sounds
    )
}

/// "To the right screen", but "to the right side of the screen" is an edge.
fn over(to: &[&str]) -> Option<Over> {
    const BETWEEN: [&str; 6] = ["over", "to", "on", "onto", "at", "my"];
    let words = to.iter().filter(|word| !BETWEEN.contains(word));
    let words: Vec<_> = words.copied().collect();
    let which = match words[..] {
        [which, "screen" | "display" | "monitor"] | ["screen" | "display" | "monitor", which] => {
            which
        }
        _ => return None,
    };
    match which {
        "other" | "next" | "second" | "another" => Some(Over::Next),
        "left" => Some(Over::Left),
        "right" => Some(Over::Right),
        _ => None,
    }
}

fn edges(to: &[&str]) -> Option<Vec<Edge>> {
    const BETWEEN: [&str; 13] = [
        "to", "at", "on", "in", "into", "of", "a", "further", "more", "screen", "side", "edge",
        "corner",
    ];
    let (mut edges, mut is_first_place) = (Vec::new(), false);
    for word in to {
        edges.push(match *word {
            "top" | "up" | "upper" => Edge::Top,
            "bottom" | "down" | "lower" => Edge::Bottom,
            "left" => Edge::Left,
            "right" => Edge::Right,
            "back" | "middle" | "center" | "centre" => {
                is_first_place = true;
                continue;
            }
            word if BETWEEN.contains(&word) => continue,
            _ => return None,
        });
    }
    let has = |edge| edges.contains(&edge);
    let is_both = has(Edge::Top) && has(Edge::Bottom) || has(Edge::Left) && has(Edge::Right);
    (!is_both && (is_first_place || !edges.is_empty())).then_some(edges)
}

/// The one that the person works in, if there is one. The bar and its numbers only float above the others.
pub fn in_front(cx: &mut App) -> Option<AnyWindowHandle> {
    let is_one = |it: &AnyWindowHandle| {
        it.downcast::<SettingsWindow>().is_some()
            || it.downcast::<SetupWindow>().is_some()
            || it.downcast::<PhotoWindow>().is_some()
            || it.downcast::<FilmWindow>().is_some()
            || it.downcast::<AreaWindow>().is_some()
            || it.downcast::<LibraryWindow>().is_some()
    };
    let active = cx.active_window();
    let mut all = cx.windows().into_iter().filter(is_one);
    all.find(|it| {
        let panel = it.update(cx, |_, window, _| Panel::of(window)).ok();
        match panel.flatten() {
            Some(panel) => panel.is_in_front(),
            None => active == Some(*it),
        }
    })
}

/// openctrl has no icon in the Dock and often no window, so the system does not do that by itself.
pub fn bring_to_front<V: Render>(window: WindowHandle<V>, cx: &mut App) {
    cx.activate(true);
    let _ = window.update(cx, |_, window, _| window.activate_window());
    cx.spawn(async move |cx| {
        let panel = window.update(cx, |_, window, _| Panel::of(window));
        if let Ok(Some(panel)) = panel {
            panel.restore();
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::Edge::{Bottom, Left, Right, Top};

    fn own(text: &str) -> Option<Own> {
        let words: Vec<_> = text.split(' ').map(String::from).collect();
        read(&words)
    }

    #[test]
    fn a_window_of_openctrl_can_be_closed_and_minimized() {
        for (does, means) in [("close", Own::Close), ("minimize", Own::Minimize)] {
            for what in [
                "",
                "it",
                "this",
                "that",
                "window",
                "this window",
                "settings",
                "your settings",
                "openctrl settings",
                "openctrl s settings",
                "settings window",
            ] {
                let text = format!("{does} {what}");
                assert_eq!(own(text.trim()), Some(means.clone()), "{text}");
            }
            for what in ["tab", "all windows", "mail", "other window", "settings app"] {
                assert_eq!(own(&format!("{does} {what}")), None, "{what}");
            }
        }
    }

    /// "The settings" and "my settings" are those of the computer.
    #[test]
    fn only_its_own_settings_are_meant_by_name() {
        for text in [
            "open your settings",
            "show me your settings",
            "show your settings",
            "open up your settings",
            "open openctrl settings",
            "open openctrl s settings",
            "open settings of openctrl",
            "open open control settings",
            "openctrl settings",
            "openctrl s settings",
        ] {
            assert_eq!(own(text), Some(Own::Settings), "{text}");
        }
        for text in [
            "open settings",
            "open my settings",
            "show settings",
            "open mail settings",
            "open your mail",
            "your settings",
            "change your settings",
            "open control settings",
        ] {
            assert_eq!(own(text), None, "{text}");
        }
    }

    #[test]
    fn the_bar_goes_where_they_send_it() {
        for (text, edges) in [
            ("move bar down", vec![Bottom]),
            ("move bar to bottom", vec![Bottom]),
            ("put bar at top of screen", vec![Top]),
            ("move bar to left", vec![Left]),
            ("move bar to right side", vec![Right]),
            ("put bar in upper right corner", vec![Top, Right]),
            ("move bar further down", vec![Bottom]),
            ("move bar back", vec![]),
            ("put bar in middle", vec![]),
            ("move bar to right side of screen", vec![Right]),
            ("put bar at left edge of screen", vec![Left]),
        ] {
            assert_eq!(own(text), Some(Own::Move(edges)), "{text}");
        }
        for (text, over) in [
            ("move bar to other screen", Over::Next),
            ("put bar on next display", Over::Next),
            ("move bar over to second monitor", Over::Next),
            ("send bar to other screen", Over::Next),
            ("bring bar to my other screen", Over::Next),
            ("put bar on right screen", Over::Right),
            ("move bar to screen on left", Over::Left),
            ("move bar to left monitor", Over::Left),
        ] {
            assert_eq!(own(text), Some(Own::Over(over)), "{text}");
        }
        for text in [
            "move bar",
            "move bar up and down",
            "move bar up down",
            "put bar at left right",
            "move bar to second page",
            "move window down",
            "move bar chart down",
            "put sam in bar",
            "move bar to other page",
            "bring bar down to other side",
            "move bar to screen",
        ] {
            assert_eq!(own(text), None, "{text}");
        }
    }

    #[test]
    fn what_was_drawn_goes_when_they_say_so() {
        let clears = |text: &str| {
            let words: Vec<_> = text.split(' ').map(String::from).collect();
            clears_the_sketch(&words)
        };
        for text in [
            "clear that",
            "clear it",
            "clear this",
            "clear screen",
            "clear drawing",
            "remove drawing",
            "remove drawing from screen",
            "remove arrow",
            "remove that arrow",
            "take drawing away",
            "take away drawing",
            "take that away",
            "erase that",
            "erase everything",
            "wipe board",
            "delete drawing",
            "hide drawing",
            "hide your drawing",
            "close board",
            "close drawing",
            "get rid of drawing",
            "clear all marks",
            "clear up drawing",
        ] {
            assert!(clears(text), "{text}");
        }
        // These are for the app, also while something is drawn.
        for text in [
            "clear",
            "delete it",
            "delete that",
            "delete this",
            "remove",
            "close it",
            "hide it",
            "clear my calendar",
            "clear search field",
            "clear history",
            "delete drawing in notes",
            "remove first row",
            "take that",
            "take a screenshot",
            "take me away",
            "draw that",
            "remove board meeting",
            "delete",
        ] {
            assert!(!clears(text), "{text}");
        }
    }
}
