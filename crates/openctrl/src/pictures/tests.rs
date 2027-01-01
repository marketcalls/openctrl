mod deleting;
pub mod desk;
mod keeping;
mod older;
mod own;
mod saving;
mod speed;

use super::*;
use desk::{Room, finished, is_pink, names, taken, taken_at};
use openctrl_core::album::Kind;
use openctrl_core::editor::{Area, Point, Symbol};
use openctrl_picture::{Kind as Put, Mark, MarkId, Style};
use std::fs;

/// Loading the fonts takes a moment, so all tests share them.
fn letters() -> Letters {
    static LETTERS: std::sync::OnceLock<Letters> = std::sync::OnceLock::new();
    LETTERS.get_or_init(Letters::new).clone()
}

fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn mark(id: u32, kind: Put) -> Arc<Mark> {
    Arc::new(Mark {
        id: MarkId(id),
        style: Style::of(kind.tool()),
        kind,
        turned: 0.0,
        group: None,
        fixed: false,
    })
}

/// Over the words "Code 4711" and their pink ground.
fn cover(id: u32) -> Arc<Mark> {
    mark(id, Put::Hide(vec![area(98.0, 38.0, 84.0, 24.0)]))
}

fn arrow(id: u32) -> Arc<Mark> {
    let kind = Put::Arrow {
        from: Point { x: 5.0, y: 90.0 },
        to: Point { x: 30.0, y: 20.0 },
        bend: None,
    };
    mark(id, kind)
}

/// As the editor does it when it closes.
fn leave(store: &Store, id: &Id, sheet: Sheet) {
    let own = |name: &str| store.own_picture(name);
    let left = Left::drawn(sheet, &letters(), own);
    store.leave(id, &left).unwrap();
}

fn found(store: &Store, word: &str) -> usize {
    let search = Search {
        words: vec![word.into()],
        ..Search::default()
    };
    store.search(&search).unwrap().len()
}

/// Every sentence that somebody hears says what they can do, and never where the folders of the person are.
#[track_caller]
fn is_plain(said: &str) {
    assert!(
        said.chars().next().is_some_and(char::is_uppercase),
        "{said}"
    );
    assert!(said.ends_with('.') || said.ends_with('”'), "{said}");
    let temp = std::env::temp_dir();
    assert!(!said.contains(&*temp.to_string_lossy()), "{said}");
    assert!(
        !said.contains("rror") && !said.contains("openctrl-test"),
        "{said}"
    );
}

/// Somebody who never takes a picture finds nothing new in their folder.
#[test]
fn making_it_touches_nothing() {
    let room = Room::new("nothing");
    let store = room.store();
    assert_eq!(store.search(&Search::default()), Ok(Vec::new()));
    assert_eq!(store.counts(), Ok(Counts::default()));
    assert_eq!(store.own_styles(), Ok(String::new()));
    assert!(store.own_pictures().is_empty());
    store.rests();
    store.ends();
    assert!(!room.folder.exists());
}

/// Nothing was lent, so there is nothing to give back, and openctrl can end.
#[test]
fn a_fault_does_not_wait_for_the_clipboard() {
    give_back_in_time();
}
