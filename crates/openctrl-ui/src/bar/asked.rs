//! A question on the screen that the person answers aloud.

use super::{Bar, SAY_AGAIN};
use crate::voice::{Listening, Moment};
use gpui::{Context, Window};
use openctrl_core::answer::{ByVoice, Said, answer};
use openctrl_core::{Action, Scene, Weight, Wish};
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

/// After so many wrong numbers, somebody else may be guessing.
const TRIES: u8 = 2;

/// Belongs to one question, so every new one begins with a new number.
pub(super) struct Asked {
    pub number: u8,
    wrong: u8,
    /// Why the last words were no answer.
    hint: Option<String>,
}

impl Asked {
    pub fn new() -> Asked {
        Asked {
            number: number(None),
            wrong: 0,
            hint: None,
        }
    }

    fn takes(&self, by_voice: ByVoice) -> ByVoice {
        match self.wrong {
            TRIES.. => ByVoice::Never,
            _ => by_voice,
        }
    }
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
                self.asked.hint = Some(SAY_AGAIN.into());
                None
            }
            Moment::Problem { title, .. } => {
                self.asked.hint = Some(title);
                None
            }
            Moment::Open(_) | Moment::Quiet | Moment::Closed { .. } => return,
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
        let takes = self.asked.takes(*by_voice);
        let said = |words: &str| answer(words, choices, takes, self.asked.number);
        let said = match (said(&wish.words), &wish.english) {
            (Said::Other, Some(english)) => said(english),
            (said, _) => said,
        };
        match said {
            Said::Choice(place) => self.engine.press(Action::Choose(place)),
            Said::NumberMissing => {
                self.asked.hint = Some(format!("Say the number too: {}", self.yes()));
            }
            Said::NumberWrong => {
                self.asked.wrong += 1;
                self.asked.number = number(Some(self.asked.number));
                self.asked.hint = Some(match self.asked.takes(*by_voice) {
                    ByVoice::Never => WRONG_AGAIN.into(),
                    _ => format!("That was another number. Now say {}", self.yes()),
                });
            }
            Said::HandMissing => self.asked.hint = Some(HAND.into()),
            Said::Other => {
                // They want something else than what they were asked about.
                if !self.engine.add(&wish) {
                    self.submit(wish, window, cx);
                }
            }
        }
    }

    /// Below a question: what can be said to it, or why the last words were no answer.
    pub(super) fn can_be_said(&self) -> Option<String> {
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
        if let Some(hint) = &self.asked.hint {
            return Some(hint.clone());
        }
        let is_yes_or_no = choices
            .iter()
            .any(|choice| matches!(choice.weight, Weight::Main | Weight::Danger));
        Some(match self.asked.takes(*by_voice) {
            _ if *write => "Say it or type it".into(),
            ByVoice::Plainly if !is_yes_or_no => "Say which one, or something else".into(),
            ByVoice::Plainly => "Say “yes”, “no”, or what to do instead".into(),
            ByVoice::WithNumber => format!("Say {}, “no”, or what to do instead", self.yes()),
            ByVoice::Never => NO_ONLY.into(),
        })
    }

    fn yes(&self) -> String {
        format!("“yes {}”", self.asked.number)
    }
}

const NO_ONLY: &str = "You can say “no”. A yes needs a click or a key";
const HAND: &str = "For a yes, please click or press a key";
const WRONG_AGAIN: &str = "The number was wrong twice, so please click or press a key";

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use gpui::TestAppContext;
    use openctrl_core::{Choice, Progress};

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
        let read = |bar: &mut Bar, _: &mut Window, _: &mut Context<Bar>| bar.can_be_said();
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

    #[gpui::test]
    fn a_risky_yes_needs_the_number_that_only_the_person_sees(cx: &mut TestAppContext) {
        let desk = asks(ByVoice::WithNumber, cx);
        let shown = number(&desk, cx);
        assert!(line(&desk, cx).contains(&format!("“yes {shown}”")));
        say(&desk, "Yes.", cx);
        assert!(desk.engine.pressed.borrow().is_empty());
        assert!(line(&desk, cx).starts_with("Say the number too"));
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
        let third = number(&desk, cx);
        say(&desk, &format!("yes {third}"), cx);
        say(&desk, "yes", cx);
        assert_eq!(line(&desk, cx), HAND);
        assert!(desk.engine.pressed.borrow().is_empty());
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
        assert_eq!(line(&desk, cx), NO_ONLY);
        say(&desk, "yes", cx);
        assert_eq!(line(&desk, cx), HAND);
        assert!(desk.engine.pressed.borrow().is_empty());
        say(&desk, "no", cx);
        assert_eq!(*desk.engine.pressed.borrow(), [Action::Choose(1)]);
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
