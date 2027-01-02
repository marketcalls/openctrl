mod cover;

use super::Front;
use crate::place::Display;
use gpui::{App, Bounds, Pixels, Point, Rgba, Window, point, px, size};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSColor, NSColorSpace, NSEvent, NSNormalWindowLevel, NSPanel, NSScreen, NSView,
    NSWindow, NSWindowAnimationBehavior, NSWindowStyleMask,
};
use objc2_core_foundation::{CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption,
    kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber,
};
use objc2_foundation::{NSNumber, NSPoint, NSRect, NSSize, NSUserDefaults, ns_string};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// All of these make the system call back into GPUI at once. So never call them inside an update.
pub struct Panel(Retained<NSWindow>);

impl Panel {
    /// Nothing in tests, where windows are not real.
    pub fn of(window: &Window) -> Option<Panel> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        // SAFETY: this is GPUI's own view. It lives as long as `window`, which exists only on the main thread.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.window().map(Panel)
    }

    /// Call it once.
    pub fn prepare(&self) {
        let first = self.0.firstResponder();
        // Around a window with a title the system draws an edge of its own, also if the title is hidden.
        let titled = NSWindowStyleMask::Titled | NSWindowStyleMask::FullSizeContentView;
        self.0.setStyleMask(self.0.styleMask() - titled);
        self.0.makeFirstResponder(first.as_deref()); // the change made it forget who gets the keys
        self.0.setHasShadow(true);
        self.0.setAnimationBehavior(NSWindowAnimationBehavior::None); // a fade would only cost time
        if let Some(panel) = self.0.downcast_ref::<NSPanel>() {
            panel.setBecomesKeyOnlyIfNeeded(true); // pressing Stop leaves the keyboard where it is
        }
    }

    /// Shows the window in front of the others. The app in front stays the active one either way.
    pub fn show(&self, at: Bounds<Pixels>, keyboard: bool) {
        self.place(at);
        if keyboard {
            self.0.makeKeyAndOrderFront(None);
        } else {
            self.0.orderFrontRegardless();
        }
    }

    pub fn take_keyboard(&self) {
        self.0.makeKeyAndOrderFront(None);
    }

    /// The window stays where it is, and typing goes to the app in front again.
    pub fn give_keyboard_back(&self) {
        // Only a window that leaves the screen gives it back. Both happen before the next picture, so nobody sees it.
        self.0.orderOut(None);
        self.0.orderFrontRegardless();
    }

    /// The app below gets every click, as if this window were not there.
    pub fn let_clicks_through(&self) {
        self.0.setIgnoresMouseEvents(true);
        self.0.setHasShadow(false);
    }

    /// If it was minimized. Bringing it to the front may not be enough for that.
    pub fn restore(&self) {
        if self.0.isMiniaturized() {
            self.0.deminiaturize(None);
        }
    }

    pub fn hide(&self) {
        self.0.orderOut(None);
    }

    pub fn place(&self, at: Bounds<Pixels>) {
        let Some(first) = first_display_height() else {
            return;
        };
        let bottom = first - f64::from(at.bottom());
        let frame = NSRect::new(
            NSPoint::new(f64::from(at.left()), bottom),
            NSSize::new(f64::from(at.size.width), f64::from(at.size.height)),
        );
        if frame != self.0.frame() {
            self.0.setFrame_display(frame, true);
        }
    }

    /// Whether the person works in this window now. The bar does not count, because it only floats above the others.
    pub fn is_in_front(&self) -> bool {
        let Some(main) = MainThreadMarker::new() else {
            return false;
        };
        let app = NSApplication::sharedApplication(main);
        let is_ordinary = |it: &Retained<NSWindow>| {
            it.level() == NSNormalWindowLevel && it.isVisible() && !it.isMiniaturized()
        };
        let first = app.orderedWindows().iter().find(is_ordinary);
        app.isActive() && first.is_some_and(|first| first == self.0)
    }

    /// Also when somebody hides openctrl with all its windows.
    pub fn stays_if_app_hides(&self) {
        self.0.setCanHide(false);
    }

    /// Whether it is on the screen, also if something lies above it.
    pub fn is_shown(&self) -> bool {
        self.0.isVisible()
    }

    /// The top left corner.
    pub fn corner(&self) -> Option<Point<Pixels>> {
        let frame = self.0.frame();
        let top = first_display_height()? - frame.origin.y - frame.size.height;
        Some(point(px(frame.origin.x as f32), px(top as f32)))
    }

    /// The system draws the shadow around what is visible, and does not notice by itself when that changes.
    pub fn renew_shadow(&self) {
        self.0.invalidateShadow();
    }
}

/// The first display first. The numbers are those of GPUI.
pub fn numbered_displays() -> Vec<(u64, Display)> {
    let (Some(main), Some(first)) = (MainThreadMarker::new(), first_display_height()) else {
        return Vec::new();
    };
    let screens = NSScreen::screens(main);
    let areas = screens.iter().map(|screen| {
        let area = screen.visibleFrame();
        // The system counts from the bottom left of the first display.
        let top = first - area.origin.y - area.size.height;
        let all = screen.frame();
        let all_top = first - all.origin.y - all.size.height;
        let display = Display {
            area: Bounds::new(
                point(px(area.origin.x as f32), px(top as f32)),
                size(px(area.size.width as f32), px(area.size.height as f32)),
            ),
            all: Bounds::new(
                point(px(all.origin.x as f32), px(all_top as f32)),
                size(px(all.size.width as f32), px(all.size.height as f32)),
            ),
            scale: 1.0,
        };
        (number(&screen), display)
    });
    areas.collect()
}

/// The same one that the system has for it everywhere. Nothing has the 0.
fn number(screen: &NSScreen) -> u64 {
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"));
    let number = number.and_then(|number| number.downcast::<NSNumber>().ok());
    number.map_or(0, |number| u64::from(number.unsignedIntValue()))
}

/// The system does it, until the button is up, and knows itself where the person has pressed.
pub fn drag(window: &Window, _: Point<Pixels>, _: &App) {
    window.start_window_move();
}

/// Whether the person holds the main button of the mouse down right now.
pub fn is_pressed() -> bool {
    NSEvent::pressedMouseButtons() & 1 == 1
}

pub fn pointer() -> Point<Pixels> {
    let pointer = NSEvent::mouseLocation();
    let first = first_display_height().unwrap_or_default();
    point(px(pointer.x as f32), px((first - pointer.y) as f32))
}

/// Asks the system, which can take a moment, so not on the thread of the windows. Menus, panels and the bar do not count.
pub fn front() -> Option<Front> {
    let shown = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let list = CGWindowListCopyWindowInfo(shown, kCGNullWindowID)?;
    // SAFETY: documented as a list of dictionaries with texts as keys, from the front to the back.
    let list = unsafe { list.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    list.iter().find_map(|window| in_front(&window))
}

/// Nothing if it is no window that a person works in.
fn in_front(window: &CFDictionary<CFString, CFType>) -> Option<Front> {
    /// Some apps keep a window of a few points that nobody sees.
    const SMALLEST: f64 = 60.0;
    let count = |key: &CFString| {
        let value: CFRetained<CFType> = window.get(key)?;
        value.downcast_ref::<CFNumber>()?.as_i64()
    };
    // SAFETY: constants of the system.
    let (layer, number, bounds) = unsafe { (kCGWindowLayer, kCGWindowNumber, kCGWindowBounds) };
    if count(layer)? != 0 {
        return None;
    }
    let mut rect = CGRect::ZERO;
    let bounds = window.get(bounds)?;
    // SAFETY: the system describes the place of a window with such a dictionary, and `rect` is a valid place for the answer.
    let known = unsafe {
        CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut rect)
    };
    let (corner, sides) = (rect.origin, rect.size);
    let is_seen = known && sides.width >= SMALLEST && sides.height >= SMALLEST;
    is_seen.then_some(Front {
        window: u64::try_from(count(number)?).ok()?,
        place: Bounds::new(
            point(px(corner.x as f32), px(corner.y as f32)),
            size(px(sides.width as f32), px(sides.height as f32)),
        ),
    })
}

/// Another number as soon as the person has clicked, scrolled or typed, in any app.
pub fn touches() -> u32 {
    /// Left and right button, and a key.
    const KINDS: [u32; 3] = [1, 3, 10];
    KINDS
        .into_iter()
        .map(count)
        .fold(scrolls(), u32::wrapping_add)
}

/// Another number as soon as they have scrolled.
pub fn scrolls() -> u32 {
    const WHEEL: u32 = 22;
    count(WHEEL)
}

/// How many events of this kind came from the devices.
fn count(kind: u32) -> u32 {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceCounterForEventType(source: i32, kind: u32) -> u32;
    }
    const DEVICES: i32 = 1;
    // SAFETY: only reads a counter of the system.
    unsafe { CGEventSourceCounterForEventType(DEVICES, kind) }
}

/// The accent colour, only if the person chose one.
pub fn chosen_accent() -> Option<Rgba> {
    NSUserDefaults::standardUserDefaults().objectForKey(ns_string!("AppleAccentColor"))?;
    let color = NSColor::controlAccentColor();
    let color = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    Some(Rgba {
        r: color.redComponent() as f32,
        g: color.greenComponent() as f32,
        b: color.blueComponent() as f32,
        a: 1.0,
    })
}

fn first_display_height() -> Option<f64> {
    let displays = NSScreen::screens(MainThreadMarker::new()?);
    Some(displays.firstObject()?.frame().size.height)
}
