//! What a person hears if a window cannot go where they want it.

use openctrl_core::screen::Trouble;

pub fn in_full_screen() -> Trouble {
    let why = "This window is in full screen. First say \u{201c}leave full screen\u{201d}.";
    Trouble::Failed(why.into())
}

pub fn stays(in_full_screen: bool) -> Trouble {
    let why = match in_full_screen {
        true => "This window did not leave full screen.",
        false => "This window did not go into full screen.",
    };
    Trouble::Failed(why.into())
}

pub fn no_other_display() -> Trouble {
    Trouble::Failed("There is no other display.".into())
}
