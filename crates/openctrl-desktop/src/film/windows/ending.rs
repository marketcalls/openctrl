//! What ends a recording although nobody said so: the computer is locked, or it goes to sleep. Then the screen shows nothing of the
//! person's any more, and what was recorded up to then is kept.

use super::between::{Bell, Running};
use crate::film::Trouble;
use crate::film::pieces::{Piece, Pieces};
use crate::microphone::prepare;
use crate::session::StayAwake;
use openctrl_core::film::Source;
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification,
};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTSActive, WTSFreeMemory, WTSINFOEXW,
    WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMSUSPEND};
use windows::core::PWSTR;

const LOCKED: &str =
    "The computer was locked, so the recording ended. Everything up to then is kept.";
const SLEEPS: &str =
    "The computer went to sleep, so the recording ended. Everything up to then is kept.";

/// So often it looks whether the computer was locked.
const TURN: Duration = Duration::from_millis(250);

/// Ends the recording when nobody is there any more, and keeps the display on until then, because somebody who only watches or speaks
/// presses nothing. All sources of one recording share it, so it is also there if only a sound is recorded.
pub struct Watch {
    _running: Running,
    _until_sleep: UntilSleep,
}

impl Watch {
    pub fn new(pieces: &Pieces) -> Result<Watch, Trouble> {
        let bell = Arc::new(Bell::default());
        let watch = Watch {
            _running: Running(bell.clone()),
            _until_sleep: UntilSleep::new(pieces),
        };
        let pieces = pieces.clone();
        let work = move || {
            prepare();
            let _awake = StayAwake::new();
            while !bell.is_over() {
                if is_locked() {
                    pieces.give(Piece::Lost(Source::Screen, LOCKED.into()));
                    return;
                }
                bell.wait(TURN);
            }
        };
        let thread = thread::Builder::new().name("recording ends".into());
        thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        Ok(watch)
    }
}

/// Whether the person has locked the computer, or somebody else is signed in now. The question whether a program may change the
/// computer also covers the screen, but that is soon over, and so the recording goes on behind it.
fn is_locked() -> bool {
    let (mut place, mut length) = (PWSTR::null(), 0);
    // SAFETY: both are valid places for the answers. Without a server it is this computer.
    let known = unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut place,
            &mut length,
        )
    };
    if known.is_err() || place.is_null() {
        return false;
    }
    let is_whole = length as usize >= size_of::<WTSINFOEXW>();
    // SAFETY: for this question the answer is one of these, and it is given back once.
    let about = unsafe {
        let about = (is_whole).then(|| place.0.cast::<WTSINFOEXW>().read_unaligned());
        WTSFreeMemory(place.0.cast());
        about
    };
    about.filter(|it| it.Level == 1).is_some_and(|about| {
        // SAFETY: the level says that it is this one of the union.
        let session = unsafe { about.Data.WTSInfoExLevel1 };
        session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32 || session.SessionState != WTSActive
    })
}

/// Everybody who wants to know when the computer goes to sleep.
static WAITING: Mutex<Vec<(u64, Pieces)>> = Mutex::new(Vec::new());

fn waiting() -> MutexGuard<'static, Vec<(u64, Pieces)>> {
    WAITING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends the recording as soon as the computer goes to sleep, as long as this lives. Nobody would know when something was recorded that
/// comes after a night.
struct UntilSleep(u64);

impl UntilSleep {
    fn new(pieces: &Pieces) -> UntilSleep {
        static TOLD: Once = Once::new();
        TOLD.call_once(|| {
            // It lives until the program ends, and so long Windows may tell.
            let who = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
                Callback: Some(on_power),
                Context: std::ptr::null_mut(),
            }));
            let mut number = std::ptr::null_mut();
            // SAFETY: `who` lives for ever, and the number has a place to go. Without it, the recording goes on after the sleep.
            let _ = unsafe {
                PowerRegisterSuspendResumeNotification(
                    DEVICE_NOTIFY_CALLBACK,
                    HANDLE((&raw mut *who).cast()),
                    &mut number,
                )
            };
        });
        let mut waiting = waiting();
        let number = waiting.last().map_or(0, |it| it.0 + 1);
        waiting.push((number, pieces.clone()));
        UntilSleep(number)
    }
}

impl Drop for UntilSleep {
    fn drop(&mut self) {
        waiting().retain(|it| it.0 != self.0);
    }
}

unsafe extern "system" fn on_power(_: *const c_void, what: u32, _: *const c_void) -> u32 {
    if what == PBT_APMSUSPEND {
        for (_, pieces) in waiting().iter() {
            // Only the first reason counts, so it does no harm to say it several times.
            pieces.give(Piece::Lost(Source::Screen, SLEEPS.into()));
        }
    }
    0
}
