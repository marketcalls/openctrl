//! Whole stories: what a person says and presses, and what becomes of their picture.

use super::*;
use crate::bar::tests::FakeEngine;
use crate::studio::Scene;
use crate::studio::tests::{Desk, FakePictures, taken};
use crate::voice::{Aside, Listening, Moment};
use gpui::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext};
use openctrl_core::editor::{Area, Color, Said, Tool, understand};
use openctrl_core::screen::Role;
use openctrl_core::taking::Seen;
use openctrl_core::{Action, ForStudio, Progress};
use openctrl_picture::{Kind, Mark, Thing, ThingKind};
use std::time::Duration;

mod forgetting;
mod keeping;
mod languages;
mod library;
mod saying;
mod using;

/// A picture of 400 x 300 in an editor that is open.
struct Story {
    desk: Desk,
}

impl Story {
    fn begins(cx: &mut TestAppContext) -> Story {
        Story::begins_with("", cx)
    }

    /// `more` is what was said after "take a picture".
    fn begins_with(more: &str, cx: &mut TestAppContext) -> Story {
        let story = Story {
            desk: Desk::new(cx),
        };
        story.takes(more, cx);
        story
    }

    fn takes(&self, more: &str, cx: &mut TestAppContext) {
        self.desk.says("take a picture of this window", cx);
        self.desk.engine_shows(picture(more), cx);
    }

    /// From the library.
    fn opens(&self, id: &Id, cx: &mut TestAppContext) {
        self.desk
            .studio
            .update(cx, |studio, cx| studio.opens_kept(id.clone(), cx));
        cx.run_until_parked();
    }

    /// By voice. Returns what the person hears or reads of it, which is often nothing.
    fn hears(&self, words: &str, cx: &mut TestAppContext) -> String {
        const NOTHING_NEW: &str = "nothing new";
        let studio = &self.desk.studio;
        studio.update(cx, |studio, cx| studio.says(NOTHING_NEW, cx));
        cx.run_until_parked();
        self.desk.hears(words, cx);
        cx.run_until_parked();
        Some(self.lines(cx))
            .filter(|line| line != NOTHING_NEW)
            .unwrap_or_default()
    }

    /// The bar stays with the task that it shows.
    fn hears_by_mouse(&self, order: &str, cx: &mut TestAppContext) {
        let seen = self.read(cx, PhotoWindow::seen);
        let Said::Orders(orders) = understand(order, &seen) else {
            panic!("{order}");
        };
        let give = |photo: &mut PhotoWindow, window: &mut Window, cx: &mut Context<PhotoWindow>| {
            photo.hear(orders, window, cx);
        };
        Story::window(cx).update(cx, give).unwrap();
        cx.run_until_parked();
    }

    /// What stands in the bar.
    fn lines(&self, cx: &mut TestAppContext) -> String {
        match self.desk.shown(cx) {
            Some(Scene::Done { text, .. } | Scene::Problem { text, .. }) => text,
            _ => String::new(),
        }
    }

    fn engine(&self) -> &FakeEngine {
        &self.desk.engine
    }

    fn pictures(&self) -> &FakePictures {
        &self.desk.pictures
    }

    /// What the library was asked to do, without what only reads.
    fn did(&self) -> Vec<String> {
        let mut did = self.desk.pictures.did();
        did.retain(|it| {
            let begins = |with| it.starts_with(with);
            !["search", "small", "letters"].into_iter().any(begins)
        });
        did
    }

    fn windows(cx: &TestAppContext) -> Vec<WindowHandle<PhotoWindow>> {
        let windows = cx.windows().into_iter();
        windows.filter_map(|window| window.downcast()).collect()
    }

    fn window(cx: &TestAppContext) -> WindowHandle<PhotoWindow> {
        let windows = Story::windows(cx);
        assert_eq!(windows.len(), 1, "one editor at a time");
        windows[0]
    }

    fn read<R>(&self, cx: &mut TestAppContext, read: impl FnOnce(&PhotoWindow) -> R) -> R {
        let window = Story::window(cx);
        window.read_with(cx, |photo, _| read(photo)).unwrap()
    }

    fn sheet(&self, cx: &mut TestAppContext) -> Sheet {
        self.read(cx, PhotoWindow::sheet_to_keep)
    }

    /// Such as "Arrow Save" and "Hide Black out".
    fn marks(&self, cx: &mut TestAppContext) -> Vec<String> {
        self.read(cx, PhotoWindow::marks_in_words)
    }

    fn mark(&self, number: usize, cx: &mut TestAppContext) -> Arc<Mark> {
        self.sheet(cx).marks[number - 1].clone()
    }

    fn view(cx: &mut TestAppContext) -> VisualTestContext {
        let window = AnyWindowHandle::from(Story::window(cx));
        VisualTestContext::from_window(window, cx)
    }

    fn click(&self, name: &'static str, cx: &mut TestAppContext) {
        let mut view = Story::view(cx);
        let bounds = view.debug_bounds(name);
        let middle = bounds.unwrap_or_else(|| panic!("no {name}")).center();
        view.simulate_click(middle, Modifiers::default());
        cx.run_until_parked();
    }

    /// As its button does it.
    fn closes_window(&self, cx: &mut TestAppContext) {
        let close = |_: &mut PhotoWindow, window: &mut Window, _: &mut Context<PhotoWindow>| {
            window.remove_window();
        };
        Story::window(cx).update(cx, close).unwrap();
        cx.run_until_parked();
    }
}

/// Made up, and in two parts as everywhere in the tests.
const MAIL: &str = concat!("mara", "@", "example.org");

/// With a button "Save", two called "Book", a mail address and a price.
fn cabin() -> Taken {
    let first = taken();
    let seen = |name: &str, role, x: f32, y: f32, width: f32| {
        let mut seen: Seen = first.seen[0].clone();
        (seen.name, seen.role) = (name.into(), role);
        (seen.place.x, seen.place.y) = (x, y);
        (seen.place.width, seen.place.height) = (width, 24.0);
        seen
    };
    let (width, height) = (400, 300);
    let mut all = Taken {
        width,
        height,
        rgba: [200, 210, 220, 255].repeat((width * height) as usize),
        seen: vec![
            seen("Save", Role::Button, 300.0, 260.0, 80.0),
            seen("Book", Role::Button, 20.0, 100.0, 80.0),
            seen("Book", Role::Button, 20.0, 160.0, 80.0),
            seen(MAIL, Role::Text, 20.0, 20.0, 160.0),
            seen("Price", Role::Text, 220.0, 20.0, 60.0),
        ],
        ..first
    };
    (all.place.width, all.place.height) = (400.0, 300.0);
    all
}

fn picture(more: &str) -> Scene {
    Scene::Studio(ForStudio::Picture {
        taken: Arc::new(cabin()),
        more: more.into(),
    })
}
