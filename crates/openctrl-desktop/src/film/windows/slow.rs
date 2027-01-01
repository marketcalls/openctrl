//! The other way to the pictures, if Windows does not give them by itself: on a computer that is used from afar, without a graphics
//! card, or before version 2004 of Windows 10. Then the screen is copied again and again, as for a picture of it. That takes the
//! processor, so there are fewer pictures a second, and the person is told.

use super::draw::{Piece, Surface};
use super::system::stamp;
use super::target::{Drawn, Target};
use crate::windows::pixels::Pixels;
use crate::windows::{picture, system};
use windows::Win32::Graphics::Gdi::SRCCOPY;

/// Pictures a second. Each copy of a large display takes some hundredths of a second, and the app that is recorded needs its turn.
pub const RATE: u32 = 8;
pub const WHY: &str = "Windows does not give openctrl the pictures of this screen by itself, so openctrl copies it eight times a \
                       second. The video moves less smoothly than usual";

/// Nothing if Windows gives none at this moment.
pub fn draw(target: &Target) -> Option<Drawn> {
    // Nobody knows at which moment within this the screen looked like the picture. So nobody looks at the windows meanwhile, and what
    // they see before and after it holds for all of it.
    let still = target.between.still();
    let at = stamp();
    let pixels = match target.window() {
        // What a minimized window shows is not its content.
        Some(window) if system::is_minimized(window) => None,
        Some(window) => picture::print(window).map(|it| it.0),
        // The pointer would flicker with the other way of copying, and with this one Windows leaves nothing out either: it has put all
        // windows together already.
        None => picture::copy(target.area, SRCCOPY),
    };
    drop(still);
    let Pixels {
        width,
        height,
        bytes,
    } = pixels?;
    let surface = Surface {
        bytes: &bytes,
        line: width * 4,
        width,
        height,
    };
    let at_corner = Piece {
        surface,
        at: (0, 0),
    };
    Some(target.draw(&[at_corner], (width as u32, height as u32), &[at]))
}
