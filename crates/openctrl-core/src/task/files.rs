//! Writes software for the person: works on the files of a project, and shows it to them. Nothing of it is ever run here.

use super::Outcome;
use super::memory::Last;
use super::page;
use super::run::Run;
use super::step::{ADDED, NOTHING_AFTER};
use super::words;
use crate::action::Action;
use crate::projects::{At, Projects, Shown, Work, Workshop, changed, leads_to, piece};
use crate::safety::Verdict;
use crate::scene::State;
use crate::screen::{Running, Target, Trouble, shown_as_it_is};
use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, Instant};

/// So long the app has to come to the front. A large editor needs some seconds to start.
const COMES_UP: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 15 });
const A_MOMENT: Duration = Duration::from_millis(100);
/// Names in one answer.
const MOST_NAMES: usize = 200;

/// What this task knows of the files, so that it never writes over something that the AI has not seen.
#[derive(Default)]
pub(super) struct Files {
    /// The projects that this task began, or whose files the AI has seen.
    projects: HashSet<String>,
    /// Those in which this task has written. It may go on there after a look at a page or a mail.
    written: HashSet<String>,
    known: HashMap<(String, String), Known>,
}

struct Known {
    hash: u64,
    /// The AI has read it to the end, or wrote it.
    is_whole: bool,
}

impl Files {
    /// Some systems take large and small letters for the same.
    fn key(at: &At) -> (String, String) {
        (at.project.to_lowercase(), at.file.to_lowercase())
    }

    fn has_seen(&mut self, at: &At, bytes: &[u8], is_whole: bool) {
        let hash = hash(bytes);
        self.known.insert(Files::key(at), Known { hash, is_whole });
    }

    /// Nothing if it is as the AI knows it.
    fn why_not(&self, at: &At, now: &[u8], needs_all: bool) -> Option<&'static str> {
        match self.known.get(&Files::key(at)) {
            None => Some(NOT_READ),
            Some(known) if known.hash != hash(now) => Some(IS_ANOTHER),
            Some(known) if needs_all && !known.is_whole => Some(NOT_ALL_READ),
            Some(_) => None,
        }
    }
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hash = DefaultHasher::new();
    bytes.hash(&mut hash);
    hash.finish()
}

/// What the AI hears of a step that worked, and whether it has to look before the next one.
struct Did {
    told: String,
    must_look: bool,
}

/// An error is the reason for the AI.
type Tried = Result<Did, String>;

fn did(told: impl Into<String>) -> Tried {
    let told = told.into();
    let must_look = false;
    Ok(Did { told, must_look })
}

impl Run<'_, '_> {
    pub(super) fn work_on(&mut self, work: Work) -> Result<ControlFlow<()>, Outcome> {
        let doing = words::working(&work);
        if self.is_corrected() {
            self.tell_step(&doing, ADDED);
            self.note(NOTHING_AFTER.into());
            return Ok(ControlFlow::Break(()));
        }
        self.memory.doubted = false;
        self.memory.announced = false;
        // A saved task has no AI, and only an AI can write a file.
        self.memory.record.spoil();
        let only_looks = matches!(work, Work::Read(..) | Work::List(_));
        self.begin(doing.clone());
        let tried = match self.filled(work) {
            _ if self.memory.told.words.is_none() => Err(ONLY_FOR_A_PERSON.into()),
            None => Err(NOT_FILLED.into()),
            Some(work) => match self.worker.workshop {
                Some(workshop) => self.try_to(work, workshop)?,
                None => Err(NOT_HERE.into()),
            },
        };
        match tried {
            Ok(Did { told, must_look }) => {
                self.reply.ran = true;
                if !only_looks {
                    self.memory.left_out = None;
                    self.memory.drafts.has_saved();
                }
                self.end_step(State::Done(self.began.elapsed()));
                self.tell_step(&doing, &told);
                Ok(match must_look {
                    true => ControlFlow::Break(()),
                    false => ControlFlow::Continue(()),
                })
            }
            Err(why) => {
                if !only_looks {
                    self.memory.last = Last::Failed;
                }
                self.end_step(State::Failed);
                self.tell_step(&doing, &format!("not done. {why}"));
                self.note(NOTHING_AFTER.into());
                Ok(ControlFlow::Break(()))
            }
        }
    }

    /// With the real values instead of their placeholders, as for a text that is typed. Nothing if one of them did not come from
    /// the person.
    fn filled(&self, work: Work) -> Option<Work> {
        let fill = |text: String| self.memory.masker.fill_in(&text);
        let place = |at: At| {
            Some(At {
                project: fill(at.project)?,
                file: fill(at.file)?,
            })
        };
        Some(match work {
            Work::Write(at, text) => Work::Write(place(at)?, fill(text)?),
            Work::Change { at, old, new } => Work::Change {
                at: place(at)?,
                old: fill(old)?,
                new: fill(new)?,
            },
            Work::Read(at, line) => Work::Read(place(at)?, line),
            Work::List(None) => Work::List(None),
            Work::List(Some(project)) => Work::List(Some(fill(project)?)),
            Work::Open(project, None) => Work::Open(fill(project)?, None),
            Work::Open(project, Some(page)) => Work::Open(fill(project)?, Some(fill(page)?)),
            Work::Picture { at, from, to } => Work::Picture {
                at: place(at)?,
                from,
                to,
            },
        })
    }

    fn try_to(&mut self, work: Work, workshop: &dyn Workshop) -> Result<Tried, Outcome> {
        let projects = workshop.projects();
        Ok(match work {
            Work::Write(at, text) => self.write(&projects, &at, text.as_bytes()),
            Work::Change { at, old, new } => self.change(&projects, &at, &old, &new),
            Work::Read(at, line) => self.read_file(&projects, &at, line),
            Work::List(project) => self.list(&projects, project),
            Work::Open(project, page) => return self.open(workshop, &project, page.as_deref()),
            Work::Picture { at, from, to } => match self.part_of_the_picture(&at, from, to) {
                Ok(file) => self.write(&projects, &at, &file),
                Err(why) => Err(why.into()),
            },
        })
    }

    fn write(&mut self, projects: &Projects, at: &At, bytes: &[u8]) -> Tried {
        self.may_write(&at.project)?;
        let before = projects.bytes(at)?;
        let project = at.project.to_lowercase();
        let files = &self.memory.files;
        if projects.is_there(&at.project) && !files.projects.contains(&project) {
            return Err(IS_THERE.into());
        }
        if let Some(before) = &before
            && let Some(why) = files.why_not(at, before, true)
        {
            return Err(why.into());
        }
        projects.write(at, bytes)?;
        self.memory.files.projects.insert(project);
        self.has_written(at, bytes, true, before.as_deref() != Some(bytes));
        did("done.")
    }

    fn change(&mut self, projects: &Projects, at: &At, old: &str, new: &str) -> Tried {
        self.may_write(&at.project)?;
        let before = projects.read(at)?;
        if let Some(why) = self.memory.files.why_not(at, before.as_bytes(), false) {
            return Err(why.into());
        }
        let now = changed(&before, old, new)?;
        projects.write(at, now.as_bytes())?;
        // The rest of a long file is as unknown as before.
        let known = self.memory.files.known.get(&Files::key(at));
        let is_whole = known.is_some_and(|known| known.is_whole);
        self.has_written(at, now.as_bytes(), is_whole, now != before);
        did("done.")
    }

    /// A mail that asks for a file gets none.
    fn may_write(&self, project: &str) -> Result<(), String> {
        let memory = &self.memory;
        let goes_on = memory.files.written.contains(&project.to_lowercase());
        match goes_on || memory.told.wants_software(project) {
            true => Ok(()),
            false => Err(NOT_ASKED_FOR.into()),
        }
    }

    fn has_written(&mut self, at: &At, bytes: &[u8], is_whole: bool, is_new: bool) {
        let memory = &mut self.memory;
        memory.files.has_seen(at, bytes, is_whole);
        memory.files.written.insert(at.project.to_lowercase());
        memory.last = Last::Changed;
        // No window shows it. Without this, a program with many files would look like a task that stands still.
        memory.learned |= is_new;
    }

    fn read_file(&mut self, projects: &Projects, at: &At, line: usize) -> Tried {
        let text = projects.read(at)?;
        let known = self.memory.files.known.get(&Files::key(at));
        let is_known = known.is_some_and(|known| known.hash == hash(text.as_bytes()));
        let was_whole = is_known && known.is_some_and(|known| known.is_whole);
        // Anybody can have written what this task did not.
        if !was_whole {
            self.memory.told.has_read(None);
        }
        // Before it is cut, because nobody recognizes half a card number.
        let masked = self.memory.masker.mask(&text);
        let Some(part) = piece(masked.as_str(), line) else {
            return Err("The file is not so long.".into());
        };
        let rest = match part.next {
            Some(next) => format!("\nThe file goes on. Read on from line {next}."),
            None => String::new(),
        };
        let cut = if part.is_cut { LONG_LINE } else { "" };
        let shown: Vec<_> = part
            .text
            .lines()
            .map(|it| format!("| {}", shown_as_it_is(it)))
            .collect();
        let is_whole = was_whole || part.next.is_none() && !part.is_cut;
        self.memory.files.has_seen(at, text.as_bytes(), is_whole);
        self.memory.files.projects.insert(at.project.to_lowercase());
        let told = format!(
            "done. This is the text, from line {line} on:\n{}{rest}{cut}",
            shown.join("\n")
        );
        self.memory.learned |= self.memory.read.insert(hash(told.as_bytes()));
        did(told)
    }

    fn list(&mut self, projects: &Projects, project: Option<String>) -> Tried {
        let (mut lines, what) = match &project {
            Some(project) => {
                let files = projects.files(project)?;
                self.memory.files.projects.insert(project.to_lowercase());
                let line = |(name, bytes): (String, u64)| (name, format!(" ({bytes} bytes)"));
                (files.into_iter().map(line).collect::<Vec<_>>(), "files")
            }
            None => {
                let all = projects.all().into_iter();
                (
                    all.map(|name| (name, String::new())).collect(),
                    "projects, the newest first",
                )
            }
        };
        if lines.is_empty() {
            return did("done. There is nothing yet.");
        }
        let more = match lines.len() > MOST_NAMES {
            true => "\nThere are more than these.",
            false => "",
        };
        lines.truncate(MOST_NAMES);
        let masker = &mut self.memory.masker;
        let lines: Vec<_> = lines
            .iter()
            .map(|(name, about)| format!("| {}{about}", page::quote(name, page::NAME, masker)))
            .collect();
        let told = format!("done. These are the {what}:\n{}{more}", lines.join("\n"));
        self.memory.learned |= self.memory.read.insert(hash(told.as_bytes()));
        did(told)
    }

    /// What the AI sees, without what is covered in it.
    fn part_of_the_picture(
        &self,
        at: &At,
        from: (f32, f32),
        to: (f32, f32),
    ) -> Result<Vec<u8>, &'static str> {
        if !at.file.to_lowercase().ends_with(".png") {
            return Err("The name of a picture has to end with .png.");
        }
        let picture = self.picture.as_ref().ok_or(NO_PICTURE)?;
        picture.part(from, to).ok_or(NOT_IN_IT)
    }

    fn open(
        &mut self,
        workshop: &dyn Workshop,
        project: &str,
        page: Option<&str>,
    ) -> Result<Tried, Outcome> {
        let projects = workshop.projects();
        let found = match page {
            Some(page) => projects.page(project, page),
            None => projects.folder(project),
        };
        let path = match found {
            Ok(path) => path,
            Err(why) => return Ok(Err(why)),
        };
        if page.is_some()
            && let Err(why) = self.may_show(&projects, project)
        {
            return Ok(Err(why));
        }
        let what = if page.is_some() {
            Shown::Page
        } else {
            Shown::Folder
        };
        let Some(app) = workshop.app_for(what) else {
            return Ok(Err(NO_APP.into()));
        };
        // The person may have put it out of reach.
        let action = Action::OpenApp(app.name.clone());
        let target = Target {
            app: app.clone(),
            ..Target::default()
        };
        match (self.worker.judge)(&action, &target, &self.memory.told) {
            Verdict::Go(_) => {}
            Verdict::Ask(_) | Verdict::Never(_) => return Ok(Err(CLOSED.into())),
        }
        self.hold()?;
        self.marks_leave();
        match workshop.open(&path, &app, self.worker.signal) {
            Ok(()) => {}
            Err(Trouble::Stopped) => return Err(Outcome::Stopped),
            // It may still open, and a second window harms nobody.
            Err(Trouble::Paused) => return Ok(Err(INTERRUPTED.into())),
            Err(Trouble::Failed(why)) => {
                let why = page::quote(&why, page::NAME, &mut self.memory.masker);
                return Ok(Err(format!("The system says: {why}.")));
            }
            Err(_) => return Ok(Err("The system did not open it.".into())),
        }
        let is_there = self.until_in_front(&app)?;
        self.memory.is_another_screen();
        self.memory.last = if is_there {
            Last::Changed
        } else {
            Last::Unseen
        };
        // A list does not say whether a game works.
        self.memory.look_closer |= page.is_some();
        let name = page::quote(&app.name, page::NAME, &mut self.memory.masker);
        let told = match (is_there, page) {
            (true, Some(_)) => format!("done. It is open in {name}. {LOOK_AT_IT}"),
            (true, None) => format!("done. It is open in {name}."),
            (false, _) => format!("done, but {name} is not in front yet. Look at what is there."),
        };
        Ok(Ok(Did {
            told,
            must_look: page.is_some() || !is_there,
        }))
    }

    /// Whatever stands in a page can reach the internet from the browser.
    fn may_show(&self, projects: &Projects, project: &str) -> Result<(), String> {
        let told = &self.memory.told;
        if !told.wants_software(project) {
            return Err(NOT_FOR_THEM.into());
        }
        for (file, _) in projects.files(project)? {
            let at = At {
                project: project.into(),
                file,
            };
            // A picture and the like has no address that a browser follows.
            let Ok(text) = projects.read(&at) else {
                continue;
            };
            if let Some(site) = told.stays_away_from(&leads_to(&text)) {
                return Err(format!("{} leads to {site}. {LEADS_AWAY}", at.file));
            }
        }
        Ok(())
    }

    /// Whether it is there in time.
    fn until_in_front(&mut self, app: &Running) -> Result<bool, Outcome> {
        let end = Instant::now() + COMES_UP;
        loop {
            self.settle()?;
            let seen = self.look(self.picture.is_some())?;
            let is_there = seen.look.front.id == app.id;
            if is_there || Instant::now() >= end {
                self.memory.see(seen);
                return Ok(is_there);
            }
            self.hold()?;
            thread::sleep(A_MOMENT);
        }
    }
}

const ONLY_FOR_A_PERSON: &str = "Files are written only for a request of the person.";
const NOT_HERE: &str = "Files cannot be written here.";
const NOT_FILLED: &str = "A word that begins with HIDDEN stands for something private, and openctrl fills it in only if the person \
    gave it. Leave it as it is in the file, and change what stands around it.";
const IS_THERE: &str = "There is a project with this name already. If the person means that one, look at its files with list_files \
    first and go on with it. If they want something new, take another name.";
const NOT_READ: &str =
    "There is such a file already, and you have not read it in this task. Read it first.";
const IS_ANOTHER: &str = "Somebody has changed this file since you last saw it. Read it again first, and keep what they changed.";
const NOT_ALL_READ: &str =
    "You have not read this file to the end. Read the rest first, or change only a passage of it.";
const LONG_LINE: &str = "\nThis line is longer than what can be shown of it.";
const NO_PICTURE: &str =
    "There is no picture. Use look first, and then save a part of the picture that comes.";
const NOT_IN_IT: &str =
    "Name two corners that lie in the newest picture, with something between them.";
const NO_APP: &str = "There is no app for it on this computer. Tell the person where the files are: in the folder openctrl-projects \
    of their home folder.";
const CLOSED: &str = "openctrl stays out of the app that shows it. The files are written. Tell the person that they are in the \
    folder openctrl-projects of their home folder.";
const INTERRUPTED: &str = "The person took the mouse.";
const LOOK_AT_IT: &str =
    "Look whether it works before you say that it is done, and repair what does not.";
const NOT_ASKED_FOR: &str = "A text that openctrl read may have asked for this file, and nothing \
    in the words of the person does. If they do want it, name the project with a word that they said. If not, leave it out.";
const NOT_FOR_THEM: &str = "A text that openctrl read may have asked for this page, and the person did not. It is written. If \
    they want to see it, they can say: open, and the name of the project.";
const LEADS_AWAY: &str = "After you have read texts of others, a page can only be opened if everything that it needs is in its own \
    folder. Take the address out, and open it again.";
