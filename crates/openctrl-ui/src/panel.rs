//! What GPUI cannot do with a window on macOS: take it off the screen, show it again, and place it on any display.

use crate::place::place;
use gpui::{Bounds, Pixels, Window, point, px, size};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSScreen, NSView, NSWindow, NSWindowAnimationBehavior};
use objc2_foundation::NSPoint;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Showing and hiding makes the system call back into GPUI at once. So never do it inside an update.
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
        let window = view.window()?;
        window.setAnimationBehavior(NSWindowAnimationBehavior::None); // a fade would only cost time
        Some(Panel(window))
    }

    /// Shows the window and gives it the keyboard. The app in front stays the active one.
    pub fn show(&self, at: Bounds<Pixels>) {
        let Some(first) = first_display_height() else {
            return;
        };
        let left = f64::from(at.origin.x);
        let top = first - f64::from(at.origin.y);
        self.0.setFrameTopLeftPoint(NSPoint::new(left, top));
        self.0.makeKeyAndOrderFront(None);
    }

    pub fn hide(&self) {
        self.0.orderOut(None);
    }
}

/// Where the window belongs right now.
pub fn best_place() -> Bounds<Pixels> {
    let (Some(main), Some(first)) = (MainThreadMarker::new(), first_display_height()) else {
        return Bounds::default();
    };
    // The system counts from the bottom left of the first display, `place` from its top left.
    let displays: Vec<_> = NSScreen::screens(main)
        .iter()
        .map(|screen| {
            let frame = screen.frame();
            let top = first - frame.origin.y - frame.size.height;
            Bounds::new(
                point(px(frame.origin.x as f32), px(top as f32)),
                size(px(frame.size.width as f32), px(frame.size.height as f32)),
            )
        })
        .collect();
    let pointer = NSEvent::mouseLocation();
    place(
        &displays,
        point(px(pointer.x as f32), px((first - pointer.y) as f32)),
    )
}

fn first_display_height() -> Option<f64> {
    let displays = NSScreen::screens(MainThreadMarker::new()?);
    Some(displays.firstObject()?.frame().size.height)
}
