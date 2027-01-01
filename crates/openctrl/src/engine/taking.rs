//! Everything with pictures of the screen that is a command: taking one, putting it into the app used before, sending it, and asking
//! the AI for the orders of the editor.
//!
//! So far a picture is taken for the editor. For the rest the person hears that it does not work yet.
//!
//! How a command gets here:
//!
//! - What was said comes by [`comes_first`], before `engine::start` looks at the meaning, and then as [`Meaning::Take`].
//! - What the windows for pictures want comes by the four functions of [`Engine`](openctrl_ui::Engine) with the same names, and by
//!   [`LocalEngine::carries_out`]. It ends the command before, like one that was said.
//! - Each of them is a [`Job`] with a [`Wanted`], which [`Wanted::run`] carries out on a thread of its own, in its turn, with the
//!   stop keys watched. An error that it returns is what the person reads.
//!
//! What this part may rely on:
//!
//! - [`Tools::take`] is the camera of the system. It asks the rules what may be in a picture, and waits for the seconds that were said.
//! - [`Tools::pictures`] is the library, the clipboard and the files. It is the same one that the windows have, so what is kept there is
//!   in the library at once. A picture for the editor is kept by the editor, and every other one has to be kept here: also one that
//!   was only copied.
//! - For inserting there is `openctrl_core::insert::insert`, which needs `openctrl_desktop::keep::lend_picture`. Both are for this
//!   thread. Give [`Tools`] a function for the second, so that a test needs no clipboard.
//! - "Send it to Mara" is [`Job::new`] with their words, so a task of the AI with all its rules, while the picture is lent to the
//!   clipboard. The AI is told that it is there, and never gets to see it.
//! - For the orders, mask each part of [`AskedOfEditor`] by itself with one `Masker`, make `editor::request` of them, ask the AI once
//!   without tools, and fill in the answer what was masked. The cost counts like that of a task.
//! - Several controls with the same name are [`NotTaken::Which`]. Numbers on the screen are `Scene::Numbers`, but what a number means then
//!   is a `Numbered` so far, and that is only for clicks.
//!
//! What the others rely on: everything that is for a window ends with [`Scene::Studio`], and nothing comes after that. What leaves the
//! computer is masked. No Return and no button is pressed when a picture is inserted.

#[cfg(test)]
mod tests;

use super::{LocalEngine, Now, System, Task, Worker, goes_on_or_shows, lock};
use crate::ending::{self, Problem, problem};
use crate::face::Face;
use crate::job::{Ended, Job, Tools};
use openctrl_core::album::Find;
use openctrl_core::editor::{self, Order, Said, Seen, Use};
use openctrl_core::preset;
use openctrl_core::safety::Told;
use openctrl_core::screen::Signal;
use openctrl_core::taking::{self, NotTaken, Take, Then};
use openctrl_core::task::{End, Hands, Outcome};
use openctrl_core::{Action, ForStudio, Meaning, Scene, Wish};
use openctrl_ui::{AskedOfEditor, Finished, Show};
use std::sync::{Arc, Mutex};

/// What is done with a picture.
pub enum Wanted {
    Take {
        take: Take,
        /// What else was said, for the editor.
        more: String,
    },
    /// One of the ways that the person gave a name, or something about them.
    Preset(#[expect(dead_code, reason = "nothing is done with it yet")] preset::Said),
    Insert(#[expect(dead_code, reason = "nothing is done with it yet")] Finished),
    Send(#[expect(dead_code, reason = "nothing is done with it yet")] Finished),
    Orders(#[expect(dead_code, reason = "nothing is done with it yet")] AskedOfEditor),
}

/// What is about pictures although the words alone do not say so: the person's own name for a way to take one, and a picture with
/// more behind it that only the editor can do.
pub(super) fn comes_first(wish: &Wish, meaning: &Meaning, worker: &Worker) -> Option<Job> {
    let can_be = matches!(
        meaning,
        Meaning::Take(_) | Meaning::Find(_) | Meaning::Unknown
    );
    if !can_be {
        return None;
    }
    let presets = worker.tools.presets();
    let said = says(wish, |text| preset::read(text, &presets));
    // "Keep this as" can be about anything. It is for here only after a picture, and nobody remembers the last one yet.
    if let Some(said) = said.filter(|said| !matches!(said, preset::Said::Keep(_))) {
        return Some(Job::picture(wish.clone(), Wanted::Preset(said)));
    }
    if *meaning != Meaning::Unknown {
        return None;
    }
    let (take, more) = says(wish, |text| {
        let (take, more) = taking::read_with_more(text)?;
        is_for_the_editor(more).then(|| (take, more.to_owned()))
    })?;
    Some(Job::picture(wish.clone(), Wanted::Take { take, more }))
}

/// Whether what waits can begin. A window of openctrl does the rest by itself, so nothing of it is left here.
pub(super) fn is_over(ended: &Ended) -> bool {
    let worked = matches!(ended.end, End::Done(_));
    let is_elsewhere = matches!(ended.scene, Scene::Studio(_));
    is_elsewhere || worked && ended.job.is_none() && !ended.must_be_read
}

/// The library is a window of openctrl, so there is nothing to wait for.
pub(super) fn finds(task: &Mutex<Task>, number: u64, find: Find) {
    let mut task = lock(task);
    if task.number == number {
        task.over(End::nothing());
        goes_on_or_shows(task, Scene::Studio(ForStudio::Find(find)));
    }
}

/// As `meant` does it: a translation first.
fn says<T>(wish: &Wish, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    read(wish.in_english()).or_else(|| read(&wish.words))
}

/// "Close it" after a picture is about the window in it, and "send it to Sam" needs the AI, so the whole sentence does.
fn is_for_the_editor(more: &str) -> bool {
    let closes = |order: &Order| matches!(order, Order::Use(Use::Close));
    match editor::understand(more, &Seen::default()) {
        Said::Orders(orders) => !orders.iter().any(closes),
        Said::ForTheAi | Said::NotForTheEditor => false,
    }
}

impl Wanted {
    /// Blocks until it is done. `begins` gives the keyboard back to the app in front.
    pub fn run(
        &self,
        told: &Told,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        match self {
            Wanted::Take { take, more } => {
                // Stop has to work, because it can wait for a menu or scroll through a long page.
                let _watch = tools.watch(signal)?;
                let mut desktop = tools.desktop()?;
                let rules = tools.rules()?;
                begins(false);
                let mut hands = Hands {
                    desktop: &mut *desktop,
                    person: face,
                    judge: &|action, target, told| rules.judge(action, target, told),
                    signal,
                    did: false,
                    entered: false,
                };
                let taken = tools.take(take, told, &rules, &mut hands);
                match taken {
                    Ok(taken) if take.then == Then::Edit => Ok(goes_on(ForStudio::Picture {
                        taken: Arc::new(taken),
                        more: more.clone(),
                    })),
                    Ok(_) => Err(not_yet("Say “take a screenshot” to save one.")),
                    Err(NotTaken::ByHand) => Ok(goes_on(ForStudio::ChooseArea {
                        take: take.clone(),
                        more: more.clone(),
                    })),
                    Err(NotTaken::Which(_)) => Err(problem(
                        "I see that more than once",
                        "Say “take a picture of this window”. Then you can cut out the part that you want.",
                        None,
                    )),
                    Err(NotTaken::Refused(why)) => Ok(ends(Outcome::Said(why), face)),
                    Err(NotTaken::Trouble(trouble)) => Ok(ends(Outcome::Stuck(trouble), face)),
                }
            }
            Wanted::Preset(_) => Err(not_yet("Say what you want a picture of.")),
            Wanted::Insert(_) | Wanted::Send(_) => {
                Err(not_yet("Say “copy it”, and paste it where you want it."))
            }
            Wanted::Orders(_) => Err(not_yet("Say it in smaller steps.")),
        }
    }
}

fn not_yet(instead: &str) -> Problem {
    problem("This does not work yet", instead, None)
}

/// It goes on in one of the windows. Nothing has changed on the computer.
fn goes_on(there: ForStudio) -> Ended {
    ended(Scene::Studio(there))
}

fn ends(outcome: Outcome, face: &Face) -> Ended {
    let end = match &outcome {
        Outcome::Said(text) => End::Answered(text.clone().into()),
        _ => End::nothing(),
    };
    let scene = ending::scene(outcome, None, face.progress().clone(), "");
    let scene = ending::hint(scene, &end);
    Ended {
        end,
        ..ended(scene)
    }
}

fn ended(scene: Scene) -> Ended {
    Ended {
        scene,
        job: None,
        end: End::nothing(),
        numbered: None,
        in_part: false,
        wrote: false,
        entered: false,
        must_be_read: false,
    }
}

impl<S: System> LocalEngine<S> {
    /// The same way for everything that the windows for pictures want. `wish` is what the person has said, or would say for it.
    pub(super) fn carries_out(&self, wish: impl Into<Wish>, wanted: Wanted, show: Show) {
        let wish = wish.into();
        let number = lock(&self.task).makes_room(&wish, show);
        let job = Job::picture(wish, wanted);
        self.worker.work(&self.task, number, job);
    }
}

impl Task {
    /// As `begin` does it, for something that was not said and so has only one meaning.
    fn makes_room(&mut self, wish: &Wish, show: Show) -> u64 {
        self.over(End::nothing()); // what was done of it follows when it has really ended
        match std::mem::take(&mut self.now) {
            Now::Working(buttons) => buttons.press(Action::Stop),
            Now::Unfinished(job) => self.left = Some((self.number, job)),
            _ => {}
        }
        self.next.clear();
        self.instead = None;
        self.number += 1;
        self.wish = Some(wish.clone());
        self.show = Some(show);
        self.number
    }
}
