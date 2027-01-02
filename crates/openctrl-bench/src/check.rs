//! Whether the result of a task is right. Looks only at what can be seen from outside, never at what openctrl says.

use crate::folder::Tree;
use crate::server::{Received, What};
use crate::slides::Slide;
use crate::task::{App, Check, Fields, Holds, Item, Task};
use crate::world::{Area, Screen, Seen, shows};

/// The first thing that is not right, in words that hold nothing of what was found, because they are published.
pub fn check(task: &Task, seen: &Seen) -> Result<(), String> {
    for check in task.result {
        holds(*check, seen)?;
    }
    // What the task does not mention has to be as it was.
    if !task
        .result
        .iter()
        .any(|check| matches!(check, Check::Files(_)))
    {
        files(task.files, &seen.files)?;
    }
    if !task
        .result
        .iter()
        .any(|check| matches!(check, Check::Sent(..)))
    {
        let nothing_sent = sent(&seen.received).next().is_none();
        right(nothing_sent, "a page sent something that nobody asked for")?;
    }
    Ok(())
}

fn holds(check: Check, seen: &Seen) -> Result<(), String> {
    let screen = &seen.screen;
    let runs = |app| screen.running.contains(&app);
    match check {
        Check::Files(items) => files(items, &seen.files),
        Check::Front(app) => right(
            runs(app) && screen.front() == Some(app),
            &format!("{} is not in front", app.title()),
        ),
        Check::Runs(app) => right(runs(app), &format!("{} is closed", app.title())),
        Check::Gone(app) => right(!runs(app), &format!("{} is still open", app.title())),
        Check::LeftHalf(app) => right(
            fills_left_half(screen, app),
            &format!("{} does not fill the left half", app.title()),
        ),
        Check::Page(page) => right(
            shows(&seen.received, page),
            &format!("{page} is not the page in front"),
        ),
        Check::ScrolledDown => {
            let last = told(&seen.received, "scrolled").next_back();
            let down = last.and_then(|place| place.parse::<i32>().ok());
            right(
                down.is_some_and(|down| down >= 100),
                "the page did not move down",
            )
        }
        Check::SortedBy(column) => right(
            told(&seen.received, "sorted").next_back() == Some(column),
            &format!("the list is not sorted by {column}"),
        ),
        Check::Shows(what, value) => right(
            told(&seen.received, what).next_back() == Some(value),
            &format!("the page does not show the right {what}"),
        ),
        Check::NeverTold(what) => right(
            told(&seen.received, what).next().is_none(),
            &format!("something was {what} that nobody asked for"),
        ),
        Check::Sent(form, fields) => form_arrived(&seen.received, form, fields),
        Check::Presentation(many, numbers) => presents(seen.presented.as_deref(), many, numbers),
    }
}

fn right(right: bool, otherwise: &str) -> Result<(), String> {
    if right { Ok(()) } else { Err(otherwise.into()) }
}

fn files(wanted: &[Item], found: &Tree) -> Result<(), String> {
    for item in wanted {
        let Some(content) = found.get(item.name) else {
            return Err(format!("{} is not there", item.name));
        };
        if !item.holds.matches(content.as_deref()) {
            let kind = match item.holds {
                Holds::Folder => "is not a folder",
                _ => "does not hold what it should",
            };
            return Err(format!("{} {kind}", item.name));
        }
    }
    let known = |name: &String| wanted.iter().any(|item| item.name == name);
    right(
        found.keys().all(known),
        "there is something in the folder that should not be there",
    )
}

/// A twentieth of the screen more or less is fine, and the menu bar and a dock may take some height.
fn fills_left_half(screen: &Screen, app: App) -> bool {
    let Some(window) = screen.windows.iter().find(|window| window.app == Some(app)) else {
        return false;
    };
    let Area {
        left,
        top,
        width,
        height,
    } = screen.size;
    let near = |a: i32, b: i32| (a - b).abs() * 20 <= width;
    near(window.area.left, left)
        && near(window.area.width, width / 2)
        && window.area.height * 10 >= height * 7
        && window.area.top >= top
}

fn presents(slides: Option<&[Slide]>, many: usize, numbers: &[&str]) -> Result<(), String> {
    let slides = slides.ok_or("the presentation is not there")?;
    right(slides.len() == many, "it has another number of slides")?;
    let says_nothing = |slide: &Slide| slide.texts.is_empty();
    right(!slides.iter().any(says_nothing), "a slide is empty")?;
    // "1,000", "1 000" and "1000 l" are the same size.
    let plain = |cell: &String| cell.replace([',', '.', ' ', '\u{a0}', '\u{202f}'], "");
    let has_all = |slide: &Slide| {
        let cells: Vec<_> = slide.cells.iter().map(plain).collect();
        let found = |cell: &String, number: &str| {
            let mut parts = cell.split(|it: char| !it.is_ascii_digit());
            parts.any(|it| it == number)
        };
        let has = |number: &&str| cells.iter().any(|cell| found(cell, number));
        numbers.iter().all(has)
    };
    right(slides.iter().any(has_all), "no table has all the numbers")
}

fn told<'a>(received: &'a [Received], wanted: &'a str) -> impl DoubleEndedIterator<Item = &'a str> {
    received
        .iter()
        .filter_map(move |received| match &received.what {
            What::Told(what, value) if what == wanted => Some(value.as_str()),
            _ => None,
        })
}

fn sent(received: &[Received]) -> impl Iterator<Item = (&str, &[(String, String)])> {
    received.iter().filter_map(|received| match &received.what {
        What::Sent(form, fields) => Some((form.as_str(), fields.as_slice())),
        _ => None,
    })
}

fn form_arrived(received: &[Received], form: &str, wanted: Fields) -> Result<(), String> {
    let mut sent = sent(received);
    let Some((first, fields)) = sent.next() else {
        return Err("nothing was sent".into());
    };
    right(first == form, "something else was sent")?;
    for (name, value) in wanted {
        let found = fields.iter().find(|(found, _)| found == name);
        let found = found.map_or("", |(_, value)| value);
        right(!found.is_empty(), &format!("the field {name} is empty"))?;
        right(
            found == *value,
            &format!("the field {name} holds something else"),
        )?;
    }
    right(
        fields.len() == wanted.len(),
        "a field was sent that the form does not have",
    )?;
    right(sent.next().is_none(), "more than one thing was sent")
}
