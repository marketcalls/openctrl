//! What is left when a job has ended.

use super::Job;
use crate::ending::Problem;
use crate::engine::numbers::Numbers;
use openctrl_core::Scene;
use openctrl_core::task::End;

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
        }
    }
}

impl From<Problem> for Ended {
    fn from(problem: Problem) -> Ended {
        Ended::with(problem.into(), End::nothing())
    }
}
