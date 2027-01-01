//! Plays a recording as it will be when it is saved: with the cuts, the loudness of both sounds, and everything that lies over the
//! picture.

use super::Trouble;
use crate::video::{Picture, Show};
use openctrl_core::film::{Changes, Millis, Part, Recorded, Recording, Track, Trail};
use openctrl_picture::film::{Canvas, Overlay};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// For the window in which the person cuts. All times are those of the recording, also where something is cut out. Everything but
/// [`open`](Preview::open) returns at once, so the UI thread may use it.
///
/// The window asks for [`picture`](Preview::picture), draws it if there is a new one, and asks again after
/// [`until_next`](Preview::until_next), and after every change and every order.
pub struct Preview {
    show: Show,
    recorded: Recorded,
    changes: Changes,
    overlay: Overlay,
    /// The newest picture of the screen, without anything over it. Needed again when the pointer moves over a screen that stands still.
    screen: Option<Picture>,
    /// For which time the window has a picture, up to which one it is right, and nothing if it has to be drawn in any case.
    drawn: Option<(Millis, Option<Millis>)>,
    /// Where it stops by itself, and what is cut out again then.
    listens: Option<Part>,
}

impl Preview {
    /// Stands at the beginning. Reads the files, so not on the UI thread.
    pub fn open(recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::with(recording, changes, Show::open)
    }

    /// The same without any sound, also if the computer has a loudspeaker.
    pub fn open_silently(recording: &Recording, changes: &Changes) -> Result<Preview, Trouble> {
        Preview::with(recording, changes, Show::open_silently)
    }

    fn with(
        recording: &Recording,
        changes: &Changes,
        open: fn(&Path) -> Result<Show, crate::video::Trouble>,
    ) -> Result<Preview, Trouble> {
        let trail = Arc::new(Trail::read(&recording.pointer()));
        let recorded = recording.recorded.clone();
        let mut preview = Preview {
            show: open(&recording.screen())?,
            overlay: Overlay::new(&recorded, trail),
            recorded,
            changes: changes.clone(),
            screen: None,
            drawn: None,
            listens: None,
        };
        preview.use_changes();
        Ok(preview)
    }

    /// After every order that changed the video. It goes on playing if it plays.
    pub fn change(&mut self, changes: &Changes) {
        self.changes = changes.clone();
        self.listens = None;
        self.use_changes();
    }

    fn use_changes(&mut self) {
        self.show.cut_out(&self.changes.left_out(&self.recorded));
        for track in [Track::Voice, Track::Computer] {
            if let Some(number) = self.recorded.tracks.number(track) {
                let loudness = self.changes.loudness(track).factor();
                self.show.set_loudness(number, loudness);
            }
        }
        self.drawn = None;
    }

    /// From the beginning again, if it was at the end.
    pub fn play(&mut self) {
        self.stop_listening();
        self.show.play();
    }

    pub fn pause(&mut self) {
        self.show.pause();
    }

    /// It stops by itself at the end, and at the end of a part that the person listens to.
    pub fn plays(&self) -> bool {
        self.show.plays()
    }

    /// In something that is cut out, it is the place where the cut is.
    pub fn go_to(&mut self, time: Millis) {
        self.stop_listening();
        self.seek(time);
    }

    fn seek(&mut self, time: Millis) {
        self.show.go_to(self.show.cuts().seen_at(time.into()));
        // The picture from before the jump may show something that is hidden there and not here.
        (self.screen, self.drawn) = (None, None);
    }

    /// Plays only this part, also what is cut out of it, and stops then.
    pub fn listen(&mut self, part: Part) {
        let everything: Duration = self.recorded.length.into();
        let (from, to) = (part.from.into(), part.to.into());
        self.show.cut_out(&[Duration::ZERO..from, to..everything]);
        self.listens = Some(part);
        self.seek(part.from);
        self.show.play();
    }

    fn stop_listening(&mut self) {
        if self.listens.take().is_some() {
            let time = self.time();
            self.show.cut_out(&self.changes.left_out(&self.recorded));
            self.seek(time);
        }
    }

    /// 1 is as usual. Only that works until now.
    pub fn set_speed(&mut self, speed: f32) -> Result<(), Trouble> {
        match speed {
            1.0 => Ok(()),
            _ => Err(Trouble::Failed(ONE_SPEED.into())),
        }
    }

    /// Which moment of the recording one hears and sees.
    pub fn time(&self) -> Millis {
        self.show.cuts().in_file(self.show.time()).into()
    }

    /// The same moment in the finished video, and how long that is. This is what stands under the picture.
    pub fn finished(&self) -> (Millis, Millis) {
        (self.show.time().into(), self.show.length().into())
    }

    /// The pictures come no larger than this from now on. A small window needs much less work then.
    pub fn fit_into(&mut self, width: u32, height: u32) {
        self.show.fit_into(width, height);
    }

    /// The finished picture of this moment, if it is another one than before.
    pub fn picture(&mut self) -> Option<Picture> {
        if let Some(picture) = self.show.picture() {
            (self.screen, self.drawn) = (Some(picture), None);
        }
        let at = self.time();
        if let Some((from, next)) = self.drawn
            && from <= at
            && next.is_none_or(|next| at < next)
        {
            return None;
        }
        let mut picture = self.screen.clone()?;
        let (width, height) = (picture.width, picture.height);
        let mut canvas = Canvas::new(width, height, &mut picture.pixels)?;
        self.overlay.finish(&self.changes, at, &mut canvas, None);
        self.drawn = Some((at, self.overlay.next_change(&self.changes, at)));
        Some(picture)
    }

    /// When to ask again. Nothing if the picture stays until somebody does something.
    pub fn until_next(&self) -> Option<Duration> {
        let screen = self.show.until_next();
        let next = self.drawn.and_then(|it| it.1).filter(|_| self.plays());
        let soon = Duration::from_millis(1);
        let overlay = next.map(|it| Duration::from_millis(it.0.saturating_sub(self.time().0)));
        screen
            .into_iter()
            .chain(overlay.map(|it| it.max(soon)))
            .min()
    }

    /// Why it does not go on.
    pub fn trouble(&self) -> Option<Trouble> {
        self.show.trouble().map(Trouble::from)
    }

    /// Waits until the files are free, because Windows neither moves nor deletes one that is still open. Otherwise it is enough to
    /// drop it.
    pub fn close(self) {
        self.show.close();
    }
}

const ONE_SPEED: &str = "The video cannot play faster or slower yet";
