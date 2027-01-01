//! Draws the settings on the right, row by row as `rows.rs` lists them, and below them what is on the picture.

use crate::controls::{field, small, switch};
use crate::icon::Icon;
use crate::parts::{Button, Kind, SEMIBOLD, pressable, reachable};
use crate::photo::art::{self, Paper};
use crate::photo::color::{Ink, SWATCHES};
use crate::photo::draw::View;
use crate::photo::icon::Sign;
use crate::photo::mouse::Mouse;
use crate::photo::rows::{self, Choice, Now, Part, Press, Row, Slide, Words};
use crate::photo::{PANEL, PhotoWindow};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, BoxShadow, ClickEvent, Context, Div, Entity, FontWeight, HitboxBehavior,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Rgba, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Toggled,
    Window, canvas, div, img, prelude::FluentBuilder, px, rgb, rgba, svg,
};
use openctrl_core::editor::{Color, Direction, Effect, Order, Setting, ShadowSetting, Tool};

pub const KNOB: f32 = 16.0;
/// Of the words before a control.
const LABEL: f32 = 78.0;
const GAP: f32 = 12.0;
/// Between the sides of the panel.
const INSIDE: f32 = PANEL - 1.0 - 2.0 * 18.0;
const PREVIEW: f32 = 156.0;
/// The picture in it. An effect such as a shadow gets the room around it.
const IN_PREVIEW: (f32, f32) = (212.0, 126.0);

/// Where a shadow can fall, with its name, and where its dot is in the small picture.
const DIRECTIONS: [(Direction, &str, f32, f32); 9] = [
    (Direction::TopLeft, "To the top left", 28.0, 18.0),
    (Direction::Top, "To the top", 83.0, 18.0),
    (Direction::TopRight, "To the top right", 138.0, 18.0),
    (Direction::Left, "To the left", 28.0, 48.0),
    (Direction::Around, "All around", 83.0, 48.0),
    (Direction::Right, "To the right", 138.0, 48.0),
    (Direction::BottomLeft, "To the bottom left", 28.0, 78.0),
    (Direction::Bottom, "To the bottom", 83.0, 78.0),
    (Direction::BottomRight, "To the bottom right", 138.0, 78.0),
];

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl PhotoWindow {
    pub fn panel(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = self.theme;
        let now = Now {
            style: self.work.style(),
            sheet: self.work.sheet(),
            ways: &self.ways,
            paper: Paper::new(self.is_dark()),
            own_pictures: &self.own_pictures,
            chosen: self.work.chosen().len(),
        };
        let (title, keeps, rows) = self.settings(&now);
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .map(|row| self.row(row, window, cx))
            .collect();
        let keep = keeps.then(|| {
            action("Keep as my style", &theme).on_click(cx.listener(|this, _, window, cx| {
                this.give(Order::KeepStyle(String::new()), window, cx);
            }))
        });
        let has_marks = !self.work.sheet().marks.is_empty();
        let list = has_marks.then(|| {
            let title = heading("On this picture", &theme)
                .h(px(46.0))
                .pt(px(12.0))
                .border_t_1()
                .border_color(theme.line);
            let rows = self.list(cx);
            div()
                .flex_none()
                .pt(px(8.0))
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(title)
                .children(rows)
        });
        div()
            .id("settings")
            .w(px(PANEL))
            .flex_none()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .px(px(18.0))
            .pt(px(16.0))
            .pb(px(16.0))
            .border_l_1()
            .border_color(theme.line)
            .child(heading(title, &theme).children(keep))
            .children(rows)
            .children(list)
    }

    /// What stands at the top, whether the look can be kept, and the rows.
    fn settings(&self, now: &Now) -> (String, bool, Vec<Row>) {
        if self.ways.whole {
            return ("The whole picture".into(), false, rows::of_whole(now));
        }
        if let Some(name) = self.name_of_chosen() {
            let same = self.tool_of_chosen();
            let rows = match same {
                Some(tool) => rows::of_tool(tool, now),
                None => rows::of_several(now),
            };
            return (name, same.is_some(), rows);
        }
        if self.ways.my_styles {
            let name = Tool::MyStyles.name().into();
            let rows = self.kept.rows(self.work.own_styles(), &now.paper);
            return (name, false, rows);
        }
        let tool = self.tool_of_chosen().unwrap_or(self.work.tool());
        let keeps = tool.leaves_a_mark();
        (tool.name().into(), keeps, rows::of_tool(tool, now))
    }

    /// If all of them were put by the same one.
    fn tool_of_chosen(&self) -> Option<Tool> {
        let chosen = self.work.chosen();
        let marks = self.work.sheet().marks.iter();
        let mut tools = marks
            .filter(|mark| chosen.contains(&mark.id))
            .map(|mark| mark.kind.tool());
        let first = tools.next()?;
        tools.all(|tool| tool == first).then_some(first)
    }

    fn row(&self, row: Row, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        match row {
            Row::Ready(choices) => self.ready(choices, cx),
            Row::Inks {
                label,
                ink,
                now,
                open,
            } => self.inks(label, ink, now, open, cx),
            Row::Strip {
                label,
                choices,
                chosen,
            } => self.choices(label, choices, chosen, cx),
            Row::Slide(slide) => self.slide(slide, cx),
            Row::Switches(switches) => self.switches(switches, cx),
            Row::Letters => self.letters(cx),
            Row::Collection => {
                let add =
                    action("Add your own", &theme).on_click(self.presses(Press::AddOwnPicture, cx));
                between()
                    .pb(px(4.0))
                    .child(self.fields.collection.clone())
                    .child(add)
                    .into_any_element()
            }
            Row::Sets => {
                let add = cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.give(Order::KeepStyle(String::new()), window, cx);
                });
                let add = Button::new("Add", Kind::Quiet, &theme, add).icon(Icon::Plus);
                div()
                    .flex()
                    .gap(px(8.0))
                    .pt(px(4.0))
                    .child(div().max_w(px(160.0)).child(self.fields.sets.clone()))
                    .child(add.in_window())
                    .into_any_element()
            }
            Row::Note(words) => small(words, &theme).pt(px(4.0)).into_any_element(),
            Row::FallsTo => self.falls_to(cx),
            Row::AnyColor(ink, now) => self.any_color(ink, now, cx),
            Row::Words(words) => self.words_row(words),
            Row::Do {
                sign,
                label,
                detail,
                press,
            } => self.act(sign, label, detail, press, cx),
            Row::Preview(effect) => self.preview(effect, window, cx),
            Row::Effect(effect, on) => self.effect(effect, on, cx),
            Row::Line => div()
                .h(px(1.0))
                .flex_none()
                .my(px(6.0))
                .bg(theme.line)
                .into_any_element(),
        }
    }

    fn presses(&self, press: Press, cx: &mut Context<Self>) -> Click {
        Box::new(cx.listener(move |this, _, window, cx| {
            this.press(press.clone(), window, cx);
        }))
    }

    fn ready(&self, choices: Vec<Choice>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let eraser = if self.is_dark() { 0x4a404f } else { 0xdad4de };
        let cells = choices.into_iter().map(|choice| {
            let ground = if choice.darker {
                rgb(eraser)
            } else {
                theme.quiet
            };
            let line = if choice.chosen { theme.text } else { rgba(0) };
            let name: SharedString = choice.name.into();
            let selector = name.to_string();
            reachable(pressable(name.clone(), name), &theme)
                .debug_selector(move || selector)
                .aria_toggled(toggled(choice.chosen))
                .size(px(39.0))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .border_2()
                .border_color(line)
                .bg(ground)
                .when(!choice.chosen, |cell| {
                    cell.hover(|cell| cell.border_color(theme.line))
                })
                .child(art::draw(&choice.art))
                .on_click(self.presses(choice.press, cx))
        });
        let cells: Vec<_> = cells.collect();
        div()
            .flex_none()
            .flex()
            .flex_wrap()
            .gap(px(4.0))
            .children(cells)
            .into_any_element()
    }

    fn inks(
        &self,
        label: &'static str,
        ink: Ink,
        now: Option<Color>,
        open: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const NAMES: [&str; 6] = ["Red", "Amber", "Green", "Blue", "Ink", "White"];
        let theme = self.theme;
        let named = Color::OFFERED.iter().zip(NAMES);
        let colors = named.map(|(color, name)| (name, Some(*color)));
        let shown: Vec<_> = match open {
            // Without a color takes the place of white, as in the design.
            true => [("None", None)].into_iter().chain(colors.take(5)).collect(),
            false => colors.collect(),
        };
        let dots: Vec<_> = shown
            .into_iter()
            .filter_map(|(name, color)| {
                let order = ink.order(color)?;
                let chosen = now == color && (open || color.is_some());
                let id = format!("{label}: {name}");
                Some(
                    self.dot(id, color, chosen)
                        .on_click(self.presses(Press::Order(order), cx)),
                )
            })
            .collect();
        let unfolded = self.ways.any_color == Some(ink);
        let name = format!("{label}: any color");
        let selector = name.clone();
        let any = reachable(pressable(name.clone(), name), &theme)
            .debug_selector(move || selector)
            .aria_expanded(unfolded)
            .group("any color")
            .w(px(LABEL))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(3.0))
            .rounded(px(4.0))
            .text_size(px(13.0))
            .line_height(px(18.0))
            .text_color(theme.muted)
            .whitespace_nowrap()
            .hover(|label| label.text_color(theme.text))
            .child(label)
            .child(
                div()
                    .when(!unfolded, |sign| {
                        sign.opacity(0.0)
                            .group_hover("any color", |sign| sign.opacity(1.0))
                    })
                    .child(
                        if unfolded { Icon::Up } else { Icon::Down }.draw(px(12.0), theme.muted),
                    ),
            )
            .on_click(self.presses(Press::AnyColor(ink), cx));
        div()
            .h(px(34.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(GAP))
            .child(any)
            .child(div().flex_1().flex().justify_between().children(dots))
            .into_any_element()
    }

    fn dot(&self, id: String, color: Option<Color>, chosen: bool) -> Stateful<Div> {
        let theme = self.theme;
        let ground = color.map_or(rgb(0xffffff), art::on_screen);
        let edge = self.edge_of(color);
        let slash = color.is_none().then(|| {
            let source = r#"<svg xmlns="http://www.w3.org/2000/svg" width="18" height="18" viewBox="0 0 18 18"><path d="M3.5 14.5L14.5 3.5" stroke="black" stroke-width="1.6"/></svg>"#;
            svg()
                .data(source.as_bytes())
                .absolute()
                .top(px(-1.0))
                .left(px(-1.0))
                .size(px(18.0))
                .text_color(art::on_screen(Color::RED))
        });
        let selector = id.clone();
        reachable(pressable(id.clone(), id), &theme)
            .debug_selector(move || selector)
            .aria_toggled(toggled(chosen))
            .size(px(26.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(13.0))
            .border_2()
            .border_color(if chosen { theme.text } else { rgba(0) })
            .when(!chosen, |dot| dot.hover(|dot| dot.border_color(theme.line)))
            .child(
                div()
                    .relative()
                    .size(px(18.0))
                    .rounded(px(9.0))
                    .border_1()
                    .border_color(edge)
                    .bg(ground)
                    .children(slash),
            )
    }

    /// White does not end in a white panel, and ink not in a dark one.
    fn edge_of(&self, color: Option<Color>) -> Rgba {
        match color {
            None | Some(Color::WHITE) => rgb(0xa79dad),
            Some(Color::INK) if self.is_dark() => self.theme.edge,
            Some(color) => art::on_screen(color),
        }
    }

    fn square(&self, id: String, color: Color, chosen: bool) -> Stateful<Div> {
        let theme = self.theme;
        let selector = id.clone();
        let edge = self.edge_of(Some(color));
        let ground = div().size(px(26.0)).bg(art::on_screen(color));
        reachable(pressable(id.clone(), id), &theme)
            .debug_selector(move || selector)
            .aria_toggled(toggled(chosen))
            .size(px(30.0))
            .flex_none()
            .border_2()
            .border_color(if chosen { theme.text } else { rgba(0) })
            .when(!chosen, |one| one.hover(|one| one.border_color(theme.line)))
            .child(ground.border_1().border_color(edge))
    }

    fn any_color(&self, ink: Ink, now: Color, cx: &mut Context<Self>) -> AnyElement {
        let swatches: Vec<_> = SWATCHES
            .iter()
            .filter_map(|(name, color)| {
                let order = ink.order(Some(*color))?;
                let id = format!("Any: {name}");
                let square = self.square(id, *color, *color == now);
                Some(square.on_click(self.presses(Press::Order(order), cx)))
            })
            .collect();
        let mut rows = swatches.into_iter();
        let mut line = || {
            let row: Vec<_> = rows.by_ref().take(8).collect();
            div().flex().gap(px(2.0)).children(row)
        };
        let (one, two) = (line(), line());
        div()
            .h(px(64.0))
            .flex_none()
            .flex()
            .flex_col()
            .justify_between()
            .child(one)
            .child(two)
            .into_any_element()
    }

    fn choices(
        &self,
        label: &'static str,
        choices: Vec<(&'static str, Press)>,
        chosen: Option<usize>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f112626).into()).blur_radius(px(2.0));
        let cells: Vec<_> = choices
            .into_iter()
            .enumerate()
            .map(|(place, (name, press))| {
                let on = chosen == Some(place);
                let id = match label {
                    "" => name.to_string(),
                    label => format!("{label}: {name}"),
                };
                let selector = id.clone();
                reachable(pressable(id.clone(), id), &theme)
                    .debug_selector(move || selector)
                    .aria_toggled(toggled(on))
                    .flex_grow(1.0)
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .px(px(6.0))
                    .rounded(px(5.0))
                    .when(on, |cell| {
                        cell.bg(theme.raised).shadow(vec![shadow.clone()])
                    })
                    .when(!on, |cell| cell.hover(|cell| cell.bg(theme.quiet_hover)))
                    .text_size(px(12.0))
                    .line_height(px(16.0))
                    .font_weight(if on { SEMIBOLD } else { FontWeight::NORMAL })
                    .whitespace_nowrap()
                    .child(name)
                    .on_click(self.presses(press, cx))
            })
            .collect();
        let strip = div()
            .flex_1()
            .h(px(30.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .px(px(2.0))
            .rounded(px(6.0))
            .bg(theme.quiet)
            .children(cells);
        let row = match label {
            "" => div().flex().items_center(),
            label => labeled(label, &theme),
        };
        row.h(px(34.0)).flex_none().child(strip).into_any_element()
    }

    /// The knob follows the mouse, whatever the editor makes of it.
    fn slide(&self, slide: Slide, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let mut slide = slide;
        if let Mouse::Slide {
            slide: pulled,
            value,
            ..
        } = &self.mouse
            && pulled.label == slide.label
        {
            slide.value = *value;
        }
        let place = slide.place();
        let long = INSIDE - LABEL - 2.0 * GAP - 40.0;
        let line = |width: f32, color: Rgba| {
            div()
                .absolute()
                .left_0()
                .top(px(6.0))
                .w(px(width))
                .h(px(4.0))
                .rounded(px(2.0))
                .bg(color)
        };
        let edge = if self.is_dark() { 0xffffff } else { 0xb8afbd };
        let shadow = BoxShadow::new(px(0.0), px(1.0), rgba(0x1f112633).into()).blur_radius(px(3.0));
        let knob = div()
            .absolute()
            .left(px(place * (long - KNOB)))
            .top_0()
            .size(px(KNOB))
            .rounded(px(KNOB / 2.0))
            .border_1()
            .border_color(rgb(edge))
            .bg(rgb(0xffffff))
            .shadow(vec![shadow]);
        let shown = (slide.shown)(slide.value);
        let label = slide.label;
        let track = reachable(div().id(label), &theme)
            .role(Role::Slider)
            .aria_label(label)
            .aria_value(shown.clone())
            .aria_numeric_value(f64::from(slide.value))
            .aria_min_numeric_value(f64::from(slide.from))
            .aria_max_numeric_value(f64::from(slide.to))
            .debug_selector(move || label.into())
            .relative()
            .w(px(long))
            .h(px(KNOB))
            .flex_none()
            .rounded(px(KNOB / 2.0))
            .child(line(long, theme.track))
            .child(line(long * place, theme.action))
            .child(knob)
            .child(hears_the_mouse(slide.clone(), cx.entity()))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if let Some(value) = by_key(&slide, event) {
                    this.slide_by_steps(&slide, value, window, cx);
                    cx.stop_propagation();
                }
            }));
        labeled(label, &theme)
            .h(px(30.0))
            .child(track)
            .child(
                div()
                    .w(px(40.0))
                    .flex_none()
                    .flex()
                    .justify_end()
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .child(shown),
            )
            .into_any_element()
    }

    fn switches(&self, switches: Vec<rows::Switch>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let several = switches.len() > 1;
        let switches: Vec<_> = switches
            .into_iter()
            .map(|it| {
                let label = match it.more {
                    None => small(it.label, &theme)
                        .line_height(px(20.0))
                        .into_any_element(),
                    Some(more) => {
                        let name = format!("More about {}", it.label.to_lowercase());
                        let selector = name.clone();
                        reachable(pressable(name.clone(), name), &theme)
                            .debug_selector(move || selector)
                            .rounded(px(4.0))
                            .text_size(px(13.0))
                            .line_height(px(20.0))
                            .text_color(theme.muted)
                            .hover(|label| label.text_color(theme.text))
                            .child(it.label)
                            .on_click(self.presses(more, cx))
                            .into_any_element()
                    }
                };
                between()
                    .min_h(px(28.0))
                    .gap(px(8.0))
                    .when(several, |one| one.w(px(112.0)))
                    // Wide letters take a second line, and the switch stays where it is.
                    .child(div().min_w_0().child(label))
                    .child(switch(it.label, it.on, &theme, self.presses(it.press, cx)))
            })
            .collect();
        match several {
            true => between().children(switches).into_any_element(),
            false => div().flex_none().children(switches).into_any_element(),
        }
    }

    /// The font, and the three buttons that every program for writing has.
    fn letters(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let style = self.work.style();
        let buttons = [
            (Sign::Bold, "Bold", style.bold, Setting::Bold(!style.bold)),
            (
                Sign::Italic,
                "Italic",
                style.italic,
                Setting::Italic(!style.italic),
            ),
            (
                Sign::Underline,
                "Underlined",
                style.underlined,
                Setting::Underlined(!style.underlined),
            ),
        ];
        let buttons: Vec<_> = buttons
            .into_iter()
            .map(|(sign, name, on, setting)| {
                reachable(pressable(name, name), &theme)
                    .debug_selector(move || name.into())
                    .aria_toggled(toggled(on))
                    .flex_grow(1.0)
                    .h(px(26.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.0))
                    .when(on, |button| button.bg(theme.raised))
                    .when(!on, |button| {
                        button.hover(|button| button.bg(theme.quiet_hover))
                    })
                    .child(sign.draw(px(16.0), theme.text))
                    .on_click(self.presses(rows::set(setting), cx))
            })
            .collect();
        let strip = div()
            .flex_1()
            .h(px(34.0))
            .flex()
            .items_center()
            .gap(px(2.0))
            .p(px(4.0))
            .rounded(px(6.0))
            .bg(theme.quiet)
            .children(buttons);
        // Names of fonts can be long. The letters beside them always have their room.
        let font = div().flex_none().max_w(px(150.0));
        between()
            .gap(px(4.0))
            .py(px(4.0))
            .child(font.child(self.fields.font.clone()))
            .child(strip)
            .into_any_element()
    }

    /// A small picture with its shadow, and a dot for every place where that can fall.
    fn falls_to(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let now = self.work.style().shadow.map(|shadow| shadow.direction);
        let at = |now: Direction| DIRECTIONS.iter().find(|(it, ..)| *it == now);
        let (x, y) = now.and_then(at).map_or((0.0, 0.0), |(_, _, x, y)| {
            ((x - 83.0) / 11.0, (y - 48.0) / 6.0)
        });
        let piece = |left: f32, top: f32, color: Rgba| {
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(34.0))
                .h(px(22.0))
                .bg(color)
        };
        let shade = Rgba {
            a: 0.28,
            ..art::on_screen(Color::INK)
        };
        let dots: Vec<_> = DIRECTIONS
            .iter()
            .map(|(direction, name, x, y)| {
                let on = now == Some(*direction);
                let hidden = *direction == Direction::Around && !on;
                let color = if on { theme.text } else { rgb(0xa79dad) };
                let press = set_shadow(ShadowSetting::Direction(*direction));
                reachable(pressable(*name, *name), &theme)
                    .debug_selector(move || (*name).into())
                    .aria_toggled(toggled(on))
                    .absolute()
                    .left(px(x - 10.0))
                    .top(px(y - 10.0))
                    .size(px(20.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(10.0))
                    .when(on, |dot| {
                        dot.bg(theme.surface).border_2().border_color(theme.text)
                    })
                    .child(
                        div()
                            .size(px(8.0))
                            .rounded(px(4.0))
                            .when(!hidden, |dot| dot.bg(color)),
                    )
                    .on_click(self.presses(press, cx))
            })
            .collect();
        let box_of_it = div()
            .relative()
            .w(px(166.0))
            .h(px(96.0))
            .flex_none()
            .rounded(px(6.0))
            .bg(theme.quiet)
            .child(piece(66.0 + x, 37.0 + y, shade))
            .child(piece(66.0, 37.0, art::on_screen(Color::RED)))
            .children(dots);
        between()
            .pt(px(2.0))
            .pb(px(8.0))
            .child(small("Falls to", &theme))
            .child(box_of_it)
            .into_any_element()
    }

    fn words_row(&self, words: Words) -> AnyElement {
        let theme = self.theme;
        let (label, name) = match words {
            Words::Caption => ("", "caption"),
            Words::Watermark => ("", "watermark"),
            Words::Style => ("Name", "name of the style"),
            Words::Set => ("Set", "name of the set"),
        };
        let field = field(self.fields.of(words).clone(), &theme);
        let row = match label {
            "" => div().flex(),
            label => labeled(label, &theme),
        };
        row.flex_none()
            .child(field.flex_1().min_w_0().debug_selector(move || name.into()))
            .into_any_element()
    }

    fn act(
        &self,
        sign: Sign,
        label: &'static str,
        detail: SharedString,
        press: Press,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        reachable(pressable(label, label), &theme)
            .debug_selector(move || label.into())
            .h(px(36.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(11.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .hover(|row| row.bg(theme.quiet))
            .child(sign.draw(px(18.0), theme.text))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .child(label),
            )
            .child(small(detail, &theme).flex_none())
            .on_click(self.presses(press, cx))
            .into_any_element()
    }

    /// The name unfolds its settings, and the switch puts it on or takes it off.
    fn effect(&self, effect: Effect, on: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let open = self.ways.open == Some(Part::Effect(effect));
        let weight = if open { SEMIBOLD } else { FontWeight::NORMAL };
        let name = format!("{} settings", effect.name());
        let selector = name.clone();
        let label = reachable(pressable(name.clone(), name), &theme)
            .debug_selector(move || selector)
            .aria_expanded(open)
            .flex_1()
            .flex()
            .items_center()
            .gap(px(6.0))
            .rounded(px(4.0))
            .text_size(px(14.0))
            .line_height(px(20.0))
            .font_weight(weight)
            .child(effect.name())
            .child(if open { Icon::Up } else { Icon::Down }.draw(px(12.0), theme.muted))
            .on_click(self.presses(Press::Open(Part::Effect(effect)), cx));
        between()
            .h(px(34.0))
            .gap(px(GAP))
            .child(label)
            .child(switch(
                effect.name(),
                on,
                &theme,
                cx.listener(move |this, _, window, cx| {
                    this.switch_effect(effect, !on, window, cx);
                }),
            ))
            .into_any_element()
    }

    /// The own picture with this effect, small.
    fn preview(&self, effect: Effect, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let sheet = rows::with_effect(self.work.sheet(), effect);
        let layout = self.painter.layout(&sheet);
        let (wide, high) = IN_PREVIEW;
        let fits = (wide / layout.width.max(1.0)).min(high / layout.height.max(1.0));
        let view = View {
            zoom: fits * window.scale_factor(),
            size: (layout.width, layout.height),
            seen: None,
        };
        let drawn = self.preview.update(cx, |preview, cx| {
            preview.want(&sheet, &view, cx);
            preview.shown().map(|shown| shown.picture.clone())
        });
        let picture = drawn.map(|picture| {
            let side = |pixels: f32| px((pixels * fits).round());
            img(picture).w(side(layout.width)).h(side(layout.height))
        });
        let ground = if self.is_dark() { 0x120e15 } else { 0xe7e4ea };
        div()
            .debug_selector(|| "preview".into())
            .w(px(INSIDE))
            .h(px(PREVIEW))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(px(6.0))
            .bg(rgb(ground))
            .children(picture)
            .into_any_element()
    }
}

fn set_shadow(setting: ShadowSetting) -> Press {
    rows::set(Setting::Shadow(setting))
}

fn toggled(on: bool) -> Toggled {
    if on { Toggled::True } else { Toggled::False }
}

/// Steps with the arrow keys, ends with Home and End, and with Shift ten steps.
fn by_key(slide: &Slide, event: &KeyDownEvent) -> Option<f32> {
    let keys = event.keystroke.modifiers;
    if keys.control || keys.platform || keys.alt {
        return None;
    }
    let steps = if keys.shift { 10.0 } else { 1.0 };
    Some(match event.keystroke.key.as_str() {
        "left" | "down" => slide.moved(-steps),
        "right" | "up" => slide.moved(steps),
        "home" => slide.at(0.0),
        "end" => slide.at(1.0),
        _ => return None,
    })
}

/// Lies over the line of a slider. Only what is drawn knows where it is, so the press begins here and the window does the rest.
fn hears_the_mouse(slide: Slide, editor: Entity<PhotoWindow>) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                let pressed = event.button == MouseButton::Left && hitbox.is_hovered(window);
                if phase.bubble() && pressed {
                    let line = (f32::from(bounds.left()), f32::from(bounds.size.width));
                    let at: Pixels = event.position.x;
                    let slide = slide.clone();
                    window.prevent_default();
                    editor.update(cx, |editor, cx| {
                        editor.slide_down(slide, line, at, window, cx);
                    });
                }
            });
        },
    )
    .absolute()
    .size_full()
}

fn heading(title: impl Into<SharedString>, theme: &Theme) -> Div {
    between()
        .h(px(28.0))
        .text_size(px(14.0))
        .line_height(px(20.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.text)
        .child(title.into())
}

/// Quiet words at the right end that can be pressed.
fn action(name: &'static str, theme: &Theme) -> Stateful<Div> {
    let theme = *theme;
    reachable(pressable(name, name), &theme)
        .debug_selector(move || name.into())
        .flex_none()
        .rounded(px(4.0))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(FontWeight::NORMAL)
        .text_color(theme.muted)
        .hover(move |action| action.text_color(theme.text))
        .child(name)
}

fn between() -> Div {
    div().flex_none().flex().items_center().justify_between()
}

fn labeled(label: &'static str, theme: &Theme) -> Div {
    let label = small(label, theme)
        .w(px(LABEL))
        .flex_none()
        .whitespace_nowrap();
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .child(label)
}
