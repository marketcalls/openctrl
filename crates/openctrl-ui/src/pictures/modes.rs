//! What differs between YOLO mode and safe mode while openctrl works: the end of an order, and the question before its last step.
#![allow(clippy::unwrap_used, reason = "a test ends when something is missing")]

use super::save;
use crate::scene_view::SceneView;
use crate::theme::Theme;
use gpui::{
    AppContext, Context, HeadlessAppContext, IntoElement, ParentElement, Render, Styled, Window,
    div, px, rgb, size,
};
use gpui_platform_apple::AppleTextSystem;
use openctrl_core::answer::ByVoice;
use openctrl_core::{Choice, Progress, Scene, State, Step, Weight};
use std::sync::Arc;
use std::time::Duration;

struct InBothModes;

/// An end that leads to its window, and whether its steps are open.
struct End {
    text: &'static str,
    steps: usize,
    undo: Option<&'static str>,
    open: bool,
}

fn ends() -> Vec<End> {
    let end = |text, steps, undo, open| End {
        text,
        steps,
        undo,
        open,
    };
    vec![
        end("Ordered for $24.90", 6, None, false),
        end("Ordered for $24.90", 6, None, true),
        end("The answer to Priya is sent", 6, None, false),
        end("The answer to Priya Nair is sent", 6, None, false),
        end("The table is in the letter", 2, Some("Undo"), false),
        end(
            "The book is ordered for $24.90 and comes on Thursday. The receipt is in your mail.",
            6,
            None,
            false,
        ),
        end("Mail is open", 1, None, false),
    ]
}

/// The first of them are done.
fn progress(done: usize) -> Progress {
    let all = [
        "Opened the shop",
        "Found The Quiet Harbour, printed",
        "Put it in the basket",
        "Chose your home address",
        "Chose the card ending in 4410",
        "Pressed Pay",
    ];
    let step = |text: &&str| Step {
        text: text.to_string(),
        state: State::Done(Duration::from_millis(400)),
    };
    Progress {
        steps: all.iter().take(done).map(step).collect(),
        ..Progress::default()
    }
}

impl End {
    fn scene(&self) -> Scene {
        Scene::Done {
            progress: progress(self.steps),
            text: self.text.into(),
            undo: self.undo.map(String::from),
        }
    }
}

fn question(title: &str, about: &str, yes: (&str, Weight), no: &str) -> Scene {
    let choice = |label: &str, weight| Choice {
        label: label.into(),
        weight,
    };
    Scene::Question {
        progress: progress(5),
        title: title.into(),
        about: about.into(),
        choices: vec![choice(yes.0, yes.1), choice(no, Weight::No)],
        write: false,
        by_voice: ByVoice::Plainly,
    }
}

fn questions() -> Vec<Scene> {
    vec![
        question(
            "Pay $24.90 to Hill Street Books?",
            "1 book, The Quiet Harbour, printed. To your home address, with the card ending in 4410.",
            ("Pay", Weight::Main),
            "Don’t pay",
        ),
        question(
            "Delete 12 photos?",
            "From the album Garden. They do not go to the bin.",
            ("Delete", Weight::Danger),
            "Don’t delete",
        ),
    ]
}

impl Render for InBothModes {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let side = |dark: bool| {
            let theme = Theme::new(dark, None);
            let view = |scene: &Scene| SceneView::new(scene, &theme, |_, _, _| {});
            let ends = ends().into_iter().map(|end| {
                view(&end.scene())
                    .steps_open(end.open)
                    .can_show(end.steps > 1)
            });
            let asked = questions().into_iter().map(|it| view(&it));
            div()
                .flex_1()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(24.0))
                .p(px(40.0))
                .bg(rgb(if dark { 0x0f0b12 } else { 0xf3f2f4 }))
                .children(ends)
                .children(asked.map(|it| it.has_keyboard(true)))
        };
        div()
            .size_full()
            .flex()
            .child(side(false))
            .child(side(true))
    }
}

#[test]
#[ignore = "draws pictures to look at"]
fn modes() {
    let text = Arc::new(AppleTextSystem::new());
    let renderer = gpui_platform::current_headless_renderer;
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(()), renderer);
    let board = |_: &mut Window, cx: &mut gpui::App| cx.new(|_| InBothModes);
    let window = cx.open_window(size(px(1040.0), px(1320.0)), board).unwrap();
    cx.run_until_parked();
    save(&mut cx, window.into(), "modes.png");
}
