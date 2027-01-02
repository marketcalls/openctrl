//! What a task remembers from its first turn to its last one.

use super::ForGood;
use super::answers::Answers;
use super::conversation::Partner;
use super::done::Deeds;
use super::drafts::Drafts;
use super::earlier::{self, Earlier, remembered};
use super::ended_in::EndedIn;
use super::files::Files;
use super::page::Seen;
use super::read_on::LongText;
use super::rounds::Rounds;
use super::same::is_same_title;
use super::slides::Shelf;
use super::step::{Page, Pressed};
use super::thought::thought;
use super::words::{self, title};
use crate::action::Action;
use crate::ai::{Thought, Turn, Usage};
use crate::learned::Record;
use crate::privacy::{Mark, Masked, MaskedPicture, Masker};
use crate::safety::typing::is_a_cell;
use crate::safety::{Painted, Told, Wanted, place_of};
use crate::scene::{Progress, State};
use crate::screen::{Control, ControlId, InFront, Look, Place, Role, Target, Window, WindowId};
use std::collections::HashSet;
use std::fmt;
use std::mem::{Discriminant, discriminant};
use std::time::Instant;

/// A task that has ended but can go on: what was said, and which steps ran already.
pub struct Rest {
    pub(super) told: Told,
    pub(super) earlier: Vec<Earlier>,
    pub(super) masker: Masker,
    /// Everything so far, as the AI gets it. Nothing in it changes unless it has become too long, so the provider can reuse it.
    pub(super) talk: Vec<Turn>,
    /// What can take the place of an old screen in the talk, with the number of its turn.
    pub(super) briefs: Vec<(usize, Masked)>,
    /// What came of the last steps, for the next request.
    pub(super) notes: Vec<String>,
    /// Those of the last answer to a coding agent, in case it was not there any more to hear them.
    pub(super) report: Vec<String>,
    /// Answers for the person that were not shown yet.
    pub(super) said: Vec<String>,
    /// Ordered texts that stand only in an answer so far.
    pub(super) drafts: Drafts,
    pub(super) progress: Progress,
    pub(super) usage: Usage,
    pub(super) turns: u32,
    /// Risky steps that were tried, as the person saw them. If the same is about to happen again, the question says so.
    pub(super) risky: Vec<String>,
    /// Those of them that ran, or may have, if safe mode asks about them. A "Share" that only opens a dialog is no first time for
    /// the "Share" in it.
    pub(super) ran: Vec<String>,
    /// Those that sent, deleted or paid something, and for whom.
    pub(super) for_good: Vec<ForGood>,
    /// What stood in the fields that this task changed.
    pub(super) was: Vec<Was>,
    /// What was done since something last changed on the screen. What pays something stays, because a page that comes back does not
    /// say that nothing was paid.
    pub(super) deeds: Deeds,
    /// Those of them that were done before the screen changed.
    pub(super) paid: Deeds,
    /// To the questions of openctrl itself
    pub(super) answers: Answers,
    /// Steps that failed and have not worked since. One that failed twice stands there twice.
    pub(super) failed: Vec<Key>,
    /// What was done since the task last came to something new, in the words of the bar.
    pub(super) tried: Vec<String>,
    /// Steps that may have happened, and nobody could say.
    pub(super) unsure: Vec<(Key, Whose)>,
    /// The steps of replies that broke off, in all the ways in which the next reply may begin with them again.
    pub(super) broken: Vec<Vec<Key>>,
    pub(super) last: Last,
    /// The AI has heard why its "done" does not count yet, and has not tried anything since.
    pub(super) doubted: bool,
    /// The last step should have finished something, but there is a sign that it did not. The AI has not seen the screen since.
    pub(super) unfinished: Option<&'static str>,
    /// What the AI was shown in this task, so that a page that it knows is not new.
    pub(super) pages: Vec<Page>,
    /// What the last step pressed. Nothing if it pressed nothing.
    pub(super) pressed: Option<Pressed>,
    /// The fields that this task wrote into.
    pub(super) filled: Vec<Filled>,
    /// Those that did not take all of a private value, and whether they were empty before. The AI only knows a word for it and
    /// cannot write it in another way.
    pub(super) cut: Vec<(Key, bool)>,
    /// Those whose text would have lost its lines. The AI has heard that, so the next time it means it.
    pub(super) one_line: Vec<Key>,
    /// The person added something while steps were running, and the AI has not been asked yet whether the rest is missing.
    pub(super) added_between: bool,
    /// The answers that the bar has shown during the task, and those of them that the person has gone on from.
    pub(super) shown: Vec<String>,
    pub(super) known: Vec<String>,
    /// Turns in a row that changed nothing.
    pub(super) idle: u32,
    /// Replies in a row that were of no use.
    pub(super) useless: u32,
    pub(super) rounds: Rounds,
    /// Requests that had to go out because something did not work.
    pub(super) troubles: u32,
    /// The person knows that the day got expensive.
    pub(super) told_the_cost: bool,
    /// Who gets the messages.
    pub(super) partner: Partner,
    /// Waits that ran out since anything was done.
    pub(super) waited: u32,
    /// The AI has heard that it only announced a step.
    pub(super) announced: bool,
    /// The AI has heard that its answer ended with a wish for a yes, and that nobody saw it. Nothing has changed since.
    pub(super) wished: bool,
    /// The question that the person did not answer, and whether the AI has asked something since.
    pub(super) unanswered: String,
    pub(super) asks_again: bool,
    /// Why the last step was left out, for a person who wants no questions. They hear it at the end.
    pub(super) left_out: Option<String>,
    /// The number of what was on the clipboard before the step under way, if that step copies.
    pub(super) copied_before: Option<u64>,
    /// As `Report` has it.
    pub(super) must_be_read: bool,
    pub(super) for_later: Option<String>,
    /// What the person has said already for the time after this.
    pub(super) next: Vec<String>,
    /// What openctrl opened for this while they were still speaking.
    pub(super) opened: Vec<Action>,
    /// Something new for the AI that does not show on the screen.
    pub(super) learned: bool,
    /// Something goes along with the words, such as a picture on the clipboard, and only the AI has heard of it.
    pub(super) goes_along: bool,
    /// The AI wants a picture, or has just clicked in one.
    pub(super) look_closer: bool,
    /// It wanted one, and none could be taken.
    pub(super) sees_none: bool,
    /// The picture that the AI wants to go on seeing.
    pub(super) kept: Option<MaskedPicture>,
    /// Where it drew, played or clicked on what an app paints itself, and the person let it.
    pub(super) painted: Vec<Painted>,
    /// As `Report` has it.
    pub(super) ended_in: Option<EndedIn>,
    /// The text that was read last, if it was too long for one reply.
    pub(super) long_text: Option<LongText>,
    /// What it knows of the software that it writes.
    pub(super) files: Files,
    /// What it knows of the presentations that it has written.
    pub(super) shelf: Shelf,
    /// Texts that were read before, as hashes.
    pub(super) read: HashSet<u64>,
    /// The screen when the last turn began.
    pub(super) before: Option<Seen>,
    /// Where the steps of this turn did something that only a picture can show.
    pub(super) touched: Vec<Place>,
    /// The screen after the last step that ran, or at the beginning of the turn.
    pub(super) newest: Seen,
    /// As the AI knows it.
    pub(super) today: String,
    /// What was done, so that it can be done again without the AI.
    pub(super) record: Record,
}

/// A field that this task wrote into, and what stood there afterwards.
pub(super) struct Filled {
    pub(super) field: Key,
    /// To tell it from others that are called the same.
    pub(super) place: Place,
    /// Of the page. On another one, a field with this name is another field.
    pub(super) address: Option<String>,
    /// The words of the AI and the text itself, if the field is to hold just that.
    pub(super) wanted: Option<(String, String)>,
    pub(super) is_whole: bool,
    pub(super) value: String,
    /// In a sheet, which reads what was written only once another cell is chosen.
    pub(super) is_cell: bool,
}

/// A field that held something before this task changed it.
pub(super) struct Was {
    pub(super) field: Key,
    pub(super) place: Place,
    /// What this task left there. If it finds something else, somebody else wrote that, or it is the next entry of a list.
    pub(super) left: String,
    /// With the name of the field.
    pub(super) text: String,
}

/// Letters of what came of one step, once the talk has become too long.
const NOTE: usize = 300;
/// Whoever reads at the end what was tried does not want more than this.
const TRIED: usize = 4;
const CUT_NOTE: &str = " (the rest is left out, read it again if you need it)";
const OLD_SCREEN: &str =
    "What happened. The controls of that time are left out, because this talk became too long.";

/// What came of the last step that should have changed something.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Last {
    #[default]
    Nothing,
    Changed,
    Unchanged,
    /// No control shows a change, but something that an app paints itself is different.
    Repainted,
    /// The screen could not be read afterwards.
    Unseen,
    Failed,
}

impl Rest {
    pub(super) fn thought(&self) -> Thought {
        let told = &self.told;
        let words = told.english.as_ref().or(told.words.as_ref());
        thought(words.map_or("", String::as_str), self.turns, self.troubles)
    }

    /// Whenever the front window was read again.
    pub(super) fn see(&mut self, seen: Seen) {
        let look = seen.hidden.is_none().then_some(&seen.look);
        // Only at the very beginning. Nobody can say later what the person had in front.
        if self.told.began_in.is_none() {
            let place = look.and_then(|look| place_of(&look.front, look.window.as_ref()));
            self.told.began_in = Some(place.unwrap_or_default());
        }
        self.record.see(look);
        self.is_shown(seen);
    }

    /// What was in front at the newest look, as the rules name it.
    pub(super) fn place(&self) -> String {
        let look = &self.newest.look;
        place_of(&look.front, look.window.as_ref()).unwrap_or_default()
    }

    /// The same, for a look that is no step of its own.
    pub(super) fn is_shown(&mut self, seen: Seen) {
        if seen.hidden.is_none() {
            self.told.visited.see(&seen.look);
        }
        self.newest = seen;
    }

    pub fn progress(&self) -> &Progress {
        &self.progress
    }

    /// With what the person asked for before that. What was read then counts as read now, because the AI hears of it.
    pub fn after(mut self, earlier: Vec<Earlier>) -> Rest {
        let earlier = remembered(earlier);
        for place in earlier.iter().flat_map(|earlier| earlier.end.read_in()) {
            self.told.has_read_none_of_others(Some(place.clone()));
        }
        // The newest one knows best what they do there, and the first one counts.
        let painted = earlier.iter().rev().flat_map(Earlier::painted);
        self.told.painted.extend(painted.cloned());
        self.earlier = earlier;
        self
    }

    /// What was in front when they began to say it.
    pub fn was_said_to(&mut self, front: Option<InFront>) {
        self.told.said_to = front;
    }

    /// These commands wait until it is done.
    pub fn comes_before(&mut self, next: Vec<String>) {
        self.next = next;
    }

    /// Apps and addresses that openctrl opened for this while they were still speaking.
    pub fn has_opened(&mut self, opened: Vec<Action>) {
        self.opened = opened;
    }

    /// The AI hears this from openctrl before its first step, and not as the words of the person. What was done then belongs to this
    /// one time, so nobody can do it again without the AI.
    pub fn with_note(mut self, note: &'static str) -> Rest {
        self.notes.push(note.into());
        self.goes_along = true;
        self.record.spoil();
        self
    }

    pub fn mark(&self) -> Mark {
        self.masker.mark()
    }

    /// The AI thinks about the same words already, and there hidden things are called by this mark. What it has heard here stays
    /// as it is.
    pub fn hides_like(&mut self, mark: Mark) {
        if self.talk.is_empty() {
            self.masker.marks_with(mark);
        }
    }

    pub fn new(told: Told) -> Rest {
        // The same words from somebody who speaks English can be another request.
        let own = told.words.as_deref();
        let own = own.filter(|_| told.translated_from.is_none());
        Rest {
            record: Record::new(own),
            masker: Masker::new(told.words.as_deref()),
            progress: Progress {
                title: told.words.as_deref().map(title).unwrap_or_default(),
                ..Progress::default()
            },
            told,
            earlier: Vec::new(),
            talk: Vec::new(),
            briefs: Vec::new(),
            notes: Vec::new(),
            report: Vec::new(),
            said: Vec::new(),
            drafts: Drafts::default(),
            usage: Usage::default(),
            turns: 0,
            risky: Vec::new(),
            ran: Vec::new(),
            for_good: Vec::new(),
            was: Vec::new(),
            deeds: Deeds::default(),
            paid: Deeds::default(),
            answers: Answers::default(),
            failed: Vec::new(),
            tried: Vec::new(),
            unsure: Vec::new(),
            painted: Vec::new(),
            ended_in: None,
            broken: Vec::new(),
            last: Last::Nothing,
            doubted: false,
            unfinished: None,
            pages: Vec::new(),
            pressed: None,
            filled: Vec::new(),
            cut: Vec::new(),
            one_line: Vec::new(),
            added_between: false,
            shown: Vec::new(),
            known: Vec::new(),
            idle: 0,
            useless: 0,
            rounds: Rounds::default(),
            troubles: 0,
            told_the_cost: false,
            partner: Partner::default(),
            waited: 0,
            announced: false,
            wished: false,
            unanswered: String::new(),
            asks_again: false,
            left_out: None,
            copied_before: None,
            must_be_read: false,
            for_later: None,
            next: Vec::new(),
            opened: Vec::new(),
            learned: false,
            goes_along: false,
            look_closer: false,
            sees_none: false,
            kept: None,
            long_text: None,
            files: Files::default(),
            shelf: Shelf::default(),
            read: HashSet::new(),
            before: None,
            touched: Vec::new(),
            newest: Seen::default(),
            today: String::new(),
        }
    }

    /// What a step changed in this field. Afterwards nothing on the screen shows it any more.
    pub(super) fn was_there(
        &mut self,
        before: &Control,
        field: Key,
        did: Option<&Action>,
        now: Option<&str>,
    ) {
        const LONGEST: usize = 400;
        let old = before.value.as_deref().unwrap_or_default();
        if before.role == Role::PasswordField || old.trim().is_empty() {
            return;
        }
        let is_short = |text: &str| text.chars().count() <= LONGEST;
        let left = now.unwrap_or_default().to_owned();
        let held = match did {
            _ if is_short(old) && now == Some(old) => return,
            _ if is_short(old) => old.to_owned(),
            // Half of a long text in its place would be worse than nothing.
            Some(Action::Replace { old, new, .. }) if is_short(old) && is_short(new) => {
                format!("{old} (now there: {new})")
            }
            _ => return,
        };
        let place = before.place;
        let mut known = self.was.iter_mut();
        let is_known = |it: &&mut Was| it.field == field && it.place == place && it.left == old;
        if let Some(known) = known.find(is_known).filter(|_| is_short(old)) {
            known.left = left;
            return;
        }
        // It shows only what came out.
        let is_result = is_a_cell(before) && old.contains(|it: char| it.is_ascii_digit());
        let note = if is_result {
            " (as shown, there may have been a formula)"
        } else {
            ""
        };
        let text = format!("{}: {held}{note}", words::name(Some(before)));
        self.was.push(Was {
            field,
            place,
            left,
            text,
        });
    }

    /// For the next command. Then nothing on the screen may tell any more that something of it is private.
    pub(super) fn what_was_there(&mut self) -> Vec<String> {
        let masker = &mut self.masker;
        let texts = self.was.iter().map(|it| {
            let masked = masker.mask(&it.text);
            masker.in_plain_words(masked.as_str())
        });
        texts.collect()
    }

    /// Each way once, and only the last ones.
    pub(super) fn tries(&mut self, doing: &str) {
        self.tried.retain(|tried| tried != doing);
        self.tried.push(doing.into());
        if self.tried.len() > TRIED {
            self.tried.remove(0);
        }
    }

    /// The steps that worked, in the words of the bar.
    pub(super) fn did(&self) -> Vec<String> {
        let steps = self.progress.steps.iter();
        let done = steps.filter(|step| matches!(step.state, State::Done(_)));
        done.map(|step| step.text.clone()).collect()
    }

    /// Answers for the person that they see at the end.
    pub(super) fn remember(&mut self, said: Vec<String>) {
        for text in said {
            if !self.said.contains(&text) {
                self.said.push(text);
            }
        }
    }

    /// Whether the end of the task has to say so.
    pub(super) fn has_left_out(&self) -> bool {
        self.left_out.is_some() || self.answers.have_left_out()
    }

    /// All they have asked for, in English if somebody translated it.
    pub(super) fn request(&self) -> &str {
        let words = self.told.english.as_ref().or(self.told.words.as_ref());
        words.map_or("", String::as_str)
    }

    /// The text that they ordered in an app. "Make it longer" is no such order if the text before stood only in an answer.
    pub(super) fn wanted(&self) -> Wanted {
        if self.shelf.is_what_they_want() {
            return Wanted::Slides;
        }
        match self.told.is_about_an_earlier_text() && earlier::was_only_told(&self.earlier) {
            true => Wanted::Nothing,
            false => self.told.wanted(),
        }
    }

    pub(super) fn wants_a_text(&self) -> bool {
        self.wanted() != Wanted::Nothing
    }

    /// The same, before the end. A text that is to go into an app is no answer, unless it gets nowhere.
    pub(super) fn set_aside(&mut self, said: Vec<String>) {
        let wants_a_text = self.wants_a_text();
        let said = said.into_iter();
        let said = said.filter(|it| !wants_a_text || !self.drafts.keeps(it));
        let said = said.collect();
        self.remember(said);
    }

    /// The task has ended without it, and nobody should have to order it once more.
    pub(super) fn bring_back_the_draft(&mut self) {
        let text = self.drafts.take("");
        self.remember(text.into_iter().collect());
    }

    /// What came of the last steps, without the screen and the long texts.
    pub(super) fn brief(&mut self) -> Masked {
        let mut lines = vec![OLD_SCREEN.to_owned()];
        for note in &self.notes {
            // Cut only what is masked: half a card number would no longer look like one.
            let note = self.masker.mask(note);
            let mut letters = note.as_str().chars();
            let begins: String = letters.by_ref().take(NOTE).collect();
            let is_cut = letters.next().is_some();
            lines.push(format!("- {begins}{}", if is_cut { CUT_NOTE } else { "" }));
        }
        self.masker.mask(&lines.join("\n"))
    }

    /// The next time, the same step is another one. Only a payment stays what it was. An AI that asks after every part of a story
    /// whether it may go on hears each time that it has to.
    pub(super) fn is_another_screen(&mut self) {
        self.wished = false;
        self.paid.add_payments(std::mem::take(&mut self.deeds));
    }

    /// Leaves out the old screens and the long texts, for a model that cannot read so much. What the person said, what the AI did
    /// and what came of it stays. False if there is nothing left to leave out.
    pub(super) fn shorten(&mut self) -> bool {
        let is_screen = |turn: &Turn| matches!(turn, Turn::Screen(_));
        let newest = self.talk.iter().rposition(is_screen).unwrap_or_default();
        let (old, new) = std::mem::take(&mut self.briefs)
            .into_iter()
            .partition::<Vec<_>, _>(|(at, _)| *at < newest);
        self.briefs = new;
        let shorter = !old.is_empty();
        for (at, brief) in old {
            self.talk[at] = Turn::Screen(brief);
        }
        // What the AI reads again because it was left out here is new for it.
        if shorter {
            self.read.clear();
        }
        shorter
    }

    /// Whether these are the first steps of a reply that broke off after they had run.
    pub(super) fn ran_before(&self, steps: &[Key]) -> bool {
        self.broken.iter().any(|ran| ran.starts_with(steps))
    }

    pub(super) fn broke_off_after(&mut self, steps: Vec<Key>) {
        if steps.is_empty() {
            return;
        }
        for ran in &mut self.broken {
            // The next reply can begin anew or only with what was left.
            if steps.starts_with(ran) {
                ran.clone_from(&steps);
            } else {
                ran.extend_from_slice(&steps);
            }
        }
        if !self.broken.contains(&steps) {
            self.broken.push(steps);
        }
    }
}

/// Without anything that was typed or shown.
impl fmt::Debug for Rest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Rest after {} turns", self.turns)
    }
}

/// Whom a step is for, as far as the window shows it. The button is the same for everybody.
#[derive(Clone)]
pub(super) struct Whose {
    about: String,
    window: Option<Window>,
    at: Instant,
}

impl Whose {
    pub(super) fn of(target: &Target) -> Whose {
        Whose {
            about: words::about(target, true),
            window: target.window.clone(),
            at: Instant::now(),
        }
    }

    /// Only if that is certain, because otherwise somebody gets the same message twice.
    pub(super) fn is_for_another(&self, now: &Whose) -> bool {
        let passed = now.at.saturating_duration_since(self.at);
        let differs = |then: &str, now: &str| {
            let is_empty = then.trim().is_empty() || now.trim().is_empty();
            !is_empty && !is_same_title(then, now, passed)
        };
        let (Some(then), Some(there)) = (&self.window, &now.window) else {
            return false;
        };
        let page = |window: &Window| {
            let address = window.address.clone()?.ok()?;
            address.split(['?', '#']).next().map(String::from)
        };
        let is_another_page = page(then).zip(page(there)).is_some_and(|(a, b)| a != b);
        differs(&self.about, &now.about) && (is_another_page || differs(&then.title, &there.title))
    }
}

/// Which step this is, also in a later turn, when the same control has another number.
#[derive(Clone, PartialEq)]
pub(super) struct Key {
    kind: Discriminant<Action>,
    with: String,
    on: Vec<Option<(Role, String, Option<String>)>>,
    window: Option<WindowId>,
}

impl Key {
    pub(super) fn of(action: &Action, look: &Look) -> Key {
        let on = |id| {
            let control = control(look, id)?;
            Some((control.role, control.name.clone(), control.row.clone()))
        };
        let mut with = match action {
            Action::OpenApp(text)
            | Action::CloseApp(text)
            | Action::Photograph(text, _)
            | Action::SetValue(_, text)
            | Action::Type(_, text)
            | Action::WaitFor(text, _) => text.clone(),
            Action::Replace { old, new, .. } => format!("{old:?} {new:?}"),
            Action::Select(_, words) => words.clone(),
            Action::OpenUrl(address) => address.as_str().into(),
            Action::OpenFolder(folder) => folder.word().into(),
            Action::FocusWindow(id) => format!("{id:?}"),
            Action::Arrange(id, position) => format!("{id:?} {position:?}"),
            Action::Adjust(dial) => format!("{dial:?}"),
            Action::Menu(names) => names.join("\n"),
            Action::Key(_, keys) => format!("{keys:?}"),
            Action::Draw(_, drawing) => format!("{drawing:?}"),
            Action::Scroll {
                direction, pages, ..
            } => format!("{direction:?} {pages}"),
            Action::ClickAt { x, y, how } => format!("{x} {y} {how:?}"),
            Action::DragAt { from, to } => format!("{from:?} {to:?}"),
            _ => String::new(),
        };
        // Two numbers that lead nowhere are two mistakes.
        for id in controls_of(action).filter(|id| control(look, *id).is_none()) {
            with += &format!(" {id:?}");
        }
        let anywhere = matches!(
            action,
            Action::OpenApp(_)
                | Action::CloseApp(_)
                | Action::Photograph(..)
                | Action::OpenUrl(_)
                | Action::OpenFolder(_)
                | Action::FocusWindow(_)
                | Action::Arrange(..)
                | Action::Adjust(_)
                | Action::WaitFor(..)
        );
        let window = look.window.as_ref().filter(|_| !anywhere);
        Key {
            kind: discriminant(action),
            with,
            on: controls_of(action).map(on).collect(),
            window: window.map(|w| w.id),
        }
    }

    /// The AI made up a number, or took one from an old list.
    pub(super) fn leads_nowhere(&self) -> bool {
        self.on.contains(&None)
    }
}

/// The same control in a newer list.
pub(super) fn found_again<'l>(key: &Key, look: &'l Look) -> Option<&'l Control> {
    let is_same = |control: &&Control| Key::of(&Action::ReadText(control.id), look) == *key;
    look.controls.iter().find(is_same)
}

pub(super) fn control(look: &Look, id: ControlId) -> Option<&Control> {
    look.controls.iter().find(|control| control.id == id)
}

pub(super) fn controls_of(action: &Action) -> impl Iterator<Item = ControlId> + use<> {
    let (first, second) = match action {
        Action::Press(id)
        | Action::Also(id)
        | Action::DoubleClick(id)
        | Action::RightClick(id)
        | Action::Hover(id)
        | Action::SetValue(id, _)
        | Action::Type(id, _)
        | Action::Replace { control: id, .. }
        | Action::Select(id, _)
        | Action::Key(id, _)
        | Action::Draw(id, _)
        | Action::ReadText(id) => (Some(*id), None),
        Action::Drag { from, to } => (Some(*from), Some(*to)),
        Action::Scroll { control, .. } => (*control, None),
        Action::OpenApp(_)
        | Action::CloseApp(_)
        | Action::EndApp(_)
        | Action::Photograph(..)
        | Action::OpenUrl(_)
        | Action::OpenFolder(_)
        | Action::FocusWindow(_)
        | Action::Arrange(..)
        | Action::Adjust(_)
        | Action::Menu(_)
        | Action::ShowMenu(_)
        | Action::ClickAt { .. }
        | Action::DragAt { .. }
        | Action::WaitFor(..) => (None, None),
    };
    first.into_iter().chain(second)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screen::Field;

    /// If that is wrong once, somebody gets the same message twice.
    #[test]
    fn a_message_is_for_somebody_else_only_if_the_window_says_so() {
        let whose = |to: &str, title: &str, address: Option<&str>| {
            Whose::of(&Target {
                fields: vec![Field {
                    name: "To".into(),
                    content: to.into(),
                }],
                window: Some(Window {
                    title: title.into(),
                    address: address.map(|it| Ok(it.into())),
                    ..Window::default()
                }),
                ..Target::default()
            })
        };
        let (sam, kim) = (
            "https://chat.example.org/sam?tab=1",
            "https://chat.example.org/kim",
        );
        let first = whose("Sam", "New message", Some(sam));
        for (now, is_for_another) in [
            (whose("Kim", "New message", Some(kim)), true),
            (whose("Kim", "Message to Kim", Some(sam)), true),
            // The field alone may only show the name in another way.
            (whose("Kim", "New message", Some(sam)), false),
            (
                whose(
                    "Kim",
                    "New message",
                    Some("https://chat.example.org/sam?tab=2"),
                ),
                false,
            ),
            (whose("Kim", "New message", None), false),
            // The page went on by itself after the message.
            (whose("Sam", "Message sent", Some(kim)), false),
            (whose("", "", Some(kim)), false),
            (Whose::of(&Target::default()), false),
        ] {
            let about = (&now.about, &now.window);
            assert_eq!(first.is_for_another(&now), is_for_another, "{about:?}");
        }
    }
}
