//! The half of the bar for taking that is for videos, and an area that the person draws for one.
//!
//! What this part may rely on: [`Studio::chooses_area_of_video`] gets the [`Record`] with everything that was said already. With a
//! [`What::Area`](openctrl_core::film::What::Area) in it, it goes to [`Studio::records`], as soon as no window of this part is on the
//! screen any more, or the dark screen would be in the video. [`Films::there`](crate::studio::Films::there) says what can be recorded,
//! and [`Films::ask_for`](crate::studio::Films::ask_for) lets the system ask for what it does not allow yet.
//!
//! What the others rely on: as for a picture, the screen is never dark for longer than somebody chooses. Nothing is recorded before the
//! person says "start" or presses it.

use crate::studio::Studio;
use gpui::Context;
use openctrl_core::film::Record;

const NO_AREA: &str = "No area could be chosen";
const NOT_YET: &str = "openctrl cannot choose an area for a video yet. Say “record the screen”.";

impl Studio {
    /// The person shows the area for this recording, and can change what is recorded with it.
    pub(in crate::studio) fn chooses_area_of_video(&mut self, _: Record, cx: &mut Context<Self>) {
        self.regrets(NO_AREA, NOT_YET.into(), cx);
    }
}
