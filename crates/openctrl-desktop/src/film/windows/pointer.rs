//! Where the pointer is, what it looks like, and its clicks. Windows is asked for the place again and again. The clicks are heard,
//! because one that is short would be missed. Nobody listens to a key.

use super::between::{Bell, Between, Running};
use super::follow::{Follow, Look};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Opened;
use crate::windows::system;
use crate::windows::watch::listen;
use openctrl_core::film::{Button, Pointed, Shape};
use std::cell::RefCell;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, CallNextHookEx, GetCursorInfo, HC_ACTION, HCURSOR, HHOOK,
    IDC_ARROW, IDC_CROSS, IDC_HAND, IDC_IBEAM, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE,
    LoadCursorW, MSLLHOOKSTRUCT, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN, WM_RBUTTONUP,
    WM_XBUTTONDOWN, WM_XBUTTONUP,
};

/// So often Windows is asked where it is. More nobody sees, and the pointer is moved on between two places when it is drawn.
const EVERY: Duration = Duration::from_millis(16);
/// Windows takes a listener off without a word if it was slow a few times. So it is put back this often.
const RENEWED: Duration = Duration::from_secs(1);

/// What was pressed or let go, where, and when, by the clock of the system.
type Click = (Duration, (i32, i32), Pointed);

thread_local! {
    /// Windows gives the function below nothing to know its listener by, but always calls it on the thread that asked.
    static CLICKS: RefCell<Vec<Click>> = const { RefCell::new(Vec::new()) };
}

pub fn open(between: &Arc<Between>, pieces: &Pieces) -> Result<Opened, Trouble> {
    let bell = Arc::new(Bell::default());
    let running = Running(bell.clone());
    let (between, pieces) = (between.clone(), pieces.clone());
    let work = move || {
        system::count_in_pixels();
        follow(&between, &pieces, &bell);
    };
    let thread = thread::Builder::new().name("recording pointer".into());
    thread
        .spawn(work)
        .map_err(|why| Trouble::Failed(why.to_string()))?;
    Ok(Box::new(running))
}

fn follow(between: &Between, pieces: &Pieces, bell: &Bell) {
    let (known, mut follow) = (known(), Follow::default());
    let (mut hook, mut renewed) = (Hook::new(), Instant::now());
    while !bell.is_over() {
        if renewed.elapsed() > RENEWED {
            drop(hook.take());
            (hook, renewed) = (Hook::new(), Instant::now());
        }
        let clicks = CLICKS.take().into_iter();
        let now = super::system::stamp();
        let (place, look) = look(&known);
        let moved = follow.next(place, look).map(|what| (now, place, what));
        for (at, place, what) in clicks.chain(moved) {
            // What is from before the recording is wanted by nobody.
            let Some(at) = pieces.clock().of_system(at) else {
                continue;
            };
            let (x, y) = between.scale().point(place);
            pieces.give(Piece::Pointer { at, x, y, what });
        }
        hear_for(EVERY);
    }
}

/// A mouse that moves wakes this thread up to a thousand times a second, and nobody needs its place so often.
fn hear_for(length: Duration) {
    let end = Instant::now() + length;
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return;
        }
        listen(left.max(Duration::from_millis(1))); // less than that counts as nothing
    }
}

/// Where the pointer is on all displays together, in pixels, and what it looks like.
fn look(known: &[(HCURSOR, Shape)]) -> ((i32, i32), Look) {
    let mut pointer = CURSORINFO {
        cbSize: size_of::<CURSORINFO>() as u32,
        ..CURSORINFO::default()
    };
    // SAFETY: `pointer` is a valid place for the answer and says how large it is. While the computer is locked there is none.
    let is_there = unsafe { GetCursorInfo(&mut pointer) }.is_ok();
    let place = (pointer.ptScreenPos.x, pointer.ptScreenPos.y);
    // An app can hide it, such as one that plays a video, and a finger or a pen has none.
    if !is_there || pointer.flags != CURSOR_SHOWING {
        return (place, Look::Nothing);
    }
    let found = known.iter().find(|it| it.0 == pointer.hCursor);
    // Many apps bring their own. Nobody can say what such a picture means.
    (place, Look::Like(found.map_or(Shape::Arrow, |it| it.1)))
}

/// Those that every app gets from Windows.
fn known() -> Vec<(HCURSOR, Shape)> {
    let all = [
        (IDC_ARROW, Shape::Arrow),
        (IDC_HAND, Shape::Hand),
        (IDC_IBEAM, Shape::Text),
        (IDC_CROSS, Shape::Cross),
        (IDC_SIZEWE, Shape::Across),
        (IDC_SIZENWSE, Shape::Across),
        (IDC_SIZENESW, Shape::Across),
        (IDC_SIZENS, Shape::Down),
    ];
    let all = all.into_iter().filter_map(|(name, shape)| {
        // SAFETY: names of the system. These belong to it and are never given back.
        Some((unsafe { LoadCursorW(None, name) }.ok()?, shape))
    });
    all.collect()
}

/// Hears the buttons of the mouse until it is dropped. Without it, the video has no clicks.
struct Hook(HHOOK);

impl Hook {
    fn new() -> Option<Hook> {
        // SAFETY: `on_mouse` has the right shape, and this thread listens as long as the hook is there.
        unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(on_mouse), None, 0) }
            .ok()
            .map(Hook)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: set by this thread and taken off once. One that Windows took off already only gives an error.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// The whole computer waits for this, so it only writes something down. It holds nothing back.
unsafe extern "system" fn on_mouse(code: i32, message: WPARAM, about: LPARAM) -> LRESULT {
    let what = match message.0 as u32 {
        WM_LBUTTONDOWN => Some(Pointed::Pressed(Button::Left)),
        WM_LBUTTONUP => Some(Pointed::Released(Button::Left)),
        WM_RBUTTONDOWN => Some(Pointed::Pressed(Button::Right)),
        WM_RBUTTONUP => Some(Pointed::Released(Button::Right)),
        WM_MBUTTONDOWN | WM_XBUTTONDOWN => Some(Pointed::Pressed(Button::Other)),
        WM_MBUTTONUP | WM_XBUTTONUP => Some(Pointed::Released(Button::Other)),
        _ => None,
    };
    if code == HC_ACTION as i32
        && let Some(what) = what
    {
        // SAFETY: for this code Windows passes such a struct, which lives during the call.
        let place = unsafe { (*(about.0 as *const MSLLHOOKSTRUCT)).pt };
        let click = (super::system::stamp(), (place.x, place.y), what);
        CLICKS.with(|clicks| {
            if let Ok(mut clicks) = clicks.try_borrow_mut() {
                clicks.push(click);
            }
        });
    }
    // SAFETY: passes on exactly what came.
    unsafe { CallNextHookEx(None, code, message, about) }
}
