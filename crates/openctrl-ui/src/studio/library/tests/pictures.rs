//! Draws the library into files, to compare it with the design:
//!
//!     cargo test -p openctrl-ui library::tests::pictures -- --ignored

use super::*;
use crate::photo::tests::pictures::{
    CHART, CHAT, GARDEN, INVOICE, LAKE, MAP, PLAN, screens, small,
};
use crate::photo::tests::preferences;
use crate::pictures::save;
use crate::studio::tests::FakePictures;
use crate::window_bar::{HEIGHT, LEAST_HEIGHT, LEAST_WIDTH, WIDTH};
use gpui::HeadlessAppContext;
use openctrl_core::settings::Appearance;

/// As in the design. The clock shows the first of January 2027, a Friday.
fn store(cx: &mut HeadlessAppContext) -> Arc<FakePictures> {
    let today = |hour, minute| [2027, 1, 1, hour, minute, 0];
    let yesterday = |hour, minute| [2026, 12, 31, hour, minute, 0];
    let wednesday = |hour, minute| [2026, 12, 30, hour, minute, 0];
    let all = [
        ("Four steps", "Browser", today(11, 20), 0.0, LAKE, "Cabin"),
        ("Heron cabin", "Browser", today(10, 42), 0.0, LAKE, "Cabin"),
        ("Way to the lake", "Browser", today(9, 15), 0.0, MAP, ""),
        ("How to book", "Browser", yesterday(16, 3), 48.0, GARDEN, ""),
        (
            "Invoice 2041",
            "Mail",
            yesterday(14, 31),
            0.0,
            INVOICE,
            "Taxes",
        ),
        ("Floor plan", "Notes", yesterday(11, 8), 0.0, PLAN, ""),
        (
            "Visitors in May",
            "Browser",
            yesterday(9, 50),
            0.0,
            CHART,
            "",
        ),
        (
            "Garden path",
            "Notes",
            yesterday(9, 12),
            0.0,
            GARDEN,
            "Garden",
        ),
        ("Boat tour", "Browser", wednesday(17, 45), 125.0, MAP, ""),
        ("Nights booked", "Mail", wednesday(15, 10), 0.0, CHART, ""),
        ("Chat with Jon", "Browser", wednesday(13, 2), 0.0, CHAT, ""),
        ("Boat house", "Notes", wednesday(10, 27), 0.0, PLAN, "Cabin"),
        (
            "Chat with Mara",
            "Browser",
            [2026, 12, 28, 9, 0, 0],
            0.0,
            CHAT,
            "",
        ),
        (
            "Invoice 2038",
            "Mail",
            [2026, 5, 27, 9, 0, 0],
            0.0,
            INVOICE,
            "Taxes",
        ),
        ("Evening", "Calendar", [2026, 5, 27, 8, 0, 0], 0.0, LAKE, ""),
    ];
    let store = FakePictures::default();
    for (number, (name, app, taken, seconds, layers, own)) in all.into_iter().enumerate() {
        let card = Card {
            kind: if seconds > 0.0 {
                Kind::Video
            } else {
                Kind::Picture
            },
            seconds,
            own_words: Some(own.to_string())
                .filter(|own| !own.is_empty())
                .into_iter()
                .collect(),
            ..card(number + 1, name, app, taken)
        };
        let picture = small(cx, layers, 196.0, 108.0);
        store.small.lock().unwrap().push((card.id.clone(), picture));
        if name == "Chat with Mara" {
            let text = "Did you get the invoice?".into();
            store.written.lock().unwrap().push((card.id.clone(), text));
        }
        store.cards.lock().unwrap().push(card);
    }
    Arc::new(store)
}

fn open(
    cx: &mut HeadlessAppContext,
    store: &Arc<FakePictures>,
    (width, height): (f32, f32),
    dark: bool,
) -> WindowHandle<LibraryWindow> {
    let look = match dark {
        true => Appearance::Dark,
        false => Appearance::Light,
    };
    let preferences = cx.update(|cx| preferences(look, cx));
    let store = store.clone();
    let window = cx
        .open_window(size(px(width), px(height)), move |window, cx| {
            cx.new(|cx| LibraryWindow::new(store, preferences, window, cx))
        })
        .unwrap();
    does(cx, window, |library, window, cx| {
        library.shows(&Show::These(Search::default()), window, cx);
    });
    window
}

fn does(
    cx: &mut HeadlessAppContext,
    window: WindowHandle<LibraryWindow>,
    does: impl FnOnce(&mut LibraryWindow, &mut Window, &mut Context<LibraryWindow>),
) {
    window.update(cx, does).unwrap();
    cx.run_until_parked();
}

fn types(cx: &mut HeadlessAppContext, window: WindowHandle<LibraryWindow>, text: &str) {
    does(cx, window, |library, _, cx| {
        library
            .field_of_it()
            .update(cx, |field, cx| field.set_text(text, cx));
    });
}

/// The screen that the owner approved, in light and in dark, and what the design does not show.
#[test]
#[ignore = "draws pictures to look at"]
fn library() {
    let mut cx = screens();
    let store = store(&mut cx);
    for dark in [false, true] {
        let name = if dark { "dark" } else { "light" };
        let window = open(&mut cx, &store, (WIDTH, HEIGHT), dark);
        types(&mut cx, window, "invoice");
        save(&mut cx, window.into(), &format!("library-{name}.png"));
        does(&mut cx, window, |library, window, cx| {
            library.shows(&Show::These(Search::default()), window, cx);
        });
        does(&mut cx, window, |library, window, cx| {
            let second = library.numbered()[1].id.clone();
            library.chooses(vec![second], window, cx);
            library.looks_again(true, cx);
        });
        save(&mut cx, window.into(), &format!("library-all-{name}.png"));
        let small = open(&mut cx, &store, (LEAST_WIDTH, LEAST_HEIGHT), dark);
        does(&mut cx, small, |library, window, cx| {
            let second = library.numbered()[1].id.clone();
            library.chooses(vec![second], window, cx);
            library.open_menu(point(px(360.0), px(160.0)), cx);
        });
        save(&mut cx, small.into(), &format!("library-small-{name}.png"));
        let empty = open(&mut cx, &Arc::default(), (WIDTH, HEIGHT), dark);
        save(&mut cx, empty.into(), &format!("library-empty-{name}.png"));
    }
    let why = "This computer cannot read words in Tamil yet. Say a day, an app or your own word.";
    *store.cannot_read.lock().unwrap() = Some(why.into());
    let gone = store.cards.lock().unwrap()[4].id.clone();
    store.cards.lock().unwrap()[4].has_marks = false;
    store.without_small.lock().unwrap().push(gone);
    let window = open(&mut cx, &store, (WIDTH, HEIGHT), false);
    types(&mut cx, window, "invoice");
    save(&mut cx, window.into(), "library-cannot-read.png");
}
