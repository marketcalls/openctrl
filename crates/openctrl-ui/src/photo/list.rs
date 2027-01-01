//! What is on the picture, each with its number and with a name that a person would give it.

use crate::parts::{SEMIBOLD, pressable, reachable};
use crate::photo::PhotoWindow;
use crate::photo::icon::Sign;
use crate::photo::keys::main_key;
use crate::photo::ready::{EVERYDAY, MORE};
use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder, px,
};
use openctrl_core::editor::{Area, Form, Order, Point, Symbol, Which};
use openctrl_picture::{Kind, Mark, MarkId, Sheet, Thing, ThingKind, beside_step};

/// Something so near to the end of an arrow is what it points to, in points.
const NEAR: f32 = 14.0;
/// More of a text does not fit into a row.
const LONGEST: usize = 40;

/// What the person sees in the list, and what an order about it is called.
pub fn name_of(mark: &Mark, sheet: &Sheet) -> String {
    let at = |place: Point| thing_at(sheet, place, NEAR * sheet.scale).map(|it| it.name.as_str());
    let inside = |area: &Area| thing_in(sheet, area).map(|it| it.name.as_str());
    let with = |plain: &str, how: &str, name: Option<&str>| match name {
        Some(name) => format!("{plain} {how} {}", name.trim()),
        None => plain.to_string(),
    };
    let words = |otherwise: &str| match mark.style.words.trim() {
        "" => otherwise.to_string(),
        words => words.to_string(),
    };
    let name = match &mark.kind {
        Kind::Arrow { to, .. } => with("Arrow", "to", at(*to)),
        Kind::Line { .. } => "Line".into(),
        Kind::Pen(_) => "Drawn by hand".into(),
        Kind::Marker(strokes) => {
            let middle = strokes.first().and_then(|one| one.get(one.len() / 2));
            with("Marker", "on", middle.and_then(|middle| at(*middle)))
        }
        Kind::Shape(area) => with(form(mark.style.form), "around", inside(area)),
        Kind::Symbol(_) => symbol(&mark.style.symbol),
        Kind::Text { .. } => words("Text"),
        Kind::Bubble { .. } => words("Bubble"),
        Kind::Step(center) => match numbered(sheet, *center, mark.style.size) {
            Some(name) => format!("Step {}, {}", mark.style.number, name.trim()),
            None => format!("Step {}", mark.style.number),
        },
        Kind::Magnify { from, .. } => with("Magnifier", "on", inside(from)),
        Kind::Hide(areas) => hidden(areas, sheet),
        Kind::Simplify { .. } => "Words as bars".into(),
        Kind::Piece { .. } => "Part of the picture".into(),
    };
    shortened(&name)
}

/// By the name of the field only. What stood in it is what the person wants to hide, so it does not appear again in the list. Most
/// often only a part of the field is covered, so the middle of that decides.
fn hidden(areas: &[Area], sheet: &Sheet) -> String {
    let field = areas.first().and_then(|area| {
        let fields = sheet
            .things
            .iter()
            .filter(|it| it.kind == ThingKind::Control && !it.name.trim().is_empty());
        let size = |it: &Thing| it.area.width * it.area.height;
        let below = fields.clone().filter(|it| it.area.has(area.center()));
        let smallest = below.min_by(|one, other| size(one).total_cmp(&size(other)));
        smallest.or_else(|| largest_share(fields, area))
    });
    match field {
        Some(field) => format!("{} is hidden", field.name.trim()),
        None => "Hidden".into(),
    }
}

fn form(form: Form) -> &'static str {
    match form {
        Form::Box | Form::RoundedBox => "Box",
        Form::Circle => "Circle",
        Form::Triangle => "Triangle",
        Form::Star => "Star",
        Form::Hexagon => "Hexagon",
        Form::Diamond => "Diamond",
        Form::Drop => "Drop",
    }
}

fn symbol(symbol: &Symbol) -> String {
    if let Symbol::Own(name) = symbol {
        return name.clone();
    }
    let known = EVERYDAY.iter().chain(&MORE).find(|(_, it, _)| it == symbol);
    known.map_or("Symbol", |(name, ..)| name).into()
}

/// One line, and not too long. The row cuts off what still does not fit.
fn shortened(name: &str) -> String {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    match name.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", name[..end].trim_end()),
        None => name,
    }
}

/// What a click there means. Of several, the smallest, because it is the most exact.
pub fn thing_at(sheet: &Sheet, at: Point, reach: f32) -> Option<&Thing> {
    let named = sheet.things.iter().filter(|it| !it.name.trim().is_empty());
    let there = named.filter(|it| it.area.grown(reach).has(at));
    there.min_by(|one, other| {
        let size = |it: &Thing| it.area.width * it.area.height;
        // What lies below it comes before what is only near.
        let key = |it: &Thing| (!it.area.has(at), size(it));
        let (one, other) = (key(one), key(other));
        one.0.cmp(&other.0).then(one.1.total_cmp(&other.1))
    })
}

/// What a step counts. It stands at a corner of that, and this can be closer to the field before. Once somebody has pulled it away,
/// what lies below it counts more than the nearest corner.
fn numbered(sheet: &Sheet, at: Point, size: f32) -> Option<&str> {
    const AS_IT_WAS_PUT: f32 = 1.5;
    let (scale, size) = (sheet.scale, size * sheet.scale);
    let found = beside_step(sheet, at, size, AS_IT_WAS_PUT * scale)
        .or_else(|| thing_at(sheet, at, 0.0))
        .or_else(|| beside_step(sheet, at, size, NEAR * scale))
        .or_else(|| thing_at(sheet, at, NEAR * scale));
    found.map(|it| it.name.as_str())
}

/// What a form goes around: the largest thing that lies in it with nearly all of it.
fn thing_in<'a>(sheet: &'a Sheet, area: &Area) -> Option<&'a Thing> {
    let named = sheet.things.iter().filter(|it| !it.name.trim().is_empty());
    largest_share(named, area)
}

fn largest_share<'a>(things: impl Iterator<Item = &'a Thing>, area: &Area) -> Option<&'a Thing> {
    let size = |it: &Area| it.width * it.height;
    let inside = things.filter_map(|it| {
        let shared = size(&it.area.shared_with(area)?);
        (shared > 0.7 * size(&it.area)).then_some((it, shared))
    });
    inside
        .max_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(it, _)| it)
}

impl PhotoWindow {
    pub fn list(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let sheet = self.work.sheet().with_everything();
        let chosen = self.work.chosen();
        let rows = sheet.marks.iter().enumerate().map(|(place, mark)| {
            let sign = Sign::Tool(mark.kind.tool());
            let name = name_of(mark, &sheet);
            self.list_row(
                place + 1,
                mark.id,
                sign,
                name,
                chosen.contains(&mark.id),
                cx,
            )
            .into_any_element()
        });
        // Chosen rows beside each other do not run together.
        let gap = if chosen.len() > 1 { 2.0 } else { 0.0 };
        let list = div().flex().flex_col().gap(px(gap)).children(rows);
        vec![list.into_any_element()]
    }

    fn list_row(
        &self,
        number: usize,
        id: MarkId,
        sign: Sign,
        name: String,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = self.theme;
        let weight = if chosen { SEMIBOLD } else { FontWeight::NORMAL };
        let selector = format!("{number}, {name}");
        let label: SharedString = selector.clone().into();
        reachable(pressable(format!("mark {}", id.0), label), &theme)
            .debug_selector(move || selector)
            .aria_selected(chosen)
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .when(chosen, |row| row.bg(theme.chosen))
            .when(!chosen, |row| row.hover(|row| row.bg(theme.quiet)))
            .on_click(
                cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                    let more = event.modifiers().shift || main_key(&event.modifiers());
                    this.choose_in_list(id, more, window, cx);
                }),
            )
            .child(number_of_it(number, &theme))
            .child(sign.draw(px(16.0), theme.text))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_weight(weight)
                    .child(name),
            )
    }

    /// With Shift, Command or Control it comes to the others, or leaves them.
    fn choose_in_list(
        &mut self,
        id: MarkId,
        more: bool,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        let marks = &self.work.sheet().marks;
        let place = |id: &MarkId| marks.iter().position(|mark| mark.id == *id);
        let Some(number) = place(&id).map(|place| place + 1) else {
            return;
        };
        let mut numbers: Vec<usize> = match more {
            true => {
                let chosen = self.work.chosen().iter();
                chosen.filter_map(place).map(|place| place + 1).collect()
            }
            false => Vec::new(),
        };
        match numbers.iter().position(|it| *it == number) {
            Some(place) => {
                numbers.remove(place);
            }
            None => numbers.push(number),
        }
        numbers.sort_unstable();
        let order = match numbers.is_empty() {
            true => Order::LetGo,
            false => Order::Choose(Which::Numbers(numbers)),
        };
        self.give(order, window, cx);
    }

    /// Of the only mark that is chosen, or how many are.
    pub fn name_of_chosen(&self) -> Option<String> {
        match self.work.chosen() {
            [] | [_] => None,
            several => Some(format!(
                "{} {} chosen",
                several.len(),
                self.kind_of(several)
            )),
        }
    }

    /// "Steps" if all of them are, or else "marks".
    fn kind_of(&self, marks: &[MarkId]) -> &'static str {
        let all = self.work.sheet().marks.iter();
        let mut tools = all
            .filter(|mark| marks.contains(&mark.id))
            .map(|mark| mark.kind.tool());
        let first = tools.next();
        let same = tools.all(|tool| Some(tool) == first);
        use openctrl_core::editor::Tool::*;
        match first.filter(|_| same) {
            Some(Arrow) => "arrows",
            Some(Line) => "lines",
            Some(Marker) => "markers",
            Some(Shape) => "shapes",
            Some(Symbol) => "symbols",
            Some(Text) => "texts",
            Some(Bubble) => "bubbles",
            Some(Steps) => "steps",
            Some(Magnify) => "magnifiers",
            _ => "marks",
        }
    }
}

fn number_of_it(number: usize, theme: &crate::theme::Theme) -> Div {
    div()
        .w(px(16.0))
        .flex_none()
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.muted)
        .child(number.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo::tests::{letters, sheet};
    use openctrl_core::editor::{At, Tool};
    use openctrl_picture::{Done, Editor, Style};

    fn named(kind: Kind, change: impl FnOnce(&mut Style)) -> String {
        let mut style = Style::of(kind.tool());
        change(&mut style);
        let mark = Mark {
            id: MarkId(1),
            kind,
            style,
            turned: 0.0,
            group: None,
            fixed: false,
        };
        name_of(&mark, &sheet(780, 520))
    }

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn marks_are_called_by_what_they_are_about() {
        let arrow = |x, y| Kind::Arrow {
            from: Point { x: 0.0, y: 0.0 },
            to: Point { x, y },
            bend: None,
        };
        assert_eq!(named(arrow(650.0, 440.0), |_| {}), "Arrow to Book");
        assert_eq!(named(arrow(-900.0, 9000.0), |_| {}), "Arrow");
        let around = Kind::Shape(area(590.0, 390.0, 140.0, 60.0));
        let circle = |style: &mut Style| style.form = Form::Circle;
        assert_eq!(named(around, circle), "Circle around Book");
        let step = Kind::Step(Point { x: 560.0, y: 417.0 });
        assert_eq!(named(step, |style| style.number = 3), "Step 3, Your mail");
    }

    #[test]
    fn a_step_between_two_fields_counts_the_one_at_whose_corner_it_stands() {
        let thing = |name: &str, area| Thing {
            name: name.into(),
            kind: ThingKind::Control,
            area,
        };
        let sheet = Sheet {
            things: std::sync::Arc::new([
                thing("From", area(356.0, 314.0, 192.0, 55.0)),
                thing("To", area(560.0, 314.0, 192.0, 55.0)),
                thing("Your mail", area(356.0, 381.0, 264.0, 55.0)),
            ]),
            ..sheet(780, 520)
        };
        let at = |x, y| numbered(&sheet, Point { x, y }, 30.0);
        assert_eq!(at(552.0, 312.0), Some("To"));
        assert_eq!(at(343.0, 374.0), Some("Your mail"));
        assert_eq!(at(540.0, 340.0), Some("From"), "on it");
        assert_eq!(at(630.0, 420.0), Some("Your mail"), "behind it");
        assert_eq!(at(20.0, 20.0), None);
    }

    /// A step stands at one of several corners, wherever there is room. Beside two near fields it is still called after the one
    /// that it was put on.
    #[test]
    fn a_step_is_called_after_what_it_was_put_on() {
        let thing = |name: &str, area| Thing {
            name: name.into(),
            kind: ThingKind::Control,
            area,
        };
        let (width, height) = (190.0, 54.0);
        let mut wrong = Vec::new();
        for gap in [4.0, 8.0, 12.0, 16.0, 20.0, 30.0] {
            for (x, y) in [(0.0, 0.0), (10.0, 4.0), (200.0, 200.0), (300.0, 440.0)] {
                for is_below in [false, true] {
                    let second = match is_below {
                        true => area(x, y + height + gap, width, height),
                        false => area(x + width + gap, y, width, height),
                    };
                    let things = [
                        thing("From", area(x, y, width, height)),
                        thing("To", second),
                    ];
                    let sheet = Sheet {
                        things: std::sync::Arc::new(things),
                        ..sheet(780, 620)
                    };
                    let mut editor = Editor::new(sheet, letters());
                    for name in ["From", "To", "To", "From"] {
                        let done = editor.carry_out(&Order::Put {
                            tool: Tool::Steps,
                            settings: Vec::new(),
                            at: At::Named(name.into()),
                        });
                        assert!(matches!(done, Done::Changed(_)), "{done:?}");
                        let mark = editor.sheet().marks.last().unwrap();
                        let called = name_of(mark, editor.sheet());
                        if !called.ends_with(name) {
                            wrong.push((gap, x, y, is_below, name, called));
                        }
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} are wrong: {wrong:#?}", wrong.len());
    }

    #[test]
    fn a_part_of_a_field_is_hidden_under_its_name() {
        let hide = |area| named(Kind::Hide(vec![area]), |_| {});
        assert_eq!(hide(area(364.0, 405.0, 160.0, 24.0)), "Your mail is hidden");
        assert_eq!(hide(area(350.0, 395.0, 240.0, 44.0)), "Your mail is hidden");
        // A text says what stands there, so its name stays out.
        assert_eq!(hide(area(26.0, 314.0, 150.0, 30.0)), "Hidden");
        assert_eq!(named(Kind::Hide(Vec::new()), |_| {}), "Hidden");
    }

    #[test]
    fn long_and_empty_words_still_make_a_name() {
        let text = || Kind::Text {
            at: Point { x: 0.0, y: 0.0 },
            width: None,
        };
        assert_eq!(named(text(), |style| style.words = " \n ".into()), "Text");
        let lines = |style: &mut Style| style.words = "Our\n  cabin".into();
        assert_eq!(named(text(), lines), "Our cabin");
        let long = named(text(), |style| style.words = "நமது வீடு ".repeat(40));
        assert!(long.ends_with('…') && long.chars().count() <= LONGEST + 1);
    }

    #[test]
    fn a_click_means_the_smallest_thing_below_it() {
        let sheet = sheet(780, 520);
        let at = |x, y| thing_at(&sheet, Point { x, y }, 4.0).map(|it| it.name.as_str());
        assert_eq!(at(650.0, 410.0), Some("Book"));
        assert_eq!(at(598.0, 410.0), Some("Book"), "a little beside it");
        assert_eq!(at(10.0, 10.0), None);
    }
}
