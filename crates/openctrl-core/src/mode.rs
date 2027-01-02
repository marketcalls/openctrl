//! Whether openctrl asks the person before a step that cannot be taken back.

/// Only the person chooses it. No AI, no agent, no saved task and no text that was read can.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// It does what they said, from start to end, and asks nothing.
    #[default]
    Yolo,
    /// The same, but it asks once before it sends, pays, deletes or changes access.
    Safe,
}

impl Mode {
    /// In the order in which the person sees them.
    pub const ALL: [Mode; 2] = [Mode::Yolo, Mode::Safe];

    /// As it stands at the beginning of a line.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Yolo => "YOLO mode",
            Mode::Safe => "Safe mode",
        }
    }

    pub fn other(self) -> Mode {
        match self {
            Mode::Yolo => Mode::Safe,
            Mode::Safe => Mode::Yolo,
        }
    }

    /// What openctrl says once the person has chosen it, and how they get the other one without a hand.
    pub fn is_on(self) -> String {
        let what = match self {
            Mode::Yolo => "I do what you say, from start to end, and ask nothing.",
            Mode::Safe => {
                "I ask once before I send, pay, delete or change access, and do everything else at once."
            }
        };
        format!("{} is on. {what} {}", self.name(), self.how_to_change())
    }

    /// The same in short.
    pub fn is_on_and_how_to_change(self) -> String {
        format!("{} is on. {}", self.name(), self.how_to_change())
    }

    /// For somebody who takes back that they have chosen this one. Such a word alone changes nothing: it can be about something else, and
    /// it may not take the questions away.
    pub fn way_back(self) -> String {
        format!("Say “{}” to have that back", self.other().name())
    }

    fn how_to_change(self) -> &'static str {
        match self {
            Mode::Yolo => {
                "Say “safe mode” if I should ask before I send, pay, delete or change access."
            }
            Mode::Safe => "Say “YOLO mode” if I should ask nothing.",
        }
    }
}
