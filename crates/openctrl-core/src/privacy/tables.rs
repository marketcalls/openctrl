//! Tables. What stands below a heading such as "Password" is private in every row, and only the first row has that word near it.

use super::find::{Found, Kind};
use super::labels::{Label, label, words};
use super::link::has;
use super::reader::Reader;
use super::words::NO_PASSWORDS;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;

const LONGEST: usize = 60;
/// More headings than these beside one tell nothing new.
const MOST_BESIDE: usize = 40;

/// What a heading says about everything below it. Nothing if it is no heading for something private: "Password strength" is not.
pub fn heading(text: &str) -> Option<Label> {
    const LITTLE: &str = "no nos number numbers num nr value required optional";
    /// "Forgot password" and "change PIN" are pages and buttons.
    const DOES: &str =
        "forgot forgotten reset change create set enter choose update confirm show recover lost";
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
        if all[..end].iter().any(|word| has(DOES, &text[word.clone()])) {
            return None;
        }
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

/// What a heading says together with the ones beside it.
#[derive(Clone, Copy)]
pub struct Column {
    label: Label,
    /// Only a mix of letters and digits or a very long word is private.
    is_mixed: bool,
    /// Six digits are a postal code or the number of a stock.
    six_are_harmless: bool,
}

impl Column {
    /// `beside`: "Pass" beside "Fail" counts pupils, and "PIN" beside "City" is a postal code.
    pub fn new<'a>(text: &str, beside: impl FnOnce() -> Vec<&'a str>) -> Option<Column> {
        const RESULTS: &str =
            "fail failed fails appeared total absent passed marks grade score percentage subject";
        const LOGINS: &str = "user username login name email mail site website url account network wifi ssid app service server \
                              host portal router id";
        const PLACES: &str =
            "city state address district area town village locality post taluk street country";
        const STOCKS: &str = "scrip isin symbol issuer";
        let label = heading(text)?;
        let words = |text: &str| -> Vec<String> {
            let all = text.split(|it: char| !it.is_alphanumeric());
            let all = all.filter(|word| !word.is_empty());
            all.map(str::to_lowercase).collect()
        };
        let own = words(text);
        let says = |word: &str| own.iter().any(|it| it.trim_end_matches('s') == word);
        let mut column = Column {
            label,
            is_mixed: false,
            six_are_harmless: false,
        };
        let is_pass = label == Label::Pass && own.iter().any(|it| it == "pass");
        let is_pin = label == Label::Pin && says("pin") && !has("upi atm card", &own[0]);
        let is_code = label == Label::CardCheck && says("security");
        if label == Label::Secret && says("token") {
            column.is_mixed = true;
        }
        if !is_pass && !is_pin && !is_code {
            return Some(column);
        }
        let beside: Vec<_> = beside().into_iter().map(str::trim).collect();
        let beside = beside.iter().filter(|text| text.len() <= LONGEST);
        let beside: Vec<_> = beside.map(|text| words(text)).collect();
        let is_beside = |list: &str| beside.iter().flatten().any(|word| has(list, word));
        if is_pass {
            if is_beside(RESULTS) {
                return None;
            }
            column.is_mixed = !is_beside(LOGINS);
        }
        let is_security =
            |it: &Vec<String>| it[..] == ["security", "name"] || it[..] == ["security", "id"];
        // Not below "Door PIN"
        let is_alone = || {
            own.iter()
                .all(|it| has("pin no number postal post area", it))
        };
        column.six_are_harmless = is_pin && is_alone() && is_beside(PLACES)
            || is_code && (is_beside(STOCKS) || beside.iter().any(is_security));
        Some(column)
    }

    /// What the text of a cell is, below this heading.
    pub fn kind(self, cell: &str) -> Option<Kind> {
        let cell = cell.trim();
        let signs = cell.chars().filter(|it| it.is_alphanumeric()).count();
        let has_digits = cell.contains(|it: char| it.is_ascii_digit());
        let is_mix = has_digits && cell.contains(char::is_alphabetic)
            || signs >= 16 && !cell.contains(char::is_whitespace);
        let is_six = cell.len() == 6 && cell.bytes().all(|it| it.is_ascii_digit());
        if self.is_mixed && !is_mix || self.six_are_harmless && is_six {
            return None;
        }
        kind(self.label, cell)
    }
}

/// What the text of a cell is, below a heading like this. "None", "not set" and dots are nothing private.
fn kind(label: Label, cell: &str) -> Option<Kind> {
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

/// The column and the row of "C2: hunter2" in a sheet, and what is in it.
fn in_sheet(cell: &str) -> Option<(&str, &str, &str)> {
    let (place, value) = cell.split_once(": ")?;
    let letters = place.trim_end_matches(|it: char| it.is_ascii_digit());
    let is_place = (1..=3).contains(&letters.len())
        && letters.bytes().all(|it| it.is_ascii_uppercase())
        && letters.len() < place.len();
    is_place.then_some((letters, &place[letters.len()..], value))
}

/// The others in each row of a sheet. In the list of controls every cell is a line of its own.
fn rows_of_sheet<'a>(lines: &[&'a str]) -> HashMap<&'a str, Vec<&'a str>> {
    let mut rows: HashMap<_, Vec<_>> = HashMap::new();
    let cells = lines
        .iter()
        .flat_map(|line| line.trim_start_matches("| ").split(" | "));
    for (_, row, value) in cells.filter_map(in_sheet) {
        let row = rows.entry(row).or_default();
        if row.len() < MOST_BESIDE {
            row.push(value);
        }
    }
    rows
}

/// "Name | Ravi", "PIN | 560001", "City | Pune": what stands on the left in the lines around this one.
fn on_the_left<'a>(lines: &[&'a str], line: usize) -> Vec<&'a str> {
    const AROUND: usize = 6;
    let near = &lines[line.saturating_sub(AROUND)..lines.len().min(line + AROUND + 1)];
    let first = |line: &&'a str| {
        let line = line.trim_start_matches("| ");
        let (first, _) = line.split_once(" | ").or_else(|| line.split_once('\t'))?;
        Some(first)
    };
    near.iter().filter_map(first).collect()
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
    labels: HashMap<String, Column>,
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

/// Every private cell in a text whose lines are the rows of a table. `titles`: the numbers of the lines that are titles of
/// windows and pages, in order. "Password | Example" is no row.
pub fn find(text: &str, titles: &[usize]) -> Vec<Found> {
    /// More lines than these without cells end a table. Below its headings there can be an empty one.
    const LONGEST_GAP: usize = 2;
    let mut found = Vec::new();
    let mut columns = Columns {
        between: None,
        labels: HashMap::new(),
        gap: 0,
    };
    let mut next = 0;
    let lines: Vec<_> = text.split('\n').collect();
    let rows = OnceCell::new();
    for (number, line) in lines.iter().enumerate() {
        let whole = next..next + line.len();
        next = whole.end + 1;
        // Lines that were read have a mark in front, and some tables have bars around them.
        let line = line.trim_start_matches("| ");
        let from = whole.end - line.len();
        let line = line.trim_end().trim_end_matches(" |");
        let is_title = titles.binary_search(&number).is_ok();
        let Some((between, cells)) = columns.cells(line).filter(|_| !is_title) else {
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
        let mut left_of_it = None;
        for (index, cell) in cells.iter().enumerate() {
            let (column, row, value) = match in_sheet(&line[cell.clone()]) {
                Some((letters, row, value)) => (letters.to_owned(), Some(row), value),
                None => (index.to_string(), None, &line[cell.clone()]),
            };
            let end = value.trim_end_matches([' ', '"']);
            let start = from + cell.end - value.len();
            let value = end.trim_start_matches([' ', '"']);
            let start = start + end.len() - value.len();
            let beside = || match row {
                Some(row) => {
                    let rows = rows.get_or_init(|| rows_of_sheet(&lines));
                    rows.get(row).cloned().unwrap_or_default()
                }
                None => {
                    let others = cells.iter().enumerate().filter(|(at, _)| *at != index);
                    let others = others.take(MOST_BESIDE);
                    let mut others: Vec<_> = others.map(|(_, it)| &line[it.clone()]).collect();
                    if index == 0 && cells.len() == 2 {
                        others.extend(on_the_left(&lines, number));
                    }
                    others
                }
            };
            let label = Column::new(value, beside);
            if let Some(label) = label {
                columns.labels.insert(column, label);
            } else {
                let above = columns.labels.get(&column).copied();
                // "Password | hunter2" has its headings on the left.
                let left = left_of_it.filter(|_| cells.len() == 2);
                let is_it = |label: Column| label.kind(value);
                if let Some(kind) = left.and_then(is_it).or_else(|| above.and_then(is_it)) {
                    let place = start..start + value.len();
                    found.push(Found { place, kind });
                }
            }
            left_of_it = label;
        }
    }
    found
}
