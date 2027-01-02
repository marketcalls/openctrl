//! A thread of its own on which the system can tell openctrl something at any time.

use objc2_core_foundation::{CFRetained, CFRunLoop};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// Listens until it is dropped.
pub struct Listener {
    run_loop: LoopHandle,
    thread: Option<JoinHandle<()>>,
}

/// The event loop of the thread, kept to end it from outside.
struct LoopHandle(CFRetained<CFRunLoop>);

// SAFETY: used only for `CFRunLoopStop`, which Apple documents as safe to call from other threads.
unsafe impl Send for LoopHandle {}

/// Given to the thread, which says with it that it can hear from now on.
pub struct Ready(Sender<LoopHandle>);

impl Ready {
    /// False if nobody waits for it any more.
    pub fn say(&self) -> bool {
        CFRunLoop::current().is_some_and(|it| self.0.send(LoopHandle(it)).is_ok())
    }
}

impl Listener {
    /// `listen` runs on the new thread: it says that it is ready, lets its event loop run, and comes back once that was stopped.
    /// Nothing if it comes back without having been ready.
    pub fn begin(name: &str, listen: impl FnOnce(&Ready) + Send + 'static) -> Option<Listener> {
        let (ready, started) = channel();
        let thread = thread::Builder::new()
            .name(name.into())
            .spawn(move || listen(&Ready(ready)))
            .ok()?;
        Some(Listener {
            run_loop: started.recv().ok()?,
            thread: Some(thread),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let Some(thread) = self.thread.take() else {
            return;
        };
        // Stopping does nothing if the loop has not begun yet, so ask until it has ended.
        while !thread.is_finished() {
            self.run_loop.0.stop();
            thread::sleep(Duration::from_millis(1));
        }
        let _ = thread.join();
    }
}
