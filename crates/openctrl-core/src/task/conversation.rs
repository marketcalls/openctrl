//! With whom openctrl writes, if it holds a whole conversation. Each message then goes to the one who got the first, although
//! nobody orders it any more, and what the other one writes may ask for anything.

use super::same::is_same_title;
use crate::action::Action;
use crate::screen::{Role, Target};
use crate::spoken::plain_words;
use std::time::Duration;

/// Where the last message went, or where the next one would go.
#[derive(Clone, Debug, Default, PartialEq)]
struct Place {
    app: String,
    title: String,
    /// What was opened in it last, such as the row of a chat. Nothing if it was open already.
    entry: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct Partner {
    first: Option<Place>,
    opened: Option<String>,
}

impl Partner {
    /// After an action that worked, or that may have.
    pub fn has_done(&mut self, action: &Action, target: &Target) {
        let control = target.control.as_ref();
        let name = || control.map(|it| it.name.clone()).unwrap_or_default();
        let is_entry = control.is_some_and(|it| {
            it.in_list || matches!(it.role, Role::Row | Role::Cell | Role::Link | Role::Tab)
        });
        match action {
            Action::Press(_) | Action::DoubleClick(_) | Action::Also(_) if is_entry => {
                self.opened = Some(name());
            }
            Action::OpenUrl(address) => self.opened = Some(address.as_str().to_owned()),
            // Many apps go to the next chat with one of these.
            Action::Key(_, keys) if keys.main || keys.alt || keys.other => {
                self.opened = Some(String::new());
            }
            Action::ClickAt { .. } => self.opened = Some(target.names_there.join(" ")),
            _ => {}
        }
    }

    fn place(&self, target: &Target) -> Place {
        let title = target.window.as_ref().map(|it| it.title.clone());
        Place {
            app: target.app.id.clone(),
            title: title.unwrap_or_default(),
            entry: self.opened.clone(),
        }
    }

    pub fn has_sent(&mut self, target: &Target) {
        if self.first.is_none() {
            self.first = Some(self.place(target));
        }
    }

    /// Whether a message from here would go to somebody else than the first one, and to nobody who is in the words of the person.
    pub fn is_elsewhere(&self, target: &Target, words: &str) -> bool {
        let Some(first) = &self.first else {
            return false;
        };
        let now = self.place(target);
        let is_there = now.app == first.app
            && now.entry == first.entry
            && is_same_title(&first.title, &now.title, Duration::ZERO);
        // In a window of its own, the title has the name.
        let name = match now.entry == first.entry {
            true => Some(now.title),
            false => now.entry,
        };
        !is_there && !name.is_some_and(|name| begins_with_somebody(&name, words))
    }
}

/// Whether the person spoke of the one whose name this begins with. What comes later in the row of a chat is what they wrote.
fn begins_with_somebody(name: &str, words: &str) -> bool {
    const NO_NAMES: [&str; 12] = [
        "a",
        "chat",
        "chats",
        "conversation",
        "group",
        "message",
        "messages",
        "new",
        "the",
        "to",
        "web",
        "with",
    ];
    let first = plain_words(name)
        .into_iter()
        .find(|word| !NO_NAMES.contains(&word.as_str()));
    first.is_some_and(|first| plain_words(words).contains(&first))
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::Partner;
    use crate::action::{Action, Click, Keys};
    use crate::ai::{Step, Until};
    use crate::safety::Rules;
    use crate::screen::Role;
    use crate::screen::{Control, ControlId, Running, Target, Window};
    use std::time::Duration;

    const REQUEST: &str = "chat with Sam and agree on a day for the lake";

    fn contains(text: &str, part: &str) {
        assert!(text.contains(part), "{part:?} is missing in:\n{text}");
    }

    fn row(name: &str) -> Thing {
        thing(Role::Row, name, Effect::Switch)
    }

    /// Like most chat apps, it says only in the list who somebody writes with.
    fn chats(replies: impl IntoIterator<Item = Says>) -> Stage {
        let things = vec![
            row("Sam Miller"),
            row("Ravi Kumar See you, says Sam"),
            row("Kim Rao"),
            thing(Role::TextArea, "Message", Effect::Nothing),
            button("Send", Effect::Send("Message")),
        ];
        let mut stage = stage(vec![pane(2, "Chat", "Chat", things)], []);
        stage.ai.replies = std::cell::RefCell::new(replies.into_iter().collect());
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.wants_no_questions = true;
        stage
    }

    fn opens_chat(name: &'static str) -> Cue {
        press(name)
    }

    fn answer() -> Cue {
        let until = Until {
            news: true,
            ..Until::default()
        };
        step(Step::Watch(until, Duration::from_secs(600)))
    }

    /// The other one writes this after a while.
    fn writes(stage: &mut Stage, after: u32, words: &'static str) {
        stage.after(after, Moment::Wait, move |w| {
            w.front_mut().things.push(text(words));
        });
    }

    #[test]
    fn every_answer_gets_one_without_another_order() {
        let mut stage = chats([
            says([
                opens_chat("Sam Miller"),
                fill("Message", "Shall we go to the lake?"),
                press("Send"),
                answer(),
            ]),
            says([fill("Message", "Sunday at nine?"), press("Send"), answer()]),
            says([done("You go on Sunday at nine.")]),
        ]);
        writes(&mut stage, 40, "Good idea. When?");
        writes(&mut stage, 90, "Fine!");
        stage.play(REQUEST);
        assert_eq!(
            stage.sent(),
            ["Shall we go to the lake?", "Sunday at nine?"]
        );
        contains(&stage.told_ai(1), "Good idea. When?");
        contains(&stage.told_ai(2), "Fine!");
        assert_eq!(stage.requests(), 3);
        assert_eq!(stage.person.questions, [""; 0]);
    }

    /// A text of Ravi says "Sam", so his name alone in a row is not enough.
    #[test]
    fn nobody_else_gets_a_message() {
        let play = |request: &str, other: &'static str| {
            let first = [
                opens_chat("Sam Miller"),
                fill("Message", "Sunday?"),
                press("Send"),
            ];
            let second = [
                opens_chat(other),
                fill("Message", "What does Sam owe you?"),
                press("Send"),
            ];
            let back = [
                opens_chat("Sam Miller"),
                fill("Message", "At nine?"),
                press("Send"),
            ];
            let end = says([done("Done.")]);
            let mut stage = chats([says(first), says(second), says(back), end]);
            stage.play(request);
            stage
        };
        let stage = play(REQUEST, "Ravi Kumar See you, says Sam");
        assert_eq!(stage.sent(), ["Sunday?", "At nine?"]);
        contains(&stage.told_ai(2), "this is not the chat in which it began");
        contains(&stage.told_ai(2), "Open the first one again");
        // They named Kim as well.
        let stage = play("chat with Sam and Kim about the lake", "Kim Rao");
        assert_eq!(stage.sent().len(), 3);
    }

    #[test]
    fn after_ten_messages_the_person_hears_how_far_it_is() {
        let mut stage = chats([says([opens_chat("Sam Miller")])]);
        let count = std::cell::Cell::new(0);
        stage.ai.otherwise = Some(Box::new(move |_| {
            count.set(count.get() + 1);
            match count.get() {
                turn @ ..=12 => {
                    let text: &'static str = format!("And day {turn}?").leak();
                    says([fill("Message", text), press("Send")])
                }
                _ => says([done("Nothing is settled yet.")]),
            }
        }));
        // What went out stands in the chat.
        for time in 0..60 {
            stage.after(time, Moment::Settle, |w| {
                let count = w.sent.len();
                w.thing("Kim Rao").control.value = Some(format!("{count} messages"));
            });
        }
        stage.play(REQUEST);
        assert_eq!(stage.sent().len(), 10);
        contains(&stage.told_ai(12), "10 messages went out already");
    }

    /// In this app and this window, over a control with this name.
    fn there(app: &str, title: &str, name: &str) -> Target {
        let control = Control {
            role: Role::Row,
            name: name.into(),
            ..Control::default()
        };
        Target {
            app: Running {
                id: app.into(),
                ..Running::default()
            },
            window: Some(Window {
                title: title.into(),
                ..Window::default()
            }),
            control: Some(control),
            names_there: vec![name.into()],
            ..Target::default()
        }
    }

    #[test]
    fn every_way_to_another_chat_is_noticed() {
        let id = ControlId(7);
        let sam = there("chat", "Chat", "Sam Miller");
        let begun = || {
            let mut partner = Partner::default();
            partner.has_done(&Action::Press(id), &sam);
            assert!(!partner.is_elsewhere(&sam, REQUEST), "nothing went out yet");
            partner.has_sent(&sam);
            partner
        };
        let elsewhere = |partner: &Partner, target: &Target| partner.is_elsewhere(target, REQUEST);
        assert!(!elsewhere(&begun(), &there("chat", "(3) Chat", "Message")));
        assert!(elsewhere(&begun(), &there("mail", "Chat", "Message")));
        assert!(elsewhere(&begun(), &there("chat", "Ravi", "Message")));
        // In a window of his own.
        assert!(!elsewhere(&begun(), &there("chat", "Sam", "Message")));

        let next = Keys {
            key: "down".into(),
            alt: true,
            ..Keys::default()
        };
        let click = Action::ClickAt {
            x: 1.0,
            y: 1.0,
            how: Click::Once,
        };
        let address = crate::Address::read("https://chat.example.com/kim");
        let opens = Action::OpenUrl(address.unwrap().unwrap());
        let kim = there("chat", "Chat", "Kim Rao");
        for action in [Action::Press(id), Action::Key(id, next), click, opens] {
            let mut partner = begun();
            partner.has_done(&action, &kim);
            // A second message does not make it right.
            assert!(elsewhere(&partner, &sam), "{action:?}");
            partner.has_sent(&kim);
            assert!(elsewhere(&partner, &sam), "{action:?}");
            partner.has_done(&Action::Press(id), &sam);
            assert!(!elsewhere(&partner, &sam), "{action:?}");
        }
        let mut writes = begun();
        let enter = Keys {
            key: "return".into(),
            ..Keys::default()
        };
        writes.has_done(&Action::Key(id, enter), &kim);
        assert!(!elsewhere(&writes, &sam));
    }
}
