//! The question to the AI what the editor or the window for cutting should do, and its answer. What is private in it is hidden on the way
//! there, and stands in the answer again, so that "hide the mail address" finds its place in the picture.

use super::{Seen, request};
use crate::ai::{Ai, AiTrouble, Request, Step, Thought, Turn};
use crate::film;
use crate::privacy::{Masked, Masker};
use crate::screen::Signal;
use std::ops::ControlFlow;

/// The services let an AI answer with words or with steps, and both are fine here.
const HOW: &str = "You write orders for a program that changes a picture or a video, and it reads them line by line. Answer with these lines as \
                   plain text. Call no tool. If you cannot answer without one, use a single step \u{201c}say\u{201d} that has all lines as its text. \
                   You see no screen, no picture and no video, and nothing else can be done here.";

pub struct Asked {
    masker: Masker,
    request: Masked,
}

impl Asked {
    /// With the words of the person, the names in the picture and what is on it, all of them as they are.
    pub fn new(words: &str, seen: &Seen, things: &[String], marks: &[String]) -> Asked {
        let mut masker = Masker::new(None);
        let words = masker.person_said(words);
        let things = hidden(&mut masker, things);
        let marks = hidden(&mut masker, marks);
        let things: Vec<_> = things.iter().map(String::as_str).collect();
        // Once more as a whole, because only together some of it tells that it is private.
        let request = masker.mask(&request(words.as_str(), seen, &things, &marks));
        Asked { masker, request }
    }

    /// With the words of the person about the video in the window for cutting. Nothing else of it is told but times.
    pub fn about_video(words: &str, seen: &film::Seen) -> Asked {
        let mut masker = Masker::new(None);
        let words = masker.person_said(words);
        let request = masker.mask(&film::request(words.as_str(), seen));
        Asked { masker, request }
    }

    fn request(&self, thought: Option<Thought>) -> Request {
        Request {
            thought: thought.unwrap_or_default(),
            rules: Some(Masked::fixed(HOW)),
            turns: vec![Turn::Person(self.request.clone())],
            ..Request::default()
        }
    }

    /// Its orders, for [`answer`](super::answer) or [`film::answer`]. Blocks until they are there. An AI that wants to do something itself is not heard.
    /// `thought` is how long it thinks, if the person has decided that.
    pub fn ask(
        &self,
        ai: &dyn Ai,
        thought: Option<Thought>,
        signal: &Signal,
    ) -> Result<String, AiTrouble> {
        let (mut said, mut done) = (Vec::new(), None);
        let mut is_useless = false;
        ai.ask(&self.request(thought), signal, &mut |step| {
            match step {
                Step::Say(text) => said.push(text),
                // "Done" after that says nothing new.
                Step::Done(text) => done = Some(text),
                _ => is_useless = true,
            }
            match is_useless {
                true => ControlFlow::Break(()),
                false => ControlFlow::Continue(()),
            }
        })?;
        let text = match said.is_empty() {
            true => done.unwrap_or_default(),
            false => said.join("\n"),
        };
        if is_useless || text.trim().is_empty() {
            return Err(AiTrouble::UselessReply(NO_ORDERS.into()));
        }
        Ok(self.filled(&text))
    }

    /// With the names as they stand in the picture.
    fn filled(&self, text: &str) -> String {
        let quotes = |line: &str| line.matches('"').count();
        let lines = text.lines().map(|line| {
            let filled = self.masker.for_the_person(line);
            // Something in the picture could end its quotes and go on as an order.
            let is_one = quotes(&filled) == quotes(line) && filled.lines().count() == 1;
            if is_one { filled } else { line.into() }
        });
        lines.collect::<Vec<_>>().join("\n")
    }
}

const NO_ORDERS: &str = "Only lines of text are of use here, and no steps.";

/// Each on a line of its own, because what is private is often told only by the one before.
fn hidden(masker: &mut Masker, lines: &[String]) -> Vec<String> {
    let flat = |line: &String| line.split_whitespace().collect::<Vec<_>>().join(" ");
    let lines: Vec<_> = lines.iter().map(flat).collect();
    let masked = masker.mask_lines(&lines, &[]);
    masked.iter().map(|it| it.as_str().to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::ai::{Reply, Usage};
    use crate::editor::{Order, answer};
    use crate::screen::ControlId;
    use std::cell::RefCell;

    /// Answers with these steps, where THIS stands for what it was told instead of something private.
    struct Says {
        steps: Vec<Step>,
        told: RefCell<Vec<Request>>,
    }

    impl Says {
        fn steps(steps: impl IntoIterator<Item = Step>) -> Says {
            Says {
                steps: steps.into_iter().collect(),
                told: RefCell::default(),
            }
        }

        fn heard(&self) -> String {
            let told = self.told.borrow();
            let [request] = &told[..] else {
                panic!("one question is enough, and not {}", told.len());
            };
            let [Turn::Person(text)] = &request.turns[..] else {
                panic!("nothing else is told");
            };
            text.as_str().into()
        }
    }

    impl Ai for Says {
        fn ask(
            &self,
            request: &Request,
            _: &Signal,
            each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        ) -> Result<Reply, AiTrouble> {
            self.told.borrow_mut().push(request.clone());
            let heard = self.heard();
            let mut words = heard.split(['"', ' ', '\n']);
            let hidden = words.rfind(|word| word.starts_with("HIDDEN_"));
            for step in self.steps.clone() {
                let step = match step {
                    Step::Say(text) => Step::Say(text.replace("THIS", hidden.unwrap_or("THIS"))),
                    step => step,
                };
                if each(step).is_break() {
                    break;
                }
            }
            Ok(Reply::default())
        }

        fn sees(&self) -> bool {
            panic!("it gets no picture")
        }

        fn used(&self) -> Usage {
            Usage::default()
        }
    }

    const CARD: &str = "4111 1111 1111 1111";

    fn ask(ai: &Says, words: &str, things: &[&str]) -> Result<String, AiTrouble> {
        let things: Vec<_> = things.iter().map(|it| (*it).to_owned()).collect();
        Asked::new(words, &Seen::default(), &things, &[]).ask(ai, None, &Signal::default())
    }

    #[test]
    fn the_orders_come_back_as_they_were_written() {
        let orders = "put a red arrow on \"Save\"\nwrite \"Press this\" next to \"Save\"";
        for step in [Step::Say(orders.into()), Step::Done(orders.into())] {
            let ai = Says::steps([step]);
            let said = ask(&ai, "explain this to a beginner", &["Save", "Cancel"]).unwrap();
            assert_eq!(said, orders);
            assert_eq!(answer(&said, "", &Seen::default()).unwrap().len(), 2);
            let heard = ai.heard();
            for part in ["explain this to a beginner", "- \"Save\"", "- \"Cancel\""] {
                assert!(heard.contains(part), "{heard}");
            }
            assert!(
                !heard.contains("HIDDEN_"),
                "nothing of this is private: {heard}"
            );
        }
        let ai = Says::steps([Step::Say(orders.into()), Step::Done("Ready.".into())]);
        assert_eq!(ask(&ai, "explain this", &["Save"]).unwrap(), orders);
    }

    #[test]
    fn what_is_private_stays_here_and_is_found_again() {
        let ai = Says::steps([Step::Say("put a red box around \"Card THIS\"".into())]);
        let name = format!("Card {CARD}");
        let said = ask(&ai, "mark the card", &["Save", &name]).unwrap();
        let heard = ai.heard();
        assert!(
            !heard.contains(CARD) && heard.contains("HIDDEN_"),
            "{heard}"
        );
        assert_eq!(said, format!("put a red box around \"{name}\""));
        let orders = answer(&said, "", &Seen::default()).unwrap();
        assert!(matches!(&orders[..], [Order::Put { .. }]), "{orders:?}");
        // Also if the person says it themselves, and if it is on a mark.
        let marks = [format!("a text with \"{CARD}\"")];
        let asked = Asked::new(
            &format!("write {CARD} below it"),
            &Seen::default(),
            &[],
            &marks,
        );
        let ai = Says::steps([Step::Say("nothing".into())]);
        asked
            .ask(&ai, Some(Thought::Most), &Signal::default())
            .unwrap();
        assert!(!ai.heard().contains(CARD), "{}", ai.heard());
    }

    /// Two things below each other, such as a field and what it is called.
    #[test]
    fn the_line_before_tells_what_is_private() {
        let ai = Says::steps([Step::Say("nothing".into())]);
        ask(&ai, "explain this", &["Password:", "tulip7Garden"]).unwrap();
        assert!(!ai.heard().contains("tulip7Garden"), "{}", ai.heard());
    }

    /// The answer is read line by line, so a name from the picture must never become a line.
    #[test]
    fn nothing_from_the_picture_becomes_an_order() {
        let asked = Asked::new("explain this", &Seen::default(), &[], &[]);
        let mut masker = Masker::new(None);
        let hidden = masker.person_answered("What is the password?", "tu\"lip7Garden");
        assert!(!hidden.as_str().contains("lip"), "{}", hidden.as_str());
        let asked = Asked { masker, ..asked };
        let line = format!("put a red arrow on \"{}\"", hidden.as_str());
        assert_eq!(asked.filled(&line), line);
    }

    /// Nothing out of it, and the person's own words are masked like all others.
    #[test]
    fn about_a_video_only_their_words_and_times_are_told() {
        let seen = film::Seen {
            length: film::Millis(80_000),
            here: film::Millis(12_000),
            ..film::Seen::default()
        };
        let words = format!("make it shorter and hide {CARD} where it is boring");
        let asked = Asked::about_video(&words, &seen);
        let orders = "cut out from 0:12 to 0:18\nhide \"THIS\" from here to the end";
        let ai = Says::steps([Step::Say(orders.into())]);
        let said = asked.ask(&ai, None, &Signal::default()).unwrap();
        let heard = ai.heard();
        for part in ["make it shorter", "1:20 long", "is at 0:12", "HIDDEN_"] {
            assert!(heard.contains(part), "{part}: {heard}");
        }
        assert!(!heard.contains(CARD), "{heard}");
        assert!(said.contains(&format!("hide \"{CARD}\"")), "{said}");
        assert_eq!(film::answer(&said, &seen).unwrap().len(), 2);
    }

    #[test]
    fn an_ai_that_wants_to_act_is_not_heard() {
        let press = Step::Do(Action::Press(ControlId(1)));
        for steps in [
            vec![Step::Say("crop to \"Save\"".into()), press.clone()],
            vec![press],
            vec![Step::Look],
            vec![],
        ] {
            let ai = Says::steps(steps);
            let said = ask(&ai, "make it nicer", &["Save"]);
            assert!(matches!(said, Err(AiTrouble::UselessReply(_))), "{said:?}");
        }
    }
}
