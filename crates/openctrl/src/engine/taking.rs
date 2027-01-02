//! Everything with pictures of the screen that is a command: taking one, putting it into the app used before, sending it, and asking
//! the AI for the orders of the editor.
//!
//! How a command gets here:
//!
//! - What was said comes by [`comes_first`], before `engine::start` looks at the meaning, and then as [`Meaning::Take`].
//! - What the windows for pictures want comes by the four functions of [`Engine`](openctrl_ui::Engine) with the same names, and by
//!   [`LocalEngine::carries_out`]. It ends the command before, like one that was said.
//! - Each of them is a [`Job`] with a [`Command`], which [`Command::run`] carries out on a thread of its own, in its turn. An error that it
//!   returns is what the person reads. Only "send it to Mara" is a task of the AI, see [`sending`].
//!
//! What becomes of a picture: the editor keeps the ones that it gets in the library by itself. Every other one is kept here, see
//! [`without_editor`]. What the next command may mean by "this" and "undo that" is in [`Last`], and for presentations in [`lately`].
//!
//! What the others rely on: everything that is for a window ends with [`Scene::Studio`], and nothing comes after that. What leaves the
//! computer is masked. No Return and no button is pressed when a picture is inserted. Nothing here is ever learned, and "again"
//! repeats only what came to nothing. A coding agent has no way to get here, because its steps are carried out elsewhere.

pub(super) mod beside;
pub(super) mod inserting;
mod last;
mod lately;
pub(super) mod orders;
mod presented;
mod presets;
pub mod sending;
#[cfg(test)]
pub mod tests;
mod without_editor;

use super::filming::handing;
use super::numbers::Numbers;
use super::{LocalEngine, Now, System, Task, Worker, filming, goes_on_or_shows, lock};
use crate::ending::{self, Problem, problem};
use crate::face::Face;
use crate::job::{Ended, Job, Tools};
use crate::slides::presenter;
pub use last::Last;
use last::{Deed, NoPreset, Went};
pub(super) use lately::Lately;
use lately::{Again, Undo};
use openctrl_core::album::{Find, Id};
use openctrl_core::editor::{self, Order, Said, Seen, Use};
use openctrl_core::film::Record;
use openctrl_core::preset::{self, SavedAs};
use openctrl_core::safety::Told;
use openctrl_core::screen::{Place, Signal};
use openctrl_core::slides::{goes_back, surely_goes_back};
use openctrl_core::taking::{self, NotTaken, Take, Taken, Then, What};
use openctrl_core::task::{End, Hands, Outcome};
use openctrl_core::{Action, ForStudio, Meaning, Progress, Scene, Wish, touch};
use openctrl_picture::Sheet;
use openctrl_ui::{Deletion, Finished, Show};
use orders::{Asks, Orders};
use presented::Goes;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A command about pictures, and what is known of the one before it.
pub struct Command {
    wanted: Wanted,
    last: Last,
}

pub(super) enum Wanted {
    Take(Taking),
    /// Something about the ways to take a picture that have a name.
    Preset(preset::Said),
    /// Nothing can be done, and this is why.
    Cannot(String),
    /// What the last command about pictures did. Nothing if that was taken back already.
    TakeBack(Option<Deed>),
    /// And it comes again after that.
    BringBack(Went),
    /// "Undo that" or "do it again" about presentations.
    Slides(Goes),
    Insert(Finished),
    /// The one that found no place a moment ago. The windows for pictures have it.
    InsertAgain,
    /// Begins a recording, see [`filming`]. Only for words and clicks of the person.
    Record(Record),
    /// The same as with a picture, see [`handing`].
    InsertVideo(Id),
    /// What the editor or the window for cutting does not understand, and whether that may cost more than the limit of the day.
    Orders(Asks, bool),
}

/// A picture that somebody wants.
#[derive(Clone)]
pub(super) struct Taking {
    take: Take,
    /// What else was said, for the editor.
    more: String,
    /// If it is saved at once. Nothing means as always.
    saved_as: Option<SavedAs>,
}

impl From<Take> for Taking {
    fn from(take: Take) -> Taking {
        Taking {
            take,
            more: String::new(),
            saved_as: None,
        }
    }
}

/// What is about pictures although the words alone do not say so: the person's own name for a way to take one, a picture with more
/// behind it that only the editor can do, and "undo that" after a picture was saved.
pub(super) fn comes_first(
    wish: &Wish,
    meaning: &Meaning,
    worker: &Worker,
    task: &Mutex<Task>,
) -> Option<Job> {
    let wanted = wanted(wish, meaning, worker, &lock(task));
    if wanted.is_none() && !matches!(meaning, Meaning::Take(_) | Meaning::Find(_)) {
        worker.last.is_about_something_else();
    }
    Some(worker.about_pictures(wish.clone(), wanted?))
}

fn wanted(wish: &Wish, meaning: &Meaning, worker: &Worker, task: &Task) -> Option<Wanted> {
    if task.takes_choice_back(wish).is_some() {
        return None; // about how openctrl works, and not about what was made before
    }
    match touch::takes_back(wish.in_english()) {
        true => task.to_take_back(&worker.last).map(Wanted::from),
        false => goes_back_or_again(wish, task, &worker.last)
            .or_else(|| inserts_again(wish, &worker.last).then_some(Wanted::InsertAgain))
            .or_else(|| preset_or_picture(wish, meaning, worker)),
    }
}

/// Whether these words come here although they say nothing that openctrl knows without what was done before. Then no AI has to think about
/// them while the person still speaks.
pub(super) fn needs_no_ai(wish: &Wish, worker: &Worker, task: &Task) -> bool {
    task.takes_choice_back(wish).is_some()
        || wanted(wish, &Meaning::Unknown, worker, task).is_some()
}

/// The same in words that are only certain right after slides were made or changed, or a picture was saved. Some can say both, such as
/// "put it back". After "undo that", they say "do it again", and for a picture they say nothing.
fn goes_back_or_again(wish: &Wish, task: &Task, last: &Last) -> Option<Wanted> {
    if let Some(again) = task.to_do_again(wish, last) {
        return Some(match again {
            Again::Slides(goes) => Wanted::Slides(goes),
            Again::Picture(went) => Wanted::BringBack(went),
        });
    }
    let wanted = task.to_take_back(last).filter(|undo| match undo {
        Undo::Slides(_) => goes_back(wish),
        Undo::Picture(_) => surely_goes_back(wish),
    });
    wanted.map(Wanted::from)
}

impl From<Undo> for Wanted {
    fn from(undo: Undo) -> Wanted {
        match undo {
            Undo::Slides(goes) => Wanted::Slides(goes),
            Undo::Picture(deed) => Wanted::TakeBack(deed),
        }
    }
}

/// "Insert it" and "try again", wherever the person is by now. Only after a picture that found no place.
fn inserts_again(wish: &Wish, last: &Last) -> bool {
    let inserts = |text: &str| match editor::understand(text, &Seen::default()) {
        Said::Orders(orders) => matches!(orders[..], [Order::Use(Use::Insert)]).then_some(()),
        Said::ForTheAi | Said::NotForTheEditor => None,
    };
    last.waits_for_a_place() && (wish.says_again() || says(wish, inserts).is_some())
}

pub(super) fn preset_or_picture(wish: &Wish, meaning: &Meaning, worker: &Worker) -> Option<Wanted> {
    let can_be = matches!(
        meaning,
        Meaning::Take(_) | Meaning::Record(_) | Meaning::Find(_) | Meaning::Unknown
    );
    if !can_be {
        return None;
    }
    let presets = worker.tools.presets();
    let said = says(wish, |text| preset::read(text, &presets));
    if let Some(said) = said.filter(|said| presets::is_meant(said, &worker.last)) {
        let wanted = match &said {
            preset::Said::Take(preset) => presets::wanted(&preset.way),
            _ => None,
        };
        return Some(wanted.unwrap_or(Wanted::Preset(said)));
    }
    if *meaning != Meaning::Unknown {
        return None;
    }
    let unknown = |text: &str| preset::forgets_an_unknown_one(text, &presets);
    if let Some(why) = says(wish, unknown) {
        return Some(Wanted::Cannot(why));
    }
    let (take, more) = says(wish, |text| {
        let (take, more) = taking::read_with_more(text)?;
        is_for_the_editor(&take, more).then(|| (take, more.to_owned()))
    })?;
    Some(Wanted::Take(Taking {
        more,
        ..Taking::from(take)
    }))
}

impl Worker {
    pub(super) fn about_pictures(&self, wish: Wish, wanted: Wanted) -> Job {
        let last = self.last.clone();
        Job::picture(wish, Command::new(wanted, last))
    }

    pub(super) fn takes(&self, wish: Wish, take: Take) -> Job {
        self.about_pictures(wish, Wanted::Take(take.into()))
    }
}

/// Whether nothing of it is left for "try again". What goes on in a window of openctrl worked, although nothing has changed on the
/// computer.
pub(super) fn has_worked(ended: &Ended) -> bool {
    matches!(ended.end, End::Done(_)) || matches!(ended.scene, Scene::Studio(_))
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
        let there = ForStudio::Find(find);
        task.over(end_in_a_window(&there));
        goes_on_or_shows(task, Scene::Studio(there));
    }
}

/// As `meant` does it: a translation first.
fn says<T>(wish: &Wish, read: impl Fn(&str) -> Option<T>) -> Option<T> {
    read(wish.in_english()).or_else(|| read(&wish.words))
}

/// "Close it" after a picture is about the window in it, and "send it to Sam" needs an AI for the whole computer, so the whole sentence
/// does. What only has to be thought about, the editor asks its own AI, if the picture comes to it at all. "Put it on slide 2" goes
/// there, too, because the editor gives the picture along.
fn is_for_the_editor(take: &Take, more: &str) -> bool {
    if editor::sends(more).is_some_and(|it| it.for_slides) {
        return take.then == Then::Edit;
    }
    let closes = |order: &Order| matches!(order, Order::Use(Use::Close));
    match editor::understand(more, &Seen::default()) {
        Said::Orders(orders) => !orders.iter().any(closes),
        Said::ForTheAi => take.then == Then::Edit && !editor::has_consequences(more),
        Said::NotForTheEditor => false,
    }
}

impl Command {
    pub(super) fn new(wanted: Wanted, last: Last) -> Command {
        Command { wanted, last }
    }

    /// Only the person begins a recording, by words that say so.
    pub fn is_recording(&self) -> bool {
        matches!(self.wanted, Wanted::Record(_))
    }

    /// Blocks until it is done. `begins` gives the keyboard back to the app in front.
    pub fn run(
        &self,
        told: &Told,
        tools: &dyn Tools,
        face: &mut Face,
        signal: &Signal,
        begins: &dyn Fn(bool),
    ) -> Result<Ended, Problem> {
        let words = told.words.as_deref().unwrap_or_default();
        match &self.wanted {
            Wanted::Take(taking) => {
                // Stop has to work, because it can wait for a menu or scroll through a long page.
                let _watch = tools.watch(signal)?;
                let mut desktop = tools.desktop()?;
                let rules = tools.rules()?;
                begins(false);
                let slides = tools.slides().map(|it| it.begins(None));
                let mut hands = Hands {
                    desktop: &mut *desktop,
                    person: face,
                    judge: &|action, target, told| rules.judge(action, target, told),
                    signal,
                    presenter: presenter(slides.as_ref()),
                    did: false,
                    entered: false,
                };
                let taken = match tools.take(&taking.take, told, &rules, &mut hands) {
                    Ok(taken) => taken,
                    Err(why) => return Ok(taking.not_taken(why, &self.last)),
                };
                self.last.was_taken(taking);
                taking.goes_on(taken, words, &mut Kit { tools, hands }, &self.last)
            }
            Wanted::Preset(said) => presets::carry_out(said, words, tools, &self.last),
            Wanted::Cannot(why) => Ok(ends(Outcome::Said(why.clone()))),
            Wanted::Slides(goes) => goes.carry_out(told, tools, face, signal, begins),
            Wanted::TakeBack(Some(Deed::Saved(id))) => {
                let cannot = |why: String| problem("I could not take that back", &why, None);
                let gone = tools.pictures().delete(std::slice::from_ref(id));
                let Deletion { number, told } = gone.map_err(cannot)?;
                Ok(self.took_back(told, Went::Saved(number)))
            }
            Wanted::TakeBack(Some(Deed::Presets(before))) => {
                let went = Went::Presets(tools.presets());
                tools.keep_presets(before.clone())?;
                Ok(self.took_back("Your presets are as they were".into(), went))
            }
            Wanted::BringBack(went) => self.brings_back(went, tools),
            Wanted::TakeBack(None) => Ok(ends(Outcome::Said("That is taken back already.".into()))),
            Wanted::Insert(picture) => self
                .last
                .inserts(|| inserting::insert(picture, told, tools, face, signal, begins)),
            Wanted::InsertVideo(id) => self
                .last
                .inserts(|| handing::insert(id, told, tools, face, signal, begins)),
            Wanted::Record(record) => filming::begins(record, tools, &self.last),
            Wanted::InsertAgain => Ok(goes_on(ForStudio::InsertAgain)),
            Wanted::Orders(asked, over_the_day) => Orders {
                asked,
                over_the_day: *over_the_day,
                last: &self.last,
            }
            .ask(told, tools, face, signal, begins),
        }
    }

    fn took_back(&self, text: String, went: Went) -> Ended {
        self.last.is_taken_back(went);
        Ended {
            only_moved: true,
            ..ends(Outcome::Done(text))
        }
    }

    fn brings_back(&self, went: &Went, tools: &dyn Tools) -> Result<Ended, Problem> {
        let text = match went {
            Went::Saved(number) => {
                let cannot = |why: String| problem("I could not bring that back", &why, None);
                tools.pictures().bring_back(*number).told.map_err(cannot)?
            }
            Went::Presets(presets) => {
                tools.keep_presets(presets.clone())?;
                "Your presets are as you changed them".into()
            }
        };
        self.last.is_back();
        let more = Vec::new();
        Ok(Ended {
            only_moved: true,
            ..Done { text, more }.ends(true)
        })
    }
}

struct Kit<'a, 'b> {
    tools: &'a dyn Tools,
    hands: Hands<'b>,
}

impl Taking {
    fn goes_on(
        &self,
        taken: Taken,
        words: &str,
        kit: &mut Kit,
        last: &Last,
    ) -> Result<Ended, Problem> {
        let pictures = || kit.tools.pictures();
        match self.take.then {
            Then::Edit => Ok(goes_on(ForStudio::Picture {
                taken: Arc::new(taken),
                more: self.more.clone(),
            })),
            Then::Save => {
                let (done, id) = without_editor::save(&taken, self, &*pictures())?;
                let can_be_undone = id.is_some();
                if let Some(id) = id {
                    last.did(words, Deed::Saved(id));
                }
                Ok(done.ends(can_be_undone))
            }
            Then::Copy => Ok(without_editor::copy(&taken, &*pictures())?.ends(false)),
            Then::Words => {
                let desktop = &mut *kit.hands.desktop;
                let done = without_editor::copy_words(&taken, desktop, &*pictures())?;
                Ok(done.ends(false))
            }
        }
    }

    fn not_taken(&self, why: NotTaken, last: &Last) -> Ended {
        match why {
            NotTaken::ByHand => {
                last.waits_for_an_area(self.saved_as);
                goes_on(ForStudio::ChooseArea {
                    take: self.take.clone(),
                    more: self.more.clone(),
                })
            }
            NotTaken::Which(seen) => {
                let places: Vec<_> = seen.into_iter().map(|it| it.place).collect();
                Ended {
                    numbered: Some(Numbers::Picture(Several {
                        places: places.clone(),
                        taking: self.clone(),
                        last: last.clone(),
                    })),
                    ..ended(Scene::Numbers(places))
                }
            }
            NotTaken::Refused(why) => ends(Outcome::Said(why)),
            NotTaken::Trouble(trouble) => ends(Outcome::Stuck(trouble)),
        }
    }
}

/// Several things with the name that the person said, and each has its number on the screen.
pub struct Several {
    places: Vec<Place>,
    taking: Taking,
    last: Last,
}

impl Several {
    pub(super) fn chosen(&self, words: &str, wish: &Wish) -> Option<Job> {
        let place = *self
            .places
            .get(touch::read_one_of(words, self.places.len())?)?;
        let mut taking = self.taking.clone();
        taking.take.what = What::Area(taking::with_room(place));
        // They have waited already, and then looked for the number.
        taking.take.wait = Duration::ZERO;
        let command = Command {
            wanted: Wanted::Take(taking),
            last: self.last.clone(),
        };
        Some(Job::picture(wish.clone(), command))
    }
}

/// As it is, without a mark. To draw nothing on it needs no letters.
fn finished(taken: &Taken) -> Result<Finished, Problem> {
    let no_picture = || {
        problem(
            "I cannot use this picture",
            "It may be too large. Take one of a smaller part.",
            None,
        )
    };
    let sheet = Sheet::of(taken).ok_or_else(no_picture)?;
    Ok(Finished::of(&sheet, sheet.ground.clone()))
}

/// Something that worked.
struct Done {
    text: String,
    /// What else the person has to know.
    more: Vec<String>,
}

impl Done {
    fn new(text: String, taken: &Taken) -> Done {
        let more = taken.incomplete.iter().cloned().collect();
        Done { text, more }
    }

    fn ends(self, can_be_undone: bool) -> Ended {
        let Done { text, more } = self;
        let end = End::Done(text.clone().into());
        let has_more = !more.is_empty();
        let scene = match has_more {
            true => {
                let all = format!("{text}\n{}", more.join("\n"));
                ending::hint(ending::answer(&all, None), &end)
            }
            false => Scene::Done {
                progress: Progress::default(),
                text,
                undo: can_be_undone.then(|| "Undo".into()),
            },
        };
        Ended {
            end,
            must_be_read: has_more,
            ..ended(scene)
        }
    }
}

/// It goes on in one of the windows. Nothing has changed on the computer.
pub(super) fn goes_on(there: ForStudio) -> Ended {
    Ended {
        end: end_in_a_window(&there),
        ..ended(Scene::Studio(there))
    }
}

/// For the AI that gets a later command: "not finished" would make it do once more what openctrl does by itself.
fn end_in_a_window(there: &ForStudio) -> End {
    let text = match there {
        ForStudio::Records | ForStudio::ChooseAreaOfVideo(_) => {
            "openctrl records that itself, and keeps the video in its library"
        }
        ForStudio::Picture { .. } | ForStudio::ChooseArea { .. } => {
            "openctrl takes that picture itself, and shows it in a window of its own"
        }
        _ => "openctrl does that itself, in a window of its own",
    };
    End::Answered(text.into())
}

pub(super) fn ends(outcome: Outcome) -> Ended {
    let end = match &outcome {
        Outcome::Done(text) => End::Done(text.clone().into()),
        Outcome::Said(text) => End::Answered(text.clone().into()),
        _ => End::nothing(),
    };
    let scene = ending::scene(outcome, None, Progress::default(), "");
    let scene = ending::hint(scene, &end);
    Ended {
        end,
        ..ended(scene)
    }
}

pub(super) fn ended(scene: Scene) -> Ended {
    Ended::with(scene, End::nothing())
}

impl<S: System> LocalEngine<S> {
    /// The same way for everything that the windows for pictures want. `wish` is what the person has said, or would say for it.
    pub(super) fn carries_out(&self, wish: impl Into<Wish>, wanted: Wanted, show: Show) {
        let wish = wish.into();
        let number = lock(&self.task).makes_room(&wish, show);
        let job = self.worker.about_pictures(wish, wanted);
        self.worker.work(&self.task, number, job);
    }

    /// A window for pictures wants one, such as of the area that was just drawn.
    pub(super) fn takes(&self, take: &Take, more: &str, show: Show) {
        let taking = Taking {
            take: take.clone(),
            more: more.into(),
            saved_as: self.worker.last.area_is_there(),
        };
        self.carries_out("take a picture", Wanted::Take(taking), show);
    }

    /// The button at the end of the last command.
    pub(super) fn takes_back(&self) {
        let (deed, show) = {
            let task = lock(&self.task);
            let deed = task.to_take_back(&self.worker.last);
            (deed, task.show.clone())
        };
        if let (Some(deed), Some(show)) = (deed, show) {
            self.carries_out("undo that", deed.into(), show);
        }
    }
}

impl Task {
    /// As `begin` does it, for something that was not said and so has only one meaning.
    pub(super) fn makes_room(&mut self, wish: &Wish, show: Show) -> u64 {
        self.over(End::nothing()); // what was done of it follows when it has really ended
        match std::mem::take(&mut self.now) {
            Now::Working(buttons) => buttons.press(Action::Stop),
            Now::Unfinished(job) => self.left = Some((self.number, job)),
            _ => {}
        }
        self.next.clear();
        self.instead = None;
        self.chose_beside = None;
        self.number += 1;
        self.wish = Some(wish.clone());
        self.show = Some(show);
        self.number
    }
}
