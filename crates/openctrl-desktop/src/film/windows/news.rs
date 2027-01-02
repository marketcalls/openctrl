//! Hears from Windows which windows appear and move. Somebody looks ten times a second, and much can happen in between.

use super::between::{Bell, Running};
use super::hidden::Seen;
use super::own::{Own, is_own};
use super::sight::{Sight, is_shown};
use crate::film::Trouble;
use crate::microphone::prepare;
use crate::windows::system;
use crate::windows::taking::number;
use crate::windows::watch::listen;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, OBJID_WINDOW,
    WINEVENT_OUTOFCONTEXT,
};

/// So long the thread may take to begin.
const PATIENCE: Duration = Duration::from_secs(5);
/// The thread looks this often whether it is still wanted.
const TURN: Duration = Duration::from_millis(50);
/// Nobody moves so many windows between two looks. If nobody takes them any more, they must not fill the memory.
const MOST: usize = 2_000;
/// Nothing else is of interest: what opens, what an app from the store shows after it has begun, and what moves.
const EVENTS: [u32; 3] = [
    EVENT_OBJECT_SHOW,
    EVENT_OBJECT_UNCLOAKED,
    EVENT_OBJECT_LOCATIONCHANGE,
];

/// Listens until it is dropped.
pub struct News {
    passed: Arc<Mutex<Vec<Seen>>>,
    _running: Running,
}

struct Listener {
    own: Arc<Own>,
    sight: Sight,
    /// What is known of a window that moves, because that happens a hundred times a second.
    moving: HashMap<u64, Seen>,
    passed: Arc<Mutex<Vec<Seen>>>,
}

thread_local! {
    /// Windows gives the function below nothing to know its listener by, but always calls it on the thread that asked.
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

fn lock(passed: &Mutex<Vec<Seen>>) -> MutexGuard<'_, Vec<Seen>> {
    passed.lock().unwrap_or_else(PoisonError::into_inner)
}

impl News {
    /// New windows of openctrl are taken out of the pictures as soon as they appear.
    pub fn open(own: &Arc<Own>) -> Result<News, Trouble> {
        let bell = Arc::new(Bell::default());
        let news = News {
            passed: Arc::default(),
            _running: Running(bell.clone()),
        };
        let listener = Listener {
            own: own.clone(),
            sight: Sight::default(),
            moving: HashMap::new(),
            passed: news.passed.clone(),
        };
        let (began, has_begun) = channel();
        let work = move || {
            system::count_in_pixels();
            prepare();
            LISTENER.set(Some(listener));
            // SAFETY: `on_event` has the right shape and uses only what belongs to this thread.
            let hook = |event| unsafe {
                SetWinEventHook(
                    event,
                    event,
                    None,
                    Some(on_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT,
                )
            };
            let hooks = EVENTS.map(hook);
            let _ = began.send(hooks.iter().all(|it| !it.is_invalid())); // whoever asked may have given up
            while !bell.is_over() {
                listen(TURN);
            }
            for hook in hooks.into_iter().filter(|it| !it.is_invalid()) {
                // SAFETY: set by this thread and taken off once.
                let _ = unsafe { UnhookWinEvent(hook) };
            }
            LISTENER.set(None);
        };
        let thread = thread::Builder::new().name("recording new windows".into());
        thread
            .spawn(work)
            .map_err(|why| Trouble::Failed(why.to_string()))?;
        match has_begun.recv_timeout(PATIENCE) {
            Ok(true) => Ok(news),
            _ => Err(Trouble::Failed(
                "Windows does not say which windows open".into(),
            )),
        }
    }

    /// Everything that appeared or moved since the last time, also if it is still there.
    pub fn take(&self) -> Vec<Seen> {
        std::mem::take(&mut *lock(&self.passed))
    }
}

impl Listener {
    fn hear(&mut self, event: u32, window: HWND) {
        if system::root(window) != window {
            return;
        }
        let moves = event == EVENT_OBJECT_LOCATIONCHANGE;
        if is_own(window) {
            if !moves {
                self.own.leave_out(window); // and the next look asks again what came of it
            }
            return;
        }
        // One that has just appeared may be gone again. One that moves can be one that nobody sees.
        if !moves || is_shown(window) {
            self.note(window, moves);
        }
    }

    fn note(&mut self, window: HWND, moves: bool) {
        let Some(area) = system::seen(window).filter(|it| !it.is_empty()) else {
            return;
        };
        let number = number(window);
        let known = self.moving.get(&number).filter(|_| moves);
        let seen = known.map(|it| Seen { area, ..it.clone() });
        let Some(seen) = seen.or_else(|| self.sight.of(window, area)) else {
            return;
        };
        if self.moving.len() > MOST {
            self.moving.clear();
        }
        if !seen.is_unknown {
            self.moving.insert(number, seen.clone());
        }
        let mut passed = lock(&self.passed);
        let is_last = |it: &Seen| it.window.number == number && it.area == area;
        if passed.len() < MOST && !passed.last().is_some_and(is_last) {
            passed.push(seen);
        }
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if object != OBJID_WINDOW.0 || child != 0 || window.is_invalid() {
        return;
    }
    LISTENER.with(|listener| {
        // Windows calls this only while the thread listens, so nobody else has it.
        if let Ok(mut listener) = listener.try_borrow_mut()
            && let Some(listener) = &mut *listener
        {
            listener.hear(event, window);
        }
    });
}
