//! Texts that the person ordered, on their way from the AI into an app. Many an AI writes a story into its answer, and then asks
//! whether it may paste it. Whether that was the work is no question of its words: somebody ordered a text, and nothing like it was
//! typed.

use super::memory::{Key, control};
use super::step::the_same;
use crate::action::Action;
use crate::safety::pastes;
use crate::safety::typing::is_cut;
use crate::screen::{Look, Role, Target};
use crate::spoken::plain_words;

/// So often an AI hears that its text is not in the app. After that the person gets what there is.
const MOST: u32 = 2;
/// In one line, a shorter answer only says something about the work. A poem has several.
const WORDS: usize = 25;
const LINES: usize = 3;

/// An AI that hears that nothing changed writes the same part a second time.
pub(super) const ONLY_THE_BEGINNING: &str = "done. The text is there, but the list of controls shows only the beginning of it. \
    If there is a next part, type it now.";
pub(super) const READ_ITS_END: &str = "The list shows only the beginning of a long text. Read it to its end with read_text and \
    read_on, and type only what is missing there.";

#[derive(Default)]
pub(super) struct Drafts {
    /// Letters that went into fields and files.
    typed: usize,
    /// Some of them went to a place for long texts, or nobody knows how many there were.
    is_written: bool,
    /// The longest text that stood only in an answer, and how much was typed before it.
    left: Option<(String, usize)>,
    told: u32,
}

impl Drafts {
    /// Also if nobody saw all of it arrive. Typed once more, half of it would stand there twice.
    pub(super) fn has_done(&mut self, action: &Action, target: &Target) {
        let role = target.control.as_ref().map(|it| it.role);
        match action {
            Action::Type(_, text)
            | Action::SetValue(_, text)
            | Action::Replace { new: text, .. } => {
                self.typed += letters(text);
                self.is_written |= role != Some(Role::TextField);
            }
            _ if pastes(action, target) => self.is_written = true,
            _ => {}
        }
    }

    /// A program or a page that openctrl wrote is no answer either.
    pub(super) fn has_saved(&mut self) {
        self.is_written = true;
    }

    /// Whether nothing like an ordered text was typed yet, for an answer that may hold it.
    pub(super) fn is_missing(&self, answer: &str) -> bool {
        !self.is_written && self.typed * 2 < letters(answer).max(1)
    }

    /// Whether the AI has to hear that the text in its answer is not in the app.
    pub(super) fn holds_back(&mut self, answer: &str) -> bool {
        if self.told == MOST || !self.keeps(answer) {
            return false;
        }
        self.told += 1;
        true
    }

    /// Whether this is such a text. Then it stays here until it is typed, because it may be the only one.
    pub(super) fn keeps(&mut self, said: &str) -> bool {
        if !is_text(said) || !self.is_missing(said) {
            return false;
        }
        let known = self.left.as_ref().map_or(0, |(text, _)| letters(text));
        if letters(said) > known {
            self.left = Some((said.into(), self.typed));
        }
        true
    }

    /// The text that got nowhere, for an answer without it.
    pub(super) fn take(&mut self, answer: &str) -> Option<String> {
        let (text, before) = self.left.take()?;
        let is_there = self.is_written || (self.typed - before) * 2 >= letters(&text);
        let is_in_the_answer = letters(answer) * 2 >= letters(&text);
        (!is_there && !is_in_the_answer).then_some(text)
    }
}

/// Whether this step wrote into a text that is so long that the list shows only its beginning.
pub(super) fn goes_out_of_sight(action: &Action, before: &Look, now: &Look) -> bool {
    let (Action::Type(id, _) | Action::SetValue(id, _)) = action else {
        return false;
    };
    let field = Key::of(&Action::ReadText(*id), before);
    let there = control(before, *id).and_then(|it| the_same(&field, it.place, now));
    there.is_some_and(|it| it.value.as_deref().is_some_and(is_cut))
}

fn letters(text: &str) -> usize {
    text.chars().count()
}

fn is_text(answer: &str) -> bool {
    let lines = answer.lines().filter(|line| !line.trim().is_empty());
    plain_words(answer).len() >= WORDS || lines.count() >= LINES
}

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::super::{Outcome, Report};
    use crate::ai::Step;
    use crate::safety::Rules;
    use crate::screen::{Role, Trouble};
    use std::cell::Cell;
    use std::sync::LazyLock;

    const ORDERED: &str = "write a very long story about a lighthouse in the document";

    const STORY: &str = "The keeper lit the lamp, and far out a boat turned. All night the wind pulled at the door. \
                         Nobody slept on the island but the cat. In the morning a letter lay on the stairs, wet and without \
                         a name. \u{201c}Come back,\u{201d} it said, \u{201c}the sea is not angry any more.\u{201d}";

    /// 5,000 words in parts of about 350. Each ends like the one before, so the last letter does not tell them apart.
    static PARTS: LazyLock<Vec<String>> = LazyLock::new(|| {
        let part = |number| format!("Chapter {number}\n{}", format!("{STORY}\n").repeat(7));
        (1..=14).map(part).collect()
    });

    fn document() -> Vec<Pane> {
        let mut page = field("Page", "");
        page.control.role = Role::TextArea;
        vec![pane(
            2,
            "Writer",
            "Document 1",
            vec![page, field("Search", "")],
        )]
    }

    fn writes_for_them<const N: usize>(replies: [Says; N]) -> Stage {
        let mut stage = stage(document(), replies);
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.wants_no_questions = true;
        stage
    }

    fn say(text: &str) -> Cue {
        step(Step::Say(text.into()))
    }

    fn ask(question: &str, choices: &[&str]) -> Cue {
        let choices = choices.iter().map(|it| (*it).into()).collect();
        step(Step::Ask(question.into(), choices))
    }

    fn text(report: &Report) -> &str {
        match &report.outcome {
            Outcome::Done(text) | Outcome::Said(text) => text,
            other => panic!("{other:?}"),
        }
    }

    /// What the owner saw: the story was written, and then openctrl asked whether it may paste it.
    #[test]
    fn a_story_that_was_ordered_is_typed_without_a_question() {
        let firsts: [fn() -> Says; 6] = [
            || {
                says([
                    say(STORY),
                    ask("Paste it into the document?", &["Paste it", "Cancel"]),
                ])
            },
            || says([ask(&format!("{} Ready to paste it?", STORY), &[])]),
            || {
                says([say(&format!(
                    "{}\n\nWant me to paste it into the document?",
                    STORY
                ))])
            },
            || says([done(&format!("Shall I paste it? Here it is: {}", STORY))]),
            // Not a word of an offer
            || says([say(STORY)]),
            || says([say("The story is ready. If you like, I can paste it.")]),
        ];
        for first in firsts {
            let typed = says([types("Page", STORY), done("It is in the document.")]);
            let mut stage = writes_for_them([first(), typed]);
            let report = stage.play(ORDERED);
            assert_eq!(stage.person.questions, [""; 0]);
            assert_eq!(stage.value("Page"), STORY);
            assert_eq!(text(&report), "It is in the document.");
            assert_eq!(stage.requests(), 2);
        }
    }

    /// They asked for it, so it is there at the end, whatever the AI does.
    #[test]
    fn an_ai_that_never_types_it_does_not_go_on_for_ever_and_the_story_is_not_lost() {
        let mut stage = writes_for_them([]);
        stage.ai.otherwise = Some(Box::new(|_| says([say(STORY)])));
        let report = stage.play(ORDERED);
        assert_eq!(stage.requests(), 3);
        assert_eq!(text(&report), STORY);

        // The last answer does not have it any more.
        let insists = says([say("I cannot type there.")]);
        let mut stage = writes_for_them([says([say(STORY)]), insists]);
        let report = stage.play(ORDERED);
        assert!(text(&report).starts_with(STORY), "{report:?}");
        assert!(
            text(&report).ends_with("I cannot type there."),
            "{report:?}"
        );

        // It only ever asks.
        let mut stage = writes_for_them([]);
        stage.ai.otherwise = Some(Box::new(|_| says([say(STORY), ask("Paste it?", &[])])));
        let report = stage.play(ORDERED);
        assert_eq!(stage.person.questions, [""; 0]);
        assert!(stage.requests() <= 4, "{}", stage.requests());
        let found = report.so_far.found_out.as_deref().unwrap_or_default();
        assert_eq!(found, STORY, "{report:?}");
    }

    /// Nothing is typed anywhere for them.
    #[test]
    fn whoever_only_asks_for_a_story_hears_it_at_once() {
        for words in [
            "tell me a story",
            "what does this mean?",
            "summarize this page",
        ] {
            let mut stage = writes_for_them([says([say(STORY)])]);
            let report = stage.play(words);
            assert_eq!(stage.requests(), 1, "{words}");
            assert_eq!(text(&report), STORY);
            assert_eq!(stage.inputs(), [""; 0]);
        }
    }

    /// The name of the document and a search are typed as well.
    #[test]
    fn a_few_letters_somewhere_else_are_not_the_story() {
        let first = says([types("Search", "lighthouse")]);
        let typed = says([types("Page", STORY), done("Done.")]);
        let mut stage = writes_for_them([first, says([say(STORY)]), typed]);
        stage.play(ORDERED);
        assert_eq!(stage.value("Page"), STORY);
    }

    /// It stood behind a step, and nobody gets to see such words.
    #[test]
    fn a_story_behind_a_step_is_not_lost_either() {
        let first = says([types("Search", "lighthouse"), say(STORY)]);
        let cannot = || says([say("I cannot type there.")]);
        let mut stage = writes_for_them([first, cannot(), cannot()]);
        let report = stage.play(ORDERED);
        assert!(text(&report).starts_with(STORY), "{report:?}");
    }

    /// "Write hello in the document and tell me about the lighthouse"
    #[test]
    fn what_was_to_be_told_is_told() {
        let first = says([types("Page", "Hello")]);
        let mut stage = writes_for_them([first, says([say(STORY)])]);
        let report = stage.play("write hello in the document and tell me about the lighthouse");
        assert_eq!(stage.requests(), 2);
        assert_eq!(text(&report), STORY);
        assert_eq!(stage.value("Page"), "Hello");
    }

    /// The first half may be there, and nobody writes it a second time.
    #[test]
    fn a_story_that_may_be_there_is_not_ordered_again() {
        let typed = says([types("Page", STORY)]);
        let mut stage = writes_for_them([typed, says([say("Nobody could see all of it arrive.")])]);
        stage.world.borrow_mut().reports = vec![Trouble::Unclear];
        stage.play(ORDERED);
        assert_eq!(stage.inputs().len(), 1);
        assert_eq!(stage.requests(), 2);
    }

    /// Each line break in it is a Return, and the rules look at what was ordered before they let one through.
    #[test]
    fn a_story_with_line_breaks_is_typed_whatever_the_words_of_the_order_were() {
        for ordered in [
            ORDERED,
            "make it longer",
            "write a letter to my landlord about the heating",
            "\u{90f}\u{915} \u{932}\u{902}\u{92c}\u{940} \u{915}\u{939}\u{93e}\u{928}\u{940} \u{932}\u{93f}\u{916}\u{94b}",
            "ek lambi kahani likho",
            "\u{b92}\u{bb0}\u{bc1} \u{ba8}\u{bc0}\u{ba3}\u{bcd}\u{b9f} \u{b95}\u{ba4}\u{bc8} \u{b8e}\u{bb4}\u{bc1}\u{ba4}\u{bc1}",
        ] {
            let mut stage = writes_for_them([
                says([types("Page", &PARTS[0]), types("Page", &PARTS[1])]),
                says([done("The story is in the document.")]),
            ]);
            let report = stage.play(ordered);
            assert_eq!(stage.value("Page"), PARTS[..2].concat(), "{ordered}");
            assert_eq!(text(&report), "The story is in the document.", "{ordered}");
            assert!(stage.person.questions.is_empty(), "{ordered}");
        }
    }

    /// As an AI sends it: one part or two in each reply.
    #[test]
    fn a_very_long_story_gets_into_the_document_part_by_part() {
        for in_one in [1, 2] {
            let mut stage = writes_for_them([]);
            let sent = Cell::new(0);
            stage.ai.otherwise = Some(Box::new(move |_| {
                let next = PARTS.iter().skip(sent.get()).take(in_one);
                let steps: Vec<_> = next.map(|part| types("Page", part)).collect();
                sent.set(sent.get() + steps.len());
                match steps.is_empty() {
                    true => says([done("The story is in the document.")]),
                    false => Says { steps, ..says([]) },
                }
            }));
            let report = stage.play(ORDERED);
            assert_eq!(text(&report), "The story is in the document.");
            assert_eq!(stage.value("Page"), PARTS.concat());
            for request in 1..stage.requests() {
                let told = stage.told_ai(request);
                assert!(!told.contains("nothing changed"), "{request}: {told}");
            }
            assert_eq!(stage.requests(), PARTS.len() / in_one + 1);
        }
    }
}
