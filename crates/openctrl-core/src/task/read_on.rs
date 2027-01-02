//! Goes on in a long text that was read, or shows only the places in it that matter. The text is already here and already masked, so
//! nothing on the screen is touched, and nobody has to scroll.

use super::page;
use super::run::Run;

/// A text that did not fit into one reply.
#[derive(Clone, Debug)]
pub(super) struct LongText {
    /// Masked.
    parts: Vec<String>,
    /// How many the AI has got.
    given: usize,
    /// Whether the end of it is there.
    is_whole: bool,
}

/// Lines around a place, so that nobody has to guess what a number is about.
const AROUND: usize = 2;
const COLUMN: &str = " | ";

impl LongText {
    /// Nothing if all of it fits. `masked` is the whole text.
    pub fn new(masked: &str, is_whole: bool) -> Option<LongText> {
        let parts = parts(masked, page::READ);
        (parts.len() > 1).then_some(LongText {
            parts,
            given: 0,
            is_whole,
        })
    }

    /// The next part, with what the AI has to know about it.
    pub fn next(&mut self) -> Option<(String, String)> {
        let part = self.parts.get(self.given)?.clone();
        self.given += 1;
        let (number, all) = (self.given, self.parts.len());
        let left = match (number < all, self.is_whole) {
            (true, _) => GO_ON,
            (false, true) => "This is the end of it.",
            (false, false) => NOT_THE_END,
        };
        let part = match self.columns(self.given - 1) {
            Some(columns) => format!("{columns}\n{part}"),
            None => part,
        };
        Some((part, format!("This is part {number} of {all}. {left}")))
    }

    /// A part can begin in the middle of a table, and then nobody knows what its numbers mean.
    fn columns(&self, part: usize) -> Option<&str> {
        let is_row = |line: &&str| line.contains(COLUMN);
        self.parts[part].lines().next().filter(is_row)?;
        let before = self.parts[..part].iter().rev();
        let lines = before.flat_map(|part| part.lines().rev());
        lines.take_while(is_row).last()
    }

    /// The lines with these words, and those around them. If they stand nowhere together, the lines with each of them.
    pub fn about(&self, words: &str) -> Option<(String, String)> {
        let lines: Vec<&str> = self.parts.iter().flat_map(|part| part.lines()).collect();
        let small: Vec<String> = lines.iter().map(|line| plain(line)).collect();
        let wanted = plain(words);
        let with = |has: &dyn Fn(&str) -> bool| -> Vec<usize> {
            (0..small.len()).filter(|&it| has(&small[it])).collect()
        };
        let mut places = with(&|line| line.contains(&wanted));
        if places.is_empty() {
            places = with(&|line| wanted.split(' ').all(|word| line.contains(word)));
        }
        let mut shown = String::new();
        let mut told = 0;
        let mut until = 0;
        for &place in &places {
            let end = (place + AROUND + 1).min(lines.len());
            let start = place.saturating_sub(AROUND).max(until);
            let gap = if start > until { "\u{2026}\n" } else { "" };
            let new = lines[start.min(end)..end].join("\n");
            if told > 0 && shown.chars().count() + new.chars().count() > page::READ {
                break;
            }
            shown += &format!("{gap}{new}\n");
            until = end;
            told += 1;
        }
        let all = places.len();
        let about = match all - told {
            0 => format!("These are all the places with these words: {all}."),
            left => {
                format!("{left} more places are left out. Use words that are in fewer of them.")
            }
        };
        let end = if self.is_whole {
            ""
        } else {
            " The end of the text could not be read."
        };
        (all > 0).then(|| (shown.trim_end().to_owned(), format!("{about}{end}")))
    }
}

fn plain(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

/// Cut between two lines, or between two words of a very long one.
fn parts(text: &str, most: usize) -> Vec<String> {
    let mut parts = Vec::new();
    let mut left = text;
    while let Some((end, _)) = left.char_indices().nth(most) {
        let cut = left[..end].rfind('\n').or_else(|| left[..end].rfind(' '));
        let cut = cut.filter(|it| *it > 0).unwrap_or(end);
        parts.push(left[..cut].to_owned());
        left = left[cut..].trim_start_matches(['\n', ' ']);
    }
    parts.push(left.to_owned());
    parts
}

impl Run<'_, '_> {
    /// Of a masked text that does not fit into one reply, with what the AI has to know about it. Nothing if all of it fits.
    pub(super) fn first_part(&mut self, masked: &str, is_whole: bool) -> Option<(String, String)> {
        self.memory.long_text = LongText::new(masked, is_whole);
        self.memory.long_text.as_mut()?.next()
    }

    /// The next part of the text that was read last, or what it says about these words.
    pub(super) fn read_on(&mut self, about: Option<&str>) {
        let memory = &mut self.memory;
        let Some(text) = &mut memory.long_text else {
            return self.note(NOTHING_READ.into());
        };
        let found = match about {
            Some(words) => text.about(words).ok_or(NOWHERE),
            None => text.next().ok_or(NO_MORE),
        };
        match found {
            Ok((text, about)) => {
                let text = page::lines(&text, usize::MAX);
                memory.learned = true;
                self.note(format!(
                    "Reading on: done. This is the text:\n{text}\n{about}"
                ));
            }
            Err(why) => self.note(why.into()),
        }
    }
}

const GO_ON: &str = "read_on gives you the next one, and with about only the places with certain words. Give no total, and do not \
    say that something is missing in it, before you have all.";
const NOT_THE_END: &str =
    "It goes on after that, but openctrl could not read more of it. Say so, and give no total.";
const NOTHING_READ: &str = "Reading on: there is no text to go on with. Only a long text that read_text has begun can be read on.";
const NO_MORE: &str = "Reading on: you have all parts of it.";
const NOWHERE: &str = "Reading on: these words are nowhere in the text. Try other words, also in the language of the text.";

#[cfg(test)]
mod tests {
    use super::super::Outcome;
    use super::super::fake::*;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::action::Action;
    use crate::ai::Step;

    fn next() -> Cue {
        step(Step::ReadOn(None))
    }

    fn about(words: &str) -> Cue {
        step(Step::ReadOn(Some(words.into())))
    }

    /// 400 lines with 100 letters each, so two parts.
    fn report() -> String {
        let line = |at: usize| match at {
            7 => "Order book: 310 crore at the end of the quarter".into(),
            300 => "The margin will rise to 18 percent next year, says Kim".into(),
            301 => "Card 4111 1111 1111 1111 pays for the lunch".into(),
            350 => "Nobody expects the MARGIN to stay as it is".into(),
            _ => format!("Line {at} {}", "word ".repeat(18)),
        };
        (0..400).map(line).collect::<Vec<_>>().join("\n")
    }

    fn reads<const N: usize>(text: &str, replies: [Says; N]) -> Stage {
        let things = vec![field("Report", text), button("Print", Effect::Nothing)];
        stage(vec![pane(2, "Reader", "Quarter", things)], replies)
    }

    fn read() -> Says {
        says([on("Report", Action::ReadText)])
    }

    #[track_caller]
    fn has(told: &str, part: &str) {
        assert!(told.contains(part), "{part:?} is missing in {told}");
    }

    #[test]
    fn a_long_report_comes_in_parts_and_nobody_scrolls() {
        let replies = [
            read(),
            says([next()]),
            says([next()]),
            says([done("It got better.")]),
        ];
        let mut stage = reads(&report(), replies);
        stage.play("how was their quarter?");
        let told = [1, 2, 3].map(|it| stage.told_ai(it));
        has(&told[0], "| Order book: 310 crore");
        has(
            &told[0],
            "This is part 1 of 2. read_on gives you the next one",
        );
        assert!(!told[0].contains("| The margin will rise"));
        has(&told[1], "| The margin will rise to 18 percent");
        has(&told[1], "This is part 2 of 2. This is the end of it.");
        has(&told[2], "you have all parts of it");
        for told in &told {
            assert!(!told.contains("4111 1111"), "{told}");
        }
        assert!(stage.inputs().is_empty());
    }

    #[test]
    fn only_the_places_that_matter_are_read() {
        let replies = [
            read(),
            says([about(" margin ")]),
            says([done("18 percent.")]),
        ];
        let mut stage = reads(&report(), replies);
        stage.play("what do they say about the margin?");
        let told = stage.told_ai(2);
        has(
            &told,
            "| The margin will rise to 18 percent next year, says Kim",
        );
        has(&told, "| Nobody expects the MARGIN");
        has(&told, "| Line 298 ");
        has(&told, "| Line 302 ");
        has(&told, "\n| \u{2026}\n| Line 348 ");
        has(&told, "These are all the places with these words: 2.");
        assert!(!told.contains("| Line 303 ") && !told.contains("| Line 297 "));
        assert!(!told.contains("4111 1111"), "{told}");
    }

    #[test]
    fn several_parts_can_be_asked_for_at_once_and_nothing_is_done_before_they_are_read() {
        let replies = [
            read(),
            says([next(), about("margin"), press("Print")]),
            says([done("Read.")]),
        ];
        let mut stage = reads(&report(), replies);
        stage.play("read it and print it if the margin rises");
        let told = stage.told_ai(2);
        has(&told, "This is part 2 of 2.");
        has(&told, "all the places with these words: 2.");
        has(&told, "Nothing after that step was carried out.");
        assert!(stage.inputs().is_empty());
    }

    #[test]
    fn whoever_has_read_nothing_or_asks_for_something_else_is_told_so() {
        let replies = [
            says([next()]),
            read(),
            says([about("dividend")]),
            says([done("Nothing.")]),
        ];
        let mut stage = reads(&report(), replies);
        stage.play("what about the dividend?");
        has(&stage.told_ai(1), "there is no text to go on with");
        has(&stage.told_ai(3), "these words are nowhere in the text");
        // A short text has no parts.
        let mut short = reads(
            "Two lines\nand no more",
            [read(), says([next()]), says([done("Read.")])],
        );
        short.play("read it");
        assert!(!short.told_ai(1).contains("part 1"));
        has(&short.told_ai(2), "there is no text to go on with");
    }

    #[test]
    fn an_ai_that_only_reads_on_comes_to_an_end() {
        let mut stage = reads(&report(), [read()]);
        stage.ai.otherwise = Some(Box::new(|_| says([next()])));
        let report = stage.play("read it");
        assert!(
            matches!(report.outcome, Outcome::Stuck(_)),
            "{:?}",
            report.outcome
        );
        assert!(stage.requests() < 11, "{}", stage.requests());
    }

    #[test]
    fn a_text_without_its_end_says_so_at_its_end_only() {
        let text = format!("{}\n\u{2026}\u{2026}", report());
        let mut stage = reads(&text, [read(), says([next()]), says([done("Read.")])]);
        stage.play("read it");
        assert!(
            !stage
                .told_ai(1)
                .contains("openctrl could not read more of it")
        );
        has(&stage.told_ai(2), "openctrl could not read more of it");
        assert!(!stage.told_ai(2).contains("| \u{2026}\u{2026}"));
    }

    /// What is known as private only later was in the text all along.
    #[test]
    fn a_word_that_becomes_private_later_is_hidden_in_the_next_part() {
        let text = report().replace("says Kim", "says moonshine42");
        let replies = [read(), says([about("next year")]), says([done("Read.")])];
        let mut stage = reads(&text, replies);
        let later = vec!["my password is moonshine42".into()];
        stage.person.adds = [vec![], vec![], vec![], later].into();
        stage.play("read it");
        assert!(stage.told_ai(1).contains("part 1 of 2"));
        let told = stage.told_ai(2);
        has(&told, "18 percent next year, says");
        assert!(!told.contains("says moonshine42"), "{told}");
    }

    #[test]
    fn a_part_that_begins_in_a_table_names_its_columns() {
        let rows = (0..900).map(|at| format!("Shop {at} | {at}.00 | Paid"));
        let table: Vec<_> = ["About us".to_owned(), "Name | Amount | State".into()]
            .into_iter()
            .chain(rows)
            .collect();
        let mut long = LongText::new(&table.join("\n"), true).unwrap();
        let (first, _) = long.next().unwrap();
        assert!(first.starts_with("About us\nName | Amount"));
        let (second, _) = long.next().unwrap();
        assert!(
            second.starts_with("Name | Amount | State\nShop "),
            "{}",
            &second[..80]
        );
        // Another part does not.
        let words = format!("Name | Amount\n{}", report());
        let mut long = LongText::new(&words, true).unwrap();
        long.next();
        assert!(long.next().unwrap().0.starts_with("Line "));
        // Nor what comes after a table.
        let parts = ["Name | Amount\nShop | 1", "Thank you"].map(str::to_owned);
        let mut long = LongText {
            parts: parts.into(),
            given: 1,
            is_whole: true,
        };
        assert_eq!(long.next().unwrap().0, "Thank you");
    }

    #[test]
    fn a_text_with_many_parts_is_read_to_its_end() {
        let text = [report(), report(), report(), "The very end".into()].join("\n");
        let mut stage = reads(&text, [read()]);
        let more = (0..5).map(|_| says([next()]));
        let replies = more.chain([says([
            step(Step::Say("It got better.".into())),
            done("Read."),
        ])]);
        stage.ai.replies.borrow_mut().extend(replies);
        let report = stage.play("sum it up");
        assert_eq!(report.outcome, Outcome::Said("It got better.".into()));
        assert!(!stage.told_ai(5).contains("| The very end"));
        has(
            &stage.told_ai(6),
            "This is part 6 of 6. This is the end of it.",
        );
        has(&stage.told_ai(6), "| The very end");
    }

    #[test]
    fn no_letter_gets_lost_between_two_parts() {
        let long_line = "word ".repeat(9_000);
        let no_end = "x".repeat(45_000);
        for text in [&*report(), &long_line, &no_end, "short", ""] {
            let all = parts(text, 20_000);
            assert!(all.iter().all(|it| it.chars().count() <= 20_000));
            let joined: String = all.concat();
            let plain = |it: &str| it.replace(['\n', ' '], "");
            assert_eq!(plain(&joined), plain(text));
        }
    }

    #[test]
    fn words_that_are_everywhere_are_not_all_shown() {
        let text: Vec<_> = (0..3_000)
            .map(|at| format!("Row {at} costs money"))
            .collect();
        let long = LongText::new(&text.join("\n"), true).unwrap();
        let (shown, about) = long.about("COSTS").unwrap();
        assert!(shown.chars().count() < 21_000);
        assert!(about.contains("more places are left out"), "{about}");
        // Places that are close to each other share the lines between them.
        let (shown, _) = long.about("Row 100").unwrap();
        let rows: Vec<_> = shown.lines().filter(|it| it.starts_with("Row")).collect();
        let expected = (98..=102).chain(998..=1_011);
        let expected: Vec<_> = expected.map(|at| format!("Row {at} costs money")).collect();
        assert_eq!(rows, expected);
        // Not together, but in one line.
        assert!(long.about("money 2999").unwrap().0.contains("Row 2999"));
        assert_eq!(long.about("money tree"), None);
    }
}
