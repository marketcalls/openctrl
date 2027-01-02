//! "Send it to Mara" and "put it on slide 2": the AI works as for every other command, by the same rules, and the finished picture or
//! video lies on the clipboard until it is done. Afterwards the clipboard is as it was.

use super::inserting::png;
use crate::ending::{Problem, problem};
use crate::engine::filming::handing::{NoFile, file_of};
use crate::engine::{LocalEngine, System, lock};
use crate::face::Face;
use crate::job::{Job, Tools};
use openctrl_core::album::Id;
use openctrl_core::insert::HandedOver;
use openctrl_core::safety::Verdict;
use openctrl_core::screen::{Signal, Target};
use openctrl_core::{Wish, action::Action};
use openctrl_ui::{Finished, Show};
use std::time::SystemTime;

/// The AI hears it from openctrl, and not as something that the person said.
const NOTE: &str = "openctrl has put a finished picture of the person on the clipboard. \u{201c}It\u{201d}, \u{201c}this\u{201d} and \
                        \u{201c}the picture\u{201d} in their words mean this picture. Paste it with the usual key for that (main and \u{201c}v\u{201d}) where \
                        it belongs, once, and copy nothing else before. In make_slides and change_slides, the picture \u{201c}newest\u{201d} is this one, \
                        and nothing has to be pasted for that. You do not get to see it here. Nothing has been sent yet.";

/// The same for a video. openctrl itself writes only pictures into the file of a presentation.
const NOTE_FOR_VIDEO: &str = "openctrl has put a finished video of the person on the clipboard, as a file. \u{201c}It\u{201d}, \u{201c}this\u{201d} and \
                              \u{201c}the video\u{201d} in their words mean this video. Paste it with the usual key for that (main and \u{201c}v\u{201d}) where \
                              it belongs, once, and copy nothing else before. An app can take a moment until the video is there. make_slides and \
                              change_slides cannot take a video, and the picture \u{201c}newest\u{201d} is another one: open the presentation in its app, \
                              go to the slide and paste it there. You do not get to see it here. Nothing has been sent yet.";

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

    /// For the file of a presentation, into which openctrl writes pictures and no videos.
    pub fn picture(&self) -> Option<&Finished> {
        match self {
            Handed::Picture(picture) => Some(picture),
            Handed::Video(_) => None,
        }
    }
}

/// Nothing if the task has nothing to hand over.
pub struct OnClipboard(Option<HandedOver>);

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
                    Ok(file) => file.lend(tools),
                    Err(NoFile::Stopped) => return Ok(None),
                    Err(NoFile::Because(why)) => Err(why),
                };
                (lent, "I could not send the video")
            }
        };
        let lent = lent.map_err(|why| problem(failed, &why, None))?;
        Ok(Some(OnClipboard(Some(HandedOver::new(lent)))))
    }

    /// The rules decide as always. In addition, nobody gets what the person has copied or hidden in the meantime.
    pub fn judge(
        &self,
        action: &Action,
        target: &Target,
        judge: impl FnOnce() -> Verdict,
    ) -> Verdict {
        match &self.0 {
            Some(handed) => handed.judge(action, target, judge),
            None => judge(),
        }
    }

    /// What to tell the person instead of what the AI says, if the task had to end.
    pub fn why_not(&self) -> Option<&'static str> {
        self.0.as_ref().and_then(HandedOver::why_not)
    }
}

impl Drop for OnClipboard {
    fn drop(&mut self) {
        if let Some(lent) = self.0.take() {
            lent.is_over();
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
