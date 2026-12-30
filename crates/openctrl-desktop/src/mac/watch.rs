//! Listens to what an app says about its changes.

use super::ax::Element;
use super::quiet::Source;
use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopRunResult, CFRunLoopSource, CFString, kCFRunLoopDefaultMode,
};
use std::cell::RefCell;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ptr::{self, NonNull};
use std::time::{Duration, Instant};

/// Not the one for the caret or the selection, which says nothing about whether the app is done.
const CHANGES: [&str; 20] = [
    "AXValueChanged",
    "AXTitleChanged",
    "AXUIElementDestroyed",
    "AXCreated",
    "AXLayoutChanged",
    "AXLoadComplete",
    "AXWindowCreated",
    "AXWindowMoved",
    "AXWindowResized",
    "AXWindowMiniaturized",
    "AXFocusedWindowChanged",
    "AXFocusedUIElementChanged",
    "AXSelectedRowsChanged",
    "AXSelectedChildrenChanged",
    "AXRowCountChanged",
    "AXRowExpanded",
    "AXRowCollapsed",
    "AXSheetCreated",
    "AXMenuOpened",
    "AXMenuClosed",
];

/// The system hands news over one by one, and only when somebody listens. While an AI thinks, a lot of it can pile up. An app
/// that never stops talking gets no more time than this.
const ALL_OF_IT: Duration = Duration::from_millis(50);

/// Changes that nobody has asked for yet are kept, but not without end.
const MOST_KEPT: usize = 10_000;

type Heard = RefCell<Vec<(Instant, Source)>>;

/// Lives on the thread that made it, because that thread's event loop brings the news.
pub struct Watch {
    pub pid: u32,
    observer: CFRetained<AXObserver>,
    source: CFRetained<CFRunLoopSource>,
    run_loop: CFRetained<CFRunLoop>,
    /// In a box, because the observer knows its address.
    heard: Box<Heard>,
}

impl Watch {
    /// Nothing if the app does not let anybody listen.
    pub fn new(pid: u32) -> Option<Watch> {
        let mut observer: *mut AXObserver = ptr::null_mut();
        // SAFETY: `heard` has the right shape, and `observer` is a valid place for the answer.
        let error = unsafe {
            AXObserver::create(pid.cast_signed(), Some(heard), NonNull::from(&mut observer))
        };
        let observer = NonNull::new(observer).filter(|_| error == AXError::Success)?;
        // SAFETY: the system hands the observer over to the caller, who has to release it.
        let observer = unsafe { CFRetained::from_raw(observer) };
        // SAFETY: only reads a part of the observer.
        let source = unsafe { observer.run_loop_source() };
        let watch = Watch {
            pid,
            observer,
            source,
            run_loop: CFRunLoop::current()?,
            heard: Box::default(),
        };
        let app = Element::app(pid);
        let place = ptr::from_ref(&*watch.heard).cast_mut().cast::<c_void>();
        for change in CHANGES {
            // An app that does not know one of them only answers with an error.
            // SAFETY: the place is valid until the source is taken off the event loop, in `drop`.
            unsafe {
                watch.observer.add_notification(
                    app.raw(),
                    &CFString::from_static_str(change),
                    place,
                );
            }
        }
        // SAFETY: a constant of the system.
        let mode = unsafe { kCFRunLoopDefaultMode };
        watch.run_loop.add_source(Some(&watch.source), mode);
        Some(watch)
    }

    /// Whether something changes, at most this long from now on. Whoever listens later still gets to know of it.
    pub fn hears(&self, limit: Duration) -> bool {
        let count = || self.heard.borrow().len();
        let (before, end) = (count(), Instant::now() + limit);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            listen(left);
            if count() > before || left.is_zero() {
                return count() > before;
            }
        }
    }

    /// Waits for the next change, and at most this long. Gives back everything since the last call.
    pub fn listen(&self, limit: Duration) -> Vec<(Instant, Source)> {
        listen(limit);
        let end = Instant::now() + ALL_OF_IT;
        while take_one() && Instant::now() < end {}
        self.heard.take()
    }
}

/// Lets one more piece of news in that is already there. False if there is none.
fn take_one() -> bool {
    // SAFETY: a constant of the system.
    let mode = unsafe { kCFRunLoopDefaultMode };
    CFRunLoop::run_in_mode(mode, 0.0, true) == CFRunLoopRunResult::HandledSource
}

/// Lets news come in. Comes back at the first one, or after this time.
pub fn listen(limit: Duration) {
    // SAFETY: a constant of the system.
    let mode = unsafe { kCFRunLoopDefaultMode };
    let start = Instant::now();
    CFRunLoop::run_in_mode(mode, limit.as_secs_f64(), true);
    // Without anything to listen to, it comes back at once.
    if start.elapsed() < Duration::from_millis(1) && !limit.is_zero() {
        std::thread::sleep(limit.min(Duration::from_millis(5)));
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: a constant of the system.
        let mode = unsafe { kCFRunLoopDefaultMode };
        // After this the system cannot call `heard` any more, so the box may go.
        self.run_loop.remove_source(Some(&self.source), mode);
        self.source.invalidate();
    }
}

unsafe extern "C-unwind" fn heard(
    _: NonNull<AXObserver>,
    element: NonNull<AXUIElement>,
    _: NonNull<CFString>,
    place: *mut c_void,
) {
    // SAFETY: `Watch::new` passes its own box and keeps it for as long as this can be called, on the same thread.
    let heard = unsafe { &*place.cast::<Heard>() };
    // SAFETY: the system passes a valid element.
    let element = Element::from_raw(unsafe { element.as_ref() });
    let mut hasher = DefaultHasher::new();
    element.hash(&mut hasher);
    let mut heard = heard.borrow_mut();
    if heard.len() < MOST_KEPT {
        heard.push((Instant::now(), hasher.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_does_not_exist_cannot_keep_openctrl_waiting() {
        let start = Instant::now();
        if let Some(watch) = Watch::new(i32::MAX.cast_unsigned()) {
            assert_eq!(watch.listen(Duration::from_millis(50)), []);
        }
        listen(Duration::from_millis(50));
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
