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
}
