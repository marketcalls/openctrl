//! What one sees of the video. The player makes the pictures in the background, and this only asks for the next one when it is due. There
//! is never more than one of them here, and the graphics card lets go of the one before at once.
//!
//! As long as nothing changes, nobody asks and nothing is drawn.

use super::{Files, FilmWindow, Frame};
use crate::film::timeline::Scope;
use gpui::{App, Context, RenderImage, Task};
use image::RgbaImage;
use openctrl_core::film::Millis;
use std::sync::Arc;
use std::time::Duration;

/// Thirty pictures a second. Nobody needs the line for now to move more often.
const OFTEN: Duration = Duration::from_millis(33);
/// The time beside the button changes every second, so this is often enough for an hour on a narrow timeline.
const SELDOM: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Screen {
    picture: Option<Shown>,
    /// What the player was told about the room, in pixels.
    fits: Option<(u32, u32)>,
    /// Asks again when something new is due.
    next: Option<Task<()>>,
    /// Whether it played when somebody looked last.
    played: bool,
    /// What the person was told about why it does not go on.
    trouble: Option<String>,
}

/// One picture as the graphics card gets it.
pub struct Shown {
    pub picture: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
}

impl Shown {
    /// Nothing if it has another size than it says.
    pub fn new(frame: Frame) -> Option<Shown> {
        let (width, height) = (frame.width, frame.height);
        let pixels = RgbaImage::from_raw(width, height, frame.pixels)?;
        let picture = RenderImage::new(vec![image::Frame::new(pixels)]);
        Some(Shown {
            picture: Arc::new(picture),
            width,
            height,
        })
    }
}

impl Screen {
    pub fn picture(&self) -> Option<&Shown> {
        self.picture.as_ref()
    }

    /// Whether anybody will ask for another picture by themselves.
    #[cfg(test)]
    pub fn waits(&self) -> bool {
        self.next.is_some()
    }

    /// For another video, or if there is none any more.
    pub fn clear(&mut self, cx: &mut App) {
        if let Some(before) = self.picture.take() {
            cx.drop_image(before.picture, None);
        }
        *self = Screen::default();
    }
}

impl FilmWindow {
    /// Shows what is new, and comes again when the next picture is due. To be called after everything that the player was told.
    pub(super) fn look(&mut self, cx: &mut Context<Self>) {
        self.screen.next = None;
        let Some(Files { player, .. }) = &mut self.files else {
            return;
        };
        let new = player.picture().and_then(Shown::new);
        let (plays, due) = (player.plays(), player.until_next());
        let trouble = player.trouble();
        if let Some(new) = new {
            if let Some(before) = self.screen.picture.replace(new) {
                cx.drop_image(before.picture, None);
            }
            cx.notify();
        }
        let has_stopped = self.screen.played && !plays;
        self.screen.played = plays;
        if plays || has_stopped {
            cx.notify(); // the line for now has moved
        }
        if has_stopped {
            self.looks(cx);
        }
        if trouble != self.screen.trouble {
            if let Some(words) = &trouble {
                self.host.tell(words);
            }
            self.screen.trouble = trouble;
            cx.notify();
        }
        let line = plays.then(|| self.line_moves_after());
        let Some(due) = due.into_iter().chain(line).min() else {
            return;
        };
        let due = due.max(Duration::from_millis(1)); // never at once, or nothing else gets its turn
        self.screen.next = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(due).await;
            let _ = this.update(cx, |this, cx| this.look(cx));
        }));
    }

    /// Until the line for now is somewhere else, which is long in a long video.
    fn line_moves_after(&self) -> Duration {
        let width = self.timeline.width();
        let scope = Scope::new(self.shown().recorded().length, width, self.timeline.close);
        let one_point = scope.long(0.5) / f64::from(self.speed.max(0.1));
        Duration::from_secs_f64(one_point / 1_000.0).clamp(OFTEN, SELDOM)
    }

    /// The player makes its pictures exactly as large as they are seen, so none of them has to be made larger or smaller here.
    pub(super) fn fit_into(&mut self, width: u32, height: u32, cx: &mut Context<Self>) {
        if self.screen.fits == Some((width, height)) {
            return;
        }
        self.screen.fits = Some((width, height));
        if let Some(files) = &mut self.files {
            files.player.fit_into(width, height);
        }
        self.look(cx);
    }

    /// Goes there without asking what can be read in every picture on the way.
    pub(super) fn shows_moment(&mut self, time: Millis, cx: &mut Context<Self>) {
        if let Some(files) = &mut self.files {
            files.player.go_to(time);
        }
        self.look(cx);
        cx.notify();
    }
}
