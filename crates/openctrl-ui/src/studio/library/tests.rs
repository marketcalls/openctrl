//! The library with a store that only writes down what it is asked for. How it looks is drawn in `pictures.rs`.

#[cfg(target_os = "macos")]
mod pictures;
mod videos;

use super::*;
use crate::photo::PhotoWindow;
use crate::studio::tests::{Desk, FORGOTTEN, sheet};
use crate::voice::Moment;
use gpui::{Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use openctrl_core::album::{Id, Kind, Time, read};
use openctrl_core::editor::Use;
use openctrl_core::{ForStudio, Progress, Scene};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const MAIN: &str = if cfg!(target_os = "macos") {
    "cmd"
} else {
    "ctrl"
};

/// The clock of the person shows the first of January 2027, a Friday.
fn card(number: usize, name: &str, app: &str, taken: Time) -> Card {
    Card {
        id: Id::read(&format!("20270101-104207-{number}")).unwrap(),
        kind: Kind::Picture,
        name: name.into(),
        app: app.into(),
        taken,
        own_words: Vec::new(),
        seconds: 0.0,
        is_saved: true,
        has_marks: true,
    }
}

/// Six pictures and a video, from today back to Christmas.
fn some() -> Vec<Card> {
    let today = |hour, minute| [2027, 1, 1, hour, minute, 0];
    let yesterday = |hour, minute| [2026, 12, 31, hour, minute, 0];
    vec![
        card(1, "Four steps", "Browser", today(10, 20)),
        card(2, "Way to the lake", "Browser", today(9, 15)),
        Card {
            kind: Kind::Video,
            seconds: 48.0,
            ..card(3, "How to book", "Browser", yesterday(16, 3))
        },
        card(4, "Invoice 2041", "Mail", yesterday(14, 31)),
        card(5, "Floor plan", "Notes", yesterday(11, 8)),
        Card {
            own_words: vec!["Cabin".into()],
            ..card(6, "Chat with Mara", "Browser", [2026, 12, 28, 13, 2, 0])
        },
        card(7, "Invoice 2038", "Mail", [2026, 12, 25, 9, 0, 0]),
    ]
}

/// The studio with its library in front.
struct Library {
    desk: Desk,
    window: WindowHandle<LibraryWindow>,
    cx: VisualTestContext,
}

fn find(text: &str) -> Scene {
    let find = read(text).unwrap_or_else(|| panic!("{text}"));
    Scene::Studio(ForStudio::Find(find))
}

fn window_of(cx: &TestAppContext) -> Option<WindowHandle<LibraryWindow>> {
    cx.windows().into_iter().find_map(|it| it.downcast())
}

/// As the engine gives it on, wherever the person is.
fn asks(desk: &Desk, text: &str, cx: &mut TestAppContext) {
    desk.says(text, cx);
    desk.engine_shows(find(text), cx);
}

impl Library {
    fn with(cards: Vec<Card>, cx: &mut TestAppContext) -> Library {
        let desk = Desk::new(cx);
        desk.pictures
            .sheets
            .lock()
            .unwrap()
            .extend(cards.iter().map(|card| (card.id.clone(), sheet())));
        *desk.pictures.cards.lock().unwrap() = cards;
        asks(&desk, "show my pictures and videos", cx);
        Library::in_front(desk, cx)
    }

    fn in_front(desk: Desk, cx: &mut TestAppContext) -> Library {
        let window = window_of(cx).expect("it opens");
        let visual = VisualTestContext::from_window(window.into(), cx);
        visual.simulate_resize(size(px(1440.0), px(900.0)));
        visual.run_until_parked();
        desk.pictures.did();
        Library {
            desk,
            window,
            cx: visual,
        }
    }

    fn new(cx: &mut TestAppContext) -> Library {
        Library::with(some(), cx)
    }

    /// What the person says while it is in front. All of it has to be for the library.
    fn hears(&mut self, text: &str) {
        assert!(!self.goes_on(text), "“{text}” went to the engine");
    }

    /// As [`Desk::hears_by_itself`].
    fn hears_by_itself(&mut self, text: &str) {
        self.comes_to_front();
        self.desk.hears_by_itself(text, &mut self.cx);
    }

    /// As [`Desk::hears_at_once`].
    fn hears_at_once(&mut self, all: &[&str]) -> Vec<bool> {
        self.comes_to_front();
        self.desk.hears_at_once(all, &mut self.cx)
    }

    /// The same, and whether it was for somebody else.
    fn goes_on(&mut self, text: &str) -> bool {
        let before = self.desk.engine.submitted.borrow().len();
        self.comes_to_front();
        self.desk.hear(Moment::Over(text.into()), &mut self.cx);
        self.desk.engine.submitted.borrow().len() > before
    }

    fn comes_to_front(&mut self) {
        self.desk.hear(Moment::Starting, &mut self.cx);
        // The bar only floats above it, but in a test every new window is the active one.
        let front = |_: &mut LibraryWindow, window: &mut Window, _: &mut Context<_>| {
            window.activate_window();
        };
        self.window.update(&mut self.cx, front).unwrap();
        self.cx.run_until_parked();
    }

    fn line(&mut self) -> String {
        self.desk.line(&mut self.cx)
    }

    /// What it was asked for besides what it needs for itself.
    fn did(&self) -> Vec<String> {
        const ITSELF: [&str; 3] = ["search", "counts", "small"];
        let did = self.desk.pictures.did().into_iter();
        let is_itself = |it: &String| ITSELF.iter().any(|own| it.starts_with(own));
        did.filter(|it| !is_itself(it)).collect()
    }

    fn look<R>(&mut self, look: impl FnOnce(&LibraryWindow) -> R) -> R {
        let library = self.window.entity(&self.cx).unwrap();
        library.read_with(&self.cx, |library, _| look(library))
    }

    fn numbered(&mut self) -> Vec<String> {
        self.look(LibraryWindow::names)
    }

    fn chosen(&mut self) -> Vec<String> {
        self.look(|it| it.chosen().into_iter().map(|card| card.name).collect())
    }

    fn titles(&mut self) -> Vec<String> {
        self.look(LibraryWindow::titles)
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn main(&mut self, key: &str) {
        self.keys(&format!("{MAIN}-{key}"));
    }

    fn place(&mut self, selector: &'static str) -> gpui::Point<gpui::Pixels> {
        let bounds = self.cx.debug_bounds(selector);
        bounds.unwrap_or_else(|| panic!("{selector}")).center()
    }

    fn click(&mut self, selector: &'static str) {
        self.click_with(selector, Modifiers::default());
    }

    fn click_with(&mut self, selector: &'static str, keys: Modifiers) {
        let place = self.place(selector);
        self.cx.simulate_click(place, keys);
        self.cx.run_until_parked();
    }

    fn double_click(&mut self, selector: &'static str) {
        let position = self.place(selector);
        let (button, modifiers) = (MouseButton::Left, Modifiers::default());
        for click_count in [1, 2] {
            self.cx.simulate_event(gpui::MouseDownEvent {
                position,
                button,
                modifiers,
                click_count,
                first_mouse: false,
            });
            self.cx.simulate_event(gpui::MouseUpEvent {
                position,
                button,
                modifiers,
                click_count,
            });
        }
        self.cx.run_until_parked();
    }

    /// The menu opens there.
    fn right_click(&mut self, selector: &'static str) {
        let place = self.place(selector);
        self.cx
            .simulate_mouse_down(place, MouseButton::Right, Modifiers::default());
        self.cx.run_until_parked();
    }

    fn field(&mut self) -> String {
        self.look(LibraryWindow::read_last)
    }
}

#[gpui::test]
fn asking_for_pictures_opens_the_window_once(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    assert!(
        library.desk.shown(&mut library.cx).is_none(),
        "the bar makes room"
    );
    assert_eq!(
        library.titles(),
        ["Today", "Yesterday", "Monday", "25 December 2026"]
    );
    assert_eq!(library.numbered().len(), 7, "each has its number");
    asks(
        &library.desk,
        "show my pictures with the invoice",
        &mut library.cx,
    );
    let windows = library.cx.windows().into_iter();
    let windows = windows.filter(|it| it.downcast::<LibraryWindow>().is_some());
    assert_eq!(windows.count(), 1);
    assert_eq!(library.numbered(), ["Invoice 2041", "Invoice 2038"]);
    assert_eq!(library.field(), "pictures with invoice");
}

/// Two sentences, before the window is there.
#[gpui::test]
fn nothing_gets_lost_while_it_opens(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = some();
    desk.studio.update(cx, |studio, cx| {
        for text in ["show my pictures", "show my videos"] {
            studio.finds(read(text).unwrap(), cx);
        }
    });
    cx.run_until_parked();
    let all = cx.windows().into_iter();
    assert_eq!(
        all.filter_map(|it| it.downcast::<LibraryWindow>()).count(),
        1
    );
    let window = window_of(cx).unwrap();
    let shown = window
        .read_with(cx, |it, _| it.numbered().to_vec())
        .unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, Kind::Video);
}

#[gpui::test]
fn everything_can_be_done_by_voice(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("only those from yesterday");
    assert_eq!(
        library.numbered(),
        ["How to book", "Invoice 2041", "Floor plan"]
    );
    assert_eq!(library.titles(), ["From yesterday"], "and nothing below");
    library.hears("add the word tax to the second one");
    assert_eq!(library.did(), [r#"add ["tax"]"#]);
    assert_eq!(library.chosen(), ["Invoice 2041"], "that is “it” now");
    library.hears("take the word tax off");
    assert_eq!(library.did(), [r#"take off ["tax"]"#]);
    library.hears("copy it");
    assert_eq!(library.line(), "Copied");
    library.did();
    library.hears("show it in the folder");
    assert_eq!(library.did(), ["show 20270101-104207-4"]);
    assert_eq!(library.line(), "Here it is");
    library.hears("delete numbers two and three");
    assert_eq!(library.did(), ["delete 2"]);
    assert_eq!(library.line(), "Deleted");
    assert_eq!(library.numbered(), ["How to book"]);
    library.hears("undo");
    assert_eq!(library.did(), ["bring back"]);
    assert_eq!(library.numbered().len(), 3);
    library.hears("show everything");
    assert_eq!(library.numbered().len(), 7);
    assert_eq!(library.field(), "");
    library.hears("show my videos");
    assert_eq!(library.numbered(), ["How to book"]);
    library.hears("close it");
    assert!(window_of(&library.cx).is_none());
    assert_eq!(library.did(), ["rests"], "and the memory goes");
}

/// However they ask for pictures, the library knows what they mean.
#[gpui::test]
fn it_shows_what_was_asked_for(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let all = [
        "Four steps",
        "Way to the lake",
        "How to book",
        "Invoice 2041",
        "Floor plan",
        "Chat with Mara",
        "Invoice 2038",
    ];
    for (text, names) in [
        (
            "show the picture with the invoice from last week",
            &all[6..],
        ),
        ("show my pictures from today", &all[..2]),
        ("show my pictures from notes", &all[4..5]),
        ("show my pictures with the word cabin", &all[5..6]),
        ("show my last two pictures", &all[..2]),
        ("show everything", &all[..]),
    ] {
        library.hears(text);
        assert_eq!(library.numbered(), names, "{text}");
        assert!(library.chosen().is_empty());
    }
}

#[gpui::test]
fn what_is_about_something_else_goes_on(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    for text in ["open the calculator", "take a picture", "two", "stop"] {
        assert!(library.goes_on(text), "{text}");
    }
}

/// Somebody who says "delete it" twice may only not have noticed that it worked.
#[gpui::test]
fn nothing_else_is_deleted_by_saying_it_twice(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("select the second one");
    assert_eq!(library.chosen(), ["Way to the lake"]);
    library.hears("delete it");
    assert_eq!(library.did(), ["delete 1"]);
    library.hears("delete it");
    assert_eq!(library.did(), Vec::<String>::new());
    assert_eq!(library.line(), WHICH);
    assert_eq!(library.numbered().len(), 6);
}

#[gpui::test]
fn if_several_can_be_meant_the_person_says_a_number(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("delete the picture with the invoice");
    assert_eq!(library.line(), WHICH);
    assert_eq!(library.did(), Vec::<String>::new());
    assert_eq!(library.numbered(), ["Invoice 2041", "Invoice 2038"]);
    library.hears("two");
    assert_eq!(library.did(), ["delete 1"]);
    assert_eq!(library.numbered(), ["Invoice 2041"]);
    library.hears("undo");
    library.hears("delete the picture with the invoice");
    library.hears("all of them");
    assert_eq!(library.numbered(), Vec::<String>::new());
    library.hears("undo");
    library.did();
    // Something else in between, and the number is no answer any more.
    library.hears("delete the picture with the invoice");
    library.hears("next page");
    assert!(library.goes_on("two"));
    assert_eq!(library.did(), Vec::<String>::new());
    library.hears("delete number 9");
    assert_eq!(library.line(), "There are only 2");
    library.hears("copy numbers one and two");
    assert_eq!(library.line(), ONE_AT_A_TIME);
    library.hears("the first one");
    assert_eq!(library.line(), "Copied");
}

/// "Send it" means the one that is chosen, and nobody has to open it for that.
#[gpui::test]
fn the_chosen_one_can_be_sent(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let sent = |library: &Library| -> Vec<String> {
        let sent = library.desk.engine.sent.take().into_iter();
        sent.map(|(words, _)| words).collect()
    };
    let which = |library: &Library| -> Vec<String> {
        let did = library.did().into_iter();
        did.filter_map(|it| it.strip_prefix("finished ").map(String::from))
            .collect()
    };
    library.hears("select the second one");
    library.hears("send it to Mara");
    assert_eq!(sent(&library), ["send it to Mara"]);
    assert_eq!(which(&library), ["20270101-104207-2"]);
    library.hears("send number 4 to Mara");
    assert_eq!(sent(&library), ["send it to Mara"]);
    assert_eq!(which(&library), ["20270101-104207-4"]);
    assert_eq!(library.chosen(), ["Invoice 2041"]);
    // Nobody is named, so it goes where the button puts it.
    library.hears("send it");
    assert_eq!(library.desk.engine.inserted.take().len(), 1);
    assert_eq!(which(&library), ["20270101-104207-4"]);
    assert_eq!(sent(&library), Vec::<String>::new());
    // Nothing is chosen, and then too much.
    library.hears("select nothing");
    library.hears("send it to Mara");
    assert_eq!(library.line(), WHICH);
    assert_eq!(sent(&library), Vec::<String>::new());
    library.hears("two");
    assert_eq!(sent(&library), ["send it to Mara"]);
    assert_eq!(which(&library), ["20270101-104207-2"]);
    library.hears("select number 1 and 2");
    library.hears("send them to Mara");
    assert_eq!(library.line(), ONE_AT_A_TIME);
    library.hears("the first one");
    assert_eq!(sent(&library), ["send it to Mara"]);
    assert_eq!(which(&library), ["20270101-104207-1"]);
    // One that can only be found.
    library.hears("send the picture with the floor plan to Mara");
    assert_eq!(sent(&library), ["send it to Mara"]);
    assert_eq!(which(&library), ["20270101-104207-5"]);
}

/// Nobody can take it back, so it is one at a time, and always one that they see.
#[gpui::test]
fn the_original_of_the_chosen_one_can_be_forgotten(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("forget the original");
    assert_eq!(library.line(), WHICH);
    library.hears("two");
    assert_eq!(library.line(), FORGOTTEN);
    assert_eq!(library.chosen(), ["Way to the lake"]);
    let forgets = |library: &Library| {
        let did = library.did().into_iter();
        did.filter(|it| it.starts_with("forget")).count()
    };
    assert_eq!(forgets(&library), 1);
    library.hears("undo");
    assert_eq!(library.line(), NOTHING_TO_UNDO);
    library.hears("forget the originals of numbers 1 and 2");
    assert_eq!(library.line(), ONE_AT_A_TIME);
    assert_eq!(forgets(&library), 0);
    library.hears("forget the original of the picture with the floor plan");
    assert_eq!(library.line(), FORGOTTEN);
    assert_eq!(forgets(&library), 1);
}

/// The bar waits after every sentence that was not said to the library itself.
#[gpui::test]
fn closing_it_from_elsewhere_lets_the_bar_go(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let in_front = Rc::new(Cell::new(0));
    let count = in_front.clone();
    let _listens = cx.update(|cx| {
        cx.subscribe(&desk.studio, move |_, _: &InFront, _| {
            count.set(count.get() + 1);
        })
    });
    let close = Find {
        does: Does::Use(Use::Close, Which::It),
        only_here: false,
    };
    for _ in ["it is there", "it is not there any more"] {
        desk.studio.update(cx, |it, cx| it.finds(close.clone(), cx));
        cx.run_until_parked();
    }
    assert_eq!(in_front.get(), 2);
}

/// Somebody deletes one, and only then looks whether it was the right one.
#[gpui::test]
fn what_was_deleted_before_it_opened_comes_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = some();
    asks(&desk, "delete my last picture", cx);
    asks(&desk, "show my pictures and videos", cx);
    let mut library = Library::in_front(desk, cx);
    assert!(library.cx.debug_bounds("Undo").is_some());
    library.hears("undo");
    assert_eq!(library.numbered().len(), 7);
}

/// The disk may only have been busy, and then the pictures must not be lost.
#[gpui::test]
fn what_could_not_be_taken_back_can_be_tried_again(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("delete number 3");
    *library.desk.pictures.fails.lock().unwrap() = Some("The disk is busy.".into());
    library.hears("undo");
    library.desk.pictures.fails.lock().unwrap().take();
    library.click("Undo");
    assert_eq!(library.numbered().len(), 7);
}

/// What came before it can still be taken back.
#[gpui::test]
fn what_was_deleted_too_long_ago_does_not_stand_in_the_way(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("add the word tax to number 1");
    library.hears("delete number 3");
    library.desk.pictures.forgets_deletions();
    library.hears("undo");
    assert_eq!(library.numbered().len(), 6);
    let Some(Scene::Problem { text, .. }) = library.desk.shown(&mut library.cx) else {
        panic!("nothing was said");
    };
    assert!(text.contains("too long ago"), "{text}");
    library.click("Undo");
    assert_eq!(library.line(), "Taken back");
}

/// Or nobody would know which ones they have to do again.
#[gpui::test]
fn one_that_does_not_work_does_not_cost_the_others(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let names = library.numbered();
    let cards = library.desk.pictures.cards.lock().unwrap().clone();
    let lost = cards.into_iter().find(|it| it.name == names[1]).unwrap();
    *library.desk.pictures.lost.lock().unwrap() = Some(lost.id);
    for (words, what) in [
        ("save numbers 1, 2 and 4", "save"),
        ("print numbers 1, 2 and 4", "print"),
    ] {
        library.did();
        library.hears(words);
        let did = library.did();
        let did = did.iter().filter(|it| it.starts_with(what));
        assert_eq!(did.count(), 2, "{words}: {}", library.line());
        let why = format!(
            "“{}”: The file of this picture is not where it was saved.",
            lost.name
        );
        assert_eq!(library.line(), format!("Done with 2 of 3 pictures.\n{why}"));
    }
}

/// The editor was closed last, so its button stands in the bar. Whoever looks at the library says "undo" to that.
#[gpui::test]
fn undo_is_heard_also_after_the_editor_was_closed(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    for words in ["undo", "bring it back", "undo that"] {
        library.hears("open number 1");
        let windows = library.cx.windows().into_iter();
        let mut editors = windows.filter_map(|it| it.downcast::<PhotoWindow>());
        let editor = editors.next().expect("it opens");
        let front = |_: &mut PhotoWindow, window: &mut Window, _: &mut Context<_>| {
            window.activate_window();
        };
        library.desk.hear(Moment::Starting, &mut library.cx);
        editor.update(&mut library.cx, front).unwrap();
        library.cx.run_until_parked();
        let closes = Moment::Over("close it".into());
        library.desk.hear(closes, &mut library.cx);
        assert_eq!(library.line(), "Closed. It is in your pictures");
        library.desk.pictures.did();
        library.hears(words);
        let did = library.did();
        assert!(
            did.iter().any(|it| it.starts_with("open")),
            "{words}: {did:?}"
        );
    }
}

/// Nobody has to open the library for that.
#[gpui::test]
fn one_that_is_clear_is_meant_from_everywhere(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = some();
    asks(&desk, "delete my last picture", cx);
    assert!(window_of(cx).is_none());
    assert_eq!(desk.line(cx), "Deleted");
    assert_eq!(desk.pictures.cards.lock().unwrap().len(), 6);
    desk.hears("undo that", cx);
    assert_eq!(desk.line(cx), "It is back");
    assert_eq!(desk.pictures.cards.lock().unwrap().len(), 7);
    asks(&desk, "delete my picture with the giraffe", cx);
    assert_eq!(desk.line(cx), "I found nothing for “pictures with giraffe”");
    asks(&desk, "delete my pictures with the invoice", cx);
    assert!(window_of(cx).is_some(), "two of them fit");
    assert_eq!(desk.line(cx), WHICH);
}

#[gpui::test]
fn typing_finds_with_every_letter(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.main("f");
    library.cx.simulate_input("inv");
    library.cx.run_until_parked();
    assert_eq!(library.numbered(), ["Invoice 2041", "Invoice 2038"]);
    assert_eq!(
        library.titles()[..2],
        ["“Inv” is written in these", "Today"],
        "the others stand below"
    );
    library.keys("enter");
    assert_eq!(library.chosen(), ["Invoice 2041"]);
    assert_eq!(library.field(), "inv", "it stays there");
    library.main("f");
    library.cx.simulate_input(" giraffe");
    library.cx.run_until_parked();
    assert!(library.chosen().is_empty(), "it cannot be seen any more");
    assert_eq!(library.titles()[0], "Nothing found for “inv giraffe”");
    library.keys("escape");
    assert_eq!(library.field(), "");
    assert_eq!(library.numbered().len(), 7);
}

/// Otherwise a search for each letter could pile up on a slow computer.
#[gpui::test]
fn only_the_last_letters_are_looked_for(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.main("f");
    library.desk.pictures.did();
    let field = library.look(LibraryWindow::field_of_it);
    for text in ["i", "in", "inv", "invo", "invoice 2038"] {
        field.update(&mut library.cx, |field, cx| field.set_text(text, cx));
    }
    library.cx.run_until_parked();
    assert_eq!(library.numbered(), ["Invoice 2038"]);
    let did = library.desk.pictures.did().into_iter();
    assert!(did.filter(|it| it == "search").count() <= 3);
}

#[gpui::test]
fn whoever_cannot_read_says_so(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let why = "This computer cannot read words in Tamil yet.";
    *library.desk.pictures.cannot_read.lock().unwrap() = Some(why.into());
    library.hears("show my pictures with the giraffe");
    assert_eq!(library.look(LibraryWindow::notes), [why]);
    library.hears("show my pictures from yesterday");
    assert!(library.look(LibraryWindow::notes).is_empty(), "no words");
}

#[gpui::test]
fn the_side_shows_what_there_is(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    assert!(
        library.cx.debug_bounds("Moving GIFs").is_none(),
        "there are none"
    );
    library.click("Mail");
    assert_eq!(library.numbered(), ["Invoice 2041", "Invoice 2038"]);
    library.main("f");
    library.cx.simulate_input("2038");
    library.cx.run_until_parked();
    assert_eq!(library.numbered(), ["Invoice 2038"]);
    library.click("Mail");
    assert_eq!(library.field(), "", "once more brings all of them back");
    assert_eq!(library.numbered().len(), 2);
    library.click("Cabin");
    assert_eq!(library.numbered(), ["Chat with Mara"]);
    library.click("All");
    assert_eq!(library.numbered().len(), 7);
    library.hears("only videos");
    library.hears("delete it");
    assert!(library.cx.debug_bounds("Videos").is_some(), "it is chosen");
    library.click("All");
    assert!(library.cx.debug_bounds("Videos").is_none());
}

#[gpui::test]
fn the_mouse_chooses_and_opens(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.click("card 1");
    assert_eq!(library.chosen(), ["Way to the lake"]);
    let shift = Modifiers::shift();
    library.click_with("card 3", shift);
    assert_eq!(library.chosen().len(), 3);
    let main = match cfg!(target_os = "macos") {
        true => Modifiers::command(),
        false => Modifiers::control(),
    };
    library.click_with("card 2", main);
    assert_eq!(library.chosen(), ["Way to the lake", "Invoice 2041"]);
    library
        .cx
        .simulate_click(point(px(1400.0), px(880.0)), Modifiers::default());
    assert!(library.chosen().is_empty());
    let opened = Rc::new(RefCell::new(Vec::new()));
    let names = opened.clone();
    let entity = library.window.entity(&library.cx).unwrap();
    let _listens = library.cx.update(|_, cx| {
        cx.subscribe(&entity, move |_, wants: &Wants, _| {
            if let Wants::Do(Act::Open, cards) = wants {
                let all = cards.iter().map(|card| card.name.clone());
                names.borrow_mut().extend(all);
            }
        })
    });
    library.double_click("card 0");
    assert_eq!(library.chosen(), ["Four steps"]);
    library.keys("right enter");
    assert_eq!(opened.borrow()[..], ["Four steps", "Way to the lake"]);
}

#[gpui::test]
fn the_menu_has_the_rest(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let menu = |library: &mut Library| library.right_click("card 1");
    menu(&mut library);
    assert_eq!(library.chosen(), ["Way to the lake"]);
    library.click("Copy its words");
    assert_eq!(
        library.did(),
        ["words 20270101-104207-2", "copy words Save"]
    );
    menu(&mut library);
    library.click("Add a word");
    library.cx.simulate_input("Holiday");
    library.keys("enter");
    assert_eq!(library.did(), [r#"add ["Holiday"]"#]);
    library.keys("shift-f10 up up");
    library.keys("enter");
    assert_eq!(library.did(), [r#"take off ["Holiday"]"#]);
    menu(&mut library);
    library.keys("escape");
    assert!(library.cx.debug_bounds("Insert").is_none());
    menu(&mut library);
    library.right_click("card 2");
    assert_eq!(library.chosen(), ["How to book"], "the next one right away");
    assert!(library.cx.debug_bounds("Delete").is_some());
    assert!(library.cx.debug_bounds("Print").is_none(), "a video");
    library.keys("escape");
    menu(&mut library);
    library.click("Insert");
    assert_eq!(library.desk.engine.inserted.borrow().len(), 1);
}

#[gpui::test]
fn the_keyboard_can_do_all_of_it(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.keys("down");
    assert_eq!(library.chosen(), ["Four steps"]);
    library.keys("right");
    assert_eq!(library.chosen(), ["Way to the lake"]);
    library.keys("down shift-right");
    assert_eq!(library.chosen(), ["Invoice 2041", "Floor plan"]);
    library.keys("backspace");
    assert_eq!(library.did(), ["delete 2"]);
    assert!(library.chosen().is_empty());
    library.main("z");
    assert_eq!(library.did(), ["bring back"]);
    library.main("a");
    assert_eq!(library.chosen().len(), 7);
    library.keys("escape");
    assert!(library.chosen().is_empty());
    library.keys("home");
    library.main("c");
    assert_eq!(library.line(), "Copied");
    library.keys("end");
    assert_eq!(library.chosen(), ["Invoice 2038"]);
    library.main("w");
    assert!(window_of(&library.cx).is_none());
}

#[gpui::test]
fn undo_stands_where_something_was_deleted(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    assert!(library.cx.debug_bounds("Undo").is_none());
    library.keys("down delete");
    let Some(Scene::Done { undo, .. }) = library.desk.shown(&mut library.cx) else {
        panic!("the bar says it");
    };
    assert_eq!(undo.as_deref(), Some("Undo"));
    library.click("Undo");
    assert_eq!(library.numbered().len(), 7);
    assert!(library.cx.debug_bounds("Undo").is_none());
    library.hears("undo");
    assert_eq!(library.line(), NOTHING_TO_UNDO);
    // Only the one that had no such word loses it again.
    library.hears("add the word cabin to numbers 5 and 6");
    library.did();
    library.hears("undo that");
    assert_eq!(library.did(), [r#"take off ["cabin"]"#]);
    library.hears("take the word tax off number 1");
    assert!(
        library.cx.debug_bounds("Undo").is_none(),
        "it had no such word, so there is nothing to take back"
    );
}

#[gpui::test]
fn new_pictures_come_from_the_buttons(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.click("Take a picture");
    let takes = library.desk.engine.takes.borrow().clone();
    assert_eq!(takes, [(Take::of(What::AreaByHand), String::new())]);
    library.click("Open a file");
    assert!(library.cx.did_prompt_for_paths());
    library.cx.simulate_path_prompt_response(|_| None);
    library.cx.run_until_parked();
    library.hears("open a file");
    library
        .cx
        .simulate_path_prompt_response(|_| Some(vec!["lake.png".into()]));
    library.cx.run_until_parked();
    let is_opened = library.did().iter().any(|it| it == "open a file");
    let says_why = library.desk.shown(&mut library.cx).is_some();
    assert!(is_opened || says_why, "the editor has it, or says why not");
}

#[gpui::test]
fn what_is_gone_says_so_and_can_be_taken_out(cx: &mut TestAppContext) {
    let mut cards = some();
    cards[1].has_marks = false;
    let desk_cards = cards.clone();
    let mut library = Library::with(cards, cx);
    let pictures = library.desk.pictures.clone();
    // The first one can still be opened with its marks, so there is nothing to say about it.
    let gone = desk_cards[..2].iter().map(|card| card.id.clone());
    pictures.gone.lock().unwrap().extend(gone);
    let damaged = desk_cards[4].id.clone();
    pictures.without_small.lock().unwrap().push(damaged);
    library.cx.deactivate_window();
    library
        .window
        .update(&mut library.cx, |_, window, _| window.activate_window())
        .unwrap();
    library.cx.run_until_parked();
    assert_eq!(
        library.look(LibraryWindow::problems),
        [
            "Way to the lake: Its file is gone",
            "Floor plan: It can’t be shown"
        ]
    );
    library.hears("delete number 2");
    assert_eq!(library.numbered().len(), 6);
    *library.desk.pictures.fails.lock().unwrap() =
        Some("The file is not there any more. Say “delete it” to take it out.".into());
    library.hears("show the first one in its folder");
    let Some(Scene::Problem { title, .. }) = library.desk.shown(&mut library.cx) else {
        panic!("nothing was said");
    };
    assert_eq!(title, "I could not show its file");
}

#[gpui::test]
fn an_empty_library_says_how_to_begin(cx: &mut TestAppContext) {
    let mut library = Library::with(Vec::new(), cx);
    let sentence = library.look(LibraryWindow::sentence_of_it);
    assert!(sentence.unwrap().contains("take a picture"));
    library.hears("delete it");
    assert_eq!(library.line(), NOTHING_HERE);
    // The same if it could not be read at all.
    let why = "I cannot read your library. Say “show everything” once more.";
    *library.desk.pictures.fails.lock().unwrap() = Some(why.into());
    library.hears("show my pictures with the lake");
    assert_eq!(
        library.look(LibraryWindow::sentence_of_it).as_deref(),
        Some(why)
    );
    library.desk.pictures.fails.lock().unwrap().take();
    *library.desk.pictures.cards.lock().unwrap() = some();
    library.hears("show everything");
    assert_eq!(library.numbered().len(), 7);
    library
        .desk
        .pictures
        .has_a_fault
        .store(true, Ordering::Relaxed);
    library.hears("show my videos");
    assert!(
        library.numbered().is_empty(),
        "nobody may take them for videos"
    );
    assert!(library.look(LibraryWindow::sentence_of_it).is_some());
}

/// The same as for the editor.
#[gpui::test]
fn a_task_goes_on_beside_what_the_library_can_do(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.desk.works(&mut library.cx);
    library.hears("select the second one");
    assert_eq!(library.chosen().len(), 1);
    library.hears("copy it");
    assert!(library.did().iter().any(|it| it.starts_with("copy")));
    assert!(library.desk.engine.added.borrow().is_empty());
    library.hears("use the other one");
    assert_eq!(library.desk.engine.added.take(), ["use the other one"]);
    // What goes into another app waits for the task, and is no order for it.
    for words in ["send it to Mara", "insert it"] {
        library.hears(words);
        assert!(library.desk.engine.added.take().is_empty(), "{words}");
    }
    assert!(library.desk.engine.sent.borrow().is_empty());
    assert!(library.desk.engine.inserted.borrow().is_empty());
    library.desk.engine.works.set(false);
    library.hears("close it");
    for _ in 0..40 {
        let clock = library.cx.executor();
        clock.advance_clock(std::time::Duration::from_millis(500));
        library.cx.run_until_parked();
    }
    assert_eq!(library.desk.engine.sent.borrow().len(), 1);
    assert_eq!(library.desk.engine.inserted.borrow().len(), 1);
}

/// What goes to the printer can be stopped like everything else.
#[gpui::test]
fn stop_reaches_the_printer(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    let all = ["print the second one", "stop"];
    assert_eq!(library.hears_at_once(&all), [true, false]);
    assert!(!library.did().iter().any(|it| it.starts_with("print")));
    assert_eq!(library.line(), "Stopped");
    library.hears("print the second one");
    assert_eq!(library.line(), "Sent to the printer");
    assert!(library.goes_on("stop"), "nothing is printed any more");
}

/// It is drawn first, and no task runs yet.
#[gpui::test]
fn stop_holds_back_what_goes_to_somebody(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.desk.engine.submitted.take();
    for sends in ["send the second one to Mara", "insert the second one"] {
        assert_eq!(library.hears_at_once(&[sends, "stop"]), [true, false]);
        assert!(library.desk.engine.sent.borrow().is_empty());
        assert!(library.desk.engine.inserted.borrow().is_empty());
        assert!(library.desk.engine.submitted.borrow().is_empty());
        assert_eq!(library.line(), "Stopped");
    }
}

fn many(count: usize) -> Vec<Card> {
    let taken = |number: usize| {
        let day = i32::try_from(number / 7).unwrap();
        let (month, day) = (12 - day / 28 % 12, 28 - day % 28);
        [
            2026 - i32::try_from(number / 2_352).unwrap(),
            month,
            day,
            12,
            0,
            0,
        ]
    };
    (0..count)
        .map(|number| {
            card(
                number + 1,
                &format!("Picture {number}"),
                "Browser",
                taken(number),
            )
        })
        .collect()
}

#[gpui::test]
fn ten_thousand_need_no_more_than_a_few(cx: &mut TestAppContext) {
    let mut library = Library::with(many(10_000), cx);
    let small = |library: &mut Library| library.look(LibraryWindow::small_of_it);
    assert!(
        small(&mut library).len() < 120,
        "only what can be seen soon"
    );
    let mut seen: Vec<std::sync::Weak<_>> = Vec::new();
    for _ in 0..40 {
        library.hears("next page");
        let now = small(&mut library);
        assert!(now.len() <= 130, "{}", now.len());
        seen.extend(now.iter().map(Arc::downgrade));
    }
    let chosen = library.look(|it| it.chosen().len());
    assert_eq!(chosen, 0);
    library.hears("scroll to the bottom");
    let last = library.cx.debug_bounds("card 9999").expect("the last one");
    assert!(last.bottom() <= px(900.0));
    library.hears("open number 10000");
    assert_eq!(library.chosen(), ["Picture 9999"]);
    library.hears("go to the top");
    assert!(library.cx.debug_bounds("card 0").is_some());
    assert!(library.cx.debug_bounds("card 500").is_none());
    library.hears("close it");
    library.cx.run_until_parked();
    assert!(
        seen.iter().all(|small| small.upgrade().is_none()),
        "nothing keeps them any longer"
    );
}

/// Number, name, when, and what is wrong: whoever cannot see it hears the same.
#[gpui::test]
fn a_screen_reader_says_what_there_is(cx: &mut TestAppContext) {
    let mut cards = some();
    cards[3].has_marks = false;
    let gone = cards[3].id.clone();
    let desk = Desk::new(cx);
    *desk.pictures.cards.lock().unwrap() = cards;
    desk.pictures.gone.lock().unwrap().push(gone);
    asks(&desk, "show my pictures with the invoice", cx);
    let mut library = Library::in_front(desk, cx);
    library.cx.simulate_accessibility_activation();
    library.keys("down right");
    assert_eq!(
        library.look(|it| [0, 1, 3].map(|place| it.in_words(place).unwrap())),
        [
            "Number 1, Invoice 2041, Yesterday, Mail, Its file is gone",
            "Number 2, Invoice 2038, 25 December 2026, Mail",
            "Way to the lake, 09:15, Browser",
        ]
    );
}

#[gpui::test]
fn a_task_keeps_its_bar(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.desk.says("write to Mara", &mut library.cx);
    let working = Scene::Working(Progress::default());
    library.desk.engine_shows(working.clone(), &mut library.cx);
    library.desk.engine.works.set(true);
    library.click("card 0");
    library.keys("delete");
    assert_eq!(library.did(), ["delete 1"], "it works all the same");
    assert_eq!(library.desk.shown(&mut library.cx), Some(working));
    library.click("Undo");
    assert_eq!(library.did(), ["bring back"]);
}

/// An AI would get what nobody here understood, and it cannot turn a page.
#[gpui::test]
fn the_window_understands_hindi_and_tamil(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    for choose in ["दूसरी वाली चुनो", "இரண்டாவதை தேர்ந்தெடு"]
    {
        library.hears(choose);
        library.hears("इसे सेव करो");
        let did = library.did();
        assert!(did.iter().any(|it| it.starts_with("save")), "{did:?}");
        library.hears("let go");
    }
    for page in [
        "अगला पेज",
        "पिछला पेज दिखाओ",
        "அடுத்த பக்கம்",
        "முந்தைய பக்கம்",
        "नीचे जाओ",
    ] {
        library.hears(page);
    }
    let before = library.numbered();
    for (delete, back) in [
        ("दूसरी वाली हटाओ", "वापस लाओ"),
        ("இரண்டாவதை அழி", "திரும்ப கொண்டு வா"),
    ] {
        library.hears(delete);
        assert_eq!(library.numbered().len(), before.len() - 1, "{delete}");
        library.hears(back);
        assert_eq!(library.numbered(), before, "{back}");
    }
    library.hears("बंद करो");
    assert!(window_of(&library.cx).is_none());
}

#[gpui::test]
fn the_window_closes_in_tamil(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("மூடு");
    assert!(window_of(&library.cx).is_none());
}

/// An AI would have to guess, and so would the library.
#[gpui::test]
fn the_other_one_needs_its_number(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("delete the picture with the invoice");
    for words in ["the other one", "No, the other one."] {
        library.hears(words);
        assert!(library.line().contains("number"), "{}", library.line());
    }
    assert!(library.did().is_empty());
    let before = library.numbered().len();
    library.hears("number two");
    assert_eq!(library.numbered().len(), before - 1);
}
