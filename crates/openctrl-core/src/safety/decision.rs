//! What a rule found.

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
}

impl Decision {
    /// The stricter of the two. So a rule can only ever add something, never take back what another one found.
    pub fn and(self, other: impl FnOnce() -> Decision) -> Decision {
        match self {
            Decision::Never(_) => self,
            Decision::Go => other(),
            Decision::Ask(_) => match other() {
                never @ Decision::Never(_) => never,
                _ => self,
            },
        }
    }
}

/// A question about something with a name that a person can see.
pub(super) fn ask(title: String, about: String, verb: &str, danger: bool) -> Decision {
    ask_by_name(title, about, verb, verb, danger)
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
        deletes: None,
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
