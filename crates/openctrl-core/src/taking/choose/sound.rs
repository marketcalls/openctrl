//! Only sound: a recording without a picture. Nothing on the screen is chosen then. The camera and the pointer are off, and as before in
//! the next video with a picture.

use super::video::Video;
use super::{Choice, Chosen, NOTHING_CHOSEN, Order};
use crate::film::{Source, With};
use crate::preset::Way;

const NO_SOUND: &str = "Nothing would be recorded. Say “my voice” or “the sound of the computer”, or press one of them.";
const NO_AREA: &str =
    "Only sound has no area. Say “window one” or “the left half” for a video with a picture.";

/// Something about each of the two sounds.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Sounds {
    voice: bool,
    computer: bool,
}

impl Sounds {
    fn set(&mut self, source: Source, to: bool) {
        match source {
            Source::Voice => self.voice = to,
            Source::Computer => self.computer = to,
            Source::Screen | Source::Camera | Source::Pointer => {}
        }
    }
}

impl Choice {
    /// The switches stay as they are. Without any of them it would record nothing, so then both go on by themselves.
    pub(super) fn becomes_only_sound(&mut self) {
        self.lets_go();
        let With {
            my_voice, computer, ..
        } = self.with();
        let is_silent = !my_voice && !computer;
        if is_silent || !self.is_only_sound() {
            self.video.by_itself = Sounds {
                voice: is_silent,
                computer: is_silent,
            };
        }
        self.chosen = Chosen::OnlySound;
        self.video.is_wanted = true;
    }

    /// Which sounds go on by themselves if a sentence chooses only sound. `before` is what it says before that, and with
    /// `begins_unseen` it begins at once, so the bar is gone before anybody sees its switches.
    pub(super) fn goes_by_its_sentence(&mut self, before: &[Order], begins_unseen: bool) {
        let Video {
            by_itself, said, ..
        } = &mut self.video;
        // It means both then, as without the bar, except for one that the person has turned off here.
        if begins_unseen && !(said.voice && said.computer) {
            *by_itself = Sounds {
                voice: !said.voice,
                computer: !said.computer,
            };
        }
        // "Without my voice, only sound": it would come back in the sentence that turns it off.
        for order in before {
            if let Order::With(source, Some(false)) = order {
                by_itself.set(*source, false);
            }
        }
    }

    pub fn is_only_sound(&self) -> bool {
        self.chosen == Chosen::OnlySound
    }

    /// What is chosen, or was before only sound took its place.
    pub(super) fn with_picture(&self) -> Chosen {
        let before = self.before.iter().rev().map(|it| it.chosen);
        let mut all = std::iter::once(self.chosen).chain(before);
        all.find(|it| *it != Chosen::OnlySound).unwrap_or_default()
    }

    /// What is recorded with a video.
    pub fn with(&self) -> With {
        let Video {
            with, by_itself, ..
        } = self.video;
        match self.is_only_sound() {
            true => With {
                my_voice: with.my_voice || by_itself.voice,
                computer: with.computer || by_itself.computer,
                camera: false,
                pointer: false,
            },
            false => with,
        }
    }

    /// The person turns this one on or off, and from now on that counts, also if "undo" brings only sound back. Until then the
    /// microphone goes off again in a video with a picture, because nobody has asked for it there.
    pub(super) fn sound_is_chosen(&mut self, source: Source) {
        if self.is_only_sound() {
            // They know what is on, so the other one stays because of them, too.
            let now = self.with();
            (self.video.with.my_voice, self.video.with.computer) = (now.my_voice, now.computer);
            self.video.by_itself = Sounds::default();
        }
        self.video.by_itself.set(source, false);
        self.video.said.set(source, true);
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
