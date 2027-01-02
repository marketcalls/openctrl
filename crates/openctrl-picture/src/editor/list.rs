//! The list "On this picture": every mark with its number.

use super::Editor;
use super::look::main_color;
use super::room::corners;
use super::shape::{between, to_area};
use super::words::short;
use crate::mark::{Kind, Mark, MarkId};
use crate::sheet::{Sheet, Thing};
use openctrl_core::editor::{Color, Count, Cover, Form, Point, Symbol, Tool};

/// "3 Text Click here"
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    /// From 1, and the front one has the highest. It is what the person says.
    pub number: usize,
    pub id: MarkId,
    pub tool: Tool,
    /// What it says or what it is on. Empty if there is nothing to tell.
    pub name: String,
    /// Nothing for a piece of a picture, which has many.
    pub color: Option<Color>,
    pub chosen: bool,
    pub fixed: bool,
    pub group: Option<u32>,
}

impl Editor {
    /// Every mark, from the back to the front. Only for the person: an arrow can point to something that another mark hides, and
    /// it is called after that.
    pub fn list(&self) -> Vec<Listed> {
        self.listed(&self.now.sheet.everything())
    }

    /// The same for everybody else, such as an AI. Like [`Editor::readable`], it knows nothing of what is hidden.
    pub fn readable_list(&self) -> Vec<Listed> {
        let mut all = self.listed(&self.readable());
        let covered = self.now.sheet.above_all_covers();
        let texts = all.iter_mut().take(covered);
        let texts = texts.filter(|it| matches!(it.tool, Tool::Text | Tool::Bubble));
        texts.for_each(|it| it.name.clear());
        all
    }

    fn listed(&self, things: &[Thing]) -> Vec<Listed> {
        let marks = self.now.sheet.marks.iter().enumerate();
        let listed = marks.map(|(at, mark)| {
            let tool = mark.kind.tool();
            let has_colors =
                tool == Tool::Area || (tool == Tool::Simplify && mark.style.colors_from_picture);
            Listed {
                number: at + 1,
                id: mark.id,
                tool,
                name: self.name_of(mark, things),
                color: (!has_colors).then(|| main_color(&mark.style, tool)),
                chosen: self.now.chosen.contains(&mark.id),
                fixed: mark.fixed,
                group: mark.group,
            }
        });
        listed.collect()
    }

    fn name_of(&self, mark: &Mark, things: &[Thing]) -> String {
        let thing_at = |point| self.thing_at(point, things);
        let style = &mark.style;
        match &mark.kind {
            Kind::Text { .. } | Kind::Bubble { .. } => short(&style.words),
            Kind::Arrow { to, .. } => thing_at(*to),
            Kind::Shape(area) => {
                let on = thing_at(area.center());
                if on.is_empty() {
                    form(style.form).into()
                } else {
                    on
                }
            }
            Kind::Symbol(_) => match &style.symbol {
                Symbol::Own(name) => short(name),
                other => sign(other),
            },
            Kind::Step(_) => step(style.number, style.count),
            Kind::Magnify { from, .. } => thing_at(from.center()),
            // Never what is below it.
            Kind::Hide(_) => match style.cover {
                Cover::BlackOut => "Black out",
                Cover::Blur => "Blur",
                Cover::Squares => "Squares",
            }
            .into(),
            Kind::Line { .. }
            | Kind::Pen(_)
            | Kind::Marker(_)
            | Kind::Simplify { .. }
            | Kind::Piece { .. } => String::new(),
        }
    }

    /// The smallest thing with a name at this place, or right beside it.
    fn thing_at(&self, point: Point, things: &[Thing]) -> String {
        let near = 2.0 * self.now.sheet.scale;
        let things = things
            .iter()
            .filter(|thing| !thing.name.trim().is_empty() && to_area(&thing.area, point) <= near);
        let size = |thing: &&Thing| thing.area.width * thing.area.height;
        let smallest = things.min_by(|one, other| size(one).total_cmp(&size(other)));
        smallest.map_or_else(String::new, |thing| short(&thing.name))
    }
}

/// "Thumb up"
fn sign(symbol: &Symbol) -> String {
    let mut words = String::new();
    for letter in format!("{symbol:?}").chars() {
        if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
            words.extend(letter.to_lowercase());
        } else {
            words.push(letter);
        }
    }
    words
}

fn form(form: Form) -> &'static str {
    match form {
        Form::Box => "Box",
        Form::Circle => "Circle",
        Form::RoundedBox => "Rounded box",
        Form::Triangle => "Triangle",
        Form::Star => "Star",
        Form::Hexagon => "Hexagon",
        Form::Diamond => "Diamond",
        Form::Drop => "Drop",
    }
}

/// What a step counts: the thing at one of whose corners its circle has its middle, or not further from it than `reach`. All in
/// pixels of the picture.
pub fn beside(sheet: &Sheet, center: Point, size: f32, reach: f32) -> Option<&Thing> {
    let named = sheet.things.iter().filter(|it| !it.name.trim().is_empty());
    let far = named.flat_map(|thing| {
        let corners = corners(&thing.area, size).into_iter().enumerate();
        corners.map(move |(order, corner)| (between(corner, center), order, thing))
    });
    let near = far.filter(|(far, ..)| *far <= reach);
    // Two things can share a place. It belongs to the one for which it is the better one.
    let best = near.min_by(|one, other| {
        let (one, other) = ((one.0.round(), one.1), (other.0.round(), other.1));
        one.0.total_cmp(&other.0).then(one.1.cmp(&other.1))
    });
    best.map(|(.., thing)| thing)
}

/// What stands in the circle of a step: 3, C or c. After Z comes AA.
pub fn step(number: u32, count: Count) -> String {
    let first = match count {
        Count::Numbers => return number.to_string(),
        Count::Capitals => b'A',
        Count::Letters => b'a',
    };
    if number == 0 {
        return "0".into();
    }
    let mut letters = Vec::new();
    let mut rest = number;
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(first + (rest % 26) as u8));
        rest /= 26;
    }
    letters.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_have_names_that_can_be_said() {
        assert_eq!(sign(&Symbol::ThumbUp), "Thumb up");
        assert_eq!(sign(&Symbol::Check), "Check");
    }

    #[test]
    fn letters_count_on_after_the_last_one() {
        let capital = |number| step(number, Count::Capitals);
        assert_eq!(
            [1, 2, 26, 27, 52, 53, 703].map(capital),
            ["A", "B", "Z", "AA", "AZ", "BA", "AAA"]
        );
        assert_eq!(step(3, Count::Letters), "c");
        assert_eq!(step(12, Count::Numbers), "12");
        assert_eq!(step(0, Count::Letters), "0");
        assert!(!step(u32::MAX, Count::Capitals).is_empty());
    }
}
