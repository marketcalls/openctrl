use super::*;
use crate::home::tests::KeysNow;
use crate::settings::tests::Desk;
use gpui::{AnyWindowHandle, KeyUpEvent, TestAppContext, size};
use openctrl_core::settings::Settings;

const LONG: &str = "a-long-key-that-ends-in-4kT9";
const WANTED: &str = "You get one on the website of Google. Until then, your AI decides alone.";

impl Desk {
    /// With the page "Your AI" open.
    fn with_keys(there: &[KeyOf], cx: &mut TestAppContext) -> Desk {
        let desk = Desk::new(cx);
        let there = there.iter().map(|whose| (*whose, LONG.into()));
        desk.home.decision_keys.now().there = there.collect();
        desk.click("Your AI", cx);
        desk
    }

    fn form(&self, cx: &TestAppContext) -> Entity<DecidingForm> {
        let read = |window: &crate::settings::SettingsWindow, _: &App| window.deciding.clone();
        self.window.read_with(cx, read).unwrap()
    }

    fn now<T>(&self, cx: &TestAppContext, read: impl FnOnce(&DecidingForm) -> T) -> T {
        self.form(cx).read_with(cx, |form, _| read(form))
    }

    fn source(&self, cx: &TestAppContext) -> String {
        let from = self.now(cx, |form| form.from.clone());
        from.read_with(cx, |pick, _| pick.chosen_name().unwrap().to_string())
    }

    fn types_a_key(&self, cx: &mut TestAppContext) -> bool {
        let form = self.form(cx);
        self.view(cx)
            .update(|window, cx| form.read(cx).key.read(cx).focus().is_focused(window))
    }

    /// A task or a spoken word has changed the file.
    fn changes(&self, change: impl FnOnce(&mut Settings), cx: &mut TestAppContext) {
        let mut settings = self.settings(cx);
        change(&mut settings);
        *self.home.changed.borrow_mut() = Some(settings);
        self.preferences
            .update(cx, |preferences, cx| preferences.catch_up(cx));
        cx.run_until_parked();
    }

    /// A button is pressed when the key comes up again.
    fn press_with(&self, key: &'static str, cx: &mut TestAppContext) {
        self.keys(key, cx);
        let keystroke = gpui::Keystroke::parse(key).unwrap();
        self.view(cx).simulate_event(KeyUpEvent { keystroke });
    }

    /// Presses a key, and looks before anything in the background has gone on.
    fn press_and_look(&self, key: &'static str, cx: &mut TestAppContext) {
        let key = gpui::Keystroke::parse(key).unwrap();
        cx.dispatch_keystroke(AnyWindowHandle::from(self.window), key);
        self.view(cx).update(|window, cx| window.draw(cx).clear(cx));
    }
}

#[gpui::test]
fn each_of_the_five_ways_can_be_chosen_and_is_kept(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    assert_eq!(desk.settings(cx).decides, Deciding::AiOnly);
    for way in Deciding::ALL.into_iter().rev() {
        desk.click(way.name(), cx);
        assert_eq!(desk.settings(cx).decides, way);
        assert_eq!(desk.home.kept.borrow().last().unwrap().decides, way);
        let needs_source = way.group() == DecidingWith::AiAndDecisions;
        assert_eq!(desk.shows("Decisions from", cx), needs_source, "{way:?}");
    }
}

/// The AI goes on alone, and the person sees at once what is missing.
#[gpui::test]
fn without_a_key_it_shows_where_one_belongs(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    assert!(desk.shows("Default", cx) && desk.shows("Recommended, needs a key", cx));
    assert!(!desk.shows("key for decisions", cx));
    for way in [
        Deciding::DecisionsFirst,
        Deciding::Together,
        Deciding::SortFirst,
    ] {
        desk.click(Deciding::AiOnly.name(), cx);
        desk.click(way.name(), cx);
        assert_eq!(desk.source(cx), "Gemini");
        assert!(desk.shows("key for decisions", cx) && desk.shows(WANTED, cx));
        assert!(desk.types_a_key(cx), "it can be pasted at once");
    }
    // Nobody chose it, so nothing says that they did.
    assert_eq!(desk.settings(cx).decisions_from, None);
}

#[gpui::test]
fn a_key_that_works_is_kept_and_then_shown_by_its_end(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Decisions first", cx);
    desk.write(LONG, cx);
    desk.press_and_look("enter", cx);
    assert!(desk.now(cx, |form| form.key_now() == KeyNow::Asking));
    assert!(desk.shows("Asking Google.", cx) && !desk.shows("key for decisions", cx));
    cx.run_until_parked();
    let tried = desk.home.decision_keys.now().tried.clone();
    assert_eq!(tried, [(DecisionsFrom::Gemini, LONG.to_string())]);
    let ends = if cfg!(target_os = "macos") {
        "Ends in 4kT9 and stays in your Mac’s key store."
    } else {
        "Ends in 4kT9 and stays in the key store of Windows."
    };
    assert!(desk.shows(ends, cx) && desk.shows("Recommended", cx));
    assert!(!desk.shows("key for decisions", cx));
}

#[gpui::test]
fn a_key_that_is_refused_says_why_and_the_next_one_can_be_pasted(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Sort first", cx);
    for why in [
        "Google Gemini did not accept this key.",
        "There is no internet connection.",
    ] {
        desk.home.decision_keys.now().refuses = Some(why.into());
        desk.write(LONG, cx);
        desk.click("Connect to Google", cx);
        let wrong = desk.now(cx, |form| form.wrong.clone());
        assert_eq!(wrong.as_deref(), Some(why));
        assert!(desk.shows("trouble with the key for decisions", cx) && desk.shows(WANTED, cx));
        assert!(desk.types_a_key(cx));
        assert!(desk.home.decision_keys.now().there.is_empty());
    }
    desk.home.decision_keys.now().refuses = None;
    desk.write(LONG, cx);
    desk.keys("enter", cx);
    assert!(!desk.shows("trouble with the key for decisions", cx));
    assert!(!desk.shows("key for decisions", cx));
}

/// Or the page says that all is well, and each order takes as long as before.
#[gpui::test]
fn a_source_that_does_not_work_says_why_below_its_key(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google, KeyOf::OpenAi], cx);
    let trouble = "trouble with the key for decisions";
    desk.click("Decisions first", cx);
    assert!(!desk.shows(trouble, cx));
    let why = "Your credit is used up. My AI decides alone until that is better.";
    desk.home.decision_keys.now().trouble = Some((DecisionsFrom::Gemini, why.into()));
    desk.click("AI and decisions together", cx);
    assert!(desk.shows(trouble, cx));
    let shown = desk.now(cx, |form| form.why_it_rests().cloned());
    assert_eq!(shown.as_deref(), Some(why));
    desk.changes(|set| set.decisions_from = Some(DecisionsFrom::OpenAi), cx);
    assert!(!desk.shows(trouble, cx), "this one works");
}

/// Somebody who only looks must not lose the key that works.
#[gpui::test]
fn another_key_replaces_the_old_one_only_if_it_works(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    desk.click("Decisions first", cx);
    let kept =
        |cx: &TestAppContext| desk.now(cx, |form| form.key_now() == KeyNow::Kept(Some("4kT9")));
    assert!(kept(cx) && !desk.types_a_key(cx));
    let change = "Change the key for decisions";
    desk.click(change, cx);
    assert!(desk.types_a_key(cx));
    assert!(desk.shows("The one from before is used until a new one works.", cx));
    // Nothing entered: back to the one that is there, and nobody is asked.
    desk.click("Connect to Google", cx);
    assert!(kept(cx));
    assert!(desk.home.decision_keys.now().tried.is_empty());
    desk.click(change, cx);
    desk.home.decision_keys.now().refuses = Some("No.".into());
    desk.write("another", cx);
    desk.keys("enter", cx);
    assert!(desk.shows("trouble with the key for decisions", cx) && !kept(cx));
    assert_eq!(desk.home.decision_keys.now().there[0].1, LONG);
    desk.home.decision_keys.now().refuses = None;
    desk.write("another-long-key-that-ends-in-7pQ2", cx);
    desk.keys("enter", cx);
    assert!(desk.now(cx, |form| form.key_now() == KeyNow::Kept(Some("7pQ2"))));
}

#[gpui::test]
fn a_key_store_that_is_locked_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    desk.home.decision_keys.now().locked = Some("It is locked.".into());
    desk.click("Decisions first", cx);
    assert!(
        desk.shows("trouble with the key for decisions", cx)
            && !desk.shows("key for decisions", cx)
    );
    // Nobody knows whether a key is missing.
    assert!(!desk.shows("Recommended, needs a key", cx));
    desk.home.decision_keys.now().locked = None;
    desk.click("Open the key store", cx);
    assert!(!desk.shows("trouble with the key for decisions", cx));
    assert!(desk.now(cx, |form| form.key_now() == KeyNow::Kept(Some("4kT9"))));
}

#[gpui::test]
fn the_menu_says_for_each_source_whether_its_key_is_there(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::OpenRouter], cx);
    desk.click("AI and decisions together", cx);
    assert_eq!(desk.source(cx), "Gemini over OpenRouter");
    let words = |cx: &TestAppContext| -> Vec<String> {
        let from = desk.now(cx, |form| form.from.clone());
        from.read_with(cx, |pick, _| {
            pick.words().iter().map(|it| it.to_string()).collect()
        })
    };
    let (add, here) = ("Add a key", "Your key is here");
    assert_eq!(words(cx), [add, add, here, here, here]);
    // A choice without a key stays a choice. Another company would get the order otherwise.
    desk.click("Decisions from", cx);
    desk.click("OpenAI", cx);
    let chosen = desk.settings(cx).decisions_from;
    assert_eq!(chosen, Some(DecisionsFrom::OpenAi));
    assert!(desk.types_a_key(cx) && desk.shows("Recommended, needs a key", cx));
    desk.write(LONG, cx);
    desk.keys("enter", cx);
    assert_eq!(words(cx), [add, here, here, here, here]);
}

#[gpui::test]
fn what_somebody_types_for_one_company_never_goes_to_another(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Decisions first", cx);
    desk.write("for-google", cx);
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::OpenAi),
        cx,
    );
    assert_eq!(desk.source(cx), "OpenAI");
    desk.click("Connect to OpenAI", cx);
    assert!(desk.home.decision_keys.now().tried.is_empty());
    // The same company at two places has one key.
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::GeminiOverOpenRouter),
        cx,
    );
    desk.click("key for decisions", cx);
    desk.write("for-the-router", cx);
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::JevOverOpenRouter),
        cx,
    );
    desk.click("Connect to OpenRouter", cx);
    let tried = desk.home.decision_keys.now().tried.clone();
    let expected = (DecisionsFrom::JevOverOpenRouter, "for-the-router".into());
    assert_eq!(tried, [expected]);
}

#[gpui::test]
fn what_is_said_shows_at_once_in_the_open_window(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::OpenAi], cx);
    assert!(!desk.shows("Decisions from", cx));
    desk.changes(|settings| settings.decides = Deciding::DecisionsFirst, cx);
    assert!(desk.shows("Decisions from", cx));
    assert_eq!(desk.source(cx), "OpenAI");
    // Who speaks has their hands somewhere else, and may be typing there.
    assert!(!desk.types_a_key(cx));
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::Gemini),
        cx,
    );
    assert_eq!(desk.source(cx), "Gemini");
    assert!(desk.shows(WANTED, cx) && !desk.types_a_key(cx));
    desk.changes(|settings| settings.decides = Deciding::AiOnly, cx);
    assert!(!desk.shows("Decisions from", cx));
}

/// The system may ask the person before it gives a key away. And no company hears of somebody who only looks at the page.
#[gpui::test]
fn only_the_key_that_is_used_is_read_and_no_company_is_asked(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google, KeyOf::OpenAi], cx);
    desk.click("AI only, as before", cx);
    assert!(desk.home.decision_keys.now().read.is_empty());
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::OpenAi),
        cx,
    );
    assert!(desk.home.decision_keys.now().read.is_empty());
    desk.click("Sort first", cx);
    let KeysNow { read, tried, .. } = &*desk.home.decision_keys.now();
    assert!(!read.is_empty() && read.iter().all(|whose| *whose == KeyOf::OpenAi));
    assert!(tried.is_empty());
}

#[gpui::test]
fn before_the_page_is_open_nobody_asks_the_key_store(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.home.decision_keys.now().there = vec![(KeyOf::Google, LONG.into())];
    desk.changes(|settings| settings.decides = Deciding::DecisionsFirst, cx);
    assert!(desk.home.decision_keys.now().read.is_empty());
    assert!(desk.now(cx, |form| form.keys.is_none()));
}

/// The menu may be open at that moment.
#[gpui::test]
fn another_change_leaves_the_open_menu_alone(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    desk.click("Decisions first", cx);
    desk.click("Decisions from", cx);
    assert!(desk.shows("OpenAI over OpenRouter", cx));
    desk.changes(|settings| settings.keep_visible = true, cx);
    assert!(desk.shows("OpenAI over OpenRouter", cx));
    desk.home.decision_keys.now().there.clear();
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::OpenAi),
        cx,
    );
    assert!(desk.shows("OpenAI over OpenRouter", cx));
}

#[gpui::test]
fn a_source_that_cannot_be_kept_goes_back(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    desk.click("Decisions first", cx);
    desk.home.refuses.set(true);
    desk.click("Decisions from", cx);
    desk.click("OpenAI", cx);
    assert!(desk.shows("problem", cx));
    assert_eq!(desk.source(cx), "Gemini");
    desk.click("Sort first", cx);
    assert!(desk.now(cx, |form| form.set.deciding == Deciding::DecisionsFirst));
}

/// The window asks before it closes, so that nobody loses a key that they just pasted.
#[gpui::test]
fn a_key_that_is_not_kept_yet_counts_as_something_to_lose(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Decisions first", cx);
    let has_words = |cx: &TestAppContext| {
        let read = |window: &crate::settings::SettingsWindow, cx: &App| window.has_words(cx);
        desk.window.read_with(cx, read).unwrap()
    };
    assert!(!has_words(cx));
    desk.write("half-a-key", cx);
    assert!(has_words(cx));
}

/// Whoever opens the page sees their AI first, as always.
#[gpui::test]
fn what_was_said_before_the_page_is_open_does_not_move_it(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    cx.simulate_window_resize(desk.window.into(), size(px(760.0), px(520.0)));
    desk.click("General", cx);
    desk.changes(|settings| settings.decides = Deciding::DecisionsFirst, cx);
    desk.click("Your AI", cx);
    let page = desk.now(cx, |form| form.page.clone());
    assert_eq!(page.offset().y, px(0.0));
    assert_eq!(desk.source(cx), "Gemini");
}

/// The answer may come late. It belongs to the company that gave it.
#[gpui::test]
fn what_one_company_says_never_stands_at_the_key_of_another(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Decisions first", cx);
    desk.home.decision_keys.now().refuses = Some("No.".into());
    desk.write(LONG, cx);
    desk.press_and_look("enter", cx);
    desk.changes(
        |settings| settings.decisions_from = Some(DecisionsFrom::OpenAi),
        cx,
    );
    assert!(!desk.shows("trouble with the key for decisions", cx));
    assert!(desk.now(cx, |form| form.key_now() == KeyNow::Wanted));
}

/// A key that somebody adds for their AI on the same page counts at once.
#[gpui::test]
fn a_new_key_for_the_ai_is_noticed(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    desk.click("Decisions first", cx);
    desk.home.decision_keys.now().there = vec![(KeyOf::OpenAi, LONG.into())];
    desk.changes(
        |settings| {
            settings.ai = Some(AiChoice {
                provider: "OpenAI".into(),
                address: None,
                model: "small".into(),
            });
        },
        cx,
    );
    assert_eq!(desk.source(cx), "OpenAI");
    assert!(desk.shows("Recommended", cx));
    assert!(!desk.shows("key for decisions", cx));
}

/// In a small window most of it is out of view, and the keyboard goes there all the same.
#[gpui::test]
fn what_the_keyboard_reaches_comes_into_view(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[KeyOf::Google], cx);
    desk.changes(|settings| settings.decides = Deciding::DecisionsFirst, cx);
    desk.click("General", cx);
    cx.simulate_window_resize(desk.window.into(), size(px(760.0), px(520.0)));
    desk.view(cx).update(|window, _| window.activate_window());
    desk.click("Your AI", cx);
    let page = desk.now(cx, |form| form.page.clone());
    assert_eq!(page.offset().y, px(0.0), "another page begins at its top");
    let in_view = |name: &'static str, cx: &mut TestAppContext| {
        let place = desk.view(cx).debug_bounds(name).unwrap();
        place.top() >= page.bounds().top() && place.bottom() <= page.bounds().bottom()
    };
    assert!(!in_view("Decisions from", cx));
    let mut seen = Vec::new();
    for _ in 0..40 {
        desk.keys("tab", cx);
        let focused = desk.view(cx).update(|window, cx| window.focused(cx));
        let parts = desk.now(cx, |form| form.parts.clone());
        for (part, name) in parts
            .iter()
            .zip(["AI only", "Sort first", "Decisions from"])
        {
            let inside = desk
                .view(cx)
                .update(|window, cx| focused.is_some() && part.contains_focused(window, cx));
            if inside {
                assert!(in_view(name, cx), "{name}");
                seen.push(name);
            }
        }
    }
    for name in ["AI only", "Sort first", "Decisions from"] {
        assert!(
            seen.contains(&name),
            "the keyboard gets to {name}: {seen:?}"
        );
    }
}

#[gpui::test]
fn what_was_chosen_by_voice_comes_into_view(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    cx.simulate_window_resize(desk.window.into(), size(px(760.0), px(520.0)));
    desk.changes(|settings| settings.decides = Deciding::DecisionsFirst, cx);
    let page = desk.now(cx, |form| form.page.clone());
    let field = desk.view(cx).debug_bounds("key for decisions").unwrap();
    assert!(field.bottom() <= page.bounds().bottom() && field.top() >= page.bounds().top());
}

#[gpui::test]
fn everything_works_with_the_keyboard_alone(cx: &mut TestAppContext) {
    let desk = Desk::with_keys(&[], cx);
    let sort = |cx: &mut TestAppContext| desk.settings(cx).decides == Deciding::SortFirst;
    let first = desk.now(cx, |form| form.parts[Part::WithDecisions as usize].clone());
    desk.view(cx).update(|window, cx| window.focus(&first, cx));
    desk.keys("tab tab tab", cx);
    desk.press_with("space", cx);
    assert!(sort(cx) && desk.types_a_key(cx));
    desk.write(LONG, cx);
    desk.keys("enter", cx);
    // The field is gone, and the next stops are the menu and the button for another key.
    desk.keys("tab down", cx);
    assert!(desk.shows("Jev over OpenRouter", cx));
    desk.keys("escape tab", cx);
    desk.press_with("enter", cx);
    assert!(desk.types_a_key(cx));
}
