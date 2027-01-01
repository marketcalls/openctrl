//! A window over everything on a display, on which a person draws.

use super::Panel;
use gpui::{Bounds, Pixels};
use objc2_app_kit::NSPopUpMenuWindowLevel;

impl Panel {
    /// Shows it over the menu bar and the dock, and below the bar. Call it once, and not [`Panel::prepare`].
    pub fn cover(&self, at: Bounds<Pixels>) {
        self.prepare();
        self.0.setHasShadow(false);
        // Without that, a click where nothing is drawn goes to the app below.
        self.0.setIgnoresMouseEvents(false);
        self.0.setLevel(NSPopUpMenuWindowLevel - 1);
        self.show(at, false);
    }

    pub fn cover_takes_keyboard(&self) {
        self.take_keyboard();
    }

    /// For the bar. It has a higher level here, and always lies above.
    pub fn stays_above_cover(&self) {}

    /// The app that had the keyboard before has it again.
    pub fn uncover(&self) {
        self.hide();
    }
}
