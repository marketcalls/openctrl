//! Listens to what an app says about its changes.

use super::ax::Element;
use super::listener::{Listener, Ready};
use super::quiet::Source;
use objc2_application_services::{AXError, AXObserver, AXUIElement};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFString, kCFRunLoopDefaultMode};
use std::cell::RefCell;
use std::ffi::c_void;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::iter;
use std::ptr::{self, NonNull};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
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

/// Changes that nobody has asked for yet are kept, but not without end.
const MOST_KEPT: usize = 10_000;

/// How often this thread looks after its own event loop while it waits for news.
const TURN: Duration = Duration::from_millis(15);

/// When it was, and what has changed.
type News = (Instant, Source);

/// Has a thread of its own. The system hands news over only while somebody listens, and does not say how old it is. So if nobody
/// listened while an AI thinks, all that had changed until then would seem to have happened at once, and a clock that ticks would
/// look like a page that has just loaded.
pub struct Watch {
    pub pid: u32,
    news: Receiver<News>,
    /// Heard by somebody who only wanted to know that something changes.
    kept: RefCell<Vec<News>>,
    /// Ends with this.
    _listener: Listener,
}

impl Watch {
    /// Nothing if the app does not let anybody listen.
    pub fn new(pid: u32) -> Option<Watch> {
        Watch::by(pid, move |news, ready| hear(pid, news, ready))
    }

    fn by(
        pid: u32,
        hear: impl FnOnce(&SyncSender<News>, &Ready) + Send + 'static,
    ) -> Option<Watch> {
        let (send, news) = sync_channel(MOST_KEPT);
        Some(Watch {
            pid,
            news,
            kept: RefCell::default(),
            _listener: Listener::begin("changes", move |ready| hear(&send, ready))?,
        })
    }

    /// One that hears only what a test tells it.
    #[cfg(test)]
    pub fn told(pid: u32) -> (SyncSender<News>, Watch) {
        let (give, take) = sync_channel(1);
        let hear = move |news: &SyncSender<News>, ready: &Ready| {
            give.send(news.clone()).unwrap();
            ready.say();
        };
        let watch = Watch::by(pid, hear).unwrap();
        (take.recv().unwrap(), watch)
    }

    /// Whether something changes, at most this long from now on, or has changed since somebody last asked. Whoever listens later
    /// still gets to know of it.
    pub fn hears(&self, limit: Duration) -> bool {
        let news = self.wait(limit);
        let hears = !news.is_empty();
        let mut kept = self.kept.borrow_mut();
        let room = MOST_KEPT.saturating_sub(kept.len());
        kept.extend(news.into_iter().take(room));
        hears
    }

    /// Everything since the last call. If that is nothing, it waits for the next change, and at most this long.
    pub fn listen(&self, limit: Duration) -> Vec<News> {
        let mut news = self.kept.take();
        let limit = match news.is_empty() {
            true => limit,
            false => Duration::ZERO,
        };
        news.extend(self.wait(limit));
        news
    }

    fn wait(&self, limit: Duration) -> Vec<News> {
        let end = Instant::now() + limit;
        loop {
            // What the system tells this thread itself, such as which app is in front.
            listen(Duration::ZERO);
            let left = end.saturating_duration_since(Instant::now());
            match self.news.recv_timeout(left.min(TURN)) {
                // An app that never stops talking is not listened to without end.
                Ok(first) => {
                    let others = self.news.try_iter().take(MOST_KEPT);
                    return iter::once(first).chain(others).collect();
                }
                Err(_) if left.is_zero() => return Vec::new(),
                Err(RecvTimeoutError::Timeout) => {}
                // The app is gone, and nothing comes from it any more.
                Err(RecvTimeoutError::Disconnected) => listen(left),
            }
        }
    }
}

/// Listens to this app until the event loop of the thread is stopped.
fn hear(pid: u32, news: &SyncSender<News>, ready: &Ready) {
    let mut observer: *mut AXObserver = ptr::null_mut();
    // SAFETY: `heard` has the right shape, and `observer` is a valid place for the answer.
    let error =
        unsafe { AXObserver::create(pid.cast_signed(), Some(heard), NonNull::from(&mut observer)) };
    let observer = NonNull::new(observer).filter(|_| error == AXError::Success);
    let (Some(observer), Some(run_loop)) = (observer, CFRunLoop::current()) else {
        return;
    };
    // SAFETY: the system hands the observer over to the caller, who has to release it.
    let observer = unsafe { CFRetained::from_raw(observer) };
    let app = Element::app(pid);
    let place = ptr::from_ref(news).cast_mut().cast::<c_void>();
    for change in CHANGES {
        // An app that does not know one of them only answers with an error.
        // SAFETY: the place is valid until the source is taken off the event loop below.
        unsafe { observer.add_notification(app.raw(), &CFString::from_static_str(change), place) };
    }
    // SAFETY: only reads a part of the observer, and the mode is a constant of the system.
    let (source, mode) = unsafe { (observer.run_loop_source(), kCFRunLoopDefaultMode) };
    run_loop.add_source(Some(&source), mode);
    if ready.say() {
        CFRunLoop::run();
    }
    // After this the system cannot call `heard` any more.
    run_loop.remove_source(Some(&source), mode);
    source.invalidate();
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

unsafe extern "C-unwind" fn heard(
    _: NonNull<AXObserver>,
    element: NonNull<AXUIElement>,
    _: NonNull<CFString>,
    place: *mut c_void,
) {
    // SAFETY: `hear` passes what it was given and keeps it for as long as this can be called, on the same thread.
    let news = unsafe { &*place.cast::<SyncSender<News>>() };
    // SAFETY: the system passes a valid element.
    let element = Element::from_raw(unsafe { element.as_ref() });
    let mut hasher = DefaultHasher::new();
    element.hash(&mut hasher);
    // If there is no room any more, openctrl has not asked for a long time and knows enough.
    let _ = news.try_send((Instant::now(), hasher.finish()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::thread;

    #[test]
    fn a_process_that_does_not_exist_cannot_keep_openctrl_waiting() {
        let start = Instant::now();
        if let Some(watch) = Watch::new(i32::MAX.cast_unsigned()) {
            assert_eq!(watch.listen(Duration::from_millis(50)), []);
        }
        listen(Duration::from_millis(50));
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    /// An app that says five things, one after the other, and is gone then. Comes back when it is.
    fn gone_after_five() -> Watch {
        let (over, is_over) = channel();
        let hear = move |news: &SyncSender<News>, ready: &Ready| {
            ready.say();
            for source in 0..5 {
                news.send((Instant::now(), source)).unwrap();
                thread::sleep(Duration::from_millis(20));
            }
            over.send(()).unwrap();
        };
        let watch = Watch::by(1, hear).unwrap();
        is_over.recv().unwrap();
        watch
    }

    #[test]
    fn what_changed_while_nobody_asked_keeps_its_own_time() {
        let heard = gone_after_five().listen(Duration::ZERO);
        let sources: Vec<_> = heard.iter().map(|it| it.1).collect();
        assert_eq!(sources, [0, 1, 2, 3, 4]);
        let apart = heard.windows(2).map(|two| two[1].0 - two[0].0);
        for apart in apart {
            assert!(apart >= Duration::from_millis(20), "{apart:?}");
        }
    }

    #[test]
    fn whoever_listens_later_still_gets_to_know_of_it() {
        let watch = gone_after_five();
        assert!(watch.hears(Duration::from_secs(5)));
        assert!(!watch.hears(Duration::ZERO));
        assert_eq!(watch.listen(Duration::from_secs(5)).len(), 5);
        // Nothing can come any more, and still it waits as long as it was told.
        let start = Instant::now();
        assert_eq!(watch.listen(Duration::from_millis(60)), []);
        assert!(start.elapsed() >= Duration::from_millis(60));
    }
}
