//! Tables. What stands below a heading such as "Password" is private in every row, and only the first row has that word near it.

use super::find::{Found, Kind};
use super::labels::{Label, label, words};
use super::link::has;
use super::reader::Reader;
use super::words::NO_PASSWORDS;
use std::collections::HashMap;
use std::ops::Range;

/// What a heading says about everything below it. Nothing if it is no heading for something private: "Password strength" is not.
pub fn heading(text: &str) -> Option<Label> {
    const LITTLE: &str = "no nos number numbers num nr value required optional";
    const LONGEST: usize = 60;
    let text = text.trim().trim_end_matches([':', '*', ' ']);
    if text.is_empty() || text.len() > LONGEST || text.contains(['\n', ':', '=']) {
        return None;
    }
    let one = |text: &str| {
        let r = Reader::new(text);
        let all = words(r);
        let found = (0..all.len().min(4)).find_map(|at| {
            let (label, count) = label(r, &all[at..])?;
            Some((label, at + count))
        });
        let (label, end) = found?;
        let mut rest = all[end..].iter();
        let is_it = rest.all(|word| has(LITTLE, &text[word.clone()]));
        (is_it && is_private(label)).then_some(label)
    };
    // "Passwords"
    one(text).or_else(|| one(text.strip_suffix(['s', 'S'])?))
}

fn is_private(label: Label) -> bool {
    match label {
        Label::Password
        | Label::Pass
        | Label::Phrase
        | Label::Secret
        | Label::Code { sure: true }
        | Label::Codes
        | Label::Pin
        | Label::CardCheck
        | Label::Number(..)
        | Label::Mixed(..)
        | Label::Iban
        | Label::Aadhaar
        | Label::Social
        | Label::Pan
        | Label::Ifsc
        | Label::Upi => true,
        Label::Code { sure: false }
        | Label::Named
        | Label::Authorization
        | Label::Bearer
        | Label::PinCode
        | Label::Harmless => false,
    }
}

/// What the text of a cell is, below a heading like this. "None", "not set" and dots are nothing private.
pub fn kind(label: Label, cell: &str) -> Option<Kind> {
    let cell = cell.trim();
    let digits = cell.bytes().filter(u8::is_ascii_digit).count();
    let signs = cell.chars().filter(|it| it.is_alphanumeric()).count();
    let says_nothing = |word: &str| has(NO_PASSWORDS, word.trim_matches(['.', '?', '!', ',']));
    let is_said = signs > 2 && !cell.split_whitespace().all(says_nothing);
    let (kind, is_one) = match label {
        Label::Password | Label::Pass | Label::Phrase => (Kind::Password, is_said),
        Label::Secret => (Kind::Key, is_said && signs > 5),
        Label::Code { .. } | Label::Codes | Label::Pin | Label::CardCheck => {
            (Kind::Code, digits > 2 && signs < 25)
        }
        Label::Number(kind, least, most) => (kind, (least..=most).contains(&digits)),
        Label::Mixed(least, most) => (Kind::Id, (least..=most).contains(&signs) && digits > 3),
        Label::Aadhaar => (Kind::Id, (12..=16).contains(&digits)),
        Label::Social => (Kind::Id, digits == 9),
        Label::Pan => (Kind::Id, signs == 10 && digits > 3),
        Label::Iban => (Kind::Account, (15..=34).contains(&signs) && digits > 3),
        Label::Ifsc => (Kind::Account, signs == 11 && digits > 3),
        Label::Upi => (Kind::Account, cell.contains('@')),
        _ => return None,
    };
    is_one.then_some(kind)
}

/// The column of "C2: hunter2" in a sheet, and what is in it.
fn in_sheet(cell: &str) -> Option<(&str, &str)> {
    let (place, value) = cell.split_once(": ")?;
    let letters = place.trim_end_matches(|it: char| it.is_ascii_digit());
    let is_place = (1..=3).contains(&letters.len())
        && letters.bytes().all(|it| it.is_ascii_uppercase())
        && letters.len() < place.len();
    is_place.then_some((letters, value))
}

/// What parts the cells of a line. The last two only in a file that programs exchange: "name,url,username,password".
#[derive(Clone, Copy, PartialEq)]
enum Between {
    Bar,
    Tab,
    Semicolon,
    Comma,
}

impl Between {
    fn cells(self, line: &str) -> Vec<Range<usize>> {
        let sign = match self {
            Between::Bar => " | ",
            Between::Tab => "\t",
            Between::Semicolon => ";",
            Between::Comma => ",",
        };
        let is_quoted = matches!(self, Between::Semicolon | Between::Comma);
        let mut cells = Vec::new();
        let (mut start, mut seen) = (0, 0);
        // Quotes hold a cell together that has the sign in it.
        let mut is_open = false;
        for (at, _) in line.match_indices(sign) {
            is_open ^= is_quoted && line[seen..at].matches('"').count() % 2 == 1;
            seen = at;
            if !is_open {
                cells.push(start..at);
                start = at + sign.len();
            }
        }
        cells.push(start..line.len());
        cells
    }

    /// Whether this can be the first line of such a file. A sentence has commas too, but spaces behind them.
    fn begins(self, line: &str) -> bool {
        const LONGEST: usize = 40;
        let cells = self.cells(line);
        let is_heading = |cell: &Range<usize>| {
            let cell = &line[cell.clone()];
            !cell.is_empty() && cell.len() <= LONGEST && !cell.starts_with(' ')
        };
        cells.len() > 1 && cells.iter().all(is_heading)
    }
}

/// The columns of a table with something private in them.
struct Columns {
    between: Option<Between>,
    /// By number or, in a sheet, by letters.
    labels: HashMap<String, Label>,
    /// So many lines without cells came since.
    gap: usize,
}

impl Columns {
    /// The cells of a line. Nothing if it is no row of a table.
    fn cells(&self, line: &str) -> Option<(Option<Between>, Vec<Range<usize>>)> {
        let between = if line.contains(" | ") {
            Between::Bar
        } else if in_sheet(line).is_some() {
            let whole = 0..line.len();
            return Some((None, vec![whole]));
        } else if line.contains('\t') {
            Between::Tab
        } else {
            let mut signs = [Between::Semicolon, Between::Comma].into_iter();
            signs.find(|it| {
                self.between == Some(*it) && it.cells(line).len() > 1 || it.begins(line)
            })?
        };
        Some((Some(between), between.cells(line)))
    }
}

/// Every private cell in a text whose lines are the rows of a table.
pub fn find(text: &str) -> Vec<Found> {
    /// More lines than these without cells end a table. Below its headings there can be an empty one.
    const LONGEST_GAP: usize = 2;
    let mut found = Vec::new();
    let mut columns = Columns {
        between: None,
        labels: HashMap::new(),
        gap: 0,
    };
    let mut next = 0;
    for line in text.split('\n') {
        let whole = next..next + line.len();
        next = whole.end + 1;
        // Lines that were read have a mark in front, and some tables have bars around them.
        let line = line.trim_start_matches("| ");
        let from = whole.end - line.len();
        let line = line.trim_end().trim_end_matches(" |");
        let Some((between, cells)) = columns.cells(line) else {
            columns.gap += 1;
            if columns.gap > LONGEST_GAP {
                columns.labels.clear();
                columns.between = None;
            }
            continue;
        };
        if columns.between != between {
            columns.labels.clear();
        }
        (columns.between, columns.gap) = (between, 0);
        let mut beside = None;
        for (index, cell) in cells.iter().enumerate() {
            let (column, value) = match in_sheet(&line[cell.clone()]) {
                Some((letters, value)) => (letters.to_owned(), value),
                None => (index.to_string(), &line[cell.clone()]),
            };
            let end = value.trim_end_matches([' ', '"']);
            let start = from + cell.end - value.len();
            let value = end.trim_start_matches([' ', '"']);
            let start = start + end.len() - value.len();
            let label = heading(value);
            if let Some(label) = label {
                columns.labels.insert(column, label);
            } else {
                let above = columns.labels.get(&column).copied();
                // "Password | hunter2" has its headings on the left.
                let left = beside.filter(|_| cells.len() == 2);
                let is_it = |label: Label| kind(label, value);
                if let Some(kind) = left.and_then(is_it).or_else(|| above.and_then(is_it)) {
                    let place = start..start + value.len();
                    found.push(Found { place, kind });
                }
            }
            beside = label;
        }
    }
    found
}
