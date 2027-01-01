//! Draws the settings on the right, row by row as `rows.rs` lists them.

use super::FilmWindow;
use crate::controls::{small, switch};
use crate::editors::{self, Sign, between, heading, numbered};
use crate::film::rows::{Press, Row, Slide, of_tool};
use crate::film::tip::tip;
use crate::parts::{Button, Kind};
use crate::theme::Theme;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};
use openctrl_core::film::Part;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl FilmWindow {
    pub(super) fn panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let frame = editors::settings(&self.theme);
        if let Some(why) = self.unclear() {
            return frame
                .child(heading("Only to watch", &self.theme))
                .child(small(why, &self.theme));
        }
        let rows = of_tool(self.tool, &self.now_of(self.shown()));
        let last = rows.len();
        let ends: Vec<bool> = (1..=last)
            .map(|next| matches!(rows.get(next), Some(Row::Heading { .. })))
            .collect();
        let rows = rows.into_iter().zip(ends).enumerate();
        let rows = rows.map(|(place, (row, ends))| {
            let row = self.row(row, place == 0, cx);
            // Before the line of the next part is a little more room.
            div()
                .flex_none()
                .flex()
                .flex_col()
                .pb(px(if ends { 8.0 } else { 0.0 }))
                .child(row)
        });
        let rows: Vec<_> = rows.collect();
        frame.children(rows)
    }

    fn row(&self, row: Row, is_first: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        match row {
            Row::Heading { title, detail } => {
                let detail = detail.map(|it| small(it, &theme).font_weight(FontWeight::NORMAL));
                let row = heading(title, &theme).children(detail);
                match is_first {
                    true => row.into_any_element(),
                    false => row
                        .h(px(46.0))
                        .pt(px(12.0))
                        .border_t_1()
                        .border_color(theme.line)
                        .into_any_element(),
                }
            }
            Row::Slide(slide) => self.slide(slide, cx),
            Row::Buttons(all) => self.buttons(all, cx),
            Row::Strip {
                label,
                choices,
                chosen,
            } => {
                let cells = choices
                    .into_iter()
                    .enumerate()
                    .map(|(place, (name, press))| {
                        let choice = editors::choice(label, name, chosen == Some(place), &theme);
                        with_tip(choice, &press, "", &theme).on_click(self.presses(press, cx))
                    });
                let cells = cells.collect();
                editors::choices(label, cells, &theme).into_any_element()
            }
            Row::Switch { label, on, press } => {
                let words = div()
                    .text_size(px(13.0))
                    .line_height(px(20.0))
                    .text_color(theme.muted)
                    .whitespace_nowrap()
                    .child(label);
                let row = between().id(format!("row {label}"));
                with_tip(row, &press, "", &theme)
                    .h(px(28.0))
                    .child(words)
                    .child(switch(label, on, &theme, self.presses(press, cx)))
                    .into_any_element()
            }
            Row::Do { sign, label, press } => {
                let row = editors::act(sign, label, "", &theme);
                with_tip(row, &press, "", &theme)
                    .on_click(self.presses(press, cx))
                    .into_any_element()
            }
            Row::Hidden {
                number,
                id,
                during,
                chosen,
            } => self.hidden_row(number, id, during, chosen, cx),
            Row::Note(words) => small(words, &theme)
                .pt(px(2.0))
                .pb(px(4.0))
                .into_any_element(),
        }
    }

    fn presses(&self, press: Press, cx: &mut Context<Self>) -> Click {
        Box::new(cx.listener(move |this, _, window, cx| {
            this.press(press.clone(), window, cx);
        }))
    }

    fn slide(&self, slide: Slide, cx: &mut Context<Self>) -> AnyElement {
        let (pulled, stepped) = (slide.clone(), slide.clone());
        let (film, same) = (cx.entity(), cx.entity());
        let drawn = slide.draw(
            &self.theme,
            move |line, at, _, cx| {
                let slide = pulled.clone();
                film.update(cx, |it, cx| it.slide_down(slide, line, at, cx));
            },
            move |value, _, cx| {
                same.update(cx, |it, cx| it.slides_by_keys(&stepped, value, cx));
            },
        );
        drawn.into_any_element()
    }

    fn buttons(&self, all: Vec<(&'static str, Press)>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let buttons = all.into_iter().map(|(label, press)| {
            let cell = div().id(label).flex_1().min_w_0().flex().flex_col();
            let cell = with_tip(cell, &press, key_of(label), &theme);
            let button = Button::new(label, Kind::Quiet, &theme, self.presses(press, cx));
            cell.child(button.in_window())
        });
        let buttons: Vec<_> = buttons.collect();
        div()
            .flex()
            .gap(px(8.0))
            .pt(px(6.0))
            .pb(px(2.0))
            .children(buttons)
            .into_any_element()
    }

    fn hidden_row(
        &self,
        number: usize,
        id: u64,
        during: Part,
        chosen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let sign = Sign::Tool(openctrl_core::editor::Tool::Hide);
        let name = format!("{} to {}", during.from, during.to);
        numbered(
            format!("hidden {id}"),
            number,
            sign,
            name,
            chosen,
            &self.theme,
        )
        .on_click(self.presses(Press::Hidden(id), cx))
        .into_any_element()
    }
}

/// The key that does the same as a button.
fn key_of(button: &str) -> &'static str {
    match button {
        "Cut it out" | "Show it again" => "Delete",
        "One back" => "\u{2190}",
        "One further" => "\u{2192}",
        _ => "",
    }
}

/// Shows what one can say instead, if there is something.
fn with_tip(it: Stateful<Div>, press: &Press, key: &'static str, theme: &Theme) -> Stateful<Div> {
    match press.in_words() {
        Some(words) => it.tooltip(tip(words, key, theme)),
        None => it,
    }
}
