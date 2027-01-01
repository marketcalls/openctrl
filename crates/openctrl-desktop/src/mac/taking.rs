//! Pictures of the screen of a Mac for the person, in all its pixels. See [`crate::taking`].
//!
//! The system draws them without the windows that must not be in them, so what is behind those is in the picture, and nothing of
//! them is, not even for a moment.

use super::page::overlap;
use super::picture::frame;
use super::system::{self, Listed};
use super::{Mac, arrange, dials};
use crate::permissions::{Permission, granted};
use crate::screenshot::{self, Whose};
use crate::taking::layout::{Spot, around, at_the_window, layout, make_straight, spot};
use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo, kCGColorSpaceSRGB,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCScreenshotManager, SCShareableContent, SCStreamConfiguration, SCWindow,
};
use openctrl_core::screen::{Desktop, Place, Running, Signal, Trouble};
use openctrl_core::taking::{Camera, Display, Of, Shot, Shown, ShownWindow, Subject};
use std::collections::HashMap;
use std::process;
use std::ptr::NonNull;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// For all parts of one picture together.
const PATIENCE: Duration = Duration::from_secs(5);
/// The Dock, the menu bar and the symbols in it. They belong to the screen and are no windows.
const DOCK: i64 = 20;
const BARS: [i64; 2] = [24, 25];

pub(crate) struct MacCamera;

impl Camera for MacCamera {
    fn shown(&mut self) -> Result<Shown, Trouble> {
        may_look()?;
        let mut titles = system::titles();
        let mut apps: HashMap<u32, Running> = HashMap::new();
        let windows = system::windows().into_iter();
        let windows = windows.filter(|it| it.pid != process::id()).map(|it| {
            let title = titles.remove(&it.number);
            (it, title.unwrap_or_default())
        });
        let app = |pid| {
            let app = apps.entry(pid);
            app.or_insert_with_key(|pid| system::running(*pid)).clone()
        };
        Ok(Shown {
            displays: displays()?,
            ..shown(windows, app)
        })
    }

    fn shoot(&mut self, subject: &Subject) -> Result<Shot, Trouble> {
        may_look()?;
        let displays = displays()?;
        let plan = match subject.of {
            Of::Window(number) => of_window(number, &system::windows(), &displays)?,
            Of::Area(place) => of_screen(place, &displays, &subject.without)?,
            Of::Screen => {
                let all = displays.iter().map(|it| it.place).reduce(around);
                of_screen(all.ok_or_else(failed)?, &displays, &subject.without)?
            }
        };
        let images = images(&plan.orders, subject.pointer)?;
        let rgba = drawn(plan.size, &images).ok_or_else(failed)?;
        Shot::of_one(plan.size, rgba, plan.place, plan.scale).ok_or_else(failed)
    }

    fn now(&self) -> [i32; 6] {
        dials::now()
    }
}

/// What the system lists, with the titles, for the rules of the core.
pub(crate) fn shown(
    windows: impl IntoIterator<Item = (Listed, String)>,
    mut app: impl FnMut(u32) -> Running,
) -> Shown {
    let mut shown = Shown::default();
    for (window, title) in windows {
        let all = match is_of_an_app(window.layer) {
            true => &mut shown.windows,
            false => &mut shown.around,
        };
        all.push(ShownWindow {
            number: window.number.into(),
            app: app(window.pid),
            title,
            place: window.place,
            is_beside: window.layer != 0 || !dials::is_large(&window),
        });
    }
    shown
}

impl Mac {
    /// Saves one of each display, as the system itself does it. Gives back the name of the folder.
    pub(super) fn screenshot(&mut self, whose: Whose, signal: &Signal) -> Result<String, Trouble> {
        dials::save(&self.pictures_of_screen(&mut MacCamera, signal)?, whose)
    }

    pub(super) fn pictures_of_screen(
        &mut self,
        camera: &mut dyn Camera,
        signal: &Signal,
    ) -> Result<Vec<Vec<u8>>, Trouble> {
        let rules = self.rules.clone();
        screenshot::of_screen(true, &rules, signal, camera, || self.look(false))
    }
}

fn may_look() -> Result<(), Trouble> {
    match granted(Permission::RecordScreen) {
        true => Ok(()),
        false => Err(Trouble::NotPermitted("Screen Recording".into())),
    }
}

/// Those that are on. Of one that sleeps there is no picture.
fn displays() -> Result<Vec<Display>, Trouble> {
    let displays = arrange::displays_with_scale();
    match displays.is_empty() {
        true => Err(Trouble::Failed(
            "The display is off. Turn it on, and say it again.".into(),
        )),
        false => Ok(displays),
    }
}

fn failed() -> Trouble {
    Trouble::Failed("macOS did not give me a picture of this. Say it again.".into())
}

/// Below the windows are the desktop and its files, and above them what belongs to the system.
fn is_of_an_app(layer: i64) -> bool {
    layer >= 0 && layer != DOCK && !BARS.contains(&layer)
}

/// How one picture is put together.
#[derive(Debug, PartialEq)]
struct Plan {
    place: Place,
    scale: f32,
    size: (u32, u32),
    /// From the back to the front.
    orders: Vec<Order>,
}

/// One picture that the system is asked for, and where it goes.
#[derive(Clone, Debug, PartialEq)]
struct Order {
    of: Source,
    spot: Spot,
}

#[derive(Clone, Debug, PartialEq)]
enum Source {
    Window(u32),
    /// What a display shows at this place, without these windows.
    Display(Place, Vec<u64>),
}

/// The window, and over it what opened beside it. All of it, also where it hangs over the edge of a display.
fn of_window(number: u64, listed: &[Listed], displays: &[Display]) -> Result<Plan, Trouble> {
    let is_it = |it: &Listed| u64::from(it.number) == number;
    let at = listed.iter().position(is_it).ok_or(Trouble::Gone)?;
    let window = &listed[at];
    let is_beside = |it: &&Listed| it.pid == window.pid && it.layer != 0 && is_of_an_app(it.layer);
    let above: Vec<&Listed> = listed[..at].iter().filter(is_beside).collect();
    let places: Vec<Place> = above.iter().map(|it| it.place).collect();
    let beside = at_the_window(window.place, &places).into_iter().rev();
    let all: Vec<&Listed> = std::iter::once(window)
        .chain(beside.map(|it| above[it]))
        .collect();
    let place = all.iter().map(|it| it.place).fold(window.place, around);
    let shown = |it: &Display| {
        let shown = overlap(it.place, window.place);
        shown.map_or(0.0, |it| it.width * it.height)
    };
    // Backwards, because of equals the last one counts: the main display for a window that is on none.
    let displays = displays.iter().rev();
    let display = displays.max_by(|a, b| shown(a).total_cmp(&shown(b)));
    let scale = display.ok_or_else(failed)?.scale;
    let whole = spot(place, place, scale).ok_or_else(failed)?;
    let orders = all.iter().filter_map(|it| {
        Some(Order {
            of: Source::Window(it.number),
            spot: spot(it.place, place, scale)?,
        })
    });
    Ok(Plan {
        place,
        scale,
        size: (whole.width, whole.height),
        orders: orders.collect(),
    })
}

fn of_screen(place: Place, displays: &[Display], without: &[u64]) -> Result<Plan, Trouble> {
    let layout = layout(place, displays).ok_or_else(failed)?;
    let orders = layout.shares.iter().map(|it| Order {
        of: Source::Display(it.place, without.to_vec()),
        spot: it.spot,
    });
    Ok(Plan {
        orders: orders.collect(),
        place: layout.place,
        scale: layout.scale,
        size: (layout.width, layout.height),
    })
}

struct Image(CFRetained<CGImage>);

// SAFETY: nobody can change an image after it was made, and the system counts its owners on every thread.
unsafe impl Send for Image {}

type Answer = (usize, Result<Image, Trouble>);

/// Asks for all at the same time. Gives them back in the order in which they were asked for.
fn images(orders: &[Order], pointer: bool) -> Result<Vec<(Spot, Image)>, Trouble> {
    let (send, receive) = channel::<Answer>();
    let wanted = orders.to_vec();
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        let content = unsafe { content.as_ref() };
        for (index, order) in wanted.iter().enumerate() {
            let Some(content) = content else {
                let _ = send.send((index, Err(failed()))); // whoever asked may have given up
                continue;
            };
            match filter(content, &order.of) {
                Some((filter, part)) => {
                    let wishes = wishes(order.spot, part, pointer);
                    photograph(index, &filter, &wishes, send.clone());
                }
                None => {
                    let _ = send.send((index, Err(Trouble::Gone)));
                }
            }
        }
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread. Also with what lies on the desktop, because
    // one can only leave out what is in the list.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, true, &found,
        );
    }
    // The block holds a sender too. Without this one, a failure would only be noticed at the limit.
    drop(found);
    let until = Instant::now() + PATIENCE;
    let mut images: Vec<Option<Image>> = orders.iter().map(|_| None).collect();
    for _ in orders {
        let left = until.saturating_duration_since(Instant::now());
        let (index, image) = receive.recv_timeout(left).map_err(|_| failed())?;
        images[index] = match (image, &orders[index].of) {
            (Ok(image), _) => Some(image),
            // A menu closes at any time. The window under it is still there.
            (Err(_), Source::Window(_)) if index > 0 => None,
            (Err(trouble), _) => return Err(trouble),
        };
    }
    let images = orders.iter().zip(images);
    Ok(images
        .filter_map(|(it, image)| Some((it.spot, image?)))
        .collect())
}

/// What the system is to draw, and for a display also which part of it. Nothing if it is not there any more.
fn filter(
    content: &SCShareableContent,
    of: &Source,
) -> Option<(Retained<SCContentFilter>, Option<CGRect>)> {
    // SAFETY: only reads a list of the content.
    let windows = unsafe { content.windows() };
    // SAFETY: only reads a number.
    let number = |it: &SCWindow| unsafe { it.windowID() };
    match of {
        Source::Window(wanted) => {
            let window = windows.iter().find(|it| number(it) == *wanted)?;
            // SAFETY: the window is a valid object.
            let filter = unsafe {
                SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window)
            };
            Some((filter, None))
        }
        Source::Display(place, without) => {
            // SAFETY: only reads a list of the content.
            let displays = unsafe { content.displays() };
            let holds = |whole: Place| overlap(whole, *place) == Some(*place);
            let display = displays.iter().find(|it| holds(frame(it)))?;
            let whole = frame(&display);
            let is_own = |it: &SCWindow| {
                // SAFETY: only reads the app of a window and a number.
                let pid = unsafe { it.owningApplication().map(|it| it.processID()) };
                pid.is_some_and(|it| it.cast_unsigned() == process::id())
            };
            let hidden = windows
                .iter()
                .filter(|it| is_own(it) || without.contains(&number(it).into()));
            let hidden: Vec<_> = hidden.collect();
            // SAFETY: all objects are valid.
            let filter = unsafe {
                SCContentFilter::initWithDisplay_excludingWindows(
                    SCContentFilter::alloc(),
                    &display,
                    &NSArray::from_retained_slice(&hidden),
                )
            };
            let part = CGRect::new(
                CGPoint::new(f64::from(place.x - whole.x), f64::from(place.y - whole.y)),
                CGSize::new(f64::from(place.width), f64::from(place.height)),
            );
            Some((filter, Some(part)))
        }
    }
}

fn wishes(spot: Spot, part: Option<CGRect>, pointer: bool) -> Retained<SCStreamConfiguration> {
    // SAFETY: only sets numbers of a new object.
    unsafe {
        let wishes = SCStreamConfiguration::new();
        wishes.setWidth(spot.width as usize);
        wishes.setHeight(spot.height as usize);
        // Otherwise a display with fewer pixels than the finest one fills only a corner of its part.
        wishes.setScalesToFit(true);
        wishes.setShowsCursor(pointer);
        wishes.setIgnoreShadowsSingleWindow(true);
        if let Some(part) = part {
            wishes.setSourceRect(part);
        }
        wishes
    }
}

fn photograph(
    index: usize,
    filter: &SCContentFilter,
    wishes: &SCStreamConfiguration,
    send: Sender<Answer>,
) {
    let done = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        // SAFETY: the system passes nothing or an image that lives during this call, and here it gets one more owner.
        let image = NonNull::new(image).map(|it| Image(unsafe { CFRetained::retain(it) }));
        let _ = send.send((index, image.ok_or_else(failed))); // whoever asked may have given up
    });
    // SAFETY: all objects are valid, and the block owns everything it uses.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            filter,
            wishes,
            Some(&done),
        );
    }
}

/// All of them on one sheet, in the colors that every screen and program understands. A display can show more than those.
fn drawn((width, height): (u32, u32), images: &[(Spot, Image)]) -> Option<Vec<u8>> {
    let (columns, rows) = (width as usize, height as usize);
    let mut rgba = vec![0; columns.checked_mul(rows)?.checked_mul(4)?];
    // SAFETY: a constant of the system.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // SAFETY: `rgba` has four bytes for each pixel, and it is not touched until the context is gone.
    let context = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast(),
            columns,
            rows,
            8,
            columns * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )
    }?;
    for (spot, image) in images {
        // Here the system counts from the bottom.
        let bottom = f64::from(height) - f64::from(spot.top) - f64::from(spot.height);
        let place = CGRect::new(
            CGPoint::new(spot.left.into(), bottom),
            CGSize::new(spot.width.into(), spot.height.into()),
        );
        CGContext::draw_image(Some(&context), place, Some(&image.0));
    }
    drop(context);
    make_straight(&mut rgba);
    Some(rgba)
}

#[cfg(test)]
mod tests;
