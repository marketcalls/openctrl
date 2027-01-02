//! What the library does with videos. A video is not drawn here, as a picture is: the recorder makes a file of it, which takes its time, and
//! everything else about that is in `saving.rs` and `sending.rs`.

use super::Act;
use crate::studio::{Card, SaveAs, SaveFilm, Studio};
use gpui::Context;
use openctrl_core::album::Kind;

const NOT_PRINTED: &str = "A video cannot be printed. Open it, and say “this moment as a picture”.";
const NOT_AS_PICTURE: &str = "A video cannot become that. Say “save it” or “save it as a GIF”, or open it and say “this moment as a picture”.";
const NO_ORIGINAL: &str = "That works only with pictures. A video keeps what you cut out of it, so that you can bring it back. Delete it if \
                           nobody should find that.";
pub(super) const ONLY_VIDEOS: &str =
    "Only a video can be saved like that. Say “save it” for a picture.";

impl Studio {
    /// Takes the videos out of these if they need a way of their own, and does it with them. What is left is for the way of pictures.
    pub(super) fn does_with_videos(
        &mut self,
        act: &Act,
        cards: Vec<Card>,
        cx: &mut Context<Self>,
    ) -> Vec<Card> {
        let is_the_same = matches!(
            act,
            Act::CopyWords | Act::ShowFile | Act::Add(_) | Act::TakeOff(_) | Act::Delete
        );
        if is_the_same {
            return cards;
        }
        let is_video = |card: &Card| card.kind == Kind::Video;
        let (videos, others): (Vec<_>, Vec<_>) = cards.into_iter().partition(is_video);
        let Some(first) = videos.first().map(|card| card.id.clone()) else {
            return others;
        };
        let saves = |how: SaveFilm, this: &mut Self, cx: &mut Context<Self>| {
            let videos = videos.into_iter().map(|card| (card.id, card.name));
            this.saves_videos(videos.collect(), how, cx);
        };
        match act.clone() {
            Act::Open => self.cuts(first, cx),
            Act::Copy => self.copies_video(first, cx),
            Act::Insert => self.hands_over_video(None, first, cx),
            Act::Send(wish) => self.hands_over_video(Some(wish), first, cx),
            Act::SaveFilm(how) => saves(how, self, cx),
            Act::Save(SaveAs { name, format: None }) => {
                let how = SaveFilm {
                    name,
                    ..SaveFilm::default()
                };
                saves(how, self, cx);
            }
            // Those beside them can, so this is only worth a word if there are none.
            _ if !others.is_empty() => {}
            Act::Save(_) => self.says(NOT_AS_PICTURE, cx),
            Act::Print => self.says(NOT_PRINTED, cx),
            _ => self.says(NO_ORIGINAL, cx),
        }
        others
    }
}
