//! Finds what the person wants to record.

use super::between::Between;
use super::draw::{Measure, evened, place_of};
use crate::film::Trouble;
use crate::film::source::Subject;
use crate::microphone::prepare;
use crate::windows::monitors::{Monitor, area_of, around};
use crate::windows::points::{Area, Scale};
use crate::windows::system;
use crate::windows::taking::{WindowsCamera, number};
use openctrl_core::film::{Kind, Source, What};
use openctrl_core::screen::{self, Place, Running};
use openctrl_core::taking::{Camera, Of, ShownWindow, window_of};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::HWND;

/// An app that hangs could hold up whoever asks for its window.
const PATIENCE: Duration = Duration::from_secs(10);
const NO_ANSWER: &str = "Windows did not answer. Say it again.";
/// Pictures a second.
pub const RATE: u32 = 30;
/// A smaller area was a click and no area, in points.
const SMALLEST: f32 = 2.0;

/// On a thread of its own that counts in pixels, because that must not change anything for whoever asks.
pub fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    let (send, receive) = channel();
    thread::spawn(move || {
        system::count_in_pixels();
        prepare();
        let _ = send.send(work()); // whoever asked may have given up
    });
    let answer = receive.recv_timeout(PATIENCE);
    answer.unwrap_or_else(|_| Err(failed(NO_ANSWER)))
}

const IS_GONE: &str = "This window is not there any more. Open it, and say it again.";

fn failed(why: impl Into<String>) -> Trouble {
    Trouble::Failed(why.into())
}

/// Also says by which display everything in this recording is counted.
pub fn find(what: &What, between: &Between) -> Result<Subject, Trouble> {
    match what {
        What::Front => {
            let windows = shown()?;
            let front = system::front_window().map(number);
            // If openctrl itself is in front, the person means the one behind it.
            let found = windows.iter().find(|it| Some(it.number) == front);
            let found = found.or_else(|| windows.iter().find(|it| !it.is_beside));
            let found = found.ok_or_else(|| failed("There is no window that I could record."))?;
            of_window(found, between)
        }
        What::App(name) => {
            let windows = shown()?;
            of_window(window_of(name, &windows)?, between)
        }
        What::Window(number) => {
            let windows = shown()?;
            let window = windows.iter().find(|it| it.number == *number);
            of_window(window.ok_or_else(|| failed(IS_GONE))?, between)
        }
        What::Screen => {
            let monitors = system::monitors();
            let front = system::front_window().and_then(system::seen);
            let display = front.and_then(|it| largest(it, &monitors));
            of_display(display.or(monitors.first().copied()), between)
        }
        What::Display(number) => {
            let monitors = system::monitors();
            let display = number.checked_sub(1).and_then(|it| monitors.get(it));
            let Some(display) = display else {
                return Err(failed(match monitors.len() {
                    0 | 1 => "This computer has only one display.".into(),
                    count => format!("This computer has {count} displays."),
                }));
            };
            of_display(Some(*display), between)
        }
        What::Area(place) => of_area(*place, between),
        What::AreaByHand => Err(Trouble::ByHand),
        What::OnlySound => Err(Trouble::Nothing),
    }
}

/// From the front to the back, without openctrl's own.
fn shown() -> Result<Vec<ShownWindow>, Trouble> {
    let shown = WindowsCamera.shown();
    Ok(shown.map_err(|why| not_seen(&why))?.windows)
}

fn not_seen(why: &screen::Trouble) -> Trouble {
    match why {
        screen::Trouble::Gone => Trouble::Missing(Source::Screen),
        screen::Trouble::Locked => failed("The computer is locked. Unlock it and say it again."),
        screen::Trouble::OutOfReach(why) => Trouble::Refused(why.clone()),
        _ => failed(NO_ANSWER),
    }
}

pub fn handle(number: u64) -> HWND {
    HWND(std::ptr::with_exposed_provenance_mut(number as usize))
}

/// The display with the largest share of this.
fn largest(area: Area, monitors: &[Monitor]) -> Option<Monitor> {
    let share = |it: &Monitor| {
        let both = it.area.overlap(area)?;
        Some(i64::from(both.width()) * i64::from(both.height()))
    };
    let on = monitors.iter().filter_map(|it| Some((share(it)?, it)));
    on.max_by_key(|it| it.0).map(|it| *it.1)
}

fn of_window(window: &ShownWindow, between: &Between) -> Result<Subject, Trouble> {
    let handle = handle(window.number);
    let area = system::seen(handle).filter(|it| !it.is_empty());
    let area = area.ok_or(Trouble::Missing(Source::Screen))?;
    Ok(Subject {
        app: window.app.clone(),
        title: window.title.clone(),
        ..subject(Kind::Window, area, system::scale(handle), between, |_| {
            Of::Window(window.number)
        })
    })
}

fn of_display(display: Option<Monitor>, between: &Between) -> Result<Subject, Trouble> {
    let Monitor { area, scale } = display.ok_or(Trouble::Missing(Source::Screen))?;
    Ok(subject(Kind::Screen, area, scale, between, Of::Area))
}

fn of_area(place: Place, between: &Between) -> Result<Subject, Trouble> {
    let monitors = system::monitors();
    let is_area = place.width >= SMALLEST && place.height >= SMALLEST;
    let area = area_of(place, &monitors).filter(|_| is_area);
    let area = area.ok_or_else(|| failed("There is nothing to record in this area."))?;
    let screen = monitors.iter().map(|it| it.area).reduce(around);
    let area = evened(area, screen.unwrap_or(area));
    let display = largest(area, &monitors).ok_or(Trouble::Missing(Source::Screen))?;
    Ok(subject(Kind::Area, area, display.scale, between, Of::Area))
}

fn subject(
    kind: Kind,
    area: Area,
    scale: Scale,
    between: &Between,
    of: impl FnOnce(Place) -> Of,
) -> Subject {
    between.begin(scale, area);
    let (wide, high) = (area.width().unsigned_abs(), area.height().unsigned_abs());
    let measure = Measure::of(wide, high);
    Subject {
        of: of(scale.place(area)),
        kind,
        app: Running::default(),
        title: String::new(),
        place: place_of((area.left, area.top), measure.shows(wide, high), scale),
        width: measure.size.0,
        height: measure.size.1,
        rate: RATE,
    }
}
