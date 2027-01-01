//! A table over the whole width. Its first row is the head, which comes again on every slide if the table is too long for one.

use super::{Board, Page, is_at_most, part};
use crate::divide::{Fit, Setting, by_size, divide};
use crate::layout::{self, Layout, area};
use crate::role::Role;
use crate::writing::stands_higher;
use openctrl_core::editor::Area;
use openctrl_core::slides::Slide;
use openctrl_core::slides::look::{self, Letters};
use std::ops::Range;

pub struct Table {
    /// As high as its rows together.
    pub area: Area,
    pub widths: Vec<f32>,
    /// The first one is the head.
    pub rows: Vec<Row>,
    pub letters: Letters,
    /// Above and below the text of a cell.
    pub around: f32,
}

pub struct Row {
    pub cells: Vec<String>,
    pub height: f32,
}

/// What all rows have in common at one setting.
struct Grid {
    widths: Vec<f32>,
    letters: Letters,
    around: f32,
    keeps_words: bool,
}

impl Board<'_> {
    pub(super) fn table(&self, slide: &Slide) -> Vec<Page> {
        let top = self.top(slide);
        let fits = |range: Range<usize>, setting: Setting| {
            let grid = self.grid(&slide.table, setting.step);
            let rows = self.rows(&cut(&slide.table, range), &grid);
            let height: f32 = rows.iter().map(|row| row.height).sum();
            Fit::of(is_at_most(height, top.room.height), grid.keeps_words)
        };
        let parts = divide(slide.table.len() - 1, slide.text_size, by_size, fits);
        let page = |(nth, (range, setting)): (usize, (Range<usize>, Setting))| {
            let grid = self.grid(&slide.table, setting.step);
            let mut slide = part(slide, nth);
            slide.table = cut(&slide.table, range);
            let ((texts, room), rows) = (top.of_page(nth), self.rows(&slide.table, &grid));
            let height: f32 = rows.iter().map(|row| row.height).sum();
            let y = room.y + (room.height - height).max(0.0) / 2.0;
            let table = Table {
                area: area(look::EDGE, y, layout::WIDTH, height),
                widths: grid.widths,
                rows,
                letters: grid.letters,
                around: grid.around,
            };
            Page {
                table: Some(table),
                ..self.page(Layout::Table, slide, texts)
            }
        };
        parts.into_iter().enumerate().map(page).collect()
    }

    fn grid(&self, rows: &[Vec<String>], step: i32) -> Grid {
        let stands_higher = rows.iter().flatten().any(|cell| stands_higher(cell));
        let (letters, _) = Role::Cell.letters(stands_higher, step);
        let (usual, _) = Role::Cell.letters(stands_higher, 0);
        let many = rows.first().map_or(0, Vec::len);
        // What its longest word needs, with the room to the next column.
        let need = |column: usize| {
            let cells = rows.iter().zip(roles()).map(|(row, role)| {
                let cell = &row[column];
                let words = self
                    .measure
                    .width_for_words(cell, role.face(), letters.size);
                words + look::BESIDE_CELL
            });
            cells.fold(0.0, f32::max)
        };
        let needs: Vec<f32> = (0..many).map(need).collect();
        let widths = widths(&needs);
        let enough = |(need, width): (&f32, &f32)| need <= &(width + 0.01);
        Grid {
            keeps_words: needs.iter().zip(&widths).all(enough),
            widths,
            letters,
            around: look::AROUND_CELL * letters.size / usual.size,
        }
    }

    fn rows(&self, rows: &[Vec<String>], grid: &Grid) -> Vec<Row> {
        let row = |(cells, role): (&Vec<String>, Role)| {
            let lines = cells.iter().zip(&grid.widths).map(|(cell, width)| {
                let inside = width - look::BESIDE_CELL;
                self.measure
                    .lines(cell, role.face(), grid.letters.size, inside)
            });
            let lines = lines.max().unwrap_or(1) as f32;
            let line_below = if role == Role::TableHead {
                look::HEAD_LINE
            } else {
                look::ROW_LINE
            };
            Row {
                cells: cells.clone(),
                height: lines * grid.letters.line + 2.0 * grid.around + line_below,
            }
        };
        rows.iter().zip(roles()).map(row).collect()
    }
}

/// Of the cells, row by row.
pub fn roles() -> impl Iterator<Item = Role> {
    [Role::TableHead]
        .into_iter()
        .chain(std::iter::repeat(Role::Cell))
}

/// The head, and these of the other rows.
fn cut(rows: &[Vec<String>], range: Range<usize>) -> Vec<Vec<String>> {
    let head = rows.first().into_iter();
    let others = rows.iter().skip(1 + range.start).take(range.len());
    head.chain(others).cloned().collect()
}

/// The first column is narrower than the others, unless a word needs more room. That one takes it from the others, as far as they
/// have it.
fn widths(needs: &[f32]) -> Vec<f32> {
    let share = |column: usize| if column == 0 { look::FIRST_COLUMN } else { 1.0 };
    let all = |columns: &[usize]| columns.iter().map(|it| share(*it)).sum::<f32>();
    let mut others: Vec<usize> = (0..needs.len()).collect();
    let usual = layout::WIDTH / all(&others).max(f32::MIN_POSITIVE);
    let mut widths: Vec<f32> = others.iter().map(|it| share(*it) * usual).collect();
    if needs.len() < 2 || needs.iter().sum::<f32>() > layout::WIDTH {
        return if needs.len() == 1 {
            vec![layout::WIDTH]
        } else {
            widths
        };
    }
    let mut left = layout::WIDTH;
    loop {
        let one = left / all(&others).max(f32::MIN_POSITIVE);
        let (narrow, wide): (Vec<usize>, Vec<usize>) = others
            .iter()
            .partition(|it| needs[**it] > share(**it) * one);
        for column in &wide {
            widths[*column] = share(*column) * one;
        }
        if narrow.is_empty() {
            return widths;
        }
        for column in narrow {
            widths[column] = needs[column];
            left -= needs[column];
        }
        others = wide;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_gets_the_room_that_its_longest_word_needs() {
        let rounded = |needs: &[f32]| -> Vec<i32> {
            let widths = widths(needs);
            assert!((widths.iter().sum::<f32>() - layout::WIDTH).abs() < 0.1);
            widths.iter().map(|it| it.round() as i32).collect()
        };
        assert_eq!(rounded(&[10.0, 10.0, 10.0]), [140, 210, 210]);
        assert_eq!(rounded(&[200.0, 10.0, 10.0]), [200, 180, 180]);
        assert_eq!(rounded(&[200.0, 185.0, 10.0]), [200, 185, 175]);
        // More than there is, so all of them keep their share.
        assert_eq!(rounded(&[300.0, 300.0]), [224, 336]);
        assert_eq!(rounded(&[700.0]), [560]);
    }
}
