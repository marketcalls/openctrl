//! What Windows asks openctrl about each event of the keyboard and the mouse, before an app gets it.
//!
//! Microsoft says that nothing comes in between the events of one `SendInput`. But between two of them Windows asks every program
//! that watches the mouse, and while it waits for the answer, the hand of the person moves on. Then a press lands where their mouse is,
//! although it carries a place of its own. So openctrl does not watch the mouse at the moment of its own presses.

use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    HHOOK, HOOKPROC, PostThreadMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL,
    WINDOWS_HOOK_ID, WM_APP,
};

/// A watcher that gets this has to call [`Mouse::renew`].
pub const LOOK_AGAIN: u32 = WM_APP + 1;

/// How long a press waits until nobody is asked any more. A watcher needs less than a thousandth of a second for that.
const LETS_GO: Duration = Duration::from_millis(200);

/// Windows asks a function of this thread while this lives.
pub struct Hook(HHOOK);

impl Hook {
    pub fn set(about: WINDOWS_HOOK_ID, ask: HOOKPROC) -> Option<Hook> {
        // SAFETY: whoever calls this gives a function of the right shape that uses only what belongs to this thread.
        unsafe { SetWindowsHookExW(about, ask, None, 0) }
            .ok()
            .map(Hook)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: set by this thread and taken off once.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

/// All watchers of the mouse.
struct Watchers {
    /// So many inputs of openctrl are just going out.
    presses: usize,
    /// The number of each thread, and whether Windows asks it now.
    asked: Vec<(u32, bool)>,
}

static WATCHERS: Mutex<Watchers> = Mutex::new(Watchers {
    presses: 0,
    asked: Vec::new(),
});
static HAS_LET_GO: Condvar = Condvar::new();

fn watchers() -> MutexGuard<'static, Watchers> {
    WATCHERS.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Watchers {
    fn tell_all(&self) {
        for (thread, _) in &self.asked {
            // SAFETY: only a number goes to the thread. A watcher leaves the list before its thread ends.
            let _ = unsafe { PostThreadMessageW(*thread, LOOK_AGAIN, WPARAM(0), LPARAM(0)) };
        }
    }

    fn note(&mut self, thread: u32, is_asked: bool) {
        self.asked.retain(|it| it.0 != thread);
        self.asked.push((thread, is_asked));
    }
}

/// One watcher of the mouse. It stays on the thread that began it.
pub struct Mouse {
    ask: HOOKPROC,
    thread: u32,
    hook: Option<Hook>,
}

impl Mouse {
    /// Nothing if Windows does not allow it.
    pub fn watch(ask: HOOKPROC) -> Option<Mouse> {
        let mut mouse = Mouse {
            ask,
            // SAFETY: only gives back a number.
            thread: unsafe { GetCurrentThreadId() },
            hook: None,
        };
        mouse.renew().then_some(mouse)
    }

    /// Windows takes a watcher off without a word if it was slow, so this puts it back. Not while openctrl presses something. Gives back
    /// whether all is as it should be.
    pub fn renew(&mut self) -> bool {
        // Nobody can begin a press between the question and the answer.
        let mut watchers = watchers();
        let may_watch = watchers.presses == 0;
        // The new one first, so that there is always one.
        let new = may_watch
            .then(|| Hook::set(WH_MOUSE_LL, self.ask))
            .flatten();
        let old = self.hook.take().filter(|_| may_watch);
        self.hook = new.or(old);
        watchers.note(self.thread, self.hook.is_some());
        HAS_LET_GO.notify_all();
        self.hook.is_some() == may_watch
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        self.hook = None;
        watchers().asked.retain(|it| it.0 != self.thread);
        HAS_LET_GO.notify_all();
    }
}

/// While this lives, Windows asks nobody in openctrl about the mouse.
pub struct Undisturbed(());

/// Only for trying: what happened before this was written.
pub static KEEPS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Undisturbed {
    pub fn begin() -> Undisturbed {
        if KEEPS.load(std::sync::atomic::Ordering::SeqCst) {
            watchers().presses += 1;
            return Undisturbed(());
        }
        let mut watchers = watchers();
        watchers.presses += 1;
        watchers.tell_all();
        let is_asked = |it: &mut Watchers| it.asked.iter().any(|it| it.1);
        // If one does not let go in time, the press goes out all the same. It carries its place, and that is nearly always enough.
        let _ = HAS_LET_GO.wait_timeout_while(watchers, LETS_GO, is_asked);
        Undisturbed(())
    }
}

impl Drop for Undisturbed {
    fn drop(&mut self) {
        let mut watchers = watchers();
        watchers.presses = watchers.presses.saturating_sub(1);
        if KEEPS.load(std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        watchers.tell_all();
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::time::Instant;

    /// Whether Windows asks somebody in openctrl about the mouse, or comes to that within a while.
    fn is_asked(wanted: bool) -> bool {
        let end = Instant::now() + Duration::from_secs(2);
        while watchers().asked.iter().any(|it| it.1) != wanted && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        watchers().asked.iter().any(|it| it.1)
    }

    #[test]
    #[ignore = "watches the mouse, so only on a real desktop"]
    fn nobody_is_asked_about_the_mouse_while_openctrl_presses() {
        use crate::windows::stop::StopWatch;
        use openctrl_core::screen::Signal;
        let watch = StopWatch::for_task(Signal::default()).unwrap();
        assert!(is_asked(true));
        let (first, second) = (Undisturbed::begin(), Undisturbed::begin());
        assert!(!is_asked(false));
        drop(first);
        // Also not when the watcher puts itself back, as it does every second.
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!is_asked(false));
        drop(second);
        assert!(is_asked(true));
        drop(watch);
        assert!(watchers().asked.is_empty());
    }
}
