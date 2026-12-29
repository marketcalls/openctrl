//! What a person hears if a window cannot go where they want it.

use openctrl_core::action::Direction;
use openctrl_core::screen::{Place, Trouble};

/// Where one display is, seen from another one. Nothing if they lie on each other, such as two that show the same.
pub fn side(from: Place, to: Place) -> Option<Direction> {
    if to.x >= from.x + from.width {
        Some(Direction::Right)
    } else if to.x + to.width <= from.x {
        Some(Direction::Left)
    } else if to.y >= from.y + from.height {
        Some(Direction::Down)
    } else if to.y + to.height <= from.y {
        Some(Direction::Up)
    } else {
        None
    }
}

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
