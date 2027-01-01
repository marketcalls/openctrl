//! What the window needs of the editor. The window only gives orders and shows what came of them, so that it can be tested without
//! a single pixel.

use openctrl_core::editor::{Color, Order, Point, Tool};
use openctrl_picture::{
    Done, Editor, Frame, Hit, Letters, Listed, MarkId, Pixmap, Sheet, Style, Thing,
};
use std::sync::Arc;

pub trait Work {
    fn sheet(&self) -> &Sheet;
    fn tool(&self) -> Tool;
    fn style(&self) -> &Style;
    fn chosen(&self) -> &[MarkId];
    fn carry_out(&mut self, order: &Order) -> Done;
    /// One step for undo. What came of each, up to the first one that cannot be carried out yet or at all.
    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done>;
    /// The same for the order that had to ask, and for those after it.
    fn answer_all(&mut self, number: usize) -> Vec<Done>;
    /// Whether something in the picture is called so.
    fn knows(&self, name: &str) -> bool;
    fn add_picture(&mut self, picture: Pixmap, scale: f32) -> Done;
    fn know_picture(&mut self, name: &str, picture: Arc<Pixmap>);
    fn use_letters(&mut self, letters: Letters);
    fn can_undo(&self) -> bool;
    fn can_redo(&self) -> bool;
    fn press(&mut self, at: Point, reach: f32, more: bool);
    fn drag(&mut self, to: Point, straight: bool);
    fn release(&mut self) -> Option<Done>;
    fn hit(&self, at: Point, reach: f32) -> Hit;
    fn frames(&self) -> Vec<Frame>;
    fn chosen_part(&self) -> Vec<Vec<Point>>;
    fn color_at(&self, at: Point) -> Option<Color>;
    fn readable(&self) -> Vec<Thing>;
    fn readable_list(&self) -> Vec<Listed>;
}

impl Work for Editor {
    fn sheet(&self) -> &Sheet {
        Editor::sheet(self)
    }

    fn tool(&self) -> Tool {
        Editor::tool(self)
    }

    fn style(&self) -> &Style {
        Editor::style(self)
    }

    fn chosen(&self) -> &[MarkId] {
        Editor::chosen(self)
    }

    fn carry_out(&mut self, order: &Order) -> Done {
        Editor::carry_out(self, order)
    }

    fn carry_out_all(&mut self, orders: &[Order]) -> Vec<Done> {
        Editor::carry_out_all(self, orders)
    }

    fn answer_all(&mut self, number: usize) -> Vec<Done> {
        Editor::answer_all(self, number)
    }

    fn knows(&self, name: &str) -> bool {
        Editor::knows(self, name)
    }

    fn add_picture(&mut self, picture: Pixmap, scale: f32) -> Done {
        Editor::add_picture(self, picture, scale)
    }

    fn know_picture(&mut self, name: &str, picture: Arc<Pixmap>) {
        Editor::know_picture(self, name, picture);
    }

    fn use_letters(&mut self, letters: Letters) {
        Editor::use_letters(self, letters);
    }

    fn can_undo(&self) -> bool {
        Editor::can_undo(self)
    }

    fn can_redo(&self) -> bool {
        Editor::can_redo(self)
    }

    fn press(&mut self, at: Point, reach: f32, more: bool) {
        Editor::press(self, at, reach, more);
    }

    fn drag(&mut self, to: Point, straight: bool) {
        Editor::drag(self, to, straight);
    }

    fn release(&mut self) -> Option<Done> {
        Editor::release(self)
    }

    fn hit(&self, at: Point, reach: f32) -> Hit {
        Editor::hit(self, at, reach)
    }

    fn frames(&self) -> Vec<Frame> {
        Editor::frames(self)
    }

    fn chosen_part(&self) -> Vec<Vec<Point>> {
        Editor::chosen_part(self)
    }

    fn color_at(&self, at: Point) -> Option<Color> {
        Editor::color_at(self, at)
    }

    fn readable(&self) -> Vec<Thing> {
        Editor::readable(self)
    }

    fn readable_list(&self) -> Vec<Listed> {
        Editor::readable_list(self)
    }
}

/// Whether both look the same. What is large is shared between them, so nobody has to compare a pixel.
pub fn is_the_same(one: &Sheet, other: &Sheet) -> bool {
    Arc::ptr_eq(&one.ground, &other.ground)
        && one.scale == other.scale
        && one.whole == other.whole
        && one.marks.len() == other.marks.len()
        && one
            .marks
            .iter()
            .zip(&other.marks)
            .all(|(one, other)| Arc::ptr_eq(one, other) || one == other)
}
