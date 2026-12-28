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
    pub danger: bool,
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
pub(super) fn ask(title: String, about: String, yes: &str, danger: bool) -> Decision {
    Decision::Ask(Asked {
        title,
        about,
        yes: yes.into(),
        danger,
    })
}

pub(super) fn never(why: &str) -> Decision {
    Decision::Never(why.into())
}
