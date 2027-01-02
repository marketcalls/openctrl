//! How long the AI thinks before it answers. Most of what people ask for takes a few presses, and there every second counts. But an AI
//! that thinks little stops early in a long task, forgets to check, and writes worse code.

use crate::ai::Thought;
use crate::spoken::plain_words;

/// A task that is not over after so many requests is no small one.
const LONG_TASK: u32 = 3;
/// Whoever says so much has not asked for a few presses.
const LONG_REQUEST: usize = 30;

/// Nobody does these without thinking.
const HARD: [&str; 14] = [
    "analyse",
    "analyze",
    "backtest",
    "compare",
    "comparison",
    "debug",
    "diagram",
    "draw",
    "explain",
    "investigate",
    "paint",
    "refactor",
    "research",
    "sketch",
];
/// Together with one of the things below. "Close the game" takes no thought, but "build a game" does.
const MAKES: [&str; 13] = [
    "add", "build", "change", "code", "create", "design", "develop", "fix", "generate", "improve",
    "make", "program", "write",
];
const MADE: [&str; 24] = [
    "algorithm",
    "app",
    "article",
    "bot",
    "code",
    "essay",
    "extension",
    "formula",
    "function",
    "game",
    "indicator",
    "macro",
    "page",
    "plan",
    "presentation",
    "program",
    "report",
    "script",
    "software",
    "strategy",
    "summary",
    "tool",
    "website",
    "webpage",
];
/// So close to each other. In "write Kim that the report is ready", nobody writes a report.
const NEAR: usize = 4;

/// `words` are what the person asked for, in English if that is known. `asked` counts the requests that went out before this one,
/// and `troubles` those that had to because something did not work.
pub(super) fn thought(words: &str, asked: u32, troubles: u32) -> Thought {
    if troubles >= 2 {
        return Thought::Much;
    }
    match troubles == 1 || asked >= LONG_TASK || is_hard(words) {
        true => Thought::More,
        false => Thought::Little,
    }
}

pub(super) fn is_hard(words: &str) -> bool {
    let words = plain_words(words);
    let is_in = |list: &[&str], word: &String| list.contains(&word.as_str());
    let makes = |(at, word): (usize, &String)| {
        let mut near = words[at + 1..].iter().take(NEAR);
        // Somebody hears about it, and it is there already.
        let what = near.by_ref().take_while(|word| *word != "that");
        is_in(&MAKES, word) && what.into_iter().any(|word| is_in(&MADE, word))
    };
    words.len() >= LONG_REQUEST
        || words.iter().any(|word| is_in(&HARD, word))
        || words.iter().enumerate().any(makes)
}

#[cfg(test)]
mod tests {
    use super::super::fake::{
        Effect, Says, button, done, field, fill, makes_no_sense, pane, press, says,
    };
    use super::super::stage::stage;
    use super::*;
    use Thought::{Little, More, Much};

    #[test]
    fn what_takes_a_few_presses_begins_at_once() {
        for words in [
            "open the mail",
            "Send Sam a message that I am late",
            "what is the weather in Oslo",
            "type the code 1234",
            "close the game",
            "open the plan for Sunday",
            "make the window bigger",
            "make a note: buy milk",
            "write Kim that the report is ready",
            "play the next song",
            "",
        ] {
            assert_eq!(thought(words, 0, 0), Little, "{words}");
        }
    }

    #[test]
    fn what_has_to_be_thought_through_gets_the_time_for_it() {
        let long = "take the first name of each row ".repeat(5);
        for words in [
            "write a snake game with two faces in it",
            "Build me a website for my bakery.",
            "make a small app that counts words",
            "compare the three offers",
            "Analyse the results of the last four quarters",
            "draw a heart",
            "explain how a heat pump works",
            "clear the chart, write a script for this rule and backtest it",
            "improve the code",
            "Create a plan for the move",
            &long,
        ] {
            assert_eq!(thought(words, 0, 0), More, "{words}");
        }
    }

    #[test]
    fn a_long_task_and_every_trouble_add_to_it() {
        for (words, asked, troubles, wanted) in [
            ("open the mail", 2, 0, Little),
            ("open the mail", 3, 0, More),
            ("open the mail", 80, 0, More),
            ("open the mail", 1, 1, More),
            ("open the mail", 2, 2, Much),
            ("draw a heart", 1, 1, More),
            ("draw a heart", 9, 5, Much),
        ] {
            assert_eq!(
                thought(words, asked, troubles),
                wanted,
                "{words} {asked} {troubles}"
            );
        }
    }

    #[test]
    fn what_the_person_decided_counts_every_time() {
        for wanted in [Little, Thought::Most] {
            let window = pane(1, "Notes", "Notes", vec![button("Save", Effect::Close)]);
            let replies = [
                says([press("Keep")]),
                says([press("Save")]),
                says([done("Saved")]),
            ];
            let mut stage = stage(vec![window], replies);
            stage.computer.thinks = Some(wanted);
            stage.play("draw a heart");
            let thoughts = stage.ai.thoughts.borrow();
            assert!(thoughts.len() > 1);
            assert!(thoughts.iter().all(|it| *it == wanted), "{thoughts:?}");
        }
    }

    #[test]
    fn who_gets_nowhere_thinks_longer_with_every_request() {
        let window = pane(1, "Notes", "Notes", vec![button("Save", Effect::Close)]);
        let replies = [
            says([press("Keep")]),
            says([fill("Title", "Milk")]),
            says([press("Save"), done("It is saved.")]),
        ];
        let mut stage = stage(vec![window], replies);
        stage.play("save this");
        assert_eq!(stage.ai.thoughts.borrow()[..3], [Little, More, Much]);
    }

    /// Also if the screen is different meanwhile, because an earlier step of the same reply worked.
    #[test]
    fn whatever_did_not_work_is_a_trouble() {
        let second = |reply: Says| {
            let light = || button("Light", Effect::Nothing);
            let list = pane(2, "Notes", "List", vec![light()]);
            let open = button("Open", Effect::Open(Box::new(list)));
            let window = pane(1, "Notes", "Notes", vec![open, light(), field("Title", "")]);
            let more = || says([done("Fine.")]);
            let mut stage = stage(vec![window], [reply, more(), more(), more()]);
            stage.play("open the list");
            let thoughts = stage.ai.thoughts.borrow();
            thoughts[1]
        };
        assert_eq!(second(says([press("Open")])), Little);
        for (reply, why) in [
            (says([press("Light")]), "nothing changed"),
            (says([press("Open"), press("Keep")]), "it failed"),
            (
                says([fill("Title", "Milk"), press("Light"), done("Fine.")]),
                "not done",
            ),
            (makes_no_sense([], "Step 1 is not known."), "of no use"),
        ] {
            assert_eq!(second(reply), More, "{why}");
        }
    }
}
