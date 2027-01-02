//! What begins while the person still speaks. Nothing of it presses, types or sends anything.

use super::{LocalEngine, Now, Opening, System, Task, lock, opened, taking};
use crate::draft::Draft;
use crate::job::Job;
use crate::services::about_ai;
use openctrl_core::action::Action as Deed;
use openctrl_core::early::{is_worth_a_try, opens_first};
use openctrl_core::safety::does_something;
use openctrl_core::touch::Typed;
use openctrl_core::{App, Meaning, Wish, asks_for_the_browser, meant};
use std::sync::MutexGuard;
use std::time::{Instant, SystemTime};

/// Of one sentence.
#[derive(Default)]
pub(super) struct Early {
    /// So many of the things that it opens first were told to open.
    began: usize,
    /// Those of them that are there.
    pub opened: Vec<Deed>,
    /// The AI thinks about the words that were said when the person rested.
    pub draft: Option<Draft>,
    drafts: u8,
}

/// Each one is paid, also if they go on speaking.
const MOST_DRAFTS: u8 = 2;

impl Early {
    /// Whether the sentence turned out to be only about this, and it is there.
    pub fn has_opened(&self, meaning: &Meaning) -> bool {
        opening(meaning).is_some_and(|(_, deed)| self.opened.contains(&deed))
    }

    /// These need no AI, whatever is on the screen. Often only the translation at the end tells that. What the AI began to think is
    /// of no use then, and would only cost more.
    pub fn ends_for(&mut self, meaning: &Meaning) {
        if let Meaning::Open(_) | Meaning::Visit(_) | Meaning::Several(_) | Meaning::Refused(_) =
            meaning
        {
            self.draft = None;
        }
    }
}

/// What it is called, and how the AI would do it.
fn opening(meaning: &Meaning) -> Option<(String, Deed)> {
    Some(match meaning {
        Meaning::Open(App { name, .. }) => (name.clone(), Deed::OpenApp(name.clone())),
        // That waits for the end of the sentence, and in safe mode for a yes.
        Meaning::Visit(address) if does_something(address) => return None,
        Meaning::Visit(address) => (address.host().into(), Deed::OpenUrl(address.clone())),
        _ => return None,
    })
}

impl<S: System> LocalEngine<S> {
    pub(super) fn hears_so_far(&self, words: &str, rests: bool) {
        let known = self.known_apps();
        let mut task = lock(&self.task);
        if words.is_empty() {
            task.early = Early::default();
            return;
        }
        let is_free = matches!(task.now, Now::Finished | Now::Unfinished(_));
        // These words may be the next ones of a text.
        let writes = task.typed.as_ref().is_some_and(Typed::is_recent);
        let Some(known) = known.filter(|_| is_free && !writes) else {
            return;
        };
        let opens = opens_first(words, &known.apps, known.browser.as_ref());
        if let Some(next) = opens.get(task.early.began) {
            return self.opens(task, next);
        }
        let wish = Wish::spoken(words, None);
        let is_known = |draft: &Draft| draft.is_about(&wish.words);
        if task.early.draft.as_ref().is_some_and(is_known) {
            return;
        }
        task.early.draft = None;
        let is_for_the_ai = rests
            && is_worth_a_try(words)
            && meant(&wish, &known.apps) == Meaning::Unknown
            && !asks_for_the_browser(&wish, &known.apps)
            && about_ai(&wish, &self.system.used_ais()).is_none()
            && !taking::needs_no_ai(&wish, &self.worker, &task);
        if !is_for_the_ai || task.instead.is_some() || task.early.drafts >= MOST_DRAFTS {
            return;
        }
        task.early.drafts += 1;
        let mut job = Job::new(wish.clone()).after(task.just_before(SystemTime::now()));
        job.was_said_to(task.said_to);
        job.has_opened(task.early.opened.clone());
        task.early.draft = Some(Draft::begin(self.worker.tools.clone(), &wish, job));
    }

    /// It is no command of its own: nothing of it is shown, and nobody can say "again" or "undo that" about it.
    fn opens(&self, mut task: MutexGuard<Task>, meaning: &Meaning) {
        let Some((name, deed)) = opening(meaning) else {
            return;
        };
        if let Now::Unfinished(job) = std::mem::take(&mut task.now) {
            task.left = Some((task.number, job));
        }
        task.early.began += 1;
        task.number += 1;
        task.began += 1; // what comes to the front now is not what they began to speak to
        task.now = Now::Opening(Opening {
            name,
            since: Instant::now(),
            early: Some(deed),
        });
        let (number, all) = (task.number, self.task.clone());
        drop(task);
        let then = Box::new(move |outcome| opened(&all, number, Some(outcome)));
        match meaning {
            Meaning::Open(app) => self.system.open_app(app, then),
            Meaning::Visit(address) => self.system.open_address(address, then),
            _ => {}
        }
    }
}
