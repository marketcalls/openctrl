//! "Send it to Mara": the AI works as for every other command, by the same rules, and the finished picture or video lies on the clipboard
//! until it is done. Afterwards the clipboard is as it was.

use super::inserting::png;
use crate::ending::{Problem, problem};
use crate::engine::filming::handing::{NoFile, file_of};
use crate::engine::{LocalEngine, System, lock};
use crate::face::Face;
use crate::job::{Job, Tools};
use openctrl_core::album::Id;
use openctrl_core::insert::{Loan, while_it_is_there};
use openctrl_core::safety::Verdict;
use openctrl_core::screen::{Signal, Target};
use openctrl_core::{Wish, action::Action};
use openctrl_ui::{Finished, Show};
use std::time::SystemTime;

/// The AI hears it from openctrl, and not as something that the person said.
const NOTE: &str = "openctrl has put a finished picture of the person on the clipboard. \u{201c}It\u{201d}, \u{201c}this\u{201d} and \
                        \u{201c}the picture\u{201d} in their words mean this picture. Paste it with the usual key for that (main and \u{201c}v\u{201d}) where \
                        it belongs, once, and copy nothing else before. You do not get to see it here. Nothing has been sent yet.";

/// The same for a video.
const NOTE_FOR_VIDEO: &str = "openctrl has put a finished video of the person on the clipboard, as a file. \u{201c}It\u{201d}, \u{201c}this\u{201d} and \
                              \u{201c}the video\u{201d} in their words mean this video. Paste it with the usual key for that (main and \u{201c}v\u{201d}) where \
                              it belongs, once, and copy nothing else before. An app can take a moment until the video is there. You do not get \
                              to see it here. Nothing has been sent yet.";

/// What somebody gets.
pub enum Handed {
    Picture(Finished),
    /// One of the library, as it looks when the task begins.
    Video(Id),
}

impl Handed {
    /// For the AI.
    pub fn note(&self) -> &'static str {
        match self {
            Handed::Picture(_) => NOTE,
            Handed::Video(_) => NOTE_FOR_VIDEO,
        }
    }
}

/// Nothing if the task has nothing to hand over.
pub struct OnClipboard(Option<Box<dyn Loan>>);

impl OnClipboard {
    /// Blocks until the file of a video is there. Nothing if the person stopped that.
    pub fn lend(
        handed: Option<&Handed>,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
    ) -> Result<Option<OnClipboard>, Problem> {
        let (lent, failed) = match handed {
            None => return Ok(Some(OnClipboard(None))),
            Some(Handed::Picture(picture)) => {
                let lent = tools.lend(&png(picture)?);
                (lent, "I could not take the picture along")
            }
            Some(Handed::Video(id)) => {
                let lent = match file_of(id, tools, face, signal) {
                    Ok(file) => tools.lend_file(&file.path),
                    Err(NoFile::Stopped) => return Ok(None),
                    Err(NoFile::Because(why)) => Err(why),
                };
                (lent, "I could not send the video")
            }
        };
        let lent = lent.map_err(|why| problem(failed, &why, None))?;
        Ok(Some(OnClipboard(Some(lent))))
    }

    /// The rules decide as always. In addition, nothing is pasted that the person has copied in the meantime.
    pub fn judge(
        &self,
        action: &Action,
        target: &Target,
        judge: impl FnOnce() -> Verdict,
    ) -> Verdict {
        match &self.0 {
            Some(loan) => while_it_is_there(&**loan, action, target, judge),
            None => judge(),
        }
    }
}

impl Drop for OnClipboard {
    fn drop(&mut self) {
        if let Some(lent) = self.0.take() {
            // An app may fetch the picture only now.
            lent.give_back_later();
        }
    }
}

impl<S: System> LocalEngine<S> {
    pub(in crate::engine) fn sends(&self, wish: &Wish, handed: Handed, show: Show) {
        let (number, before) = {
            let mut task = lock(&self.task);
            let number = task.makes_room(wish, show);
            (number, task.just_before(SystemTime::now()))
        };
        let job = Job::hands_over(wish, handed, before);
        self.worker.work(&self.task, number, job);
    }
}
