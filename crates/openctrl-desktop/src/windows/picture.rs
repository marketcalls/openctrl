//! Pictures of the window in front. Only this window and its own menus are in them, so nothing else on the screen can get out
//! by accident, and neither can openctrl's own windows. A picture of everything is only for the person, as a file.

use super::monitors::around;
use super::pixels::Pixels;
use super::points::{Area, Scale};
use super::system::{self, count_in_pixels, seen};
use openctrl_core::screen::{Picture, Place};
use std::ffi::c_void;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HBITMAP, HDC, ROP_CODE, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetSystemMetrics, GetWindowDisplayAffinity, GetWindowThreadProcessId,
    IsWindowVisible, PW_RENDERFULLCONTENT, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
    WDA_NONE,
};
use windows::core::BOOL;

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
    let longest = Picture::longest_side(width as f32, height as f32);
    let pixels = pixels.at_most(longest);
    let place: Place = scale.place(area);
    let png = pixels.to_png()?.into();
    Some(Shot {
        picture: Picture { png, place },
        pixels,
        area,
    })
}

/// This window alone as a PNG in full size, also where something else covers it.
pub fn of_window(window: HWND) -> Option<Vec<u8>> {
    const PATIENCE: Duration = Duration::from_secs(5);
    // Only a number, which another thread may use as well.
    let window = window.0 as usize;
    let (send, receive) = channel();
    thread::spawn(move || {
        count_in_pixels();
        let drawn = print(handle(window)).filter(|(pixels, _)| !pixels.is_blank());
        let _ = send.send(drawn.and_then(|(pixels, _)| pixels.to_png()));
    });
    receive.recv_timeout(PATIENCE).ok().flatten()
}

/// All displays as one PNG in full size, without openctrl's own windows. Windows from before 2020 leaves
/// a black area in their place.
pub fn whole_screen() -> Option<Vec<u8>> {
    let work = || {
        count_in_pixels();
        // SAFETY: only reads numbers.
        let [left, top, width, height] = [
            SM_XVIRTUALSCREEN,
            SM_YVIRTUALSCREEN,
            SM_CXVIRTUALSCREEN,
            SM_CYVIRTUALSCREEN,
        ]
        .map(|which| unsafe { GetSystemMetrics(which) });
        let all = Area {
            left,
            top,
            right: left + width,
            bottom: top + height,
        };
        of_screen(all)?.to_png()
    };
    // Counting in pixels must not change anything for the thread that asks.
    thread::spawn(work).join().ok()?
}

/// The same for a part of the screen, as pixels. Only on a thread that counts in them.
pub(super) fn of_screen(area: Area) -> Option<Pixels> {
    let _own = Hidden::new();
    // SAFETY: takes nothing. It returns once the screen was drawn again, now without the windows.
    unsafe {
        let _ = DwmFlush();
        let _ = DwmFlush();
    }
    copy(area, SRCCOPY | CAPTUREBLT)
}

/// What the screen shows there at this moment, with whatever windows of openctrl can be in a picture.
pub(crate) fn copy(area: Area, how: ROP_CODE) -> Option<Pixels> {
    let paper = Paper::new(area.width(), area.height())?;
    // SAFETY: the paper is as large as the part of the screen, and the screen is given back once.
    let drawn = unsafe {
        let screen = GetDC(None);
        let drawn = BitBlt(
            paper.context,
            0,
            0,
            area.width(),
            area.height(),
            Some(screen),
            area.left,
            area.top,
            how,
        );
        ReleaseDC(None, screen);
        drawn
    };
    drawn.ok()?;
    paper.pixels()
}

/// openctrl's own windows, which nobody can take a picture of until this is dropped.
struct Hidden(Vec<HWND>);

impl Hidden {
    fn new() -> Hidden {
        let mut own = Vec::<HWND>::new();
        // SAFETY: the list lives longer than the call, which is over when it returns.
        unsafe {
            let _ = EnumWindows(Some(collect_own), LPARAM(&raw mut own as isize));
        }
        own.retain(|window| {
            let mut now = 0;
            // SAFETY: the window belongs to this process, and `now` is a valid place for the answer.
            unsafe {
                GetWindowDisplayAffinity(*window, &mut now).is_ok()
                    && now == WDA_NONE.0
                    && SetWindowDisplayAffinity(*window, WDA_EXCLUDEFROMCAPTURE).is_ok()
            }
        });
        Hidden(own)
    }
}

impl Drop for Hidden {
    fn drop(&mut self) {
        for window in &self.0 {
            // SAFETY: a window that is gone by now only gives an error.
            let _ = unsafe { SetWindowDisplayAffinity(*window, WDA_NONE) };
        }
    }
}

unsafe extern "system" fn collect_own(window: HWND, own: LPARAM) -> BOOL {
    let mut process = 0;
    // SAFETY: `own` is the list from above, and `process` is a valid place for the answer.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut process));
        if process == GetCurrentProcessId() && IsWindowVisible(window).as_bool() {
            (*(own.0 as *mut Vec<HWND>)).push(window);
        }
    }
    true.into()
}

/// Whether the app wants to be in no picture, such as while it shows a password.
pub(super) fn wants_no_picture(window: HWND) -> bool {
    let mut hidden = 0;
    // SAFETY: `hidden` is a valid place for the answer.
    let known = unsafe { GetWindowDisplayAffinity(window, &mut hidden) }.is_ok();
    known && hidden != 0
}

/// Lets the window draw itself, and cuts the invisible borders off. Works also where something else covers it.
pub(crate) fn print(window: HWND) -> Option<(Pixels, Area)> {
    if wants_no_picture(window) {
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
pub(super) struct Paper {
    pub context: HDC,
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

    /// With this picture on it.
    pub fn of(pixels: &Pixels) -> Option<Paper> {
        let side = |it: usize| i32::try_from(it).ok();
        let paper = Paper::new(side(pixels.width)?, side(pixels.height)?)?;
        // SAFETY: Windows made the bits with this size, and `Pixels` always has four bytes for each of them.
        unsafe {
            let _ = GdiFlush();
            let bits = paper.bits.cast::<u8>();
            bits.copy_from_nonoverlapping(pixels.bytes.as_ptr(), pixels.bytes.len());
        }
        Some(paper)
    }

    pub fn pixels(&self) -> Option<Pixels> {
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
