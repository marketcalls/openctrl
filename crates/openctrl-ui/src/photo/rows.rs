//! What stands in the settings on the right, as plain data: which row, what it shows, and what a press on it does. Drawing it is up
//! to `panel.rs`. So a test can read every row of every tool without opening a window.

use crate::photo::art::{Art, Paper};
use crate::photo::color::Ink;
use crate::photo::host::OwnPicture;
use crate::photo::icon::Sign;
use crate::photo::ready::{self, Ready};
use gpui::SharedString;
use openctrl_core::editor::{
    Across, Amount, Color, EdgeForm, Effect, Form, Order, Ratio, Setting, Tool, Which,
};
use openctrl_picture::{MarkId, Sheet, Style};
use std::fmt;
use std::rc::Rc;

/// What a press does. Everything that changes the picture is an order. The rest only changes what the window shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Press {
    Order(Order),
    /// Shows every color below the row, or puts them away.
    AnyColor(Ink),
    /// The next click on the picture takes the color there.
    TakeColor(Ink, bool),
    MoreAboutShadow,
    Finds(bool),
    Way(AreaWay),
    Ratio(Option<Ratio>),
    Strip(usize),
    Across(Across),
    /// In points.
    Gap(f32),
    AllAtOnce(bool),
    AddOwnPicture,
    /// A picture from a file, beside this one.
    AddFile,
    Open(Part),
    OwnWords(bool),
    WatermarkPicture(bool),
}

/// Something of the whole picture that can be unfolded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Effect(Effect),
    Size,
    Canvas,
    CanvasColor,
    /// Which other picture comes beside this one.
    Another,
}

/// How a part of the picture is chosen with the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AreaWay {
    #[default]
    Box,
    Circle,
    Corners,
    Freehand,
}

/// What the person set that belongs to the window and not to the picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Ways {
    pub finds: bool,
    pub snap: bool,
    pub grid: bool,
    pub area: AreaWay,
    pub ratio: Option<Ratio>,
    pub across: Across,
    pub edge: Option<EdgeForm>,
    /// Between the two halves, in points.
    pub gap: f32,
    /// The bars that cover the whole picture, if they were put with the switch.
    pub all_at_once: Option<MarkId>,
    /// Waits for a click on the picture.
    pub takes_color: Option<Ink>,
    /// Where every color is unfolded.
    pub any_color: Option<Ink>,
    pub more_about_shadow: bool,
    /// Instead of the settings of a tool.
    pub whole: bool,
    /// The same with the styles of the person, whatever tool they belong to.
    pub my_styles: bool,
    pub open: Option<Part>,
    /// Which collection of symbols.
    pub collection: usize,
    /// The caption has words of the person, also if there are none yet.
    pub own_words: bool,
    /// The same for a watermark that is a picture.
    pub watermark_picture: bool,
}

impl Default for Ways {
    fn default() -> Ways {
        Ways {
            finds: true,
            snap: true,
            grid: false,
            area: AreaWay::default(),
            ratio: None,
            across: Across::default(),
            edge: Some(EdgeForm::Torn),
            gap: 8.0,
            all_at_once: None,
            takes_color: None,
            any_color: None,
            more_about_shadow: false,
            whole: false,
            my_styles: false,
            open: None,
            collection: 0,
            own_words: false,
            watermark_picture: false,
        }
    }
}

impl Ways {
    /// The person took a tool, so they want to see its settings and nothing else waits for them.
    pub fn taken(&mut self, tool: Tool) {
        self.whole = false;
        self.my_styles = tool == Tool::MyStyles;
        self.any_color = None;
        self.takes_color = None;
        self.more_about_shadow = false;
    }
}

/// Everything that the rows depend on.
pub struct Now<'a> {
    pub style: &'a Style,
    pub sheet: &'a Sheet,
    pub ways: &'a Ways,
    pub paper: Paper,
    /// Names of the pictures of the person.
    pub own_pictures: &'a [OwnPicture],
    /// How many marks.
    pub chosen: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    /// Buttons with a small picture, at most six in a line.
    Ready(Vec<Choice>),
    Inks {
        label: &'static str,
        ink: Ink,
        now: Option<Color>,
        /// Whether there can also be no color.
        open: bool,
    },
    Strip {
        /// Empty for none.
        label: &'static str,
        choices: Vec<(&'static str, Press)>,
        chosen: Option<usize>,
    },
    Slide(Slide),
    /// One, or two beside each other.
    Switches(Vec<Switch>),
    /// The font and bold, italic, underlined.
    Letters,
    /// Which collection of symbols, and adding one.
    Collection,
    /// Which set of styles, and adding one.
    Sets,
    Note(&'static str),
    /// The nine places of a shadow.
    FallsTo,
    /// Every color, for this.
    AnyColor(Ink, Color),
    /// A field for words.
    Words(Words),
    /// Something to do with one press.
    Do {
        sign: Sign,
        label: &'static str,
        /// At the right end.
        detail: SharedString,
        press: Press,
    },
    /// How the picture would look with it.
    Preview(Effect),
    /// The name of an effect, and whether it is on.
    Effect(Effect, bool),
    Line,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Words {
    Caption,
    Watermark,
    /// The name of the style that is chosen, and of its set.
    Style,
    Set,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub name: String,
    pub art: Art,
    pub press: Press,
    pub chosen: bool,
    /// A darker ground, for what is nearly white.
    pub darker: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    pub label: &'static str,
    pub on: bool,
    pub press: Press,
    /// What a press on the label unfolds.
    pub more: Option<Press>,
}

/// A value between two ends.
#[derive(Clone)]
pub struct Slide {
    pub label: &'static str,
    pub value: f32,
    pub from: f32,
    pub to: f32,
    /// The knob stops only at these.
    pub step: f32,
    /// The value in words.
    pub shown: fn(f32) -> String,
    pub gives: Rc<dyn Fn(f32) -> Press>,
    /// Only when the knob is let go, for what cannot be tried in between.
    pub at_the_end: bool,
}

impl PartialEq for Slide {
    fn eq(&self, other: &Slide) -> bool {
        self.label == other.label && self.value == other.value && self.to == other.to
    }
}

impl fmt::Debug for Slide {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(out, "Slide({} {})", self.label, (self.shown)(self.value))
    }
}

impl Slide {
    /// `ends` are the values at both ends of the line.
    pub fn new(
        label: &'static str,
        value: f32,
        ends: (f32, f32),
        gives: impl Fn(f32) -> Press + 'static,
    ) -> Slide {
        Slide {
            label,
            value,
            from: ends.0,
            to: ends.1,
            step: 1.0,
            shown: plainly,
            gives: Rc::new(gives),
            at_the_end: false,
        }
    }

    pub fn step(mut self, step: f32) -> Slide {
        self.step = step;
        self
    }

    pub fn shown(mut self, shown: fn(f32) -> String) -> Slide {
        self.shown = shown;
        self
    }

    pub fn at_the_end(mut self) -> Slide {
        self.at_the_end = true;
        self
    }

    /// From 0 to 1. A value that was said may lie behind the end.
    pub fn place(&self) -> f32 {
        let range = self.to - self.from;
        if range > 0.0 && self.value.is_finite() {
            ((self.value - self.from) / range).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The value at this part of the line.
    pub fn at(&self, place: f32) -> f32 {
        self.near(self.from + place.clamp(0.0, 1.0) * (self.to - self.from))
    }

    /// So many steps further.
    pub fn moved(&self, steps: f32) -> f32 {
        self.near(self.value + steps * self.step)
    }

    fn near(&self, value: f32) -> f32 {
        let step = self.step.max(0.001);
        ((value / step).round() * step).clamp(self.from.min(self.to), self.to)
    }
}

pub fn plainly(value: f32) -> String {
    let short = (value * 10.0).round() / 10.0;
    // Nobody wants to read "-0".
    format!("{}", if short == 0.0 { 0.0 } else { short })
}

pub fn percent(value: f32) -> String {
    format!("{}%", plainly(value.round()))
}

/// For what goes both ways.
pub fn signed(value: f32) -> String {
    match value.round() {
        value if value > 0.0 => format!("+{value}"),
        value => plainly(value),
    }
}

pub fn set(setting: Setting) -> Press {
    Press::Order(Order::Set {
        which: Which::Chosen,
        settings: vec![setting],
    })
}

pub fn switch(label: &'static str, on: bool, press: Press) -> Switch {
    Switch {
        label,
        on,
        press,
        more: None,
    }
}

pub fn strip(
    label: &'static str,
    choices: Vec<(&'static str, Press)>,
    chosen: Option<usize>,
) -> Row {
    Row::Strip {
        label,
        choices,
        chosen,
    }
}

/// The settings below the name of a tool.
pub fn of_tool(tool: Tool, now: &Now) -> Vec<Row> {
    let mut rows = match tool {
        Tool::Move | Tool::Area | Tool::SameColor | Tool::Crop | Tool::CutOut => cutting(tool, now),
        Tool::Arrow | Tool::Line | Tool::Pen | Tool::Marker => drawing(tool, now),
        Tool::Text | Tool::Bubble | Tool::Steps => writing(tool, now),
        Tool::MyStyles => Vec::new(), // they come from the app, see `styles.rs`
        _ => covering(tool, now),
    };
    unfold(&mut rows, now);
    rows
}

/// What can be said about marks of different tools at once.
pub fn of_several(now: &Now) -> Vec<Row> {
    let mut rows = vec![
        inks("Color", Ink::Color, now),
        see_through(now),
        Row::Switches(vec![shadow(now)]),
    ];
    unfold(&mut rows, now);
    rows
}

/// Puts what a press on a label shows below its row.
pub fn unfold(rows: &mut Vec<Row>, now: &Now) {
    let about_shadow = now.ways.more_about_shadow && now.style.shadow.is_some();
    let has_shadow =
        |row: &Row| matches!(row, Row::Switches(all) if all.iter().any(|it| it.label == "Shadow"));
    if about_shadow && let Some(at) = rows.iter().position(has_shadow) {
        rows.splice(at + 1..at + 1, about_the_shadow(now));
    }
    let Some(ink) = now.ways.any_color else {
        return;
    };
    let is_it = |row: &Row| matches!(row, Row::Inks { ink: this, .. } if *this == ink);
    if let Some(at) = rows.iter().position(is_it) {
        let color = ink.now(now.style, now.sheet).unwrap_or(Color::RED);
        rows.splice(at + 1..at + 1, every_color(ink, color, now));
    }
}

fn every_color(ink: Ink, color: Color, now: &Now) -> Vec<Row> {
    use crate::photo::color::{lightness, strength, with};
    let (light, strong) = (lightness(color), strength(color));
    let change = move |color: Color| match ink.order(Some(color)) {
        Some(order) => Press::Order(order),
        None => Press::AnyColor(ink),
    };
    let lighter = move |percent: f32| change(with(color, percent / 100.0, strong));
    let stronger = move |percent: f32| change(with(color, light, percent / 100.0));
    vec![
        Row::AnyColor(ink, color),
        Row::Slide(Slide::new("Lighter", light * 100.0, (0.0, 100.0), lighter).shown(percent)),
        Row::Slide(Slide::new("Stronger", strong * 100.0, (0.0, 100.0), stronger).shown(percent)),
        Row::Switches(vec![takes_color(ink, now)]),
    ]
}

fn takes_color(ink: Ink, now: &Now) -> Switch {
    let on = now.ways.takes_color == Some(ink);
    switch(
        "Take a color from the picture",
        on,
        Press::TakeColor(ink, !on),
    )
}

fn about_the_shadow(now: &Now) -> Vec<Row> {
    use openctrl_core::editor::ShadowSetting as About;
    let Some(shadow) = now.style.shadow else {
        return Vec::new();
    };
    let soft = |value| set(Setting::Shadow(About::Soft(Amount::To(value))));
    let distance = |value| set(Setting::Shadow(About::Distance(Amount::To(value))));
    vec![
        Row::FallsTo,
        Row::Inks {
            label: "Color",
            ink: Ink::Shadow,
            now: Some(shadow.color),
            open: false,
        },
        Row::Slide(Slide::new("Soft", shadow.soft, (0.0, 23.0), soft)),
        Row::Slide(Slide::new(
            "Distance",
            shadow.distance,
            (0.0, 22.0),
            distance,
        )),
    ]
}

fn ready_rows(tool: Tool, now: &Now) -> Row {
    let all = ready::styles(tool, &now.paper);
    let chosen = ready::chosen(&all, now.style);
    Row::Ready(choices(all, chosen, tool))
}

pub fn choices(all: Vec<Ready>, chosen: Option<usize>, tool: Tool) -> Vec<Choice> {
    let nearly_white =
        |name: &str| tool == Tool::Eraser || tool == Tool::Text && name == "White with a red edge";
    all.into_iter()
        .enumerate()
        .map(|(number, ready)| Choice {
            darker: nearly_white(&ready.name),
            name: ready.name,
            art: ready.art,
            press: Press::Order(Order::Set {
                which: Which::Chosen,
                settings: ready.settings,
            }),
            chosen: chosen == Some(number),
        })
        .collect()
}

fn inks(label: &'static str, ink: Ink, now: &Now) -> Row {
    Row::Inks {
        label,
        ink,
        now: ink.now(now.style, now.sheet),
        open: false,
    }
}

fn inks_or_none(label: &'static str, ink: Ink, now: &Now) -> Row {
    Row::Inks {
        label,
        ink,
        now: ink.now(now.style, now.sheet),
        open: true,
    }
}

fn see_through(now: &Now) -> Row {
    let gives = |percent| set(Setting::SeeThrough(Amount::To(percent)));
    let value = now.style.see_through * 100.0;
    Row::Slide(Slide::new("See-through", value, (0.0, 100.0), gives).shown(percent))
}

fn shadow(now: &Now) -> Switch {
    use openctrl_core::editor::ShadowSetting;
    let on = now.style.shadow.is_some();
    Switch {
        more: on.then_some(Press::MoreAboutShadow),
        ..switch("Shadow", on, set(Setting::Shadow(ShadowSetting::On(!on))))
    }
}

fn amount(
    label: &'static str,
    value: f32,
    ends: (f32, f32),
    gives: fn(Amount) -> Setting,
) -> Slide {
    Slide::new(label, value, ends, move |value| {
        set(gives(Amount::To(value)))
    })
}

mod covering;
mod cutting;
mod drawing;
mod whole;
mod writing;

use covering::covering;
use cutting::cutting;
use drawing::drawing;
pub use whole::{begins_with, is_on, of_whole, with_effect};
use writing::writing;

/// One of a few, by what each of them sets.
fn one_of<T: Copy + PartialEq>(
    label: &'static str,
    all: &[(&'static str, T)],
    now: T,
    gives: fn(T) -> Press,
) -> Row {
    let chosen = all.iter().position(|(_, it)| *it == now);
    let choices = all.iter().map(|(name, it)| (*name, gives(*it)));
    strip(label, choices.collect(), chosen)
}

/// The two forms that a magnifier and a spotlight have.
pub const ROUND_OR_BOX: [(&str, Form); 2] = [("Circle", Form::Circle), ("Box", Form::Box)];

#[cfg(test)]
mod tests;
