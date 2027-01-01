//! Changes a sheet by orders and with the mouse, and takes changes back.

use crate::draw::Letters;
use crate::mark::{MarkId, Style};
use crate::sheet::Sheet;
use openctrl_core::editor::{Area, Order, Point, Tool, Use};

pub struct Editor {
    sheet: Sheet,
    letters: Letters,
    tool: Tool,
    style: Style,
    chosen: Vec<MarkId>,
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

impl Editor {
    pub fn new(sheet: Sheet, letters: Letters) -> Editor {
        Editor {
            sheet,
            letters,
            tool: Tool::Move,
            style: Style::of(Tool::Move),
            chosen: Vec::new(),
        }
    }

    pub fn sheet(&self) -> &Sheet {
        &self.sheet
    }

    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// Of the mark that is chosen, or else what the tool puts next.
    pub fn style(&self) -> &Style {
        &self.style
    }

    pub fn chosen(&self) -> &[MarkId] {
        &self.chosen
    }

    pub fn carry_out(&mut self, order: &Order) -> Done {
        let _ = (order, &self.letters);
        Done::Not(String::new())
    }

    /// The person said or pressed one of the numbers that `WhichPlace` or `WhichMark` gave.
    pub fn answer(&mut self, number: usize) -> Done {
        let _ = number;
        Done::Not(String::new())
    }

    pub fn can_undo(&self) -> bool {
        false
    }

    pub fn can_redo(&self) -> bool {
        false
    }

    /// The button of the mouse went down. `reach` is how far beside something still counts, in pixels of the picture. `more`
    /// chooses this one, too.
    pub fn press(&mut self, at: Point, reach: f32, more: bool) {
        let _ = (at, reach, more);
    }

    /// `straight` keeps the shape, or the line to steps of 45 degrees.
    pub fn drag(&mut self, to: Point, straight: bool) {
        let _ = (to, straight);
    }

    pub fn release(&mut self) -> Option<Done> {
        None
    }

    pub fn hit(&self, at: Point, reach: f32) -> Hit {
        let _ = (at, reach);
        Hit::Nothing
    }

    pub fn frames(&self) -> Vec<Frame> {
        Vec::new()
    }

    /// The part of the picture that is chosen, as outlines. Each is a closed line.
    pub fn chosen_part(&self) -> Vec<Vec<Point>> {
        Vec::new()
    }
}
