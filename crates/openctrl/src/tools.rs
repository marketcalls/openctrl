//! What a task needs, from this computer and from the person's settings.

use crate::ending::{Problem, problem};
use crate::job::Tools;
use openctrl_core::ai::Ai;
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Desktop, Signal};
use openctrl_core::task::Budget;
use std::any::Any;

pub struct RealTools;

fn not_yet() -> Problem {
    problem(
        "I can’t do that yet",
        "So far I open apps and websites. Try “open calculator” or “open example.com”.",
        None,
    )
}

impl Tools for RealTools {
    fn watch(&self, _: &Signal) -> Result<Box<dyn Any>, Problem> {
        Err(not_yet())
    }

    fn ai(&self) -> Result<Option<Box<dyn Ai>>, Problem> {
        Err(not_yet())
    }

    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
        Err(not_yet())
    }

    fn rules(&self) -> Rules {
        Rules::default()
    }

    fn budget(&self) -> Budget {
        Budget::default()
    }

    fn spent(&self, _: f64) {}
}
