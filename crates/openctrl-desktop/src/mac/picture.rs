//! Pictures of the app in front. Only its own windows are in them, so nothing else on the screen can get out by accident, and
//! neither can openctrl's own windows. A picture of everything is only for the person, as a file.

use super::page::overlap;
use super::pixels::Pixels;
use crate::permissions::{Permission, granted};
use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::Retained;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDataProvider, CGImage};
use objc2_foundation::{NSArray, NSDictionary, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration, SCWindow,
};
use openctrl_core::screen::{Picture, Place};
use std::process;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

/// Bigger ones cost more and AI services make them smaller anyway.
const LONGEST_SIDE: f32 = 1568.0;
const LIMIT: Duration = Duration::from_millis(1500);

/// A picture, and its points to compare with later ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub picture: Picture,
    pub pixels: Pixels,
}

/// The windows of these processes in this part of the screen. Nothing if the person has not allowed that, or if it takes too long.
pub fn capture(pids: &[u32], place: Place) -> Option<Shot> {
    if !granted(Permission::RecordScreen) || place.width < 1.0 || place.height < 1.0 {
        return None;
    }
    let (send, receive) = channel();
    let pids: Vec<u32> = pids
        .iter()
        .copied()
        .filter(|it| *it != process::id())
        .collect();
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        if let Some(content) = unsafe { content.as_ref() } {
            take(content, &pids, place, send.clone());
        }
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, true, &found,
        );
    }
    // The block holds a sender too. Without this one, a failure would only be noticed at the limit.
    drop(found);
    receive.recv_timeout(LIMIT).ok()
}

fn take(content: &SCShareableContent, pids: &[u32], place: Place, send: Sender<Shot>) {
    // SAFETY: only reads lists of the content.
    let (displays, apps) = unsafe { (content.displays(), content.applications()) };
    let middle = Place {
        x: place.x + place.width / 2.0,
        y: place.y + place.height / 2.0,
        width: 1.0,
        height: 1.0,
    };
    let shows = |display: &Retained<SCDisplay>| overlap(frame(display), middle).is_some();
    let Some(display) = displays.iter().find(shows) else {
        return;
    };
    // SAFETY: only reads a number.
    let wanted = |app: &Retained<SCRunningApplication>| {
        pids.contains(&unsafe { app.processID() }.cast_unsigned())
    };
    let apps: Vec<_> = apps.iter().filter(wanted).collect();
    let (whole, Some(place)) = (frame(&display), overlap(frame(&display), place)) else {
        return;
    };
    if apps.is_empty() {
        return;
    }
    let scale = (LONGEST_SIDE / place.width.max(place.height)).min(2.0);
    let source = CGRect::new(
        CGPoint::new(f64::from(place.x - whole.x), f64::from(place.y - whole.y)),
        CGSize::new(f64::from(place.width), f64::from(place.height)),
    );
    let done = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        // SAFETY: the system passes nothing or an image that lives during this call.
        if let Some(shot) = unsafe { image.as_ref() }.and_then(|it| shot(it, place)) {
            let _ = send.send(shot);
        }
    });
    // SAFETY: all objects are valid, and the block owns everything it uses.
    unsafe {
        let filter = SCContentFilter::initWithDisplay_includingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&apps),
            &NSArray::new(),
        );
        let wishes = SCStreamConfiguration::new();
        wishes.setSourceRect(source);
        wishes.setWidth((place.width * scale).round() as usize);
        wishes.setHeight((place.height * scale).round() as usize);
        wishes.setShowsCursor(false);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &wishes,
            Some(&done),
        );
    }
}

/// Every display as a PNG in full size, without openctrl's own windows.
pub fn whole_screen() -> Option<Vec<Vec<u8>>> {
    const PATIENCE: Duration = Duration::from_secs(5);
    let (send, receive) = channel();
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        if let Some(content) = unsafe { content.as_ref() } {
            // SAFETY: only reads a list of the content.
            let displays = unsafe { content.displays() };
            let _ = send.send(Display::All(displays.len())); // whoever asked may have given up
            for (number, display) in displays.iter().enumerate() {
                take_all(content, &display, number, send.clone());
            }
        }
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, true, &found,
        );
    }
    drop(found);
    let until = Instant::now() + PATIENCE;
    let next = || receive.recv_timeout(until.saturating_duration_since(Instant::now()));
    let Ok(Display::All(count)) = next() else {
        return None;
    };
    let mut pictures = vec![Vec::new(); count];
    for _ in 0..count {
        let Ok(Display::One(number, png)) = next() else {
            return None;
        };
        pictures[number] = png;
    }
    (count > 0).then_some(pictures)
}

/// This window alone as a PNG in full size, without its shadow and whatever covers it.
pub fn of_window(number: u32) -> Option<Vec<u8>> {
    const PATIENCE: Duration = Duration::from_secs(5);
    let (send, receive) = channel();
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        let windows = unsafe { content.as_ref().map(|it| it.windows()) };
        // SAFETY: only reads a number.
        let is_it = |it: &Retained<SCWindow>| unsafe { it.windowID() } == number;
        if let Some(window) = windows.and_then(|it| it.iter().find(is_it)) {
            take_window(&window, send.clone());
        }
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            true, true, &found,
        );
    }
    drop(found);
    receive.recv_timeout(PATIENCE).ok()
}

fn take_window(window: &SCWindow, send: Sender<Vec<u8>>) {
    let done = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        // SAFETY: the system passes nothing or an image that lives during this call.
        if let Some(png) = unsafe { image.as_ref() }.and_then(png) {
            let _ = send.send(png); // whoever asked may have given up
        }
    });
    // SAFETY: all objects are valid, and the block owns everything it uses.
    unsafe {
        let filter =
            SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), window);
        let (size, scale) = (window.frame().size, f64::from(filter.pointPixelScale()));
        let wishes = SCStreamConfiguration::new();
        wishes.setWidth((size.width * scale).round() as usize);
        wishes.setHeight((size.height * scale).round() as usize);
        wishes.setShowsCursor(false);
        wishes.setIgnoreShadowsSingleWindow(true);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &wishes,
            Some(&done),
        );
    }
}

enum Display {
    /// So many there are.
    All(usize),
    One(usize, Vec<u8>),
}

fn take_all(
    content: &SCShareableContent,
    display: &SCDisplay,
    number: usize,
    send: Sender<Display>,
) {
    let done = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
        // SAFETY: the system passes nothing or an image that lives during this call.
        if let Some(png) = unsafe { image.as_ref() }.and_then(png) {
            let _ = send.send(Display::One(number, png));
        }
    });
    // SAFETY: all objects are valid, and the block owns everything it uses.
    unsafe {
        let apps = content.applications();
        let own = apps
            .iter()
            .filter(|app| app.processID().cast_unsigned() == process::id());
        let own: Vec<_> = own.collect();
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            &NSArray::from_retained_slice(&own),
            &NSArray::new(),
        );
        let (whole, scale) = (frame(display), filter.pointPixelScale());
        let wishes = SCStreamConfiguration::new();
        wishes.setWidth((whole.width * scale).round() as usize);
        wishes.setHeight((whole.height * scale).round() as usize);
        wishes.setShowsCursor(false);
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &wishes,
            Some(&done),
        );
    }
}

fn png(image: &CGImage) -> Option<Vec<u8>> {
    let image = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), image);
    // SAFETY: no properties, so none of a wrong type.
    let png = unsafe {
        image.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    Some(png.to_vec())
}

fn frame(display: &SCDisplay) -> Place {
    // SAFETY: only reads a place.
    let frame = unsafe { display.frame() };
    Place {
        x: frame.origin.x as f32,
        y: frame.origin.y as f32,
        width: frame.size.width as f32,
        height: frame.size.height as f32,
    }
}

fn shot(image: &CGImage, place: Place) -> Option<Shot> {
    if CGImage::bits_per_pixel(Some(image)) != 32 {
        return None;
    }
    let data = CGImage::data_provider(Some(image))?;
    let pixels = Pixels {
        width: CGImage::width(Some(image)),
        height: CGImage::height(Some(image)),
        line: CGImage::bytes_per_row(Some(image)),
        bytes: CGDataProvider::data(Some(&data))?.to_vec(),
    };
    Some(Shot {
        picture: Picture {
            png: png(image)?.into(),
            place,
        },
        pixels,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_without_size_or_an_app_without_windows_has_no_picture() {
        assert_eq!(capture(&[1], Place::default()), None);
        let place = Place {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        };
        // Also not of openctrl itself.
        assert_eq!(capture(&[process::id()], place), None);
    }
}
