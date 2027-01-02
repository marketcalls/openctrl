//! What spoken words mean for what the bar shows, before anybody takes them for a command.

use super::{Bar, BarEvent, STILL_MEANT};
use crate::own::{self, Own};
use crate::scene_view::{Pressed, SHOW_IT, has_steps};
use crate::updates::News;
use gpui::{Context, Pixels, Window, point, px};
use openctrl_core::indian::card;
use openctrl_core::local::without_amount;
use openctrl_core::short::Short;
use openctrl_core::sketch::OnScreen;
use openctrl_core::touch::{says_no_thanks, says_thanks, takes_back};
use openctrl_core::{Action, It, Scene, Wish, bare};
use std::time::SystemTime;

/// What can be said to a card that is only there to be read. A question has rules of its own, see [`asked`].
fn buttons(scene: &Scene) -> Vec<(&str, Pressed)> {
    match scene {
        Scene::Problem { fix: Some(fix), .. } => {
            vec![(&fix.label, Pressed::Action(Action::Fix))]
        }
        Scene::Answer { .. } => vec![("Copy", Pressed::Copy), ("Close", Pressed::Close)],
        Scene::Numbers(_) => vec![("Hide", Pressed::Close)],
        Scene::Offer { buttons, .. } => buttons
            .iter()
            .enumerate()
            .map(|(place, label)| (&**label, Pressed::Action(Action::Choose(place))))
            .collect(),
        _ => vec![],
    }
}

/// Whether somebody says what stands on this button, and nothing else.
fn says_button(wish: &Wish, label: &str) -> bool {
    let in_english = card::in_english(&wish.words);
    let label = without_fillers(label);
    says(wish, |words| *words == label) || in_english.is_some_and(|it| without_fillers(it) == label)
}

fn says(wish: &Wish, are_meant: impl Fn(&[String]) -> bool) -> bool {
    let mut texts = std::iter::once(&wish.words).chain(&wish.english);
    texts.any(|text| ways(text).iter().any(|words| are_meant(words)))
}

/// As it was said, and then without what is only polite: "Could you copy that?"
fn ways(text: &str) -> [Vec<String>; 2] {
    [without_fillers(text), without_fillers(&bare(text))]
}

pub(super) fn without_fillers(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words = words.filter(|word| !["", "please", "the"].contains(word));
    words.map(String::from).collect()
}

/// What "copy that" and "close it" press on an answer. An app behind it could only copy something else.
fn meant_for_an_answer(wish: &Wish) -> Option<Pressed> {
    const IT: [&str; 7] = [
        "it",
        "that",
        "this",
        "answer",
        "text",
        "translation",
        "summary",
    ];
    let is = |does: &str| {
        says(wish, |words| {
            let (first, rest) = words.split_first().unzip();
            let is_it = |words: &[String]| words.iter().all(|word| IT.contains(&word.as_str()));
            first.is_some_and(|first| first == does) && rest.is_some_and(is_it)
        })
    };
    match () {
        () if is("copy") => Some(Pressed::Copy),
        () if is("close") => Some(Pressed::Close),
        () => None,
    }
}

/// Whether "undo that" can still be about something that was done then.
pub fn is_still_meant(since: &SystemTime) -> bool {
    since.elapsed().is_ok_and(|time| time < STILL_MEANT)
}

pub(super) fn leaves(wish: &Wish) -> bool {
    wish.short() == Some(Short::Leave)
}

impl Bar {
    /// Whether they only said what stands on a button. Then it is pressed.
    pub(super) fn says_what_is_shown(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some((scene, _)) = self.was_shown.take().filter(|_| wish.spoken) else {
            let is_free = wish.spoken && self.scene.is_none();
            return is_free && (self.is_about_the_note(wish, cx) || self.answers_news(wish, cx));
        };
        let it = match scene {
            Scene::Answer { it, .. } => Some(it),
            _ => None,
        };
        let is_answer = it.is_some();
        let is_read = is_answer || matches!(scene, Scene::Done { .. } | Scene::Offer { .. });
        // Whoever thanks has read it.
        let goes_on_reading =
            || is_answer && self.asks_for_nothing(wish) && !says_thanks(wish) && !leaves(wish);
        if is_read && self.reads_on(wish) || goes_on_reading() {
            self.scene = Some(scene);
            return true;
        }
        let mut buttons = buttons(&scene)
            .into_iter()
            .chain(self.studio_button(&scene))
            .chain(self.buttons_at_the_end(&scene));
        let said = buttons.find(|(label, _)| says_button(wish, label));
        drop(buttons);
        let said = said.map(|(_, pressed)| pressed);
        let pressed = match (said, meant_for_an_answer(wish), it) {
            (Some(pressed), ..) => pressed,
            // It has gone already. Only the word on the button closes everything, because no word brings the bar back.
            (_, Some(Pressed::Close), Some(It::Answer | It::Hint)) if self.is_open() => {
                return true;
            }
            (_, Some(pressed), Some(It::Answer)) => pressed,
            (_, Some(Pressed::Close), Some(It::Hint)) => Pressed::Close,
            _ => return false,
        };
        self.scene = Some(scene);
        self.press(pressed, cx);
        true
    }

    /// Whether the end of an order leads to the window in which it ended. What a window of openctrl itself has done is there already.
    pub(super) fn can_show(&self, scene: &Scene) -> bool {
        let is_end = matches!(scene, Scene::Done { .. });
        is_end && self.for_studio.is_none() && self.engine.can_show()
    }

    fn buttons_at_the_end(&self, scene: &Scene) -> Vec<(&'static str, Pressed)> {
        let steps = match self.steps_open {
            true => "Hide steps",
            false => "Show steps",
        };
        let can_show = self.can_show(scene);
        let show = can_show.then_some((SHOW_IT, Pressed::Action(Action::Show)));
        let steps = has_steps(scene).then_some((steps, Pressed::Steps));
        show.into_iter().chain(steps).collect()
    }

    /// The same for an answer that stands beside what it is about.
    fn is_about_the_note(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let Some(pressed) = meant_for_an_answer(wish).filter(|_| self.noted.is_some()) else {
            return false;
        };
        if matches!(pressed, Pressed::Close) && self.is_open() {
            cx.emit(BarEvent::NoteRead);
        } else {
            self.press(pressed, cx);
        }
        true
    }

    /// Whether it was about openctrl itself. That is done here, because the engine only knows the windows of other apps.
    pub(super) fn is_about_openctrl(&mut self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let mut texts = std::iter::once(&wish.words).chain(&wish.english);
        if texts.clone().any(|text| takes_back(text)) {
            return self.takes_own_back(cx);
        }
        let clears = |text: &String| ways(text).iter().any(|words| own::clears_the_sketch(words));
        if self.has_drawn && texts.clone().any(clears) {
            self.draws(OnScreen::Nothing, cx);
            return true;
        }
        let about = texts.find_map(|text| ways(text).iter().find_map(|words| own::read(words)));
        match about.clone() {
            Some(Own::Settings) => cx.emit(BarEvent::WantsSettings(None)),
            Some(Own::Move(edges)) => cx.emit(BarEvent::Move(edges)),
            Some(Own::Over(over)) => cx.emit(BarEvent::Over(over)),
            Some(does @ (Own::Close | Own::Minimize)) => {
                let Some(window) = own::in_front(cx) else {
                    return false;
                };
                let _ = window.update(cx, |_, window, _| match does {
                    Own::Close => window.remove_window(),
                    _ => window.minimize_window(),
                });
            }
            None => return false,
        }
        self.own = about.map(|own| (own, SystemTime::now()));
        true
    }

    /// Whether they mean what they said about openctrl a moment ago. Said twice, it still means the same.
    fn takes_own_back(&self, cx: &mut Context<Self>) -> bool {
        let Some((own, _)) = self.own.as_ref().filter(|it| is_still_meant(&it.1)) else {
            return false;
        };
        match own {
            Own::Move(_) | Own::Over(_) => cx.emit(BarEvent::MoveBack),
            Own::Settings => {
                if let Some(window) = own::in_front(cx) {
                    let _ = window.update(cx, |_, window, _| window.remove_window());
                }
            }
            Own::Close | Own::Minimize => cx.emit(BarEvent::WantsSettings(None)),
        }
        true
    }

    /// Instead of the numbers that have just come.
    pub fn refuses_numbers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let why = Scene::Answer {
            title: "This is my own window".into(),
            text: "I press nothing in it. Say \u{201c}close this window\u{201d} to go on.".into(),
            about: None,
            it: It::Window,
        };
        self.show(why, window, cx);
    }

    /// They want the bar on another display.
    pub fn has_one_display(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let why = Scene::Answer {
            title: "I see only one screen".into(),
            text: "Say \u{201c}move the bar down\u{201d} if it is in the way here.".into(),
            about: None,
            it: It::Hint,
        };
        self.show(why, window, cx);
    }

    /// Whether the words change nothing, as far as openctrl is concerned.
    pub(super) fn asks_for_nothing(&self, wish: &Wish) -> bool {
        match wish.short() {
            // The engine says once more how to answer the app.
            Some(Short::Yes) => !self.engine.asked_back() && !self.engine.app_asks(),
            Some(Short::Kind) if says_no_thanks(wish) => !self.engine.app_asks(),
            // It can be the end of a message.
            Some(Short::Kind) if says_thanks(wish) => !self.engine.has_typed(),
            Some(Short::Kind | Short::Leave) => true,
            _ => false,
        }
    }

    /// Whether they want to see the rest of an answer that is longer than its card. Then it moves by most of what is shown.
    fn reads_on(&self, wish: &Wish) -> bool {
        const DOWN: [&str; 11] = [
            "more",
            "show more",
            "scroll down",
            "scroll further",
            "scroll on",
            "go on reading",
            "keep reading",
            "continue reading",
            "read on",
            "page down",
            "next page",
        ];
        const UP: [&str; 5] = [
            "scroll up",
            "scroll back",
            "back up",
            "page up",
            "previous page",
        ];
        const STAYS: Pixels = px(42.0); // two lines, to find the place again
        let says = |list: &[&str]| {
            says(wish, |words| {
                let words: Vec<_> = words.iter().map(String::as_str).collect();
                let shorter = without_amount(&words).unwrap_or_default().join(" ");
                list.contains(&words.join(" ").as_str()) || list.contains(&shorter.as_str())
            })
        };
        let most = self.read.max_offset().y;
        let is_down = says(&DOWN);
        if most <= px(0.0) || !is_down && !says(&UP) {
            return false;
        }
        let page = self.read.bounds().size.height - STAYS;
        let now = -self.read.offset().y;
        let then = if is_down { now + page } else { now - page };
        self.read.set_offset(point(px(0.0), -then));
        true
    }

    fn answers_news(&self, wish: &Wish, cx: &mut Context<Self>) -> bool {
        let answers: &[_] = match self.news {
            Some(News::Ready(_)) => &[("Update and reopen", true), ("Not now", false)],
            Some(News::Failed(_)) => &[("OK", false)],
            _ => &[],
        };
        let answer = answers.iter().find(|(label, _)| says_button(wish, label));
        if let Some((_, now)) = answer {
            cx.emit(BarEvent::Update(*now));
        }
        answer.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::voice::{Listening, Moment, Open};
    use gpui::{TestAppContext, VisualTestContext, size};
    use openctrl_core::{Progress, State, Step};
    use std::time::Duration;

    /// An order of so many steps, as it ends.
    fn ends(steps: usize) -> Scene {
        let step = |number| Step {
            text: format!("Step {number}"),
            state: State::Done(Duration::from_millis(400)),
        };
        Scene::Done {
            progress: Progress {
                steps: (0..steps).map(step).collect(),
                ..Progress::default()
            },
            text: "Ordered for $24.90".into(),
            undo: None,
        }
    }

    fn shows(desk: &Desk, name: &'static str, cx: &mut TestAppContext) -> bool {
        let mut view = VisualTestContext::from_window(desk.window.into(), cx);
        view.simulate_resize(size(px(500.0), px(400.0)));
        view.run_until_parked();
        view.debug_bounds(name).is_some()
    }

    fn hear_over(desk: &Desk, words: &str, cx: &mut TestAppContext) {
        hear(desk, [Moment::Open(Open::default()), over(words)], cx);
    }

    /// Nobody was asked on the way, so the end is where they see what was done.
    #[gpui::test]
    fn the_end_of_an_order_leads_to_its_steps_and_its_window(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.engine.works.set(false);
        desk.engine.can_show.set(true);
        desk.show(ends(6), cx);
        assert!(shows(&desk, SHOW_IT, cx) && shows(&desk, "steps", cx));
        hear_over(&desk, "Show steps.", cx);
        let is_open = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.steps_open;
            desk.window.update(cx, read).unwrap()
        };
        assert!(is_open(cx) && shows(&desk, "steps", cx));
        hear_over(&desk, "Hide the steps.", cx);
        assert!(!is_open(cx));
        hear_over(&desk, "Please show it.", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Show]);
        assert_eq!(*desk.engine.submitted.borrow(), ["plan it"], "no new order");
    }

    /// With the key they begin to speak before the window is there, and its end comes in the middle of their sentence.
    #[gpui::test]
    fn who_speaks_while_something_ends_is_heard(cx: &mut TestAppContext) {
        for meanwhile in [
            vec![Scene::Working(Progress::default()), ends(0)],
            vec![Scene::Working(Progress::default())],
            vec![],
        ] {
            let desk = at_work(cx);
            desk.show(ends(6), cx);
            let now = Listening {
                words: "undo".into(),
                ..Listening::default()
            };
            hear(&desk, [Moment::Starting], cx);
            for scene in meanwhile {
                desk.show(scene, cx);
            }
            hear(&desk, [Moment::Listening(now)], cx);
            assert_eq!(desk.text(cx), "undo", "they see their words");
            hear(&desk, [over("undo that")], cx);
            assert_eq!(*desk.engine.submitted.borrow(), ["plan it", "undo that"]);
        }
    }

    /// A long order would reach beyond the screen otherwise, and nobody could read its first steps.
    #[gpui::test]
    fn many_steps_are_read_on_by_voice(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.engine.works.set(false);
        desk.show(ends(40), cx);
        hear_over(&desk, "Show steps.", cx);
        assert!(shows(&desk, "steps", cx));
        let place = |cx: &mut TestAppContext| {
            let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| {
                (bar.read.offset().y, bar.read.bounds().size.height)
            };
            desk.window.update(cx, read).unwrap()
        };
        let (before, height) = place(cx);
        assert!(before == px(0.0) && height <= px(338.0), "{height}");
        hear_over(&desk, "Scroll down.", cx);
        assert!(place(cx).0 < before);
        assert_eq!(*desk.engine.submitted.borrow(), ["plan it"]);
    }

    /// A button that does nothing is worse than none. Then the words are an order like any other.
    #[gpui::test]
    fn nothing_is_offered_that_cannot_be_shown(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.engine.works.set(false);
        desk.show(ends(1), cx);
        assert!(!shows(&desk, SHOW_IT, cx) && !shows(&desk, "steps", cx));
        hear_over(&desk, "Show it.", cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert_eq!(desk.engine.submitted.borrow().last().unwrap(), "Show it.");
    }
}
