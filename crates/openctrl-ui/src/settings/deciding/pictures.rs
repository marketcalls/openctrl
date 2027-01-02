//! Every state of "How it decides", in light and in dark, as `crate::pictures` draws the other pages.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::*;
use crate::home::tests::{FakeHome, FakeShortcuts};
use crate::pictures::save;
use crate::settings::{self, Page, SettingsWindow, View};
use crate::updates::tests::{FakeUpdater, updates};
use gpui::{HeadlessAppContext, WindowHandle};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::settings::{Appearance, Settings};
use std::rc::Rc;
use std::sync::Arc;

struct Case {
    name: &'static str,
    deciding: Deciding,
    there: &'static [KeyOf],
    locked: Option<&'static str>,
    height: f32,
    after: fn(&mut DecidingForm, &mut Window, &mut Context<DecidingForm>),
}

const USUAL: Case = Case {
    name: "alone",
    deciding: Deciding::AiOnly,
    there: &[],
    locked: None,
    height: 720.0, // all of it at once, as in the design
    after: |_, _, _| {},
};

const CASES: [Case; 9] = [
    USUAL,
    Case {
        name: "wanted",
        deciding: Deciding::DecisionsFirst,
        ..USUAL
    },
    Case {
        name: "menu",
        deciding: Deciding::DecisionsFirst,
        there: &[KeyOf::OpenAi],
        height: 1100.0, // or there is no room below the button
        after: |form, window, cx| {
            form.ask_at(DecisionsFrom::Gemini, window, cx);
            form.from.update(cx, |from, cx| from.open(cx));
        },
        ..USUAL
    },
    Case {
        name: "kept",
        deciding: Deciding::DecisionsFirst,
        there: &[KeyOf::Google],
        ..USUAL
    },
    Case {
        name: "usual-size",
        deciding: Deciding::DecisionsFirst,
        there: &[KeyOf::OpenRouter],
        height: 520.0,
        ..USUAL
    },
    Case {
        name: "another",
        deciding: Deciding::Together,
        there: &[KeyOf::Google],
        after: DecidingForm::change_key,
        ..USUAL
    },
    Case {
        name: "asking",
        deciding: Deciding::SortFirst,
        after: |form, _, _| form.asks = Some(KeyOf::Google),
        ..USUAL
    },
    Case {
        name: "refused",
        deciding: Deciding::DecisionsFirst,
        after: |form, _, _| {
            let why = "Google Gemini did not accept this key.";
            form.wrong = Some(why.into());
        },
        ..USUAL
    },
    Case {
        name: "locked",
        deciding: Deciding::DecisionsFirst,
        locked: Some("The key store of your Mac says: The keychain is locked."),
        ..USUAL
    },
];

fn open(
    case: &Case,
    appearance: Appearance,
    cx: &mut HeadlessAppContext,
) -> WindowHandle<SettingsWindow> {
    let home = FakeHome {
        first: Settings {
            appearance,
            decides: case.deciding,
            ..Settings::default()
        },
        ..FakeHome::default()
    };
    let there = case.there.iter();
    let mut keys = home.decision_keys.now();
    keys.there = there
        .map(|whose| (*whose, "a-long-key-that-ends-in-4kT9".into()))
        .collect();
    keys.locked = case.locked.map(Into::into);
    drop(keys);
    let shown = |window: &mut Window, cx: &mut App| {
        let shortcuts = Box::new(FakeShortcuts::default());
        let preferences = cx.new(|_| Preferences::new(Rc::new(home), shortcuts));
        let updates = updates(Rc::new(FakeUpdater::default()), &preferences, cx);
        cx.new(|cx| {
            let mut settings = SettingsWindow::new(preferences, updates, window, cx);
            settings.show(View::Page(Page::Ai), window, cx);
            settings
        })
    };
    let mut size = settings::SIZE;
    size.height = px(case.height);
    let window = cx.open_window(size, shown).unwrap();
    cx.run_until_parked();
    window
}

#[test]
#[ignore = "draws pictures to look at"]
fn pictures_of_how_it_decides() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    for (look, appearance) in [("light", Appearance::Light), ("dark", Appearance::Dark)] {
        for case in &CASES {
            let window = open(case, appearance, &mut cx);
            let change = window.update(&mut cx, |settings, window, cx| {
                settings.deciding.update(cx, |form, cx| {
                    (case.after)(form, window, cx);
                    form.page.scroll_to_bottom();
                    cx.notify();
                });
            });
            change.unwrap();
            cx.run_until_parked();
            let name = format!("settings-deciding-{}-{look}.png", case.name);
            save(&mut cx, window.into(), &name);
        }
    }
}
