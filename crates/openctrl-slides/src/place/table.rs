//! A table over the whole width. Its first row is the head, which comes again on every slide if the table is too long for one.

use super::{Board, Page, TIGHT, is_at_most, part};
use crate::divide::{Fit, Ways, in_form, parts_of};
use crate::layout::{self, Layout, area};
use crate::measure::Face;
use crate::role::Role;
use crate::writing::stands_higher;
use openctrl_core::editor::Area;
use openctrl_core::slides::look::{self, Letters};
use openctrl_core::slides::{Form, Setting, Slide};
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

/// First smaller like everything else, and then closer together and smaller still. Whoever reads a table compares its rows, and for
/// that it has to stand on one slide.
const WAYS: Ways = Ways {
    steps: look::STEPS_TO_FIT_A_TABLE,
    at: |steps| {
        let others = |step: &&i32| **step >= -look::STEPS_TO_FIT;
        let usual: Vec<i32> = steps.iter().take_while(others).copied().collect();
        let close = &steps[usual.len().saturating_sub(1)..];
        [in_form(&usual, Form::Usual), in_form(close, Form::Tight)].concat()
    },
};
/// A cell with 100 letters in one of six columns has about so many lines.
const MOST_LINES: usize = 12;
/// Lines break between words and are never quite full.
const NEVER_FULL: f32 = 1.1;

/// What the rows of one slide have in common at one setting.
struct Grid {
    widths: Vec<f32>,
    letters: Letters,
    around: f32,
    keeps_words: bool,
}

impl Board<'_> {
    pub(super) fn table(&self, slide: &Slide) -> Vec<Page> {
        let top = self.top(slide);
        // The columns are as wide on every slide that the table needs.
        let widths = |setting: Setting| {
            let taken = slide.taken.as_ref().filter(|it| it.text == Some(setting));
            let taken = taken.map(|it| it.widths.clone());
            let cells = slide.table.first().map_or(0, Vec::len);
            let taken = taken.filter(|it| it.len() == cells);
            taken.unwrap_or_else(|| self.widths(&slide.table, setting))
        };
        let set = |range: Range<usize>, setting: Setting, widths: Vec<f32>| {
            let rows = cut(&slide.table, range);
            let grid = self.grid(&rows, setting, widths);
            (self.rows(&rows, &grid), grid)
        };
        let fits = |range: Range<usize>, setting: Setting| {
            let (rows, grid) = set(range, setting, widths(setting));
            Fit::of(is_at_most(height(&rows), top.room.height), grid.keeps_words)
        };
        let parts = parts_of(slide, slide.table.len() - 1, &WAYS, fits);
        let page = |(nth, (range, setting)): (usize, (Range<usize>, Setting))| {
            let widths = widths(setting);
            let mut slide = part(slide, nth, setting);
            slide.table = cut(&slide.table, range.clone());
            if let Some(taken) = &mut slide.taken {
                taken.widths.clone_from(&widths);
            }
            let ((texts, room), (rows, grid)) = (top.of_page(nth), set(range, setting, widths));
            let height = height(&rows);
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

    /// Of the columns of a whole table: as they are drawn, unless others save a line.
    fn widths(&self, rows: &[Vec<String>], setting: Setting) -> Vec<f32> {
        let (letters, _) = letters(rows, setting.step);
        let words = self.needs(rows, |cell, face| {
            self.measure.width_for_words(cell, face, letters.size)
        });
        let lines = self.needs(rows, |cell, face| {
            self.measure.width_for_one_line(cell, face, letters.size)
        });
        let drawn = widths(&words);
        let Some(others) = widths_for_few_lines(&words, &lines) else {
            return drawn;
        };
        let height = |widths: &Vec<f32>| {
            let grid = self.grid(rows, setting, widths.clone());
            height(&self.rows(rows, &grid))
        };
        if is_at_most(height(&drawn), height(&others)) {
            drawn
        } else {
            others
        }
    }

    /// Of each column what its widest cell needs, with the room to the next column.
    fn needs(&self, rows: &[Vec<String>], of_cell: impl Fn(&str, Face) -> f32) -> Vec<f32> {
        let many = rows.first().map_or(0, Vec::len);
        let need = |column: usize| {
            let cells = rows.iter().zip(roles());
            let cells = cells.map(|(row, role)| of_cell(&row[column], role.face()));
            cells.fold(0.0, f32::max) + look::BESIDE_CELL
        };
        (0..many).map(need).collect()
    }

    fn grid(&self, rows: &[Vec<String>], setting: Setting, widths: Vec<f32>) -> Grid {
        let (letters, usual) = letters(rows, setting.step);
        let around = look::AROUND_CELL * letters.size / usual.size;
        let words = self.needs(rows, |cell, face| {
            self.measure.width_for_words(cell, face, letters.size)
        });
        let enough = |(need, width): (&f32, &f32)| *need <= width + 0.01;
        Grid {
            keeps_words: words.iter().zip(&widths).all(enough),
            widths,
            letters,
            around: if setting.form == Form::Tight {
                around * TIGHT
            } else {
                around
            },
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

/// At this step, and the usual ones.
fn letters(rows: &[Vec<String>], step: i32) -> (Letters, Letters) {
    let stands_higher = rows.iter().flatten().any(|cell| stands_higher(cell));
    let at = |step: i32| Role::Cell.letters(stands_higher, step).0;
    (at(step), at(0))
}

fn height(rows: &[Row]) -> f32 {
    rows.iter().map(|row| row.height).sum()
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

/// Each column as wide as it needs to be so that no cell has more than a few lines. Nothing if there is no such way. `words` is what
/// the longest word of a column needs, and `lines` what its longest text needs on one line.
fn widths_for_few_lines(words: &[f32], lines: &[f32]) -> Option<Vec<f32>> {
    (1..=MOST_LINES).find_map(|many| {
        let need = |(word, line): (&f32, &f32)| match many {
            1 => word.max(*line),
            many => word.max(line * NEVER_FULL / many as f32),
        };
        let needs: Vec<f32> = words.iter().zip(lines).map(need).collect();
        (needs.iter().sum::<f32>() <= layout::WIDTH).then(|| widths(&needs))
    })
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

    #[test]
    fn a_column_with_long_texts_gets_more_room_than_one_with_numbers() {
        let rounded = |words: &[f32], lines: &[f32]| -> Option<Vec<i32>> {
            let widths = widths_for_few_lines(words, lines)?;
            Some(widths.iter().map(|it| it.round() as i32).collect())
        };
        // All on one line, and the numbers share what is left.
        let found = rounded(&[60.0, 40.0, 40.0], &[300.0, 40.0, 40.0]);
        assert_eq!(found, Some(vec![300, 130, 130]));
        // On two lines, each of them a little longer than half of the text.
        let found = rounded(&[60.0, 60.0], &[800.0, 60.0]);
        assert_eq!(found, Some(vec![440, 120]));
        // The words alone need more than there is.
        assert_eq!(rounded(&[300.0, 300.0], &[300.0, 300.0]), None);
    }
}
