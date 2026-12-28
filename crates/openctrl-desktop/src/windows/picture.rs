//! Pictures of the window in front. Only this window and its own menus are in them, so nothing else on the screen can get out
//! by accident, and neither can openctrl's own windows.

use super::pixels::Pixels;
use super::points::{Area, Scale};
use super::system::{self, count_in_pixels, seen};
use openctrl_core::screen::{Picture, Place};
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, GdiFlush, HBITMAP, HDC, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, PW_RENDERFULLCONTENT};

/// Bigger ones cost more and AI services make them smaller anyway.
const LONGEST_SIDE: usize = 1568;
const LIMIT: Duration = Duration::from_millis(1500);

/// A picture, and its points to compare with later ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub picture: Picture,
    pub pixels: Pixels,
    /// What it shows, in pixels of the screen.
    pub area: Area,
}

/// A picture that is being taken, on a thread of its own, because an app that hangs can hold it up.
pub struct Coming(Receiver<Option<Shot>>);

impl Coming {
    /// Nothing if the window lets nobody take one, or if it takes too long.
    pub fn wait(self) -> Option<Shot> {
        self.0.recv_timeout(LIMIT).ok().flatten()
    }
}

/// `area` is the part of the screen to show. Without one, all of the window and of the menus that opened beside it.
pub fn take(window: HWND, menus: &[HWND], scale: Scale, area: Option<Area>) -> Coming {
    // Only numbers, which another thread may use as well.
    let window = window.0 as usize;
    let menus: Vec<usize> = menus.iter().map(|it| it.0 as usize).collect();
    let (send, receive) = channel();
    thread::spawn(move || {
        count_in_pixels();
        let menus: Vec<HWND> = menus.into_iter().map(handle).collect();
        let _ = send.send(shot(handle(window), &menus, scale, area));
    });
    Coming(receive)
}

fn handle(number: usize) -> HWND {
    HWND(number as *mut c_void)
}

fn shot(window: HWND, menus: &[HWND], scale: Scale, area: Option<Area>) -> Option<Shot> {
    let (first, seen) = print(window)?;
    let menus: Vec<_> = menus.iter().filter_map(|it| print(*it)).collect();
    let (all, _) = system::areas(system::display(window))?;
    let area = area.or_else(|| {
        let whole = menus.iter().fold(seen, |all, (_, menu)| around(all, *menu));
        whole.overlap(around(all, seen))
    })?;
    let size = |it: i32| usize::try_from(it).ok();
    let (width, height) = (size(area.width())?, size(area.height())?);
    let mut pixels = Pixels::new(width, height, vec![0; width.checked_mul(height)? * 4])?;
    for (part, at) in std::iter::once((first, seen)).chain(menus) {
        pixels.cover_with(&part, at.left - area.left, at.top - area.top);
    }
    if pixels.is_blank() {
        return None;
    }
    let pixels = pixels.at_most(LONGEST_SIDE);
    let place: Place = scale.place(area);
    let png = pixels.to_png()?.into();
    Some(Shot {
        picture: Picture { png, place },
        pixels,
        area,
    })
}

/// The smallest area that holds both.
fn around(a: Area, b: Area) -> Area {
    Area {
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

/// Lets the window draw itself, and cuts the invisible borders off. Works also where something else covers it.
fn print(window: HWND) -> Option<(Pixels, Area)> {
    let mut hidden = 0;
    // SAFETY: `hidden` is a valid place for the answer.
    let known = unsafe { GetWindowDisplayAffinity(window, &mut hidden) }.is_ok();
    if known && hidden != 0 {
        // The app wants to be in no picture, such as while it shows a password.
        return None;
    }
    let (outer, seen) = (system::outer(window)?, seen(window)?);
    let seen = seen.overlap(outer)?;
    let paper = Paper::new(outer.width(), outer.height())?;
    // SAFETY: the paper is as large as the window.
    let drawn = unsafe {
        PrintWindow(
            window,
            paper.context,
            PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT),
        )
    };
    if !drawn.as_bool() {
        return None;
    }
    let printed = paper.pixels()?;
    // SAFETY: only reads a state.
    let own = unsafe { GetDpiForWindow(window) } as f32 / 96.0;
    let factor = own / system::scale(window).factor;
    let is_stretched = own > 0.0 && (factor - 1.0).abs() > 0.01;
    let left = (seen.left - outer.left, seen.top - outer.top);
    if !is_stretched {
        return Some((cut(&printed, left, seen)?, seen));
    }
    // An old app that knows nothing of scaling draws itself in its own size, and Windows stretches it on the screen.
    let small = |it: i32| (it as f32 * factor) as i32;
    let part = Area {
        left: 0,
        top: 0,
        right: small(seen.width()),
        bottom: small(seen.height()),
    };
    let own_size = cut(&printed, (small(left.0), small(left.1)), part)?;
    let size = |it: i32| usize::try_from(it).ok();
    Some((
        own_size.stretched(size(seen.width())?, size(seen.height())?)?,
        seen,
    ))
}

/// The part of this size that begins there.
fn cut(pixels: &Pixels, (left, top): (i32, i32), size: Area) -> Option<Pixels> {
    let (width, height) = (
        usize::try_from(size.width()).ok()?,
        usize::try_from(size.height()).ok()?,
    );
    let mut part = Pixels::new(width, height, vec![0; width.checked_mul(height)? * 4])?;
    part.cover_with(pixels, -left, -top);
    Some(part)
}

/// Something to draw on.
struct Paper {
    context: HDC,
    bitmap: HBITMAP,
    bits: *mut c_void,
    width: i32,
    height: i32,
}

impl Paper {
    fn new(width: i32, height: i32) -> Option<Paper> {
        if width <= 0 || height <= 0 || width > 30_000 || height > 30_000 {
            return None;
        }
        let about = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Upside down for Windows means from top to bottom for everyone else.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `about` and `bits` are valid, and `Drop` gives everything back.
        unsafe {
            let context = CreateCompatibleDC(None);
            if context.is_invalid() {
                return None;
            }
            match CreateDIBSection(Some(context), &about, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) if !bits.is_null() => {
                    SelectObject(context, bitmap.into());
                    Some(Paper {
                        context,
                        bitmap,
                        bits,
                        width,
                        height,
                    })
                }
                _ => {
                    let _ = DeleteDC(context);
                    None
                }
            }
        }
    }

    fn pixels(&self) -> Option<Pixels> {
        let (width, height) = (
            usize::try_from(self.width).ok()?,
            usize::try_from(self.height).ok()?,
        );
        // SAFETY: Windows made the bits with this size, and they live as long as the bitmap.
        let bytes = unsafe {
            let _ = GdiFlush();
            std::slice::from_raw_parts(self.bits.cast::<u8>(), width * height * 4)
        };
        Pixels::new(width, height, bytes.to_vec())
    }
}

impl Drop for Paper {
    fn drop(&mut self) {
        // SAFETY: both were made by `new` and are given back once. A bitmap in use can only go after its context.
        unsafe {
            let _ = DeleteDC(self.context);
            let _ = DeleteObject(self.bitmap.into());
        }
    }
}
