//! Pictures of the screen of a Windows computer for the person, in all its pixels. See [`crate::taking`].
//!
//! A window draws itself, so nothing that lies over it is in its picture. The screen is copied as it is, and there Windows can
//! leave out only the windows of openctrl. What one sees of any other window that must not be in the picture is painted over.

use super::desk::Desk;
use super::monitors::{Layer, area_of, around, parts, to_cover};
use super::names::{is_app_window, is_part_of_system, is_stand_in};
use super::picture::{self, Paper};
use super::pixels::Pixels;
use super::points::Area;
use super::system::{self, Programs, count_in_pixels};
use super::{dials, window};
use crate::screenshot::{self, Whose};
use crate::taking::layout::at_the_window;
use openctrl_core::screen::{Place, Signal, Trouble};
use openctrl_core::taking::{Camera, Display, Of, Shot, Shown, ShownWindow, Subject};
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::WindowsAndMessaging::{
    CURSOR_SHOWING, CURSORINFO, DI_NORMAL, DrawIconEx, GetCursorInfo, GetIconInfo, ICONINFO,
};

/// An app that hangs holds up whoever wants a picture of it.
const PATIENCE: Duration = Duration::from_secs(5);
/// Over windows that must not be in the picture. Blue, green, red: a grey that nobody takes for a window.
const COVER: [u8; 4] = [96, 96, 96, 255];

pub(crate) struct WindowsCamera;

impl Camera for WindowsCamera {
    fn shown(&mut self) -> Result<Shown, Trouble> {
        aside(|| {
            let displays = system::monitors().into_iter().map(|it| Display {
                place: it.place(),
                scale: it.scale.factor,
            });
            Ok(Shown {
                displays: displays.collect(),
                windows: windows(),
                around: Vec::new(), // the system draws the symbols of the apps itself
            })
        })
    }

    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble> {
        let subject = subject.clone();
        aside(move || match subject.of {
            Of::Window(number) => of_window(handle(number)?, subject.pointer),
            Of::Area(place) => of_screen(Some(place), &subject),
            Of::Screen => of_screen(None, &subject),
        })
    }

    fn now(&self) -> [i32; 6] {
        dials::now()
    }
}

impl Desk {
    /// Saves one of all displays, as Windows itself does it. Gives back the name of the folder.
    pub(super) fn screenshot(&mut self, whose: Whose, signal: &Signal) -> Result<String, Trouble> {
        let rules = self.rules.clone();
        let look = || self.look(false, true);
        let pictures = screenshot::of_screen(false, &rules, signal, &mut WindowsCamera, look)?;
        dials::save(&pictures, whose)
    }
}

fn failed() -> Trouble {
    Trouble::Failed("Windows did not give me a picture of this. Say it again.".into())
}

/// On a thread of its own that counts in pixels, because that must not change anything for whoever asks.
fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Trouble> + Send + 'static,
) -> Result<T, Trouble> {
    let (send, receive) = channel();
    thread::spawn(move || {
        count_in_pixels();
        // SAFETY: a success is paired with one `CoUninitialize` on the same thread.
        let ready = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = send.send(work()); // whoever asked may have given up
        if ready.is_ok() {
            // SAFETY: nothing of COM is left on this thread.
            unsafe { CoUninitialize() };
        }
    });
    receive
        .recv_timeout(PATIENCE)
        .map_err(|_| Trouble::NoAnswer)?
}

/// As [`system::in_front`] counts them.
pub(crate) fn number(window: HWND) -> u64 {
    window.0.addr() as u64
}

fn handle(number: u64) -> Result<HWND, Trouble> {
    let all = system::windows().into_iter();
    let mut same = all.filter(|it| self::number(*it) == number);
    same.next().ok_or(Trouble::Gone)
}

/// Those that one can see, from the front to the back, also the small ones that the task bar leaves out.
pub(crate) fn on_screen() -> impl Iterator<Item = (HWND, Area)> {
    laid_out().filter(|it| !system::is_cloaked(it.0))
}

/// The same with those that Windows shows nowhere at the moment, such as on another virtual desktop.
pub(crate) fn laid_out() -> impl Iterator<Item = (HWND, Area)> {
    let is_there = |it: &HWND| {
        system::is_visible(*it) && !system::is_minimized(*it) && !system::is_invisible(*it)
    };
    let windows = system::windows().into_iter().filter(is_there);
    windows.filter_map(|it| Some((it, system::seen(it).filter(|it| !it.is_empty())?)))
}

fn windows() -> Vec<ShownWindow> {
    let mut programs = Programs::default();
    let windows = on_screen().filter(|(it, _)| {
        !system::is_own(system::app_of(*it)) && !is_part_of_system(&system::class(*it))
    });
    let windows = windows.map(|(window, area)| ShownWindow {
        number: number(window),
        app: programs.of(window),
        title: system::title(window),
        place: system::scale(window).place(area),
        is_beside: !is_app_window(&system::traits(window)),
    });
    windows.collect()
}

/// The window, and over it what opened beside it. All of it, also where it hangs over the edge of a display.
fn of_window(window: HWND, pointer: bool) -> Result<Shot, Trouble> {
    if picture::wants_no_picture(window) {
        let why = "This app lets nobody take a picture of its window.";
        return Err(Trouble::Failed(why.into()));
    }
    let (main, seen) = picture::print(window).ok_or_else(|| match system::exists(window) {
        true => failed(),
        false => Trouble::Gone,
    })?;
    let as_place = |it: Area| Place {
        x: it.left as f32,
        y: it.top as f32,
        width: it.width() as f32,
        height: it.height() as f32,
    };
    let handles = window::popups(window);
    let popups = handles.iter().filter_map(|it| picture::print(*it));
    let popups: Vec<(Pixels, Area)> = popups.collect();
    let places: Vec<Place> = popups.iter().map(|(_, it)| as_place(*it)).collect();
    let beside = at_the_window(as_place(seen), &places).into_iter().rev();
    // From the back to the front, because that is how they are drawn.
    let all: Vec<&(Pixels, Area)> = beside.map(|it| &popups[it]).collect();
    let area = all.iter().map(|it| it.1).fold(seen, around);
    let mut pixels = empty(area).ok_or_else(failed)?;
    let mut filled = vec![seen];
    pixels.cover_with(&main, seen.left - area.left, seen.top - area.top);
    for (part, at) in all {
        pixels.cover_with(part, at.left - area.left, at.top - area.top);
        filled.push(*at);
    }
    if pixels.is_blank() {
        let why = "This app shows nothing in a picture of its window. Say \u{201c}take a picture of an area\u{201d} instead.";
        return Err(Trouble::Failed(why.into()));
    }
    if pointer {
        let is_ours = |it: HWND| it == system::root(window) || handles.contains(&it);
        pixels = with_pointer(pixels, area, |it| {
            area.holds(it) && system::at(it).is_some_and(is_ours)
        });
    }
    let scale = system::scale(window);
    let rgba = pixels.to_rgba(&inside(&filled, area));
    let size = size(area).ok_or_else(failed)?;
    Shot::of_one(size, rgba, scale.place(area), scale.factor).ok_or_else(failed)
}

/// Without a place, all displays.
fn of_screen(place: Option<Place>, subject: &Subject) -> Result<Shot, Trouble> {
    let monitors = system::monitors();
    let area = match place {
        Some(place) => area_of(place, &monitors),
        None => monitors.iter().map(|it| it.area).reduce(around),
    };
    let area = area.ok_or_else(failed)?;
    // A window can move while the picture is taken, so it is covered where it was and where it is.
    let mut hidden = covered(&subject.without);
    let mut pixels = picture::of_screen(area).ok_or_else(failed)?;
    hidden.extend(covered(&subject.without));
    for hidden in inside(&hidden, area) {
        pixels.paint(hidden, COVER);
    }
    if subject.pointer {
        pixels = with_pointer(pixels, area, |it| area.holds(it));
    }
    let shown: Vec<Area> = monitors.iter().map(|it| it.area).collect();
    let rgba = pixels.to_rgba(&inside(&shown, area));
    let size = size(area).ok_or_else(failed)?;
    Shot::of_several(size, rgba, parts(area, &monitors)).ok_or_else(failed)
}

/// Where one sees something of these windows, or of one of which nobody can say whose it is.
fn covered(without: &[u64]) -> Vec<Area> {
    // openctrl's own windows are not in the picture, so they cover nothing there.
    let windows = on_screen().filter(|(it, _)| !system::is_own(system::app_of(*it)));
    let layers: Vec<Layer> = windows
        .map(|(window, area)| Layer {
            area,
            is_hidden: without.contains(&number(window)) || is_stand_in(&system::class(window)),
            is_solid: is_app_window(&system::traits(window)) && system::is_solid(window),
            factor: system::scale(window).factor,
        })
        .collect();
    to_cover(&layers)
}

/// These parts of the screen in a picture of `area`, whose top left corner counts as 0, 0.
fn inside(parts: &[Area], area: Area) -> Vec<Area> {
    let moved = parts.iter().map(|it| Area {
        left: it.left.saturating_sub(area.left),
        top: it.top.saturating_sub(area.top),
        right: it.right.saturating_sub(area.left),
        bottom: it.bottom.saturating_sub(area.top),
    });
    moved.collect()
}

fn size(area: Area) -> Option<(u32, u32)> {
    let side = |it: i32| u32::try_from(it).ok();
    Some((side(area.width())?, side(area.height())?))
}

fn empty(area: Area) -> Option<Pixels> {
    let (width, height) = size(area)?;
    let (width, height) = (width as usize, height as usize);
    Pixels::new(
        width,
        height,
        vec![0; width.checked_mul(height)?.checked_mul(4)?],
    )
}

/// Draws the pointer in where it is, if that place counts. Without it, it is still a good picture.
fn with_pointer(pixels: Pixels, area: Area, counts: impl Fn((i32, i32)) -> bool) -> Pixels {
    let drawn = || {
        let mut pointer = CURSORINFO {
            cbSize: size_of::<CURSORINFO>() as u32,
            ..CURSORINFO::default()
        };
        // SAFETY: `pointer` is a valid place for the answer and says how large it is.
        unsafe { GetCursorInfo(&mut pointer) }.ok()?;
        let at = (pointer.ptScreenPos.x, pointer.ptScreenPos.y);
        if pointer.flags != CURSOR_SHOWING || !counts(at) {
            return None;
        }
        let mut shape = ICONINFO::default();
        // SAFETY: `shape` is a valid place for the answer. Both pictures in it are ours, and are given back once.
        unsafe {
            GetIconInfo(pointer.hCursor.into(), &mut shape).ok()?;
            let _ = DeleteObject(shape.hbmMask.into());
            let _ = DeleteObject(shape.hbmColor.into());
        }
        let hot = |it: u32| i32::try_from(it).unwrap_or(0);
        let (left, top) = (
            at.0 - area.left - hot(shape.xHotspot),
            at.1 - area.top - hot(shape.yHotspot),
        );
        let paper = Paper::of(&pixels)?;
        let icon = pointer.hCursor.into();
        // SAFETY: the paper is valid, and Windows draws nothing beside it. Sizes of 0 mean the size that the pointer has.
        unsafe { DrawIconEx(paper.context, left, top, icon, 0, 0, 0, None, DI_NORMAL) }.ok()?;
        paper.pixels()
    };
    drawn().unwrap_or(pixels)
}
