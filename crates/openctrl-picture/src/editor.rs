//! Changes a sheet by orders and with the mouse, and takes changes back.

mod arrange;
mod covering;
mod effects;
pub(crate) mod find;
mod goes_along;
mod ground;
mod history;
mod list;
mod look;
mod mouse;
mod own;
mod paint;
mod part;
pub(crate) mod private;
pub(crate) mod put;
mod restyle;
pub(crate) mod room;
mod series;
mod shape;
mod stays_hidden;
pub(crate) mod target;
#[cfg(test)]
mod tests;
mod which;
mod words;

use crate::draw::Letters;
use crate::mark::{MarkId, Style};
use crate::sheet::{SharedPicture, Sheet, Thing};
use covering::Watched;
use history::{History, Moment};
use mouse::Hand;
use openctrl_core::editor::{
    Amount, Area, Order, OwnStyle as OwnStyleOrder, Point, Tool, Use, Which,
};
use own::OwnStyles;
use series::Series;
use std::collections::VecDeque;
use std::sync::Arc;
use tiny_skia::Pixmap;

pub use list::{Listed, beside as beside_step, step as step_sign};
pub use look::{fits as tool_has, main_color};
pub use mouse::AreaBy;
pub use own::{FIRST_SET, OwnStyle, read_styles, write_styles};
pub(crate) use room::is_in;
pub(crate) use shape::{Ruler, around_all, box_of, corners, moved, turned};

/// What can be done to the picture although somebody should know something about it. They hear it behind what was done.
const BLUR_IS_WEAK: &str = "Blurred words can sometimes be read again. Black out is safe.";
const OLDEST_ARE_GONE: &str = "The oldest steps cannot be taken back any more, because they took too much memory. The original is \
    still there.";

pub struct Editor {
    now: Moment,
    letters: Letters,
    tool: Tool,
    /// It was taken twice, so it stays in the hand.
    keeps_tool: bool,
    /// What each tool puts next, in the order of `Tool::ALL`.
    styles: [Style; Tool::ALL.len()],
    history: History,
    /// A slider that is pulled, or words that are being written.
    series: Option<Series>,
    question: Option<Sentence>,
    /// What the person said to questions about the sentence at hand.
    answers: Vec<(Asked, usize)>,
    hand: Hand,
    area_by: AreaBy,
    /// Those that were clicked with `AreaBy::Corners` until the line is closed.
    corners_so_far: Vec<Point>,
    own: OwnStyles,
    /// Of the person, by name, for watermarks.
    pictures: Vec<(String, SharedPicture)>,
    grid: bool,
    snap: bool,
    warned_of_blur: bool,
    /// As long as somebody works on the picture who does not see it.
    watched: Option<Box<Watched>>,
    last_id: u32,
    last_group: u32,
}

/// What came of an order, in words for the person.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    /// Such as "Arrow on Save".
    Changed(String),
    /// Nothing was changed, and why.
    Not(String),
    /// Each of these places fits. They have numbers now, from 1, and `Editor::answer` goes on.
    WhichPlace(Vec<Area>),
    /// The same for marks.
    WhichMark(Vec<MarkId>),
    /// The editor has nothing to do with it, but the app.
    ForTheApp(Use),
    /// The app brings this picture of its library, by its number there, or the last one, and gives it to `Editor::add_picture`.
    AddPicture(Option<usize>),
    /// The app shows the picture in another size. The same as in `Order::Zoom`.
    Zoom(Option<Amount>),
}

impl Done {
    /// What the person should hear also where the change itself can be seen.
    pub fn warning(&self) -> Option<&str> {
        let Done::Changed(words) = self else {
            return None;
        };
        let begins = [BLUR_IS_WEAK, OLDEST_ARE_GONE].map(|warning| words.find(warning));
        let first = begins.into_iter().flatten().min()?;
        words.get(first..)
    }
}

/// A finished picture that comes beside the one on the desk. What was hidden in it is not in its pixels any more, nor in its words.
pub struct Neighbor {
    pub picture: Arc<Pixmap>,
    /// How many pixels a point has in it.
    pub scale: f32,
    /// What can be seen in it and has a name, by its place there. Nothing if nobody could read it, which is not the same as no
    /// words: openctrl never says that it has hidden something by name in a picture that it cannot read.
    pub things: Option<Arc<[Thing]>>,
}

/// What lies below the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Grip(MarkId, Grip),
    Mark(MarkId),
    Nothing,
}

/// What can be pulled at a mark that is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    TopLeft,
    Top,
    TopRight,
    Left,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// Of an arrow or a line, and where its curve is pulled to.
    Start,
    End,
    Bend,
    /// Where the tip of a bubble points to, or what a magnifier shows.
    Aim,
    Rotate,
}

/// What is chosen, with everything to pull at. The UI draws it, because it is no part of the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub mark: MarkId,
    pub area: Area,
    /// In degrees around the center of the area.
    pub turned: f32,
    pub grips: Vec<(Grip, Point)>,
}

/// Why an order is not carried out, or not yet.
#[derive(Clone, Debug)]
enum Stop {
    Not(String),
    WhichPlace(Asked, Vec<Area>),
    WhichMark(Asked, Vec<MarkId>),
}

/// What a question is about. The same name in one sentence is asked only once.
#[derive(Clone, Debug, PartialEq)]
enum Asked {
    Place(Vec<String>),
    Mark(Which),
}

/// Orders that belong together. One undo takes all of them back.
struct Sentence {
    /// The first one waits for an answer, if there is one.
    orders: VecDeque<Order>,
    before: Moment,
    /// What has a number now.
    choices: Vec<Area>,
    asked: Option<Asked>,
}

impl Editor {
    pub fn new(sheet: Sheet, letters: Letters) -> Editor {
        let last_id = sheet.marks.iter().map(|mark| mark.id.0).max();
        let last_group = sheet.marks.iter().filter_map(|mark| mark.group).max();
        let steps = sheet
            .marks
            .iter()
            .filter(|mark| mark.kind.tool() == Tool::Steps);
        let last_step = steps.map(|mark| mark.style.number).max();
        Editor {
            history: History::new(sheet.clone()),
            now: Moment {
                sheet,
                chosen: Vec::new(),
                last: Vec::new(),
                part: None,
                next_step: last_step.map_or(1, |last| last.saturating_add(1)),
            },
            letters,
            tool: Tool::Move,
            keeps_tool: false,
            styles: Tool::ALL.map(Style::of),
            series: None,
            question: None,
            answers: Vec::new(),
            hand: Hand::Free,
            area_by: AreaBy::Form,
            corners_so_far: Vec::new(),
            own: OwnStyles::default(),
            pictures: Vec::new(),
            grid: false,
            snap: true,
            warned_of_blur: false,
            watched: None,
            last_id: last_id.unwrap_or(0),
            last_group: last_group.unwrap_or(0),
        }
    }

    /// The fonts are there now. Whoever began without them goes on with what they have done.
    pub fn use_letters(&mut self, letters: Letters) {
        self.letters = letters;
    }

    pub fn sheet(&self) -> &Sheet {
        &self.now.sheet
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Of the mark that is chosen, or else what the tool puts next.
    pub fn style(&self) -> &Style {
        let chosen = self.now.chosen.first().and_then(|id| self.mark(*id));
        chosen.map_or(self.style_of(self.tool), |mark| &mark.style)
    }

    /// What this tool puts next, whatever is chosen.
    pub fn style_of(&self, tool: Tool) -> &Style {
        &self.styles[tool as usize]
    }

    pub fn chosen(&self) -> &[MarkId] {
        &self.now.chosen
    }

    /// One order by itself.
    pub fn carry_out(&mut self, order: &Order) -> Done {
        only(self.carry_out_all(std::slice::from_ref(order)))
    }

    /// The orders of one sentence, one after the other. They are one step for undo. It ends at the first one that cannot be carried
    /// out, so a picture is never copied or saved if hiding something in it failed. After a question, `answer_all` goes on.
    pub fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done> {
        self.release();
        self.give_up_question();
        self.end_series();
        self.go_on(Sentence {
            orders: orders.iter().cloned().collect(),
            before: self.now.clone(),
            choices: Vec::new(),
            asked: None,
        })
    }

    /// The person said or pressed one of the numbers that `WhichPlace` or `WhichMark` gave.
    pub fn answer(&mut self, number: usize) -> Done {
        only(self.answer_all(number))
    }

    /// The same for a sentence: what came of the order that had to wait, and of those after it.
    pub fn answer_all(&mut self, number: usize) -> Vec<Done> {
        let Some(mut sentence) = self.question.take() else {
            return vec![Done::Not("There is nothing to choose right now.".into())];
        };
        let count = sentence.choices.len();
        if !(1..=count).contains(&number) {
            self.question = Some(sentence);
            return vec![Done::Not(format!("Please say a number from 1 to {count}."))];
        }
        if let Some(asked) = sentence.asked.take() {
            self.answers.push((asked, number));
        }
        self.go_on(sentence)
    }

    /// The places that have a number now, from 1, because the person has to choose. Empty if no question is open.
    pub fn waiting(&self) -> &[Area] {
        self.question
            .as_ref()
            .map_or(&[], |sentence| &sentence.choices)
    }

    /// The question stays without an answer. What was done before it stays done.
    pub fn give_up_question(&mut self) {
        if let Some(sentence) = self.question.take() {
            self.keep(sentence.before);
        }
        self.answers.clear();
    }

    fn go_on(&mut self, mut sentence: Sentence) -> Vec<Done> {
        let mut all = Vec::new();
        while let Some(order) = sentence.orders.front() {
            let order = order.clone();
            let before = self.now.clone();
            let result = match order {
                Order::Undo(steps) | Order::Redo(steps) => {
                    let goes_back = matches!(order, Order::Undo(_));
                    let old = std::mem::replace(&mut sentence.before, before.clone());
                    self.keep(old);
                    let result = self.step(goes_back, steps.max(1));
                    sentence.before = self.now.clone();
                    result
                }
                _ => self.one(&order),
            };
            let stop = match result {
                Ok(done) => {
                    all.push(done);
                    sentence.orders.pop_front();
                    continue;
                }
                Err(stop) => stop,
            };
            self.now = before;
            let (asked, choices, done) = match stop {
                Stop::Not(words) => {
                    all.push(Done::Not(words));
                    break;
                }
                Stop::WhichPlace(asked, places) => {
                    (asked, places.clone(), Done::WhichPlace(places))
                }
                Stop::WhichMark(asked, marks) => {
                    let places = marks.iter().map(|id| self.bounds_of(&[*id]));
                    (asked, places.collect(), Done::WhichMark(marks))
                }
            };
            all.push(done);
            sentence.choices = choices;
            sentence.asked = Some(asked);
            self.question = Some(sentence);
            return all;
        }
        self.answers.clear();
        if self.keep(sentence.before) {
            add_words(&mut all, OLDEST_ARE_GONE);
        }
        all
    }

    /// The state before a change, for undo. True if the oldest ones had to go for that.
    fn keep(&mut self, before: Moment) -> bool {
        self.history.keep(before, &self.now)
    }

    fn step(&mut self, goes_back: bool, steps: usize) -> Result<Done, Stop> {
        let done = if goes_back {
            self.history.back(&mut self.now, steps)
        } else {
            self.history.forward(&mut self.now, steps)
        };
        let what = if goes_back {
            "taken back"
        } else {
            "done again"
        };
        let words = match done {
            0 if goes_back && self.history.forgot => {
                "Older steps are not there any more. Say: back to the original.".into()
            }
            0 if goes_back => "There is nothing to take back.".into(),
            0 => "There is nothing to do again.".into(),
            1 => return Ok(Done::Changed(format!("One step is {what}"))),
            done => return Ok(Done::Changed(format!("{done} steps are {what}"))),
        };
        Err(Stop::Not(words))
    }

    fn one(&mut self, order: &Order) -> Result<Done, Stop> {
        let words = match order {
            Order::Take(tool) => self.take(*tool),
            Order::Put { tool, settings, at } => self.put_any(*tool, settings, at)?,
            Order::Set { which, settings } => {
                let words = self.set(which, settings)?;
                self.warned(words)
            }
            Order::Choose(which) => self.choose(which)?,
            Order::LetGo => {
                self.now.chosen.clear();
                self.now.part = None;
                "Nothing is chosen".into()
            }
            Order::Move(which, shift) => self.move_any(which, shift)?,
            Order::Resize(which, by) => self.resize(which, *by)?,
            Order::Rotate(which, degrees) => self.rotate(which, *degrees)?,
            Order::Delete(which) => self.delete(which)?,
            Order::Repeat(which) => self.repeat(which)?,
            Order::Layer(which, layer) => self.layer(which, *layer)?,
            Order::LineUp(which, how) => self.line_up(which, *how)?,
            Order::Group(which, together) => self.group(which, *together)?,
            Order::Fix(which, fixed) => self.fix(which, *fixed)?,
            _ => return self.one_for_the_picture(order),
        };
        Ok(Done::Changed(words))
    }

    fn one_for_the_picture(&mut self, order: &Order) -> Result<Done, Stop> {
        let words = match order {
            Order::Area(form, at) => self.area_part(*form, at)?,
            Order::Corners(points) => self.corners(points)?,
            Order::SameColor(which, settings) => self.same_color(which, settings, false)?,
            Order::TakeOut(behind) => self.take_out(*behind)?,
            Order::Lift(behind) => self.lift(*behind)?,
            Order::Crop(crop) => self.crop(crop)?,
            Order::CutOut {
                at,
                across,
                edge,
                gap,
            } => self.cut_out(at, *across, *edge, *gap)?,
            Order::Fill(color, at, settings) => self.fill(*color, at, settings)?,
            Order::Erase(at, settings) => self.erase(at, settings)?,
            Order::Effect(effect, settings) => self.effect(*effect, settings)?,
            Order::TakeOff(effect) => self.take_off(*effect)?,
            Order::TrimEdges => self.trim()?,
            Order::PictureSize(width, height) => self.picture_size(*width, *height)?,
            Order::PicturePercent(percent) => self.picture_percent(*percent)?,
            Order::Canvas {
                width,
                height,
                color,
            } => self.canvas(*width, *height, *color)?,
            Order::TurnPicture(turn) => self.turn_picture(*turn)?,
            Order::Original => self.original()?,
            Order::KeepStyle(name) => self.keep_style(name)?,
            Order::Style(OwnStyleOrder::Use(name)) => self.use_style(name)?,
            Order::Style(OwnStyleOrder::Rename(old, new)) => self.own.rename(old, new)?,
            Order::Style(OwnStyleOrder::Forget(name)) => self.own.forget(name)?,
            Order::Grid(on) => {
                self.grid = *on;
                format!("The grid is {}", if *on { "on" } else { "off" })
            }
            Order::Snap(on) => {
                self.snap = *on;
                format!("Snapping is {}", if *on { "on" } else { "off" })
            }
            Order::AddPicture(number) => return Ok(Done::AddPicture(*number)),
            Order::Zoom(by) => return Ok(Done::Zoom(*by)),
            Order::Use(what) => return Ok(Done::ForTheApp(what.clone())),
            // All others were carried out before.
            _ => return Err(Stop::Not("I cannot do that here.".into())),
        };
        Ok(Done::Changed(words))
    }

    /// Twice the same one stays in the hand.
    fn take(&mut self, tool: Tool) -> String {
        self.keeps_tool = tool == self.tool && !matches!(tool, Tool::Move | Tool::MyStyles);
        self.tool = tool;
        self.corners_so_far.clear();
        // A style of the person is for the marks that are chosen.
        if !matches!(tool, Tool::Move | Tool::MyStyles) {
            self.now.chosen.clear();
        }
        if self.keeps_tool {
            format!("{} stays in the hand", tool.name())
        } else {
            tool.name().into()
        }
    }

    fn original(&mut self) -> Result<String, Stop> {
        let original = self.history.original.clone();
        if self.now.looks_like(&original) {
            return Err(Stop::Not("This is the original already.".into()));
        }
        let steps = original
            .marks
            .iter()
            .filter(|mark| mark.kind.tool() == Tool::Steps);
        let last = steps.map(|mark| mark.style.number).max();
        self.now = Moment {
            sheet: original,
            chosen: Vec::new(),
            last: Vec::new(),
            part: None,
            next_step: last.map_or(1, |last| last.saturating_add(1)),
        };
        Ok("Back to the original".into())
    }

    /// Blurred words can sometimes be read again. Who wants blur gets it, and hears this once.
    fn warned(&mut self, words: String) -> String {
        use openctrl_core::editor::Cover;
        let ids = &self.now.last;
        let is_weak = |id: &MarkId| {
            let mark = self.mark(*id);
            mark.is_some_and(|it| it.kind.tool() == Tool::Hide && it.style.cover != Cover::BlackOut)
        };
        if self.warned_of_blur || !ids.iter().any(is_weak) {
            return words;
        }
        self.warned_of_blur = true;
        format!("{words}. {BLUR_IS_WEAK}")
    }

    pub fn can_undo(&self) -> bool {
        let is_changed = |before: &Moment| !self.now.looks_like(&before.sheet);
        let asks = self.question.as_ref().map(|it| &it.before);
        let tries = self.series.as_ref().map(Series::before);
        self.history.can_go_back() || asks.into_iter().chain(tries).any(is_changed)
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_go_forward()
    }

    /// Whether the picture looks different than when it was opened or saved.
    pub fn changed(&self) -> bool {
        !self.history.is_saved(&self.now)
    }

    /// The app has saved the picture as it is now.
    pub fn saved(&mut self) {
        self.history.save(&self.now);
    }

    /// Whether the grid is on, and how far apart its lines are in pixels of the picture.
    pub fn grid(&self) -> Option<f32> {
        self.grid.then_some(mouse::GRID * self.now.sheet.scale)
    }

    pub fn snaps(&self) -> bool {
        self.snap
    }

    /// The styles with a name, in the order in which they were kept.
    pub fn own_styles(&self) -> &[OwnStyle] {
        self.own.all()
    }

    /// Instead of those that are there. `read_styles` and `write_styles` are for the file that they come from.
    pub fn know_own_styles(&mut self, all: Vec<OwnStyle>) {
        self.own.know(all);
    }

    /// The one that somebody means, also with "my" and "style" around its name.
    pub fn own_style(&self, name: &str) -> Option<&OwnStyle> {
        self.own.named(name).ok()
    }

    /// `Order::KeepStyle` puts new ones into this set.
    pub fn keep_styles_in(&mut self, set: &str) {
        self.own.keep_in(set);
    }

    pub fn rename_set(&mut self, old: &str, new: &str) -> Done {
        self.own
            .rename_set(old, new)
            .map_or_else(refused, Done::Changed)
    }

    /// What the app brings after `Done::AddPicture`.
    pub fn add_picture(&mut self, other: Neighbor) -> Done {
        self.release();
        self.give_up_question();
        self.end_series();
        let before = self.now.clone();
        match self.put_beside(other) {
            Ok(words) => {
                self.keep(before);
                Done::Changed(words)
            }
            Err(stop) => {
                self.now = before;
                refused(stop)
            }
        }
    }

    /// The picture as it was taken, if it was opened again with what somebody had done to it before. "Back to the original" means
    /// this one then, and not how it was when the window opened.
    pub fn know_original(&mut self, original: Sheet) {
        self.history.original = original;
    }

    /// A picture of the person that a watermark can show by its name.
    pub fn know_picture(&mut self, name: &str, picture: Arc<Pixmap>) {
        self.pictures.retain(|(known, _)| known != name);
        self.pictures.push((name.into(), SharedPicture(picture)));
    }

    fn own_picture(&self, name: &str) -> Result<SharedPicture, Stop> {
        let said = words::without_small(&words::plain(name));
        let fits = |known: &str| words::without_small(&words::plain(known)) == said;
        let found = self.pictures.iter().find(|(known, _)| fits(known));
        found.map(|(_, picture)| picture.clone()).ok_or_else(|| {
            let name = words::short(name);
            Stop::Not(format!("I do not know a picture called {name}."))
        })
    }

    fn picture(&self) -> Area {
        let ground = &self.now.sheet.ground;
        Area {
            x: 0.0,
            y: 0.0,
            width: ground.width() as f32,
            height: ground.height() as f32,
        }
    }

    fn ruler(&self) -> Ruler<'_> {
        Ruler {
            scale: self.now.sheet.scale,
            letters: &self.letters,
        }
    }

    fn answer_to(&self, asked: &Asked) -> Option<usize> {
        let answer = self.answers.iter().find(|(it, _)| it == asked);
        answer.map(|(_, number)| *number)
    }

    /// Never given twice, also not after undo, so that nobody mixes up two marks.
    fn new_id(&mut self) -> MarkId {
        self.last_id += 1;
        MarkId(self.last_id)
    }

    fn new_group(&mut self) -> u32 {
        self.last_group += 1;
        self.last_group
    }
}

/// For who can only take one answer: a question, something for the app or a refusal counts more than what was changed.
fn only(all: Vec<Done>) -> Done {
    let counts = |done: &&Done| !matches!(done, Done::Changed(_));
    let first = all.iter().rev().find(counts).cloned();
    first
        .or_else(|| all.into_iter().next_back())
        .unwrap_or_else(|| Done::Not("There was nothing to do.".into()))
}

fn add_words(all: &mut [Done], more: &str) {
    if let Some(Done::Changed(words)) = all.last_mut() {
        *words = format!("{words}. {more}");
    }
}

fn refused(stop: Stop) -> Done {
    match stop {
        Stop::Not(words) => Done::Not(words),
        Stop::WhichPlace(_, places) => Done::WhichPlace(places),
        Stop::WhichMark(_, marks) => Done::WhichMark(marks),
    }
}
