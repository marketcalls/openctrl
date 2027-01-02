//! What is left when a job has ended.

use super::Job;
use crate::ending::{Problem, problem};
use crate::engine::numbers::Numbers;
use crate::slides::Deed;
use openctrl_core::task::{End, EndedIn};
use openctrl_core::{Progress, Scene};

pub struct Ended {
    /// The last one.
    pub scene: Scene,
    /// If it can go on, also if it could not even start.
    pub job: Option<Job>,
    /// For the next request, which may go on from here.
    pub end: End,
    /// What has a number on the screen now, in this order.
    pub numbered: Option<Numbers>,
    /// Something was done, or may have been, that a second time would do once more. Only for what needs no AI.
    pub in_part: bool,
    /// Their words were a text and no command, and it stands there now, or a part of it.
    pub wrote: bool,
    /// As `Hands` has it.
    pub entered: bool,
    /// As `Report` has it.
    pub must_be_read: bool,
    /// The presentations that it has made or changed.
    pub slides: Option<Deed>,
    /// It has done nothing new with them: it took them back, or brought them back after that.
    pub only_moved: bool,
    /// As `Report` has it.
    pub ended_in: Option<EndedIn>,
}

impl Ended {
    /// It is over, and there is no more to say about it.
    pub fn with(scene: Scene, end: End) -> Ended {
        Ended {
            scene,
            job: None,
            end,
            numbered: None,
            in_part: false,
            wrote: false,
            entered: false,
            must_be_read: false,
            slides: None,
            only_moved: false,
            ended_in: None,
        }
    }

    /// Something in openctrl has failed that must not. `end` is what had come of the job before.
    pub fn after_a_fault(progress: &Progress, end: End) -> Ended {
        let text = "This is a fault in openctrl. What was done before that stays done.";
        let problem = problem("Something went wrong", text, None);
        // Whoever is told only that it is not finished sends the same message once more.
        let so_far = Some(End::so_far(progress));
        Ended {
            end: so_far.filter(|it| *it != End::nothing()).unwrap_or(end),
            in_part: true,
            ..problem.into()
        }
    }

    /// "Undo that" can take these back.
    pub fn with_slides(mut self, slides: Option<Deed>) -> Ended {
        if slides.is_some() {
            self.scene = can_be_undone(self.scene);
        }
        Ended { slides, ..self }
    }
}

/// With the button for it, if there is room for one.
pub fn can_be_undone(mut scene: Scene) -> Scene {
    if let Scene::Done { undo, .. } = &mut scene {
        *undo = Some("Undo".into());
    }
    scene
}

impl From<Problem> for Ended {
    fn from(problem: Problem) -> Ended {
        Ended::with(problem.into(), End::nothing())
    }
}
