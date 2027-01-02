//! Two or three columns, each with a head, a line below it, and points without dashes.

use super::{Board, Page, Words, is_at_most, part, set};
use crate::divide::{Fit, Ways, by_size, parts_of};
use crate::layout::{self, AROUND_LINE, FREE_IN_BOX, Layout, area};
use crate::role::Role;
use openctrl_core::editor::Area;
use openctrl_core::slides::look;
use openctrl_core::slides::{Column, Setting, Slide};
use std::ops::Range;

const WAYS: Ways = Ways {
    steps: look::STEPS_TO_FIT,
    at: by_size,
};

/// All columns of one slide, as large as at one step.
struct Columns {
    heads: Vec<Words>,
    points: Vec<Words>,
    /// Of the longest head, with the line below it.
    head: f32,
    height: f32,
}

impl Board<'_> {
    pub(super) fn columns(&self, slide: &Slide) -> Vec<Page> {
        let top = self.top(slide);
        let fits = |range: Range<usize>, setting: Setting| {
            let found = self.at(&cut(&slide.columns, range), setting);
            let mut words = found.heads.iter().chain(&found.points);
            let keeps_words = words.all(|it| it.keeps_words);
            Fit::of(is_at_most(found.height, top.room.height), keeps_words)
        };
        let longest = slide.columns.iter().map(|it| it.points.len()).max();
        let parts = parts_of(slide, longest.unwrap_or(0), &WAYS, fits);
        let page = |(nth, (range, setting)): (usize, (Range<usize>, Setting))| {
            let mut slide = part(slide, nth, setting);
            slide.columns = cut(&slide.columns, range);
            self.page_with_columns(slide, setting, top.of_page(nth))
        };
        parts.into_iter().enumerate().map(page).collect()
    }

    /// The texts are those above, and the area is the room below them.
    fn page_with_columns(
        &self,
        slide: Slide,
        setting: Setting,
        (mut texts, room): (Vec<Words>, Area),
    ) -> Page {
        let (found, many) = (self.at(&slide.columns, setting), slide.columns.len());
        let layout = if many > 2 {
            Layout::ThreeColumns
        } else {
            Layout::TwoColumns
        };
        let y = room.y + (room.height - found.height).max(0.0) / 2.0;
        let below = y + found.head;
        let mut lines = Vec::new();
        for (nth, (head, points)) in found.heads.into_iter().zip(found.points).enumerate() {
            let (x, width) = layout::column(nth, many);
            if found.head > 0.0 {
                let end = below - AROUND_LINE;
                if !head.paragraphs.is_empty() {
                    // Its last line stands above the line. A font with lower lines than ours leaves room there, and not above.
                    let y = end - head.height;
                    texts.push(Words { nth, ..head }.at(layout, x, y, end + FREE_IN_BOX));
                }
                lines.push(area(
                    x,
                    end + look::AROUND_HEAD_LINE,
                    width,
                    look::HEAD_LINE,
                ));
            }
            if !points.paragraphs.is_empty() {
                let height = room.bottom() + FREE_IN_BOX - below;
                let place = area(x, below, width, height);
                texts.push(Words { nth, ..points }.within(place));
            }
        }
        Page {
            lines,
            ..self.page(layout, slide, texts)
        }
    }

    fn at(&self, columns: &[Column], setting: Setting) -> Columns {
        let (_, width) = layout::column(0, columns.len());
        let words = |role, texts: &[String]| set(self.measure, role, texts, setting.step, width);
        let highest = |all: &[Words]| all.iter().map(|it| it.height).fold(0.0, f32::max);
        let heads: Vec<Words> = columns
            .iter()
            .map(|column| {
                let title = [column.title.clone()];
                let has_title = !column.title.is_empty();
                words(Role::ColumnHead, if has_title { &title } else { &[] })
            })
            .collect();
        let points: Vec<Words> = columns
            .iter()
            .map(|column| words(Role::ColumnPoints, &column.points))
            .collect();
        let head = match highest(&heads) {
            0.0 => 0.0,
            head => head + AROUND_LINE,
        };
        Columns {
            height: head + highest(&points),
            heads,
            points,
            head,
        }
    }
}

/// The same columns with only these points. One that has no more of them stays with its head, so that the others keep their place.
fn cut(columns: &[Column], range: Range<usize>) -> Vec<Column> {
    let points = |column: &Column| {
        let end = range.end.min(column.points.len());
        column.points[range.start.min(end)..end].to_vec()
    };
    let cut = |column: &Column| Column {
        title: column.title.clone(),
        points: points(column),
    };
    columns.iter().map(cut).collect()
}
