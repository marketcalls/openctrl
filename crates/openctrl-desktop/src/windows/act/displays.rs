//! Full screen, and the other display. Windows has no call for either, only keys.

use super::super::find::Found;
use super::super::input::{self, Input, chord, key};
use super::super::points;
use super::super::post::{has_kept_up, has_taken, post};
use super::super::system::{self, front_window};
use super::{BUSY, Done, SIGN, bring, nobody_holds, wait_until};
use crate::seen::places::{no_other_display, stays};
use openctrl_core::action::Keys;
use openctrl_core::screen::{Signal, Trouble};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_F11, VK_RIGHT};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, IsZoomed, SM_CMONITORS, WS_CAPTION,
};

pub fn is_full_screen(window: HWND) -> bool {
    // SAFETY: a window that is gone only gives an error.
    let is_maximized = unsafe { IsZoomed(window) }.as_bool();
    let has_title = system::style(window) & WS_CAPTION.0 == WS_CAPTION.0;
    let display = system::areas(system::display(window));
    let places = system::seen(window).zip(display);
    places.is_some_and(|(seen, (display, _))| {
        points::is_full_screen(seen, display, is_maximized && has_title)
    })
}

/// The apps of Windows itself in which this key was tried: folders, films and music, pictures, and the terminal.
fn knows_f11(app: &str) -> bool {
    const TRIED: [&str; 4] = [
        "explorer.exe",
        "microsoft.zunemusic_8wekyb3d8bbwe!microsoft.zunemusic",
        "microsoft.windows.photos_8wekyb3d8bbwe!app",
        "microsoft.windowsterminal_8wekyb3d8bbwe!app",
    ];
    TRIED.contains(&app)
}

/// F11 does the opposite of what is there, so it is pressed only if that is wanted. In other apps it can mean anything, such as a
/// new chart.
pub fn full_screen(found: &Found, wanted: bool, signal: &Signal) -> Done {
    let window = found.window()?;
    if is_full_screen(window) == wanted {
        return Ok(None);
    }
    let shown = found.target.window.as_ref();
    let is_browser = shown.is_some_and(|it| it.address.is_some());
    if !is_browser && !knows_f11(&found.target.app.id) {
        let why = "On Windows I know the full screen of browsers, folders and a few apps of Windows only. In many other apps, \u{201c}press F11\u{201d} \
             or \u{201c}press escape\u{201d} does it.";
        return Err(Trouble::Failed(why.into()));
    }
    press_there(window, key(VK_F11.0), signal)?;
    match wait_until(SIGN * 3, || is_full_screen(window) == wanted) {
        true => Ok(None),
        false => Err(stays(!wanted)),
    }
}

/// It keeps its share of the display, or stays maximized.
pub fn next_display(found: &Found, signal: &Signal) -> Done {
    // SAFETY: takes nothing and only reads a setting.
    if unsafe { GetSystemMetrics(SM_CMONITORS) } < 2 {
        return Err(no_other_display());
    }
    let window = found.window()?;
    let before = system::display(window);
    let keys = Keys {
        other: true,
        shift: true,
        ..Keys::default()
    };
    press_there(window, chord(&keys, VK_RIGHT.0, false), signal)?;
    if wait_until(SIGN * 2, || system::display(window) != before) {
        return Ok(None);
    }
    Err(Trouble::Failed(
        "This window did not go to the other display.".into(),
    ))
}

/// Only this window gets the keys, and none of its questions.
fn press_there(window: HWND, input: Input, signal: &Signal) -> Result<(), Trouble> {
    bring(window, signal)?;
    let check = || {
        if !has_kept_up(window, SIGN) {
            return Err(Trouble::NoAnswer);
        }
        let is_in_front = || match front_window() {
            Some(front) if front == window => Ok(()),
            front => Err(Trouble::LostFocus(
                front.map(system::title).unwrap_or_default(),
            )),
        };
        is_in_front()?;
        nobody_holds(signal)?;
        is_in_front()
    };
    input::send(&[input], signal, check, |input| {
        post(input)?;
        let is_taken = has_taken(window, input.len(), BUSY);
        is_taken.then_some(()).ok_or(Trouble::Unclear)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In any other app the key can mean something else, and nobody has tried it there.
    #[test]
    fn full_screen_by_a_key_is_only_for_apps_in_which_it_was_tried() {
        assert!(knows_f11("explorer.exe"));
        assert!(knows_f11("microsoft.windowsterminal_8wekyb3d8bbwe!app"));
        for other in ["sheets.exe", "terminal.exe", "photos.exe", ""] {
            assert!(!knows_f11(other), "{other}");
        }
    }
}
