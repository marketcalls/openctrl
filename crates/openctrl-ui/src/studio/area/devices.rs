//! What can be recorded besides the screen, and what the system still has to ask the person for. Nobody waits for a device that is not
//! there, and nobody is asked in the middle of a recording.

use crate::studio::{May, There};
use openctrl_core::film::{Source, With};

#[derive(Default)]
pub(super) struct Devices {
    /// Nothing until somebody has looked.
    there: Option<There>,
    /// What the person has named and nobody has looked at since. They hear it if that does not work.
    named: Vec<Source>,
    /// Once is enough, whatever the answer was.
    asked: Vec<Source>,
    /// One look at a time.
    pub is_looking: bool,
    /// The system asks the person now, and nothing may lie over its question.
    pub is_asking: bool,
    /// They have said that it starts. It does as soon as everything is known.
    pub starts: bool,
}

/// What comes after a look.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Next {
    /// The system asks for this one, and then somebody has to look again.
    Ask(Source),
    /// Nothing more to ask. Why something does not work that the person has named, if there is anything.
    Known(Option<String>),
}

impl Devices {
    pub fn is_known(&self) -> bool {
        self.there.is_some()
    }

    pub fn has_new_names(&self) -> bool {
        !self.named.is_empty()
    }

    /// Why this cannot be recorded, in words for the person.
    pub fn refusal(&self, source: Source) -> Option<&str> {
        match self.there.as_ref().map(|there| may(there, source))? {
            May::No(why) => Some(why),
            May::Yes | May::AsksFirst => None,
        }
    }

    /// The person wants this one.
    pub fn names(&mut self, source: Source) {
        if !self.named.contains(&source) {
            self.named.push(source);
        }
    }

    /// The microphone and the camera, if they are on. The rest needs no question.
    pub fn names_all(&mut self, with: With) {
        for source in [Source::Voice, Source::Camera] {
            if with.has(source) {
                self.names(source);
            }
        }
    }

    /// Nothing for `there` if the system did not answer in time. Then the recorder has to find out.
    pub fn looked(&mut self, there: Option<There>, with: With) -> Next {
        if there.is_some() {
            self.there = there;
        }
        let Some(there) = &self.there else {
            self.named.clear();
            return Next::Known(None);
        };
        let asks_for = |source: &Source| {
            let is_new = !self.asked.contains(source);
            is_new && with.has(*source) && *may(there, *source) == May::AsksFirst
        };
        if let Some(source) = self.named.iter().copied().find(asks_for) {
            self.asked.push(source);
            return Next::Ask(source); // it stays among the names, so that they hear it if nothing comes of it
        }
        let named = std::mem::take(&mut self.named);
        let named = named.into_iter().filter(|source| with.has(*source));
        let refused: Vec<_> = named.filter_map(|source| self.refusal(source)).collect();
        Next::Known((!refused.is_empty()).then(|| refused.join(". ")))
    }
}

fn may(there: &There, source: Source) -> &May {
    match source {
        Source::Voice => &there.voice,
        Source::Computer => &there.computer,
        Source::Camera => &there.camera,
        // Both systems give the pointer with the screen.
        Source::Screen | Source::Pointer => &there.screen,
    }
}
