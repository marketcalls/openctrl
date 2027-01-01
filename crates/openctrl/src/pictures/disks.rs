//! Asks the disk where a saved file is, and does not wait for ever. A folder on the network or in the cloud may never answer, and nobody
//! can stop a thread that waits for it. So it is left alone with that, and the folder is not asked again as long as it still waits.

use super::desk::Desk;
use super::locked;
use openctrl_core::album::{SavedFile, Whereabouts};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak, mpsc};
use std::thread;
use std::time::Duration;

/// For a small picture, and many of them are shown.
pub const FOR_A_CARD: Duration = Duration::from_secs(2);
/// For somebody who wants to do something with this one. A disk that sleeps needs some seconds.
pub const FOR_THE_PERSON: Duration = Duration::from_secs(10);

/// Folders that did not answer in time, each with what its thread holds until it is over.
#[derive(Default)]
pub struct Disks(Mutex<HashMap<PathBuf, Weak<()>>>);

impl Disks {
    pub fn look(&self, saved: &SavedFile, desk: &Arc<dyn Desk>, at_most: Duration) -> Whereabouts {
        let folder = saved.file.parent().unwrap_or(&saved.file).to_path_buf();
        let hangs = |it: &Weak<()>| it.strong_count() > 0;
        if locked(&self.0).get(&folder).is_some_and(hangs) {
            return Whereabouts::OutOfReach;
        }
        let waits = Arc::new(());
        let is_waiting = Arc::downgrade(&waits);
        let (send, found) = mpsc::channel();
        let (desk, saved) = (desk.clone(), saved.clone());
        let look = move || {
            let _ = send.send(desk.look(&saved)); // nobody waits any more
            drop(waits);
        };
        let began = thread::Builder::new().spawn(look);
        let found = began.ok().and_then(|_| found.recv_timeout(at_most).ok());
        found.unwrap_or_else(|| {
            locked(&self.0).insert(folder, is_waiting);
            Whereabouts::OutOfReach
        })
    }
}
