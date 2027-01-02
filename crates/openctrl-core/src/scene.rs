//! What a task can show, and what the person can answer. How it looks is up to the UI.

use crate::album::{Find, Id};
use crate::answer::ByVoice;
use crate::film::Record;
use crate::screen::Place;
use crate::sketch::OnScreen;
use crate::taking::{Take, Taken};
use std::sync::Arc;
use std::time::Duration;

/// One picture of a running or finished task. Before the first and after the last one, the person types.
#[derive(Clone, Debug, PartialEq)]
pub enum Scene {
    Working(Progress),
    /// The person is speaking or said "wait", so openctrl waits.
    Paused(Progress),
    Question {
        progress: Progress,
        title: String,
        /// The exact words or thing that the question is about.
        about: String,
        choices: Vec<Choice>,
        /// The person can also answer in their own words.
        write: bool,
        /// How they can say yes.
        by_voice: ByVoice,
    },
    Answer {
        title: String,
        text: String,
        /// What on the screen it is about, if it is one thing there.
        about: Option<Place>,
        it: It,
    },
    /// Each of these places has its number on the screen, from 1. The person says or types one of them.
    Numbers(Vec<Place>),
    /// It stands on the screen besides everything else, and the bar goes on showing what it shows.
    Sketch(OnScreen),
    /// It goes on in a window of openctrl. Nothing more comes of the command, so the bar is free for the next one.
    Studio(ForStudio),
    Done {
        progress: Progress,
        text: String,
        /// What the undo button says. Only for steps that can be reversed exactly.
        undo: Option<String>,
    },
    /// Something is there now, such as a video, and this can be done with it. Nothing waits for an answer. The person says or presses
    /// one of the buttons, and [`Action::Choose`] has its place from 0.
    Offer {
        text: String,
        /// At most two or three short ones.
        buttons: Vec<String>,
    },
    Problem {
        title: String,
        text: String,
        fix: Option<Fix>,
    },
}

/// What the windows for pictures and videos do with a command that was about them.
#[derive(Clone, Debug, PartialEq)]
pub enum ForStudio {
    /// The editor opens with it. Shared, because it is large. Nobody has kept it yet.
    Picture {
        taken: Arc<Taken>,
        /// What else was said in the same breath, for the editor: "put a red arrow on Save". Often empty.
        more: String,
    },
    /// The person shows the area first. Then the same is wanted once more, with that area in it.
    ChooseArea {
        take: Take,
        /// As with the picture.
        more: String,
    },
    /// Something with the pictures that there are.
    Find(Find),
    /// The picture that found no place in another app a moment ago goes there after all, as it looks now.
    InsertAgain,
    /// What the AI answered to the last words for the editor, for `editor::answer`. It may be anything, and is only data.
    Orders(String),
    /// A recording of the screen has begun, and its sign has to be seen. The windows ask the app for it, because nothing that is at work
    /// belongs into a scene.
    Records,
    /// The person shows the area first. Then the same recording is wanted once more, with that area in it.
    ChooseAreaOfVideo(Record),
    /// The window for cutting opens with this video of the library.
    Cut(Id),
    /// As [`ForStudio::Orders`], but for the window for cutting and [`film::answer`](crate::film::answer).
    OrdersForVideo(String),
}

/// What "copy that" and "close it" mean while an answer is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum It {
    Answer,
    /// openctrl only says how its own work went, and nobody wants to copy that.
    Hint,
    /// It tells of a window that came up, and that is what they mean.
    Window,
}

/// The one button that leads to the solution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub label: String,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// The engine goes on, for example with another try.
    GoOn,
    Settings(Part),
}

/// The parts of the settings that a problem can be about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Shortcut,
    Ai,
    Permissions,
    Speech,
}

/// What a button in a scene means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Stop,
    Resume,
    Undo,
    /// The window in which the order ended comes to the front. Nothing is done in it.
    Show,
    Fix,
    /// The choice with this number, or the button of an [`Offer`](Scene::Offer).
    Choose(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    pub weight: Weight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    /// At most one in a scene. Return presses it.
    Main,
    Quiet,
    /// Says no, or leaves everything as it is. Escape presses it.
    No,
    /// It cannot be taken back. Never pressed by a key.
    Danger,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// What the person asked for, in a few words.
    pub title: String,
    pub steps: Vec<Step>,
    /// The answer to something that the person asked in between.
    pub said: Option<String>,
    /// Why it waits, if that was not the idea of the person. In a few words.
    pub waits_for: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    pub state: State,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Done(Duration),
    Now,
    Next,
    Failed,
}

impl Progress {
    /// The step under way, and otherwise what was asked for.
    pub fn now(&self) -> &str {
        self.current()
            .map_or(&self.title, |place| &self.steps[place].text)
    }

    pub fn finished(&self) -> usize {
        let done = |step: &&Step| matches!(step.state, State::Done(_));
        self.steps.iter().filter(done).count()
    }

    /// "2 of 4", or nothing if there is only one step or none under way.
    pub fn position(&self) -> Option<String> {
        let place = self.current().filter(|_| self.steps.len() > 1)?;
        Some(format!("{} of {}", place + 1, self.steps.len()))
    }

    fn current(&self) -> Option<usize> {
        let current = |step: &Step| matches!(step.state, State::Now | State::Failed);
        self.steps.iter().position(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(states: &[State]) -> Progress {
        let steps = states.iter().enumerate();
        Progress {
            title: "Reply to Sam".into(),
            steps: steps
                .map(|(number, state)| Step {
                    text: format!("Step {}", number + 1),
                    state: *state,
                })
                .collect(),
            ..Progress::default()
        }
    }

    const DONE: State = State::Done(Duration::from_millis(400));

    #[test]
    fn names_the_step_under_way_and_its_place() {
        let now = progress(&[DONE, State::Now, State::Next, State::Next]);
        assert_eq!(now.now(), "Step 2");
        assert_eq!(now.finished(), 1);
        assert_eq!(now.position().as_deref(), Some("2 of 4"));
    }

    #[test]
    fn a_failed_step_is_not_a_finished_one() {
        let failed = progress(&[DONE, State::Failed, State::Next]);
        assert_eq!(failed.now(), "Step 2");
        assert_eq!(failed.finished(), 1);
        assert_eq!(failed.position().as_deref(), Some("2 of 3"));
    }

    #[test]
    fn a_single_step_needs_no_number() {
        assert_eq!(progress(&[State::Now]).position(), None);
        assert_eq!(progress(&[DONE, DONE]).position(), None);
    }

    #[test]
    fn between_two_steps_it_names_the_whole_task() {
        assert_eq!(progress(&[DONE, State::Next]).now(), "Reply to Sam");
        assert_eq!(progress(&[]).now(), "Reply to Sam");
    }
}
