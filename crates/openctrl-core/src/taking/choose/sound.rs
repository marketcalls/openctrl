//! Only sound: a recording without a picture. Nothing on the screen is chosen then. The camera and the pointer are off, and as before in
//! the next video with a picture.

use super::{Choice, Chosen, NOTHING_CHOSEN, Order};
use crate::film::{Source, With};
use crate::preset::Way;

const NO_SOUND: &str = "Nothing would be recorded. Say “my voice” or “the sound of the computer”, or press one of them.";
const NO_AREA: &str =
    "Only sound has no area. Say “window one” or “the left half” for a video with a picture.";

impl Chosen {
    pub(super) fn is_only_sound(self) -> bool {
        matches!(self, Chosen::OnlySound { .. })
    }
}

impl Choice {
    /// The switches stay as they are. Without any of them it would record nothing, so then both are on.
    pub(super) fn becomes_only_sound(&mut self) {
        self.lets_go();
        let With {
            my_voice, computer, ..
        } = self.video.with;
        self.chosen = Chosen::OnlySound {
            both: !my_voice && !computer,
        };
        self.video.is_wanted = true;
    }

    pub fn is_only_sound(&self) -> bool {
        self.chosen.is_only_sound()
    }

    /// What is chosen, or was before only sound took its place.
    pub(super) fn with_picture(&self) -> Chosen {
        let before = self.before.iter().rev().map(|it| it.chosen);
        let mut all = std::iter::once(self.chosen).chain(before);
        all.find(|it| !it.is_only_sound()).unwrap_or_default()
    }

    /// What is recorded with a video.
    pub fn with(&self) -> With {
        let with = self.video.with;
        match self.chosen {
            Chosen::OnlySound { both } => With {
                my_voice: with.my_voice || both,
                computer: with.computer || both,
                camera: false,
                pointer: false,
            },
            _ => with,
        }
    }

    /// The person says something about the switches, so those that are on now are on because of them. Until then the microphone goes off
    /// again in a video with a picture, because nobody has asked for it there.
    pub(super) fn sounds_are_chosen(&mut self) {
        if let Chosen::OnlySound { both: true } = self.chosen {
            (self.video.with.my_voice, self.video.with.computer) = (true, true);
            self.chosen = Chosen::OnlySound { both: false };
        }
    }

    /// Why something of this sentence cannot be recorded.
    pub(super) fn can_have(&self, orders: &[Order]) -> Result<(), String> {
        let needs_picture = |order: &Order| match order {
            Order::With(Source::Camera, on) if *on != Some(false) => Some("camera"),
            Order::Pointer(on) if *on != Some(false) => Some("pointer"),
            _ => None,
        };
        match orders.iter().find_map(needs_picture) {
            Some(name) if self.is_only_sound() => Err(format!(
                "Only sound has no {name}. Say “the whole screen with the {name}” for a video with it."
            )),
            _ => Ok(()),
        }
    }

    /// Why there is no area that could be changed.
    pub(super) fn no_area(&self) -> &'static str {
        match self.is_only_sound() {
            true => NO_AREA,
            false => NOTHING_CHOSEN,
        }
    }

    pub(super) fn can_be_heard(&self) -> Result<(), String> {
        let With {
            my_voice, computer, ..
        } = self.with();
        (my_voice || computer).then_some(()).ok_or(NO_SOUND.into())
    }

    /// The same as [`Choice::way`], to keep it under a name. Not if it would record nothing.
    pub fn way_to_keep(&self) -> Result<Way, String> {
        if self.is_only_sound() {
            self.can_be_heard()?;
        }
        Ok(self.way())
    }
}
