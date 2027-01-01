//! What stands on one slide, as plain content, and how much of it fits. There is no choice of a layout: whoever writes the file takes the
//! one that fits what is there.

use super::Taken;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::ops::RangeInclusive;

/// Letters of a title, of the line below it, of a point and of the text beside a number.
pub const LONGEST_LINE: usize = 200;
/// In one list, also in a column.
pub const MOST_POINTS: usize = 8;
pub const COLUMNS: RangeInclusive<usize> = 2..=3;
/// Letters of the one big number, which is as high as a third of the slide.
pub const LONGEST_NUMBER: usize = 20;
/// Of a table, with its head.
pub const MOST_ROWS: usize = 8;
/// In one row.
pub const MOST_CELLS: usize = 6;
pub const LONGEST_CELL: usize = 100;
pub const LONGEST_NOTES: usize = 3_000;

/// Written down it has the names that the AI uses, and only what is there.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slide {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// The line below the title.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub under: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<Column>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number: Option<Number>,
    /// Row by row. All of them have as many cells as the first one, which is the head.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table: Vec<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<Picture>,
    /// For whoever speaks. They can have several lines.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub notes: String,
    #[serde(skip_serializing_if = "Size::is_normal")]
    pub title_size: Size,
    /// Of everything else on it.
    #[serde(skip_serializing_if = "Size::is_normal")]
    pub text_size: Size,
    /// Only on a slide that came from a longer one. Whoever writes the file sets it, and the AI never does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taken: Option<Taken>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Column {
    pub title: String,
    pub points: Vec<String>,
}

/// One big number, and what it is about.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Number {
    pub value: String,
    pub about: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Picture {
    /// The one that was last made or opened in openctrl. Before anything is written, [`Presenter::newest_picture`] says which one that
    /// is.
    ///
    /// [`Presenter::newest_picture`]: super::Presenter::newest_picture
    Newest,
    /// The name under which the [`Presenter`](super::Presenter) has put one aside.
    Kept(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    Smaller,
    #[default]
    Normal,
    Larger,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Smaller, Size::Normal, Size::Larger];

    /// What the AI calls it.
    pub fn word(self) -> &'static str {
        match self {
            Size::Smaller => "smaller",
            Size::Normal => "normal",
            Size::Larger => "larger",
        }
    }

    /// How many times [`STEP`](super::look::STEP) larger, or smaller if it is below 0.
    pub fn steps(self) -> i32 {
        match self {
            Size::Smaller => -1,
            Size::Normal => 0,
            Size::Larger => 1,
        }
    }

    fn is_normal(&self) -> bool {
        *self == Size::Normal
    }
}

/// One thing on a slide that is given or becomes different. Empty means that it goes away.
#[derive(Clone, PartialEq)]
pub enum Field {
    Title(String),
    Under(String),
    Points(Vec<String>),
    Columns(Vec<Column>),
    Number(Option<Number>),
    Table(Vec<Vec<String>>),
    Picture(Option<Picture>),
    Notes(String),
    TitleSize(Size),
    TextSize(Size),
}

/// An error says for the AI what it can do instead.
type Fits = Result<(), String>;

impl Field {
    /// Whether it is small enough, whatever else is on the slide.
    pub fn fits(&self) -> Fits {
        match self {
            Field::Title(text) => is_short("the title", text, LONGEST_LINE),
            Field::Under(text) => is_short("the line below the title", text, LONGEST_LINE),
            Field::Points(points) => points_fit(points),
            Field::Columns(columns) => {
                let many = columns.len();
                if many > 0 && !COLUMNS.contains(&many) {
                    let (least, most) = COLUMNS.into_inner();
                    return Err(format!(
                        "a slide has {least} or {most} columns, and here it is {many}."
                    ));
                }
                columns.iter().try_for_each(|column| {
                    is_short("the title of a column", &column.title, LONGEST_LINE)?;
                    points_fit(&column.points)
                })
            }
            Field::Number(None) => Ok(()),
            Field::Number(Some(Number { value, about })) => {
                is_short("the big number", value, LONGEST_NUMBER)?;
                is_short("the text beside the number", about, LONGEST_LINE)
            }
            Field::Table(rows) => table_fits(rows),
            Field::Notes(text) => match letters(text) {
                many if many > LONGEST_NOTES => Err(format!(
                    "the notes have {many} letters, and at most {LONGEST_NOTES} fit. Make them shorter."
                )),
                _ => Ok(()),
            },
            Field::Picture(_) | Field::TitleSize(_) | Field::TextSize(_) => Ok(()),
        }
    }

    pub(super) fn texts(&mut self) -> Vec<&mut String> {
        match self {
            Field::Title(text) | Field::Under(text) | Field::Notes(text) => vec![text],
            Field::Points(points) => points.iter_mut().collect(),
            Field::Columns(columns) => columns.iter_mut().flat_map(Column::texts).collect(),
            Field::Number(number) => number.iter_mut().flat_map(Number::texts).collect(),
            Field::Table(rows) => rows.iter_mut().flatten().collect(),
            Field::Picture(_) | Field::TitleSize(_) | Field::TextSize(_) => Vec::new(),
        }
    }
}

impl Column {
    fn texts(&mut self) -> Vec<&mut String> {
        let Column { title, points } = self;
        [title].into_iter().chain(points).collect()
    }
}

impl Number {
    fn texts(&mut self) -> [&mut String; 2] {
        let Number { value, about } = self;
        [value, about]
    }
}

fn letters(text: &str) -> usize {
    text.chars().count()
}

fn is_short(what: &str, text: &str, most: usize) -> Fits {
    match letters(text) {
        many if many > most => Err(format!(
            "{what} has {many} letters, and at most {most} fit. Make it shorter. The notes have room for more."
        )),
        _ => Ok(()),
    }
}

fn points_fit(points: &[String]) -> Fits {
    let many = points.len();
    if many > MOST_POINTS {
        return Err(format!(
            "there are {many} points in one list, and at most {MOST_POINTS} fit. Put the others on another slide."
        ));
    }
    let mut numbered = (1..).zip(points);
    numbered
        .try_for_each(|(number, point)| is_short(&format!("point {number}"), point, LONGEST_LINE))
}

fn table_fits(rows: &[Vec<String>]) -> Fits {
    let Some(head) = rows.first() else {
        return Ok(());
    };
    let (many, cells) = (rows.len(), head.len());
    if cells == 0 {
        return Err("the table has no cell in its first row, which is the head.".into());
    }
    if many > MOST_ROWS || cells > MOST_CELLS {
        return Err(format!(
            "the table has {many} rows and {cells} columns, and at most {MOST_ROWS} rows and {MOST_CELLS} columns fit. Divide it \
             into several slides, each with the head."
        ));
    }
    if many == 1 {
        return Err("the table has only its head. Give it at least one more row.".into());
    }
    for (number, row) in (1..).zip(rows) {
        if row.len() != cells {
            return Err(format!(
                "row {number} of the table has {} cells, and the first one has {cells}. Give every row the same number, with an empty \
                 text where nothing belongs.",
                row.len()
            ));
        }
        let fits = |cell: &String| is_short("a cell of the table", cell, LONGEST_CELL);
        row.iter().try_for_each(fits)?;
    }
    Ok(())
}

impl Slide {
    /// With each of these in place of what was there.
    pub fn with(mut self, fields: impl IntoIterator<Item = Field>) -> Slide {
        for field in fields {
            let larger = match &field {
                Field::TitleSize(size) => size.steps() - self.title_size.steps(),
                Field::TextSize(size) => size.steps() - self.text_size.steps(),
                _ => 0,
            };
            if let Some(taken) = &mut self.taken {
                taken.changes(&field, larger);
            }
            match field {
                Field::Title(text) => self.title = text,
                Field::Under(text) => self.under = text,
                Field::Points(points) => self.points = points,
                Field::Columns(columns) => self.columns = columns,
                Field::Number(number) => self.number = number,
                Field::Table(rows) => self.table = rows,
                Field::Picture(picture) => self.picture = picture,
                Field::Notes(text) => self.notes = text,
                Field::TitleSize(size) => self.title_size = size,
                Field::TextSize(size) => self.text_size = size,
            }
        }
        self
    }

    /// Whether all of it can stand on one slide. What has no letters is not there, because nobody would see it.
    pub fn goes_together(&self) -> Fits {
        let says = |text: &String| !text.trim().is_empty();
        let in_column = |column: &Column| says(&column.title) || column.points.iter().any(says);
        let in_number = |it: &Number| says(&it.value) || says(&it.about);
        let has = [
            ("points", self.points.iter().any(says)),
            ("columns", self.columns.iter().any(in_column)),
            ("a big number", self.number.as_ref().is_some_and(in_number)),
            ("a table", self.table.iter().flatten().any(says)),
        ];
        let has: Vec<_> = has.iter().filter(|(_, is_there)| *is_there).collect();
        if let [(one, _), (other, _), ..] = has[..] {
            return Err(format!(
                "there would be {one} and {other}. Only one of points, columns, number and table has room, so put the other one on \
                 a slide of its own. An empty one takes away what is there."
            ));
        }
        let has_text = says(&self.title) || says(&self.under);
        match (&self.picture, has.first()) {
            (Some(_), Some((other, _))) if *other != "points" => Err(format!(
                "there would be a picture and {other}. A picture has room only beside a title and points, so give it a slide of its \
                 own."
            )),
            (None, None) if !has_text => {
                Err("there would be nothing to see on it. Give it at least a title.".into())
            }
            _ => Ok(()),
        }
    }

    /// Every text on it and in its notes.
    pub fn texts(&mut self) -> Vec<&mut String> {
        // Whoever adds a field hears of it here. A text that is forgotten would show a placeholder instead of what was hidden.
        let Slide {
            title,
            under,
            points,
            columns,
            number,
            table,
            picture: _,
            notes,
            title_size: _,
            text_size: _,
            taken: _,
        } = self;
        let mut texts = vec![title, under, notes];
        texts.extend(points);
        texts.extend(columns.iter_mut().flat_map(Column::texts));
        texts.extend(number.iter_mut().flat_map(Number::texts));
        texts.extend(table.iter_mut().flatten());
        texts
    }
}

/// Without what stands on it.
impl fmt::Debug for Slide {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Slide")
    }
}
