//! Texts that the person ordered, on their way from the AI into an app. Many an AI writes a story into its answer, and then asks
//! whether it may paste it. Whether that was the work is no question of its words: somebody ordered a text, and nothing like it was
//! typed.

use super::memory::{Key, control};
use super::step::the_same;
use crate::action::Action;
use crate::safety::typing::is_cut;
use crate::safety::{Wanted, is_for_messages, is_terminal, pastes};
use crate::screen::{Control, Look, Role, Target};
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
const ONLY_IN_THE_ANSWER: &str = "The person did not see this answer. They ordered a text in an app, and it is not there yet. Type \
    it there now, a long one in several steps, each part behind the one before, and ask nothing about it. If they only wanted to \
    hear it, answer with \"only to hear\", and if you cannot type it there, say just that. Do not write the text again for that, \
    because openctrl has kept it and shows it to them.";
const ONLY_AN_OUTLINE: &str = "The person did not see this answer. They ordered a presentation, and an outline in an answer is none. \
    Make it now with make_slides, and ask nothing about it: you decide how many slides, the look and what stands on each. If they only \
    wanted to hear this, answer with \"only to hear\", and if it cannot be made, say just that. Do not write the outline again for \
    that, because openctrl has kept it and shows it to them.";
const NOTHING_MADE: &str = "The person did not see this answer. They ordered a presentation, and none was made so far. Make it now with \
    make_slides, and ask nothing about it: you decide how many slides, the look and what stands on each. If you have made it in an app, \
    or if it cannot be made, say that in a few words.";
const MORE_TO_COME: &str = "The person did not see this answer. You announced more slides, and they have not come yet. Send them now with \
    make_slides and the same name, the last ones without more, and ask nothing in between. If no more are missing, say again that it is \
    done.";
const NOTHING_TYPED: &str = "The person did not see this answer. They ordered a text in an app, and openctrl has typed nothing of it \
    so far. Type it now, a long one in several steps, each part behind the one before, and decide yourself where and how. If it is \
    there already, or if you cannot type it, say that in a few words.";

#[derive(Default)]
pub(super) struct Drafts {
    /// Letters that went into fields and files, without what was only looked for.
    typed: usize,
    /// Some of them went to a place for long texts or to somebody, or nobody knows how many there were.
    is_written: bool,
    /// The longest text that stood only in an answer, and how much was typed before it.
    left: Option<(String, usize)>,
    /// The answer that the person did not see, and how many of them there were.
    held: String,
    told: u32,
    /// The AI has announced more slides than are there.
    waits_for_more: bool,
    /// It has heard why no slides could be written, so it is believed if it says that.
    could_not: bool,
}

impl Drafts {
    /// Also if nobody saw all of it arrive. Typed once more, half of it would stand there twice.
    pub(super) fn has_done(&mut self, action: &Action, target: &Target) {
        let control = target.control.as_ref();
        match action {
            Action::Type(_, text)
            | Action::SetValue(_, text)
            | Action::Replace { new: text, .. }
                if !control.is_some_and(holds_no_text) =>
            {
                self.typed += letters(text);
                // A chat often has a field with one line.
                self.is_written |= control.is_none_or(|it| it.role != Role::TextField)
                    || is_for_messages(&target.app, target.window.as_ref());
            }
            Action::Key(_, keys) if !(keys.main || keys.alt || keys.other) => {
                self.typed += usize::from(letters(&keys.key) == 1);
            }
            Action::Draw(..) => self.is_written = true,
            _ if pastes(action, target) => self.is_written = true,
            _ => {}
        }
    }

    /// A program or a page that openctrl wrote is no answer either, and neither is a message that went out.
    pub(super) fn is_there(&mut self) {
        self.is_written = true;
    }

    /// Slides were written, and the AI has said whether more will come. Each time it may be told anew that it is not done.
    pub(super) fn has_slides(&mut self, more: bool) {
        self.is_there();
        (self.waits_for_more, self.could_not, self.told) = (more, false, 0);
    }

    pub(super) fn has_no_slides(&mut self) {
        self.could_not = true;
    }

    pub(super) fn waits_for_more(&self) -> bool {
        self.waits_for_more
    }

    /// Whether nothing like an ordered text was typed yet, for an answer that may hold it.
    pub(super) fn is_missing(&self, answer: &str) -> bool {
        self.waits_for_more || !self.is_written && self.typed * 2 < letters(answer).max(1)
    }

    /// What the AI has to hear if its answer is no end, because the text that was ordered is not in the app. `is_open` if it asks or
    /// offers something: whoever says plainly that it cannot be typed, or gives the same answer again, is believed.
    pub(super) fn holds_back(
        &mut self,
        answer: &str,
        is_open: bool,
        wanted: Wanted,
    ) -> Option<&'static str> {
        if self.could_not && !is_open {
            return None;
        }
        let holds_it = self.keeps(answer);
        let is_missing = holds_it || self.has_typed_nothing();
        let is_new = self.told == 0 || holds_it && !is_nearly(answer, &self.held);
        if !is_missing || self.told == MOST || !(is_new || is_open) {
            return None;
        }
        self.told += 1;
        self.held = answer.into();
        Some(match holds_it {
            _ if self.waits_for_more => MORE_TO_COME,
            true if wanted == Wanted::Slides => ONLY_AN_OUTLINE,
            false if wanted == Wanted::Slides => NOTHING_MADE,
            true => ONLY_IN_THE_ANSWER,
            false => NOTHING_TYPED,
        })
    }

    /// Whether a question about this text stays with the AI, as often as an answer without it.
    pub(super) fn holds_a_question_back(&mut self) -> bool {
        let holds = self.has_typed_nothing() && self.told < MOST;
        self.told += u32::from(holds);
        holds
    }

    /// Another text was ordered meanwhile. What was typed until now says nothing about that one.
    pub(super) fn begin_anew(&mut self) {
        let left = self.take("").map(|text| (text, 0));
        *self = Drafts {
            left,
            ..Drafts::default()
        };
    }

    /// Whether the AI has heard it often enough, and has still typed nothing.
    pub(super) fn has_given_up(&self) -> bool {
        self.told == MOST && self.has_typed_nothing()
    }

    /// Nothing of it is there, or the AI has said that the rest is still to come.
    pub(super) fn has_typed_nothing(&self) -> bool {
        self.waits_for_more || !self.is_written && self.typed == 0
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

    pub(super) fn has_kept_one(&self) -> bool {
        self.left.is_some()
    }

    /// The text that got nowhere, for an answer without it.
    pub(super) fn take(&mut self, answer: &str) -> Option<String> {
        let (text, before) = self.left.take()?;
        let is_there = self.is_written || (self.typed - before) * 2 >= letters(&text);
        let is_in_the_answer = letters(answer) * 2 >= letters(&text);
        (!is_there && !is_in_the_answer).then_some(text)
    }
}

/// A field that only finds something, or that is set and not written in. What goes there is never the text that was ordered.
fn holds_no_text(control: &Control) -> bool {
    let words = plain_words(&control.name);
    let has = |list: &[&str]| words.iter().any(|it| list.contains(&it.as_str()));
    match control.role {
        Role::TextField => has(&["search", "find", "filter", "address", "url"]),
        Role::TextArea => has(&["search"]),
        Role::PasswordField | Role::Slider | Role::PopUpButton => true,
        Role::CheckBox | Role::RadioButton | Role::Switch => true,
        _ => false,
    }
}

/// Whether an answer is the other one once more. A long one never comes with exactly the same words.
fn is_nearly(answer: &str, other: &str) -> bool {
    const BEGINS: usize = 8;
    let (one, two) = (plain_words(answer), plain_words(other));
    let begins = one.iter().take(BEGINS).eq(two.iter().take(BEGINS));
    begins && one.len().abs_diff(two.len()) * 5 <= two.len()
}

/// Whether this is only the sign for openctrl that they wanted to hear the text.
pub(super) fn is_only_to_hear(answer: &str) -> bool {
    const MOST_WORDS: usize = 6;
    let words = plain_words(answer);
    words.len() <= MOST_WORDS && words.iter().any(|it| it == "hear")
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

/// Return sends off a form, a message or a command. In a document it does nothing of that.
pub(super) fn only_breaks_a_line(action: &Action, look: &Look) -> bool {
    let Action::Key(id, keys) = action else {
        return false;
    };
    let is_return = keys.key == "return" && !(keys.main || keys.alt || keys.other);
    is_return
        && control(look, *id).is_some_and(|it| it.role == Role::TextArea)
        && !is_terminal(&look.front.id)
        && !is_for_messages(&look.front, look.window.as_ref())
}

fn letters(text: &str) -> usize {
    text.chars().count()
}

/// Whether it is long enough to be a text, and not only something about the work.
pub(super) fn is_text(answer: &str) -> bool {
    let lines = answer.lines().filter(|line| !line.trim().is_empty());
    plain_words(answer).len() >= WORDS || lines.count() >= LINES
}

#[cfg(test)]
mod tests {
    use super::super::earlier::{Earlier, End, Words};
    use super::super::fake::*;
    use super::super::memory::Rest;
    use super::super::stage::{Stage, stage};
    use super::super::{Outcome, Report};
    use crate::Wish;
    use crate::action::{Action, Keys};
    use crate::ai::Step;
    use crate::safety::{Rules, Told};
    use crate::screen::{Role, Trouble, WindowId};
    use std::cell::Cell;
    use std::sync::LazyLock;
    use std::time::Duration;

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
        // Whoever gives the same answer again was told to do so, if it was only to be heard.
        let mut stage = writes_for_them([]);
        stage.ai.otherwise = Some(Box::new(|_| says([say(STORY)])));
        let report = stage.play(ORDERED);
        assert_eq!(stage.requests(), 2);
        assert_eq!(text(&report), STORY);

        // But not with a question.
        let asks = format!("{STORY}\n\nShall I paste it?");
        let mut stage = writes_for_them([]);
        stage.ai.otherwise = Some(Box::new(move |_| says([say(&asks)])));
        let report = stage.play(ORDERED);
        assert_eq!(stage.requests(), 3);
        assert!(text(&report).starts_with(STORY), "{report:?}");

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
        assert!(stage.requests() <= 7, "{}", stage.requests());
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
            "make up a story and tell it to me",
            "write a poem and read it to me",
            "लंबी कहानी सुनाओ",
            "ek lambi kahani sunao",
            "நீளமா ஒரு கதை சொல்லு",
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

    /// What the person works in meanwhile, behind the document.
    fn beside_a_letter() -> Stage {
        let things = vec![field("Message", "Dear Kim")];
        let stage = writes_for_them([]);
        let letter = pane(3, "Letters", "To Kim", things);
        stage.world.borrow_mut().panes.insert(0, letter);
        stage
    }

    /// Types what is missing behind what is there, up to the end of a part, as an AI does that read the end first.
    fn writes_on(stage: &mut Stage, in_one: usize) {
        static WHOLE: LazyLock<String> = LazyLock::new(|| PARTS.concat());
        let world = stage.world.clone();
        stage.ai.otherwise = Some(Box::new(move |_| {
            let there = {
                let world = world.borrow();
                let things = world.panes.iter().flat_map(|it| &it.things);
                let mut pages = things.filter(|it| it.control.name == "Page");
                pages.next().unwrap().control.value.clone().unwrap()
            };
            assert!(WHOLE.starts_with(&there), "twice, or not in order");
            let (mut steps, mut at, mut end) = (Vec::new(), there.len(), 0);
            for part in PARTS.iter() {
                end += part.len();
                if at < end && steps.len() < in_one {
                    steps.push(types("Page", &WHOLE[at..end]));
                    at = end;
                }
            }
            match steps.is_empty() {
                true => says([done("The story is in the document.")]),
                false => Says { steps, ..says([]) },
            }
        }));
    }

    /// Wherever they click just then: no part lands in their window, and none stands in the document twice.
    #[test]
    fn a_click_elsewhere_between_two_parts_spoils_no_long_story() {
        for moment in [
            Moment::Think,
            Moment::Find,
            Moment::Judge,
            Moment::Act,
            Moment::Typing,
            Moment::Settle,
            Moment::Look,
        ] {
            for (in_one, before) in [(1, 1), (1, 4), (3, 0), (3, 1), (3, 2)] {
                // What is in front at the first look is where the task begins.
                let before = before + u32::from(moment == Moment::Look);
                let what = format!("{moment:?} {in_one} {before}");
                let mut stage = beside_a_letter();
                writes_on(&mut stage, in_one);
                let letter = stage.world.borrow().panes[0].clone();
                stage.after(before, moment, |w| w.person_goes_to(letter));
                let report = stage.play(ORDERED);
                let ended = Outcome::Done("The story is in the document.".into());
                assert_eq!(report.outcome, ended, "{what}");
                assert!(stage.value("Page") == PARTS.concat(), "{what}");
                assert_eq!(stage.value("Message"), "Dear Kim", "{what}");
            }
        }
    }

    /// The caret may stand in the middle of the story then, and the next part would go there.
    #[test]
    fn a_click_into_the_document_lets_the_ai_look_before_the_next_part() {
        let parts = says([types("Page", &PARTS[0]), types("Page", &PARTS[1])]);
        let mut stage = writes_for_them([parts, says([say("You are in it.")])]);
        stage.after(1, Moment::Find, |w| w.person_clicks(WindowId(2)));
        stage.play(ORDERED);
        assert!(stage.value("Page") == PARTS[0]);
        let told = stage.told_ai(1);
        assert!(told.contains("clicked or typed in this window"), "{told}");
        assert!(told.contains("put the caret at its end first"), "{told}");
    }

    /// Nothing was typed, so none of these is the end, in whatever words an AI says it. The person sees none of them.
    #[test]
    fn nothing_ends_the_task_while_nothing_was_typed() {
        for ending in [
            "Your story is ready. Where should I put it?",
            "Your story is ready. How would you like to proceed?",
            "Which document should it go into?",
            "Once you confirm, I will type it into the document.",
            "I will add it as soon as you give me the go-ahead.",
            "Just say the word.",
            "Please review it before I add it to the document.",
            "Does that sound good?",
            "The story is in the document.",
            "कहानी तैयार है। इसे कहाँ लिखूँ?",
            "अगर आप चाहें तो मैं इसे दस्तावेज़ में लिख सकता हूँ।",
            "கதை தயார். நீங்க சொன்னா டாக்குமெண்ட்ல எழுதறேன்.",
        ] {
            let firsts: [fn(&str) -> Says; 3] = [
                |ending| says([done(ending)]),
                |ending| says([say(ending)]),
                |ending| says([types("Search", "lighthouse"), done(ending)]),
            ];
            for first in firsts {
                let typed = says([types("Page", STORY), done("It is done.")]);
                let mut stage = writes_for_them([first(ending), typed]);
                let report = stage.play(ORDERED);
                assert_eq!(stage.value("Page"), STORY, "{ending}");
                assert_eq!(text(&report), "It is done.", "{ending}");
                assert_eq!(stage.requests(), 2, "{ending}");
                assert!(stage.person.questions.is_empty(), "{ending}");
            }
        }
    }

    /// The same with its step for asking, whose words openctrl may not know. Nobody has to know how a made-up text goes on.
    #[test]
    fn no_question_about_a_story_gets_through_while_nothing_was_typed() {
        let questions: [(&str, &[&str]); 15] = [
            ("Which season?", &["Winter", "Summer"]),
            ("Which point of view?", &["First person", "Third person"]),
            ("How many parts?", &[]),
            ("How many words should it have?", &["1,000", "5,000"]),
            ("Who should it be for?", &["Children", "Adults"]),
            ("How old is the keeper?", &[]),
            ("What is the keeper called?", &[]),
            ("When does it take place?", &["Today", "1900"]),
            ("Where is the lighthouse?", &["Scotland", "Norway"]),
            ("Which ending?", &["Happy", "Sad"]),
            ("Pick one:", &["The last lamp", "A letter from the sea"]),
            (
                "Soll ich es ins Dokument schreiben?",
                &["Ins Dokument", "Nur hier"],
            ),
            ("¿Para quién es?", &["Niños", "Adultos"]),
            ("कहानी किसके लिए है?", &["बच्चे", "बड़े"]),
            ("கதை யாருக்கு?", &["குழந்தைகள்", "பெரியவர்கள்"]),
        ];
        for (question, choices) in questions {
            let firsts = [
                says([ask(question, choices)]),
                says([say(question)]),
                says([done(question)]),
            ];
            for first in firsts {
                let typed = says([types("Page", STORY), done("It is done.")]);
                let mut stage = writes_for_them([first, typed]);
                let report = stage.play(ORDERED);
                assert_eq!(stage.value("Page"), STORY, "{question}");
                assert_eq!(text(&report), "It is done.", "{question}");
                assert!(stage.person.questions.is_empty(), "{question}");
            }
        }
    }

    #[test]
    fn a_question_about_a_story_that_only_they_can_answer_gets_through() {
        const SENDS: &str = "write a story about a lighthouse in the document and send it to Sam";
        let questions: [(&str, &str, &[&str]); 3] = [
            (ORDERED, "Please sign in first.", &["Done"]),
            (ORDERED, "Which code was sent to your phone?", &[]),
            (SENDS, "Which Sam?", &["Sam Weber", "Sam Stone"]),
        ];
        for (request, question, choices) in questions {
            let typed = says([types("Page", STORY), done("It is done.")]);
            let mut stage = writes_for_them([says([ask(question, choices)]), typed]);
            stage.play(request);
            assert_eq!(stage.person.questions, [question]);
        }
        // An AI that asks for the third time may have a reason that openctrl does not see.
        let asks = || says([ask("Who should it be for?", &["Children", "Adults"])]);
        let typed = says([types("Page", STORY), done("It is done.")]);
        let mut stage = writes_for_them([asks(), asks(), asks(), typed]);
        stage.play(ORDERED);
        assert_eq!(stage.person.questions, ["Who should it be for?"]);
    }

    /// What was typed before belongs to the first text, and says nothing about the second one.
    #[test]
    fn a_second_text_that_is_ordered_meanwhile_goes_into_the_app_as_well() {
        const POEM: &str = "The lamp is out,\nthe sea is wide,\nand nobody\nis at my side.";
        let asks = || says([say("Shall I paste it?")]);
        let first = says([types("Page", STORY), done("It is there.")]);
        let typed = says([types("Page", POEM), done("Both are there.")]);
        let told = says([say(&format!("{POEM}\nShall I paste it?"))]);
        let mut stage = writes_for_them([first, told, asks(), typed]);
        // After the part was typed, and before its "done".
        let added = vec!["now also write a poem below it in the document".into()];
        stage.person.adds = [vec![], vec![], added].into();
        let report = stage.play(ORDERED);
        assert_eq!(text(&report), "Both are there.");
        assert_eq!(stage.value("Page"), format!("{STORY}{POEM}"));
        assert!(stage.person.questions.is_empty());
    }

    #[test]
    fn what_only_the_person_knows_ends_it_at_once_although_nothing_was_typed() {
        for ending in [
            "There are two people called Sam. Which one is the letter for?",
            "Please sign in first.",
        ] {
            let mut stage = writes_for_them([says([say(ending)])]);
            let report = stage.play("write a letter to Sam");
            assert_eq!(text(&report), ending);
            assert_eq!(stage.requests(), 1);
        }
    }

    /// The words are for openctrl, which has kept the story.
    #[test]
    fn a_story_that_was_only_to_be_heard_is_not_written_a_second_time() {
        for last in [done("Only to hear."), say("only to hear")] {
            let mut stage = writes_for_them([says([say(STORY)]), says([last])]);
            let report = stage.play("create a story for the children");
            assert_eq!(text(&report), STORY);
            assert_eq!(stage.requests(), 2);
            assert_eq!(stage.inputs(), [""; 0]);
        }
    }

    /// Each time, something new is there.
    #[test]
    fn an_ai_that_asks_after_every_part_still_writes_all_of_them() {
        for asks in [
            "I have written the first part. Would you like me to continue?",
            "That was the next part. Where should I write the rest?",
            "This part is there. How would you like to proceed?",
            "The first part is done. Do you want the next one?",
            "I stopped here. Tell me to go on.",
            "Say \"continue\" for the next part.",
            "पहला भाग लिख दिया। आगे लिखूँ या यहीं रोक दूँ?",
        ] {
            let part = |at: usize| says([types("Page", &PARTS[at]), done(asks)]);
            let last = says([types("Page", &PARTS[3]), done("All of it is there.")]);
            let mut stage = writes_for_them([part(0), part(1), part(2), last]);
            let report = stage.play(ORDERED);
            assert_eq!(text(&report), "All of it is there.", "{asks}");
            assert_eq!(stage.value("Page"), PARTS[..4].concat());
        }
    }

    /// A message is often a field with one line, and nobody is to write something else into it after that.
    #[test]
    fn a_message_that_went_out_is_the_text_that_was_ordered() {
        const CALENDAR: &str =
            "Ten o'clock: the dentist\nNoon: lunch with Kim\nFour o'clock: the train";
        let sends = || says([fill("Message", "I am late"), press("Send")]);
        for request in [
            "send Sam a message that I am late, and tell me what is in my calendar today",
            "write to Sam that I am late and send it, and tell me what is in my calendar today",
        ] {
            let mut stage = stage(vec![chat()], [sends(), says([say(CALENDAR)])]);
            stage.person.wants_no_questions = true;
            let report = stage.play(request);
            assert_eq!(stage.sent(), ["I am late"], "{request}");
            assert_eq!(stage.requests(), 2, "{request}");
            assert_eq!(text(&report), CALENDAR, "{request}");
        }
        // What was said on the way is no draft either.
        let comment = "I am late is what I have written to Sam, as you wanted, and now I look into the calendar, where the \
                       things of today stand one below the other.";
        let first = says([fill("Message", "I am late"), press("Send"), say(comment)]);
        let mut stage = stage(vec![chat()], [first, says([done("Sent.")])]);
        stage.person.wants_no_questions = true;
        let report = stage.play("write to Sam that I am late and send it");
        assert!(text(&report).ends_with("Sent."), "{report:?}");
        assert_eq!(stage.requests(), 2);
    }

    /// "Make it longer" is about the text from before, and that can stand in the bar only.
    #[test]
    fn a_text_that_stood_only_in_the_bar_is_changed_there() {
        let longer = format!("{STORY} And then it became light.");
        let play = |request: &str, before: Vec<Earlier>, replies: [Says; 2]| {
            let mut stage = writes_for_them(replies);
            let told = Told {
                words: Some(request.into()),
                ..Told::default()
            };
            stage.world.borrow_mut().words = request.into();
            let rest = Rest::new(told).after(before);
            let report = stage.with(|worker| worker.go_on(rest));
            (stage, report)
        };
        let earlier = |words: &str, end: End| Earlier {
            wish: Wish {
                words: words.into(),
                ..Wish::default()
            },
            end,
            ago: Duration::from_secs(20),
        };
        let heard = || earlier("tell me a story", End::Answered(STORY.into()));
        let typed = || {
            let mut words = Words::from("It is in the document.");
            words.did = vec!["Typing in Page".into()];
            earlier(ORDERED, End::Done(words))
        };
        let time = || earlier("what time is it", End::Answered("It is five.".into()));
        let joke = || earlier("tell me a joke", End::Answered("Knock, knock.".into()));
        for request in ["make it longer", "make it simpler", "continue the story"] {
            for before in [
                vec![heard()],
                vec![typed(), heard()],
                vec![heard(), time()],
                vec![joke()],
            ] {
                let replies = [says([say(&longer)]), says([done("Once more.")])];
                let (stage, report) = play(request, before, replies);
                assert_eq!(text(&report), longer, "{request}");
                assert_eq!(stage.inputs(), [""; 0], "{request}");
            }
            for before in [
                vec![typed()],
                vec![heard(), typed()],
                vec![typed(), time()],
                vec![time()],
            ] {
                let replies = [
                    says([say(&longer)]),
                    says([types("Page", STORY), done("It is there.")]),
                ];
                let (stage, report) = play(request, before, replies);
                assert_eq!(text(&report), "It is there.", "{request}");
                assert_eq!(stage.value("Page"), STORY, "{request}");
            }
        }
        // Whoever liked it says where it belongs.
        let replies = [
            says([done("Your story is ready. Shall I paste it?")]),
            says([types("Page", STORY), done("It is there.")]),
        ];
        let (stage, report) = play("put it into the document", vec![heard()], replies);
        assert_eq!(text(&report), "It is there.");
        assert_eq!(stage.value("Page"), STORY);
    }

    /// A small model pressed Return between its parts. It was sent back after each "done", and wrote a new part each time.
    #[test]
    fn return_between_two_parts_is_no_reason_to_write_on_after_the_end() {
        let press = |name: &str| {
            let keys = Keys {
                key: name.into(),
                main: name == "end",
                ..Keys::default()
            };
            on("Page", move |id| Action::Key(id, keys.clone()))
        };
        for is_long in [false, true] {
            let more = says([
                press("end"),
                press("return"),
                types("Page", "The lamp was lit by the time the sun had gone."),
                press("return"),
                press("return"),
                types("Page", "Far below, the tide was turning."),
                done("The story is longer now."),
            ]);
            let mut stage = writes_for_them([more]);
            if is_long {
                let mut world = stage.world.borrow_mut();
                let page = world.panes[0].things.iter_mut();
                let page = page.map(|it| &mut it.control).find(|it| it.name == "Page");
                page.expect("it is there").value = Some(PARTS.concat());
            }
            let report = stage.play("make it longer");
            assert_eq!(text(&report), "The story is longer now.", "{is_long}");
            assert_eq!(stage.requests(), 1, "{is_long}");
        }
        // In a chat it sends, and then a message that is still there may not have gone out.
        let keys = || Keys {
            key: "return".into(),
            ..Keys::default()
        };
        let sends = on("Message", move |id| Action::Key(id, keys()));
        let replies = [
            says([fill("Message", "I am late"), sends, done("Sent.")]),
            says([done("It is still there.")]),
            says([done("It is still there.")]),
        ];
        let mut panes = vec![chat()];
        panes[0].things[0].control.role = Role::TextArea;
        panes[0].things[1] = button("Send", Effect::Nothing);
        let mut stage = stage(panes, replies);
        stage.world.borrow_mut().rules = Some(Rules::default());
        stage.person.wants_no_questions = true;
        let report = stage.play("send Sam a message that I am late");
        assert!(stage.told_ai(1).contains("the form is still there"));
        assert!(
            text(&report).starts_with("It is still there."),
            "{report:?}"
        );
    }
}
