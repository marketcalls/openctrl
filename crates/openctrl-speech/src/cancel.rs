//! The person changed their mind.

use std::sync::Arc;
use tokio::sync::watch;

/// Ends a download from another thread. What is there so far stays, so that it can go on later.
#[derive(Clone, Default)]
pub struct Cancel(Arc<watch::Sender<bool>>);

impl Cancel {
    pub fn now(&self) {
        self.0.send_replace(true);
    }

    pub fn is_set(&self) -> bool {
        *self.0.borrow()
    }

    pub(crate) async fn wait(&self) {
        // It cannot fail, because this end is still here.
        let _ = self.0.subscribe().wait_for(|cancelled| *cancelled).await;
    }
}
