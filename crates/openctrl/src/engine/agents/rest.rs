//! A coding agent can announce more slides and never send them, because it was ended or has forgotten it. Then nothing opens, and nobody
//! else would tell the person where their slides are.

use super::super::{Now, Task, Visits, lock};
use crate::slides::{Deed, Slides};
use openctrl_core::{Progress, Scene};
use openctrl_ui::Show;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime};

/// As often openctrl looks again if the person is in the middle of something in the bar.
const MOST_TRIES: usize = 10;

/// What one call has left unfinished.
pub(super) struct Rest {
    pub agent: String,
    pub deed: Deed,
    /// When these slides came. The next ones are waited for by their own call.
    pub since: SystemTime,
}

impl Rest {
    /// Waits on a thread of its own, so long after the last call of this agent, and then says it in the bar.
    pub(super) fn wait(
        self,
        thinks: Duration,
        slides: Arc<Slides>,
        task: Arc<Mutex<Task>>,
        visits: Visits,
    ) {
        // Without a thread nobody says it, and the file is there all the same.
        let _ = thread::Builder::new().spawn(move || {
            let (mut tries, mut left) = (0, thinks);
            while tries < MOST_TRIES {
                thread::sleep(left);
                let mut task = lock(&task);
                if !self.is_the_last(&task) {
                    return;
                }
                left = self.still_thinks(&task, thinks);
                if !left.is_zero() {
                    continue;
                }
                if !task.is_used && matches!(task.now, Now::Finished) {
                    return self.tell(&mut task, &slides, &visits);
                }
                (tries, left) = (tries + 1, thinks);
            }
        });
    }

    /// Not if more slides came, and not if the person has taken them back.
    fn is_the_last(&self, task: &Task) -> bool {
        let growing = task.lately.growing(&self.agent);
        growing.is_some_and(|(deed, since)| deed == self.deed && since == self.since)
    }

    /// An agent can read and look as long as it likes before it sends the next ones.
    fn still_thinks(&self, task: &Task, thinks: Duration) -> Duration {
        let calls = task.agents.values().filter(|it| it.name == self.agent);
        let last = calls.map(|it| it.since).chain([self.since]).max();
        let ago = last.and_then(|last| last.elapsed().ok());
        ago.map_or(Duration::ZERO, |ago| thinks.saturating_sub(ago))
    }

    fn tell(&self, task: &mut Task, slides: &Slides, visits: &Visits) {
        let (show, scenes) = Show::new();
        let _ = visits.unbounded_send(scenes);
        task.number += 1;
        show.scene(Scene::Done {
            progress: Progress::default(),
            text: slides.where_it_is(&self.deed),
            undo: Some("Undo".into()),
        });
        task.show = Some(show);
    }
}
