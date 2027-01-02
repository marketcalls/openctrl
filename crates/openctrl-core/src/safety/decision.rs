//! What a rule found.

use super::Sensitive;
use super::meaning::Kind;
use super::unasked::{Act, Needs};

#[derive(Debug)]
pub(super) enum Decision {
    Go,
    Ask(Asked),
    Never(String),
}

#[derive(Debug, Default)]
pub(super) struct Asked {
    pub title: String,
    pub about: String,
    pub yes: String,
    pub no: String,
    pub danger: bool,
    /// The name of the one thing that would be deleted.
    pub deletes: Option<String>,
    /// Without a question, the request has to answer for these.
    pub needs: Needs,
}

impl Decision {
    /// The stricter of the two. So a rule can only ever add something, never take back what another one found.
    pub fn and(self, other: impl FnOnce() -> Decision) -> Decision {
        match self {
            Decision::Never(_) => self,
            Decision::Go => other(),
            Decision::Ask(first) => match other() {
                never @ Decision::Never(_) => never,
                Decision::Ask(second) => Decision::Ask(first.with(second)),
                Decision::Go => Decision::Ask(first),
            },
        }
    }
}

impl Decision {
    /// What stands beside it counts only if nothing was found in the thing itself.
    pub fn and_beside(self, other: impl FnOnce() -> Decision) -> Decision {
        match self {
            Decision::Ask(Asked {
                needs:
                    Needs {
                        ref acts,
                        counts_as,
                        only_opens,
                        ..
                    },
                ..
            }) if !acts.is_empty() || counts_as.is_some() || only_opens => self,
            _ => self.and(other),
        }
    }
}

impl Asked {
    /// One yes answers both, so both are told. The more dangerous one leads. Otherwise it is the second, because the rules judge
    /// first where something happens and then what.
    fn with(self, second: Asked) -> Asked {
        let danger = self.danger || second.danger;
        let (leads, follows) = if self.danger && !second.danger {
            (self, second)
        } else {
            (second, self)
        };
        let mut about = leads.about;
        if follows.title != leads.title {
            // A list of ten files is told once.
            let told: Vec<_> = about.lines().map(str::to_owned).collect();
            let is_new = |line: &&str| !line.trim().is_empty() && !told.iter().any(|it| it == line);
            for line in follows
                .title
                .lines()
                .chain(follows.about.lines())
                .filter(is_new)
            {
                about = format!("{about}\n{line}").trim().into();
            }
        }
        Asked {
            about,
            danger,
            needs: leads.needs.with(follows.needs),
            ..leads
        }
    }
}

/// A question about something with a name that a person can see.
pub(super) fn ask(title: String, about: String, verb: &str, danger: bool) -> Decision {
    ask_by_name(title, about, verb, verb, danger)
}

/// The same decision about something that needs an order of the person.
pub(super) fn of_kind(kind: Kind, decision: Decision) -> Decision {
    does(Act::of(kind), decision)
}

pub(super) fn does(act: Act, decision: Decision) -> Decision {
    needs(decision, |needs| needs.acts.push(act))
}

/// The same decision about something that can take private things along.
pub(super) fn gives_away(decision: Decision) -> Decision {
    needs(decision, |needs| needs.gives_away = true)
}

/// The same decision about a change that a text may have asked for.
pub(super) fn led(decision: Decision) -> Decision {
    needs(decision, |needs| needs.led = true)
}

/// The same decision about a text of which every line would be a message.
pub(super) fn line_by_line(decision: Decision) -> Decision {
    needs(decision, |needs| needs.is_line_by_line = true)
}

/// The same decision about a text that nobody sent and that makes room for another one.
pub(super) fn is_draft(decision: Decision) -> Decision {
    needs(decision, |needs| needs.is_draft = true)
}

/// The same decision about a button that only opens the form for a message.
pub(super) fn is_no_message(decision: Decision) -> Decision {
    needs(decision, |needs| needs.is_message = false)
}

/// The same question, but nobody has to order it.
pub(super) fn orders_nothing(decision: Decision) -> Decision {
    needs(decision, |needs| {
        needs.acts.clear();
        needs.only_opens = true;
    })
}

/// The same decision about something that safe mode asks about, whatever it is called.
pub(super) fn counts_as(kind: Sensitive, decision: Decision) -> Decision {
    needs(decision, |needs| needs.counts_as = Some(kind))
}

/// A question that there is only in safe mode, about something that nobody has to order.
pub(super) fn only_in_safe_mode(kind: Sensitive, decision: Decision) -> Decision {
    needs(decision, |needs| {
        needs.counts_as = Some(kind);
        needs.is_only_for_safe_mode = true;
    })
}

pub(super) fn needs(mut decision: Decision, change: impl FnOnce(&mut Needs)) -> Decision {
    if let Decision::Ask(asked) = &mut decision {
        change(&mut asked.needs);
    }
    decision
}

/// The same decision, with the name of what a yes deletes.
pub(super) fn deletes(decision: Decision, thing: Option<&str>) -> Decision {
    match decision {
        Decision::Ask(asked) => Decision::Ask(Asked {
            deletes: thing.map(|thing| thing.trim().into()),
            ..asked
        }),
        other => other,
    }
}

/// The same, with what the button in the app says instead of the verb.
pub(super) fn ask_by_name(
    title: String,
    about: String,
    yes: &str,
    verb: &str,
    danger: bool,
) -> Decision {
    Decision::Ask(Asked {
        title,
        about,
        yes: yes.into(),
        no: no(verb),
        danger,
        ..Asked::default()
    })
}

fn no(verb: &str) -> String {
    if verb.starts_with("Don") {
        return "Go back".into();
    }
    let mut letters = verb.chars();
    let first = letters.next().map(|c| c.to_ascii_lowercase());
    let verb: String = first.into_iter().chain(letters).collect();
    format!("Don\u{2019}t {verb}")
}

pub(super) fn never(why: &str) -> Decision {
    Decision::Never(why.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn about(title: &str, danger: bool) -> Decision {
        ask(title.into(), format!("About {title}"), "Yes", danger)
    }

    fn asked(decision: Decision) -> Asked {
        match decision {
            Decision::Ask(asked) => asked,
            _ => panic!("{decision:?}"),
        }
    }

    #[test]
    fn of_two_questions_the_more_dangerous_one_leads_and_both_are_told() {
        for (first, second, leads) in [
            (false, true, "Second?"),
            (true, false, "First?"),
            // The second is about what happens, the first about where.
            (false, false, "Second?"),
            (true, true, "Second?"),
        ] {
            let both = asked(about("First?", first).and(|| about("Second?", second)));
            assert_eq!(both.title, leads);
            assert_eq!(both.danger, first || second);
            for part in ["First?", "Second?"] {
                let told = format!("{} {}", both.title, both.about);
                assert!(told.contains(part), "{told}");
                assert!(both.about.contains(&format!("About {part}")), "{told}");
            }
        }
    }

    #[test]
    fn the_same_question_is_told_once() {
        let both = asked(about("Delete?", true).and(|| about("Delete?", true)));
        assert_eq!(both.about, "About Delete?");
    }

    #[test]
    fn a_no_is_stronger_than_any_question() {
        for decision in [
            never("no").and(|| about("First?", true)),
            about("First?", true).and(|| never("no")),
            Decision::Go.and(|| never("no")),
        ] {
            assert!(matches!(decision, Decision::Never(_)), "{decision:?}");
        }
    }

    /// Whoever ordered only one of the two gets neither.
    #[test]
    fn a_step_that_does_two_things_needs_an_order_for_both() {
        let one = |kind| of_kind(kind, about("Sure?", true));
        for turned in [false, true] {
            let (first, second) = (one(Kind::Delete), gives_away(one(Kind::Send)));
            let both = match turned {
                true => second.and(|| first),
                false => first.and(|| second),
            };
            let both = asked(both);
            let has = |kind| both.needs.acts.contains(&Act::of(kind));
            assert!(has(Kind::Delete) && has(Kind::Send) && both.needs.acts.len() == 2);
            assert!(both.needs.gives_away);
        }
    }
}
