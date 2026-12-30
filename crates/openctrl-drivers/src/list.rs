//! Reads the list of steps while it is still being written.

use openctrl_core::ai::Step;
use openctrl_core::steps;

const NAME: &[u8] = br#""steps""#;

/// Far more than any task needs. Without an end, a reply would fill the memory.
const MOST_BYTES: usize = 1024 * 1024;

/// What has arrived of `{"steps":[{…},{…}]}` so far.
#[derive(Default)]
pub(crate) struct List {
    text: String,
    at: At,
    /// Where each step that was handed over ends.
    ends: Vec<usize>,
    /// The last number in the reply before this one. The first step may go on from there, as small models do, or begin at 1.
    before: u64,
    /// What the numbers of this reply count on from.
    from: u64,
    /// For the AI.
    wrong: Option<String>,
}

const NOT_A_LIST: &str = "Your reply was not built as the tool describes it, so nothing from there on ran. \"steps\" has to be a \
    list of steps, not a text, and nothing else belongs beside it.";

#[derive(Clone, Copy, Default)]
enum At {
    #[default]
    Start,
    /// So many letters of the name have arrived.
    Name(usize),
    Colon,
    Steps,
    First,
    Inside(Inside),
    AfterStep,
    Next,
    AfterSteps,
    End,
    Broken,
}

/// Inside of a step only its end counts. What it says is read when it is there.
#[derive(Clone, Copy)]
struct Inside {
    from: usize,
    depth: usize,
    quoted: bool,
    escaped: bool,
}

impl List {
    /// The next list, where the one before ended with this number.
    pub(crate) fn after(before: u64) -> List {
        List {
            before,
            ..List::default()
        }
    }

    /// The number of the last step.
    pub(crate) fn last(&self) -> u64 {
        self.from + self.ends.len() as u64
    }

    /// The steps that are complete with this piece. After something that is not understood, nothing comes any more.
    pub(crate) fn add(&mut self, piece: &str) -> Vec<Step> {
        let mut steps = vec![];
        if self.is_broken() {
            return steps;
        }
        let before = self.text.len();
        if before + piece.len() > MOST_BYTES {
            self.at = At::Broken;
            return steps;
        }
        self.text.push_str(piece);
        for (offset, letter) in piece.bytes().enumerate() {
            let (at, step) = self.next(letter, before + offset);
            self.at = at;
            steps.extend(step);
        }
        steps
    }

    /// Everything arrived and was understood.
    pub(crate) fn is_whole(&self) -> bool {
        matches!(self.at, At::End) && !self.ends.is_empty()
    }

    pub(crate) fn is_broken(&self) -> bool {
        matches!(self.at, At::Broken)
    }

    /// What to tell the AI about it.
    pub(crate) fn what_is_wrong(&self) -> String {
        self.wrong.clone().unwrap_or_else(|| NOT_A_LIST.into())
    }

    /// Complete, but without a single step.
    pub(crate) fn is_empty(&self) -> bool {
        self.ends.is_empty() && (self.text.is_empty() || matches!(self.at, At::End))
    }

    /// As it arrived.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// Only the first steps, as a list of its own.
    pub(crate) fn first(&self, steps: usize) -> String {
        let end = steps.checked_sub(1).and_then(|last| self.ends.get(last));
        let start = end.map_or(r#"{"steps":["#, |end| &self.text[..*end]);
        format!("{start}]}}")
    }

    fn next(&mut self, letter: u8, place: usize) -> (At, Option<Step>) {
        if let At::Inside(inside) = self.at {
            return self.inside(inside, letter, place);
        }
        let blank = matches!(letter, b' ' | b'\t' | b'\n' | b'\r');
        let at = match (self.at, letter) {
            (At::Broken, _) => At::Broken,
            (At::Name(read), _) if read > 0 && letter == NAME[read] => match NAME.get(read + 1) {
                Some(_) => At::Name(read + 1),
                None => At::Colon,
            },
            (At::Name(1..), _) => At::Broken,
            (at, _) if blank => at,
            (At::Start, b'{') => At::Name(0),
            (At::Name(0), b'"') => At::Name(1),
            (At::Colon, b':') => At::Steps,
            (At::Steps, b'[') => At::First,
            (At::First | At::Next, b'{') => At::Inside(Inside {
                from: place,
                depth: 1,
                quoted: false,
                escaped: false,
            }),
            (At::First | At::AfterStep, b']') => At::AfterSteps,
            (At::AfterStep, b',') => At::Next,
            (At::AfterSteps, b'}') => At::End,
            _ => At::Broken,
        };
        (at, None)
    }

    fn inside(&mut self, mut now: Inside, letter: u8, place: usize) -> (At, Option<Step>) {
        match letter {
            _ if now.escaped => now.escaped = false,
            b'\\' if now.quoted => now.escaped = true,
            b'"' => now.quoted = !now.quoted,
            _ if now.quoted => {}
            b'{' | b'[' => now.depth += 1,
            b'}' | b']' => now.depth -= 1,
            _ => {}
        }
        if now.depth > 0 {
            return (At::Inside(now), None);
        }
        let step = &self.text[now.from..=place];
        let mut number = self.last() + 1;
        let mut read = steps::read(number, step);
        // Only the first one can choose. After it every number has to be the next, or a piece that comes twice would run twice.
        if read.is_none() && self.ends.is_empty() && steps::read(self.before + 1, step).is_some() {
            self.from = self.before;
            number = self.last() + 1;
            read = steps::read(number, step);
        }
        match read {
            Some(step) => {
                self.ends.push(place + 1);
                (At::AfterStep, Some(step))
            }
            None => {
                self.wrong = Some(steps::what_is_wrong(number, step));
                (At::Broken, None)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::action::Action;
    use openctrl_core::screen::ControlId;

    /// With everything in a text that could confuse a reader: brackets, quotes, escapes, and letters of several bytes.
    const REPLY: &str = r#" { "steps" : [ {"n":1,"do":"open_app","app":"Mail"},
        {"do":"type","n":2,"control":12,"text":"}],{\"n\":3} \\\" [é–🙂\u00e9\\"} ,{"n":3,"do":"menu",
        "path":["File","Save [as]…"]},{"n":4,"do":"done","text":"Saved."} ] } "#;

    fn steps() -> Vec<Step> {
        vec![
            Step::Do(Action::OpenApp("Mail".into())),
            Step::Do(Action::Type(
                ControlId(12),
                "}],{\"n\":3} \\\" [é–🙂é\\".into(),
            )),
            Step::Do(Action::Menu(vec!["File".into(), "Save [as]…".into()])),
            Step::Done("Saved.".into()),
        ]
    }

    /// Where the closing bracket of every step is.
    fn ends() -> Vec<usize> {
        [r#""Mail"}"#, r#"\\"}"#, r#"…"]}"#, r#""Saved."}"#]
            .iter()
            .map(|end| REPLY.find(end).unwrap() + end.len())
            .collect()
    }

    fn cuts() -> impl Iterator<Item = usize> {
        (0..=REPLY.len()).filter(|at| REPLY.is_char_boundary(*at))
    }

    #[test]
    fn a_step_comes_with_its_last_letter_and_not_before() {
        for cut in cuts() {
            let mut list = List::default();
            let arrived = list.add(&REPLY[..cut]);
            let complete = ends().iter().filter(|end| **end <= cut).count();
            assert_eq!(arrived, steps()[..complete], "cut at {cut}");
            assert!(!list.is_broken(), "cut at {cut}");
            let whole = cut >= REPLY.trim_end().len();
            assert_eq!(list.is_whole(), whole, "cut at {cut}");
        }
    }

    #[test]
    fn it_does_not_matter_where_the_pieces_begin_and_end() {
        for cut in cuts() {
            let mut list = List::default();
            let mut arrived = list.add(&REPLY[..cut]);
            arrived.extend(list.add(&REPLY[cut..]));
            assert_eq!(arrived, steps(), "cut at {cut}");
            assert!(list.is_whole());
        }
        let mut list = List::default();
        let mut letter = [0; 4];
        let arrived: Vec<Step> = REPLY
            .chars()
            .flat_map(|c| list.add(c.encode_utf8(&mut letter)))
            .collect();
        assert_eq!(arrived, steps());
        assert_eq!(list.text(), REPLY);
    }

    #[test]
    fn a_piece_that_comes_twice_never_makes_a_step_twice() {
        let reply = r#"{"steps":[{"do":"press","control":1,"n":1},{"do":"type","control":2,"text":"a, {b}","n":2},
            {"do":"look","n":3},{"do":"menu","path":["File","Save"],"n":4},{"do":"done","text":"Saved.","n":5}]}"#;
        let counted_on = (1..6).rev().fold(reply.to_string(), |reply, n| {
            reply.replace(&format!("\"n\":{n}}}"), &format!("\"n\":{}}}", n + 1))
        });
        for (before, reply) in [(0, reply), (1, reply), (1, &counted_on)] {
            for from in 0..reply.len() {
                for to in from + 1..=reply.len() {
                    let mut list = List::after(before);
                    let mut arrived = list.add(&reply[..to]);
                    arrived.extend(list.add(&reply[from..]));
                    let mut seen: Vec<&Step> = vec![];
                    for step in &arrived {
                        assert!(!seen.contains(&step), "{from}..{to} twice: {step:?}");
                        seen.push(step);
                    }
                }
            }
        }
    }

    /// Small models do that, although they are told to begin at 1 again.
    #[test]
    fn a_reply_may_count_on_from_the_one_before() {
        let numbered = |numbers: &[u64]| {
            let steps = numbers
                .iter()
                .map(|n| format!(r#"{{"do":"look","n":{n}}}"#));
            format!(r#"{{"steps":[{}]}}"#, steps.collect::<Vec<_>>().join(","))
        };
        // How many steps the last reply had, the numbers in this one, and how many of its steps count.
        let table: [(u64, &[u64], usize); 11] = [
            (2, &[3, 4, 5], 3),
            (2, &[1, 2, 3], 3),
            (0, &[1, 2], 2),
            (0, &[2, 3], 0),
            (2, &[2, 3], 0),
            (2, &[4, 5], 0),
            (2, &[3, 3], 1),
            (2, &[3, 2], 1),
            (2, &[3, 5], 1),
            (2, &[1, 3], 1),
            (2, &[1, 1], 1),
        ];
        for (before, numbers, fine) in table {
            let mut list = List::after(before);
            let reply = numbered(numbers);
            let what = format!("{numbers:?} after {before}");
            assert_eq!(list.add(&reply).len(), fine, "{what}");
            assert_eq!(list.is_whole(), fine == numbers.len(), "{what}");
            if list.is_whole() {
                assert_eq!(Some(list.last()), numbers.last().copied(), "{what}");
            }
        }
    }

    #[test]
    fn nothing_comes_after_a_step_that_is_not_understood() {
        let list = r#"{"steps":[{"n":1,"do":"look"},{"n":2,"do":"fly"},{"n":3,"do":"look"}]}"#;
        let mut read = List::default();
        assert_eq!(read.add(list), [Step::Look]);
        assert!(read.is_broken() && !read.is_whole());
        assert_eq!(read.add(r#"{"steps":[{"n":1,"do":"look"}]}"#), []);
    }

    #[test]
    fn a_list_that_is_built_differently_is_not_guessed_at() {
        for wrong in [
            r#"[{"n":1,"do":"look"}]"#,
            r#"{"n":1,"do":"look"}"#,
            r#"{"actions":[{"n":1,"do":"look"}]}"#,
            r#"{"steps":{"n":1,"do":"look"}}"#,
            r#"{"steps":"[{\"n\":1,\"do\":\"look\"}]"}"#,
            r#"{"why":"because","steps":[{"n":1,"do":"look"}]}"#,
            r#"{"steps":[,{"n":1,"do":"look"}]}"#,
            r#"{"steps":[[{"n":1,"do":"look"}]]}"#,
            r#"{"steps":["look"]}"#,
        ] {
            let mut list = List::default();
            assert_eq!(list.add(wrong), [], "{wrong}");
            assert!(list.is_broken(), "{wrong}");
        }
    }

    #[test]
    fn what_follows_the_steps_has_to_make_sense_too() {
        for wrong in [
            r#"{"steps":[{"n":1,"do":"look"},]}"#,
            r#"{"steps":[{"n":1,"do":"look"}{"n":2,"do":"look"}]}"#,
            r#"{"steps":[{"n":1,"do":"look"}],"steps":[]}"#,
            r#"{"steps":[{"n":1,"do":"look"}]}{"steps":[]}"#,
            r#"{"steps":[{"n":1,"do":"look"}]]"#,
        ] {
            let mut list = List::default();
            assert_eq!(list.add(wrong), [Step::Look], "{wrong}");
            assert!(list.is_broken() && !list.is_whole(), "{wrong}");
        }
    }

    #[test]
    fn an_empty_list_is_no_reply() {
        let mut list = List::default();
        assert_eq!(list.add(r#"{"steps":[]}"#), []);
        assert!(!list.is_whole());
    }

    #[test]
    fn a_reply_that_never_ends_is_given_up() {
        let mut list = List::default();
        list.add(r#"{"steps":[{"n":1,"do":"say","text":""#);
        let mut added = 0;
        while !list.is_broken() {
            list.add(&"a".repeat(64 * 1024));
            added += 64;
            assert!(added < 10_000, "still reading after {added} KB");
        }
    }

    #[test]
    fn the_first_steps_are_a_list_of_their_own() {
        let mut whole = List::default();
        whole.add(REPLY);
        for count in 0..=steps().len() {
            let first = whole.first(count);
            let mut again = List::default();
            assert_eq!(again.add(&first), steps()[..count]);
            assert!(!again.is_broken(), "{first}");
        }
    }
}
