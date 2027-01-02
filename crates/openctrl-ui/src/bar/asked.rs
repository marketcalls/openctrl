//! A question on the screen that the person answers aloud.

use super::{Bar, SAY_AGAIN};
use crate::voice::{Listening, Moment, PLAYS_BUT_STOP, THE_KEYS};
use gpui::{App, Context, Window};
use openctrl_core::answer::{ByVoice, Said, answer, answer_about_going_on};
use openctrl_core::short::Short;
use openctrl_core::touch::says_thanks;
use openctrl_core::{Choice, Scene, Weight, Wish};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

/// After so many wrong numbers, somebody else may be guessing.
const TRIES: u8 = 2;

/// Belongs to one question, so every new one begins with a new number.
pub(super) struct Asked {
    pub number: u8,
    wrong: u8,
    /// Why the last words were no answer.
    hint: Option<Hint>,
}

enum Hint {
    Words(String),
    /// Only a hand can say yes.
    Hand,
    WrongAgain,
}

impl Asked {
    pub fn new() -> Asked {
        Asked {
            number: number(None),
            wrong: 0,
            hint: None,
        }
    }

    pub fn say_again(&mut self) {
        self.hint = Some(Hint::Words(SAY_AGAIN.into()));
    }

    /// `beside` a film a plain yes could come from there.
    fn takes(&self, by_voice: ByVoice, beside: bool) -> ByVoice {
        match (self.wrong, by_voice) {
            (TRIES.., _) => ByVoice::Never,
            (_, ByVoice::Plainly | ByVoice::WhileDictating) if beside => ByVoice::WithNumber,
            _ => by_voice,
        }
    }

    /// What these words say to the question.
    fn hears(&self, wish: &Wish, choices: &[Choice], by_voice: ByVoice, beside: bool) -> Said {
        // Where the rules ask whether to go on, a plain yes never counts.
        let reads = match by_voice {
            ByVoice::Plainly => answer_about_going_on,
            _ => answer,
        };
        let takes = self.takes(by_voice, beside);
        let said = |words: &str| reads(words, choices, takes, self.number);
        match (said(&wish.words), &wish.english) {
            (Said::Other, Some(english)) => said(english),
            (said, _) => said,
        }
    }
}

/// Whether this can be the next sentence of a text.
fn goes_on(wish: &Wish) -> bool {
    wish.short().is_none() || says_thanks(wish)
}

/// Two different digits from 2 to 9. A one and a zero sound like too many other words.
fn number(last: Option<u8>) -> u8 {
    loop {
        // The keys of this hash come from the system, and nobody can tell them in advance.
        let random = RandomState::new().hash_one(0_u8).to_le_bytes();
        let [tens, ones] = [random[0], random[1]].map(|byte| 2 + byte % 8);
        let number = tens * 10 + ones;
        if tens != ones && Some(number) != last {
            return number;
        }
    }
}

/// What to say to a question that has no yes. Nothing if it has one.
fn which(choices: &[Choice]) -> Option<String> {
    let is_yes = |choice: &&Choice| matches!(choice.weight, Weight::Main | Weight::Danger);
    if choices.iter().any(|choice| is_yes(&choice)) {
        return None;
    }
    let names = choices
        .iter()
        .filter(|choice| choice.weight == Weight::Quiet);
    let names: Vec<_> = names.map(|choice| format!("“{}”", choice.label)).collect();
    match &names[..] {
        [one, other] => Some(format!("Say which one: {one} or {other}")),
        _ => Some("Say which one".into()),
    }
}

impl Bar {
    /// A question with answers to choose from is on the screen, and the person speaks.
    pub(super) fn question_hears(
        &mut self,
        moment: Moment,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.listening = match moment {
            Moment::Starting => {
                self.asked.hint = None;
                Some(Listening::default())
            }
            Moment::Listening(now) => Some(now),
            Moment::Finishing { words } => Some(Listening {
                words,
                ..Listening::default()
            }),
            Moment::Over(wish) => {
                self.done_listening(cx);
                self.answered_aloud(wish, window, cx);
                None
            }
            Moment::Kept { .. } => {
                self.asked.say_again();
                None
            }
            Moment::Problem { title, .. } => {
                self.asked.hint = Some(Hint::Words(title));
                None
            }
            Moment::Called(_)
            | Moment::Open(_)
            | Moment::Instead(_)
            | Moment::Aside(_)
            | Moment::Quiet
            | Moment::Closed { .. } => return,
        };
        cx.notify();
    }

    fn answered_aloud(&mut self, wish: Wish, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Scene::Question {
            choices, by_voice, ..
        }) = &self.scene
        else {
            return;
        };
        if wish.is_empty() {
            return;
        }
        let (choices, by_voice, which) = (choices.clone(), *by_voice, which(choices));
        let wish = self.after_recording(wish, cx);
        let said = self.asked.hears(&wish, &choices, by_voice, false);
        match said {
            Said::Choice(place) => self.engine.choose_aloud(place),
            Said::NumberMissing => {
                let hint = format!("Say the number too: {}", self.yes());
                self.asked.hint = Some(Hint::Words(hint));
            }
            Said::NumberWrong => self.number_was_wrong(),
            Said::HandMissing => self.asked.hint = Some(Hint::Hand),
            // "Stop recording" and "pause" while a recording runs beside the task that asks.
            Said::Other if self.is_for_recording(&wish, cx) => {}
            Said::Other if by_voice == ByVoice::WhileDictating && goes_on(&wish) => {
                self.start(wish, window, cx);
            }
            Said::Other if matches!(wish.short(), Some(Short::Wait | Short::Kind)) => {} // it waits anyway
            Said::Other => {
                // They want something else than what they were asked about.
                if self.engine.add(&wish) {
                    return;
                }
                match (wish.short(), which) {
                    // As a new command it would end the question.
                    (Some(Short::Yes), Some(hint)) => self.asked.hint = Some(Hint::Words(hint)),
                    _ => self.submit(wish, window, cx),
                }
            }
        }
    }

    /// The words began before the question was there, so they are no answer to it. Gives back whether they went on with a text.
    pub(super) fn goes_on_dictating(
        &mut self,
        wish: &Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let by_voice = match &self.scene {
            Some(Scene::Question { by_voice, .. }) => *by_voice,
            _ => return false,
        };
        let is_next = by_voice == ByVoice::WhileDictating && !wish.is_empty() && goes_on(wish);
        if is_next {
            self.start(wish.clone(), window, cx);
        }
        is_next
    }

    fn number_was_wrong(&mut self) {
        self.asked.wrong += 1;
        self.asked.number = number(Some(self.asked.number));
        self.asked.hint = Some(match self.asked.wrong {
            TRIES.. => Hint::WrongAgain,
            _ => Hint::Words(format!("That was another number. Now say {}", self.yes())),
        });
    }

    /// A yes with a number, while the computer plays sound. Everything else that it could mean counts for nothing.
    pub(super) fn answered_beside(&mut self, wish: &Wish) {
        let Some(Scene::Question {
            choices,
            by_voice,
            write: false,
            ..
        }) = &self.scene
        else {
            return;
        };
        match self.asked.hears(wish, choices, *by_voice, true) {
            Said::Choice(place) => self.engine.choose_aloud(place),
            Said::NumberWrong => self.number_was_wrong(),
            Said::HandMissing => self.asked.hint = Some(Hint::Hand),
            Said::NumberMissing | Said::Other => {}
        }
    }

    /// Below a question: what can be said to it, or why the last words were no answer.
    pub(super) fn can_be_said(&self, has_keys: bool, cx: &App) -> Option<String> {
        let Some(Scene::Question {
            choices,
            write,
            by_voice,
            ..
        }) = &self.scene
        else {
            return None;
        };
        if let Some(now) = &self.listening
            && !now.words.is_empty()
            && !write
        {
            return Some(now.words.clone());
        }
        // What cannot be undone has no key.
        let is_danger = choices.iter().any(|choice| choice.weight == Weight::Danger);
        let (needs, please) = if has_keys && !is_danger {
            ("a click or a key", "click or press a key")
        } else {
            ("a click", "click")
        };
        match &self.asked.hint {
            Some(Hint::Words(hint)) => return Some(hint.clone()),
            Some(Hint::Hand) => return Some(format!("For a yes, please {please}")),
            Some(Hint::WrongAgain) => {
                return Some(format!("The number was wrong twice, so please {please}"));
            }
            None => {}
        }
        let is_yes_or_no = choices
            .iter()
            .any(|choice| matches!(choice.weight, Weight::Main | Weight::Danger));
        let beside = self.open.is_some_and(|open| open.plays);
        let takes = self.asked.takes(*by_voice, beside);
        if beside {
            let hears_stop = || PLAYS_BUT_STOP.replace(THE_KEYS, self.keys);
            return Some(match takes {
                ByVoice::Never if !write => format!("{} A yes needs {needs}.", hears_stop()),
                ByVoice::WithNumber if is_yes_or_no && !write => {
                    let yes = self.yes();
                    format!("Your computer plays sound, so I only hear {yes} and “stop”")
                }
                _ => hears_stop(),
            });
        }
        if self.hears_for_video(cx) && takes != ByVoice::Never {
            let choices = match takes {
                _ if *write => return Some("Begin with “openctrl”, or type it".into()),
                _ if !is_yes_or_no => "Say which one".into(),
                ByVoice::WithNumber => format!("Say {} or “no”", self.yes()),
                _ => "Say “yes” or “no”".to_owned(),
            };
            return Some(format!("{choices}. Begin everything else with “openctrl”"));
        }
        Some(match takes {
            _ if *write => "Say it or type it".into(),
            ByVoice::Plainly | ByVoice::WhileDictating if !is_yes_or_no => {
                "Say which one, or something else".into()
            }
            ByVoice::Plainly | ByVoice::WhileDictating => {
                "Say “yes”, “no”, or what to do instead".into()
            }
            ByVoice::WithNumber => format!("Say {}, “no”, or what to do instead", self.yes()),
            ByVoice::Never => format!("You can say “no”. A yes needs {needs}"),
        })
    }

    fn yes(&self) -> String {
        format!("“yes {}”", self.asked.number)
    }
}

#[cfg(test)]
mod tests {
    use super::super::TOO_SOON;
    use super::super::tests::*;
    use super::*;
    use crate::voice::{Aside, NoService, Open, Unheard};
    use gpui::TestAppContext;
    use openctrl_core::{Action, Progress};

    fn asked(by_voice: ByVoice, choices: &[(&str, Weight)]) -> Scene {
        let choice = |(label, weight): &(&str, Weight)| Choice {
            label: (*label).into(),
            weight: *weight,
        };
        Scene::Question {
            progress: Progress::default(),
            title: "Send this to Sam?".into(),
            about: "Thursday at 3 works.".into(),
            choices: choices.iter().map(choice).collect(),
            write: false,
            by_voice,
        }
    }

    const SEND: [(&str, Weight); 2] = [("Send", Weight::Main), ("Don’t send", Weight::No)];

    fn asks(by_voice: ByVoice, cx: &mut TestAppContext) -> Desk {
        let desk = at_work(cx);
        desk.show(asked(by_voice, &SEND), cx);
        desk
    }

    fn number(desk: &Desk, cx: &mut TestAppContext) -> u8 {
        let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.asked.number;
        desk.window.update(cx, read).unwrap()
    }

    fn line(desk: &Desk, cx: &mut TestAppContext) -> String {
        let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| bar.can_be_said(true, cx);
        desk.window.update(cx, read).unwrap().unwrap_or_default()
    }

    fn say(desk: &Desk, words: &str, cx: &mut TestAppContext) {
        hear(desk, [Moment::Starting, over(words)], cx);
    }

    #[gpui::test]
    fn a_plain_yes_opens_a_page_and_a_no_does_not(cx: &mut TestAppContext) {
        for (words, place) in [
            ("Yes.", 0),
            ("send it", 0),
            ("No.", 1),
            ("don’t send it", 1),
        ] {
            let desk = asks(ByVoice::Plainly, cx);
            assert!(line(&desk, cx).contains("“yes”"));
            say(&desk, words, cx);
            assert_eq!(
                *desk.engine.pressed.borrow(),
                [Action::Choose(place)],
                "{words}"
            );
            assert!(desk.engine.added.borrow().is_empty());
        }
    }

    /// The engine cannot see who it was, so the bar has to say it. A key could be pressed by a program as well.
    #[gpui::test]
    fn the_engine_knows_what_was_said_aloud(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::Plainly, cx);
        say(&desk, "yes", cx);
        assert_eq!(*desk.engine.aloud.borrow(), [0]);
        let desk = asks(ByVoice::Plainly, cx);
        beside(&desk, yes(number(&desk, cx)), cx);
        assert_eq!(*desk.engine.aloud.borrow(), [0]);
        let desk = asks(ByVoice::Plainly, cx);
        cx.executor().advance_clock(TOO_SOON);
        desk.keys("enter", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
        assert_eq!(*desk.engine.aloud.borrow(), [0; 0]);
    }

    #[gpui::test]
    fn a_risky_yes_needs_the_number_that_only_the_person_sees(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::WithNumber, cx);
        let shown = number(&desk, cx);
        assert!(line(&desk, cx).contains(&format!("“yes {shown}”")));
        say(&desk, "Yes.", cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert!(line(&desk, cx).starts_with("Say the number too"));
        // Whoever begins anew does not see why the last words were no answer.
        hear(&desk, [Moment::Starting], cx);
        assert!(line(&desk, cx).ends_with("“no”, or what to do instead"));
        say(&desk, &format!("Yes {shown}."), cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
    }

    #[gpui::test]
    fn nobody_can_try_all_numbers(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::WithNumber, cx);
        let first = number(&desk, cx);
        say(&desk, "yes 11", cx);
        let second = number(&desk, cx);
        assert_ne!(first, second);
        assert!(line(&desk, cx).contains(&second.to_string()));
        say(&desk, "yes 11", cx);
        assert!(line(&desk, cx).starts_with("The number was wrong twice"));
        let third = number(&desk, cx);
        for words in [&format!("yes {third}")[..], "yes"] {
            say(&desk, words, cx);
            assert_eq!(line(&desk, cx), "For a yes, please click or press a key");
        }
        assert!(desk.engine.pressed.borrow().is_empty());
        assert!(desk.engine.added.borrow().is_empty(), "it still waits");
        say(&desk, "no", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(1)]);
        // The next question starts anew.
        desk.show(asked(ByVoice::WithNumber, &SEND), cx);
        let new = number(&desk, cx);
        say(&desk, &format!("yes {new}"), cx);
        assert_eq!(desk.engine.pressed.borrow().len(), 2);
    }

    #[gpui::test]
    fn what_a_program_asks_takes_no_yes_by_voice(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::Never, cx);
        assert!(line(&desk, cx).ends_with("A yes needs a click or a key"));
        say(&desk, "yes", cx);
        assert_eq!(line(&desk, cx), "For a yes, please click or press a key");
        assert!(desk.engine.pressed.borrow().is_empty());
        say(&desk, "no", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(1)]);
    }

    /// Without the keyboard, the key would go to the app in front and could press something there.
    #[gpui::test]
    fn a_key_is_only_promised_where_it_counts(cx: &mut TestAppContext) {
        let danger = [("Delete", Weight::Danger), ("Keep", Weight::No)];
        for (choices, has_keys) in [(SEND, false), (danger, true)] {
            let desk = at_work(cx);
            desk.show(asked(ByVoice::Never, &choices), cx);
            let line = |cx: &mut TestAppContext| {
                let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                    bar.can_be_said(has_keys, cx)
                };
                desk.window.update(cx, read).unwrap().unwrap()
            };
            assert_eq!(line(cx), "You can say “no”. A yes needs a click");
            say(&desk, "yes", cx);
            assert_eq!(line(cx), "For a yes, please click");
        }
    }

    fn beside(desk: &Desk, aside: Aside, cx: &mut TestAppContext) {
        let plays = Moment::Open(Open {
            plays: true,
            ..Open::default()
        });
        hear(desk, [plays, Moment::Aside(aside)], cx);
    }

    fn yes(number: u8) -> Aside {
        Aside::Yes(format!("yes {number}").as_str().into())
    }

    /// Only somebody who sees the bar knows the number, also for a question that takes a plain yes in silence.
    #[gpui::test]
    fn beside_a_film_every_yes_needs_the_number(cx: &mut TestAppContext) {
        for by_voice in [
            ByVoice::WithNumber,
            ByVoice::Plainly,
            ByVoice::WhileDictating,
        ] {
            let desk = asks(by_voice, cx);
            let shown = number(&desk, cx);
            beside(&desk, yes(if shown == 23 { 24 } else { 23 }), cx);
            assert!(desk.engine.pressed.borrow().is_empty());
            let shown = number(&desk, cx);
            assert!(line(&desk, cx).contains(&format!("“yes {shown}”")));
            beside(&desk, yes(shown), cx);
            assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
            assert!(desk.engine.added.borrow().is_empty());
        }
        // A film cannot try them all either.
        let desk = asks(ByVoice::Plainly, cx);
        for _ in 0..2 {
            let shown = number(&desk, cx);
            beside(&desk, yes(if shown == 23 { 24 } else { 23 }), cx);
        }
        beside(&desk, yes(number(&desk, cx)), cx);
        assert!(desk.engine.pressed.borrow().is_empty());
    }

    #[gpui::test]
    fn beside_a_film_only_a_yes_and_a_stop_reach_a_question(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::WithNumber, cx);
        for aside in [
            Aside::Wait,
            Aside::Pause,
            Aside::Sound("turn up the volume"),
        ] {
            beside(&desk, aside, cx);
        }
        assert!(desk.engine.added.borrow().is_empty());
        assert!(desk.engine.pressed.borrow().is_empty());
        beside(&desk, Aside::Stop, cx);
        assert_eq!(*desk.engine.added.borrow(), ["stop"]);
        assert_eq!(submitted(&desk).len(), 1);
        // What a program asks still needs a hand, and a name is no yes.
        let desk = asks(ByVoice::Never, cx);
        beside(&desk, yes(number(&desk, cx)), cx);
        assert!(line(&desk, cx).starts_with("For a yes, please click"));
        let which = [("Photo Studio", Weight::Quiet), ("Cancel", Weight::No)];
        desk.show(asked(ByVoice::Plainly, &which), cx);
        beside(&desk, yes(number(&desk, cx)), cx);
        let mut name = asked(ByVoice::Plainly, &[]);
        if let Scene::Question { write, .. } = &mut name {
            *write = true;
        }
        desk.show(name, cx);
        beside(&desk, yes(number(&desk, cx)), cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert!(desk.engine.added.borrow().is_empty());
        assert!(desk.engine.answered.borrow().is_empty());
    }

    /// The core knows the usual words for a yes in many languages, but not the words for all numbers.
    #[gpui::test]
    fn an_answer_in_another_language_counts_by_its_english(cx: &mut TestAppContext) {
        let tamil = |english: String| Wish::spoken("ஆமா நாற்பத்தேழு", Some(&english));
        let desk = asks(ByVoice::WithNumber, cx);
        let yes = tamil(format!("yes {}", number(&desk, cx)));
        hear(&desk, [Moment::Starting, Moment::Over(yes)], cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
        let desk = asks(ByVoice::WithNumber, cx);
        let yes = tamil(format!("yes {}", number(&desk, cx)));
        beside(&desk, Aside::Yes(yes), cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
    }

    /// Words after a dictated text can be its next sentence, but a "stop" is none.
    #[gpui::test]
    fn a_stop_to_a_question_about_a_text_stops_it(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::WhileDictating, cx);
        say(&desk, "Stop.", cx);
        assert_eq!(*desk.engine.added.borrow(), ["Stop."]);
        assert_eq!(submitted(&desk).len(), 1);
    }

    #[gpui::test]
    fn the_line_below_says_how_to_answer(cx: &mut TestAppContext) {
        let which = [("Photo Studio", Weight::Quiet), ("Cancel", Weight::No)];
        let desk = at_work(cx);
        desk.show(asked(ByVoice::Plainly, &which), cx);
        assert_eq!(line(&desk, cx), "Say which one, or something else");
        let mut name = asked(ByVoice::Plainly, &[]);
        if let Scene::Question { write, .. } = &mut name {
            *write = true;
        }
        desk.show(name, cx);
        // What is heard already stands in the field.
        let now = Listening {
            words: "Budget".into(),
            ..Listening::default()
        };
        hear(&desk, [Moment::Starting, Moment::Listening(now)], cx);
        assert_eq!(line(&desk, cx), "Say it or type it");
    }

    /// To "Write this, or do it?" a yes says nothing. As a new command it would end the question.
    #[gpui::test]
    fn a_yes_to_one_of_two_is_asked_for_again(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        let either = [
            ("Write it", Weight::Quiet),
            ("Do it", Weight::Quiet),
            ("Neither", Weight::No),
        ];
        desk.show(asked(ByVoice::Plainly, &either), cx);
        desk.engine.works.set(false); // it takes in no words
        let before = submitted(&desk).len();
        say(&desk, "Yes.", cx);
        assert_eq!(line(&desk, cx), "Say which one: “Write it” or “Do it”");
        assert_eq!(submitted(&desk).len(), before);
        assert!(desk.engine.pressed.borrow().is_empty());
        say(&desk, "Write it.", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
    }

    /// Nobody could answer without it, and the service is no matter of that question.
    #[gpui::test]
    fn without_the_service_the_question_still_shows_its_number(cx: &mut TestAppContext) {
        for moment in [
            Moment::Instead(NoService::KeyRefused),
            Moment::Open(Open {
                lost: Some(Unheard::AllButStop(NoService::KeyRefused)),
                ..Open::default()
            }),
        ] {
            let desk = asks(ByVoice::Plainly, cx);
            hear(&desk, [Moment::Open(Open::default()), moment], cx);
            let says = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.trouble_in_words();
            assert_eq!(desk.window.update(cx, says).unwrap(), None);
        }
    }

    /// The line below a question tells what counts, and that must not be hidden when a video starts.
    #[gpui::test]
    fn beside_a_film_the_question_still_shows_its_number(cx: &mut TestAppContext) {
        let plays = || {
            Moment::Open(Open {
                plays: true,
                ..Open::default()
            })
        };
        let desk = asks(ByVoice::Plainly, cx);
        hear(&desk, [plays()], cx);
        let shown = format!("“yes {}”", number(&desk, cx));
        assert!(line(&desk, cx).contains(&shown) && line(&desk, cx).contains("“stop”"));
        let trouble = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.trouble();
        assert_eq!(desk.window.update(cx, trouble).unwrap(), None);
        let desk = asks(ByVoice::Never, cx);
        hear(&desk, [plays()], cx);
        assert!(!line(&desk, cx).contains("“yes"));
        assert!(line(&desk, cx).contains("A yes needs a click"));
    }

    #[gpui::test]
    fn a_question_stays_while_the_person_thinks(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::Plainly, cx);
        for words in ["Hmm.", "Wait a second.", "Thanks"] {
            say(&desk, words, cx);
            assert!(desk.engine.added.borrow().is_empty(), "{words}");
        }
        assert!(desk.engine.pressed.borrow().is_empty());
        assert!(line(&desk, cx).contains("“yes”"));
    }

    /// Only for the card about a coding agent they count as a yes. The rules have a button of the same name.
    #[gpui::test]
    fn other_words_for_going_on_answer_only_the_question_about_an_agent(cx: &mut TestAppContext) {
        let go_on = [("Go on", Weight::Main), ("Don’t go on", Weight::No)];
        let desk = at_work(cx);
        desk.show(asked(ByVoice::Plainly, &go_on), cx);
        say(&desk, "let it continue", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(0)]);
        let desk = at_work(cx);
        desk.show(asked(ByVoice::WithNumber, &go_on), cx);
        let words = format!("continue {}", number(&desk, cx));
        say(&desk, &words, cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert_eq!(*desk.engine.added.borrow(), [words]);
    }

    /// An address that was heard wrong, for example.
    #[gpui::test]
    fn other_words_go_to_the_task_that_asks(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::Plainly, cx);
        say(&desk, "no, send it to Alex", cx);
        assert_eq!(*desk.engine.added.borrow(), ["no, send it to Alex"]);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert_eq!(desk.engine.submitted.borrow().len(), 1);
        say(&desk, "Stop.", cx);
        assert_eq!(desk.engine.added.borrow().len(), 2, "it stops there");
    }

    #[gpui::test]
    fn of_several_apps_one_can_be_named(cx: &mut TestAppContext) {
        let desk = at_work(cx);
        desk.engine.works.set(false); // that question is asked before any task
        let which = [
            ("Photo Studio", Weight::Quiet),
            ("Sound Studio", Weight::Quiet),
            ("Cancel", Weight::No),
        ];
        desk.show(asked(ByVoice::Plainly, &which), cx);
        say(&desk, "the sound one", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(1)]);
        desk.show(asked(ByVoice::Plainly, &which), cx);
        say(&desk, "open the calculator", cx);
        assert_eq!(
            desk.engine.submitted.borrow().last().unwrap(),
            "open the calculator"
        );
    }

    #[gpui::test]
    fn the_person_sees_what_is_heard_and_an_answer_meant_for_something_else_is_none(
        cx: &mut TestAppContext,
    ) {
        let desk = asks(ByVoice::Plainly, cx);
        let now = Listening {
            words: "yes".into(),
            ..Listening::default()
        };
        hear(&desk, [Moment::Starting, Moment::Listening(now)], cx);
        assert_eq!(line(&desk, cx), "yes");
        // Somebody clicked, and the task asks something new while they still speak.
        desk.show(asked(ByVoice::Plainly, &SEND), cx);
        hear(&desk, [over("yes")], cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        let why = String::new();
        let cut_off = Moment::Kept {
            words: "ye".into(),
            why,
        };
        hear(&desk, [Moment::Starting, cut_off], cx);
        assert_eq!(line(&desk, cx), SAY_AGAIN);
    }

    #[test]
    fn the_number_is_easy_to_say_and_never_the_same_again() {
        let mut seen = std::collections::HashSet::new();
        let mut last = None;
        for _ in 0..500 {
            let number = super::number(last);
            assert!((23..=98).contains(&number) && number % 10 > 1 && number % 11 != 0);
            assert_ne!(Some(number), last);
            last = Some(number);
            seen.insert(number);
        }
        assert!(seen.len() > 40, "{}", seen.len());
    }
}
