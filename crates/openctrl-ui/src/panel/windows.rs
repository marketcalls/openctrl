mod cover;

use super::Front;
use crate::place::{Display, arriving, put_right};
use gpui::{Bounds, Pixels, Point, Rgba, Window, point, px, rgb};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromRect,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON, VK_RBUTTON,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetForegroundWindow, GetMessagePos, GetSystemMetrics,
    GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, HWND_TOPMOST, IsIconic,
    IsWindowVisible, MONITORINFOF_PRIMARY, SM_SWAPBUTTON, SW_HIDE, SW_SHOWNOACTIVATE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetForegroundWindow,
    SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE,
    WDA_NONE, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::BOOL;

/// All of these make the system call back into GPUI at once. So never call them inside an update.
pub struct Panel(HWND);

/// The window that had the keyboard before the bar took it. Windows does not give it back by itself.
static BEFORE: AtomicIsize = AtomicIsize::new(0);
/// The bar, once it has taken the keyboard.
static BAR: AtomicIsize = AtomicIsize::new(0);

impl Panel {
    /// Nothing in tests, where windows are not real.
    pub fn of(window: &Window) -> Option<Panel> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        Some(Panel(HWND(handle.hwnd.get() as *mut c_void)))
    }

    /// Call it once.
    pub fn prepare(&self) {
        // SAFETY: only changes styles of our own window.
        unsafe {
            // Pressing Stop leaves the keyboard where it is.
            let style = GetWindowLongPtrW(self.0, GWL_EXSTYLE);
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, style | WS_EX_NOACTIVATE.0 as isize);
            // Any other kind of window gets a frame that nobody sees and that cuts off the right and the lower edge of the bar.
            SetWindowLongPtrW(self.0, GWL_STYLE, WS_POPUP.0 as isize);
            let only_the_frame =
                SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            let _ = SetWindowPos(self.0, None, 0, 0, 0, 0, only_the_frame);
        }
    }

    /// Shows the window in front of the others.
    pub fn show(&self, at: Bounds<Pixels>, keyboard: bool) {
        self.place(at);
        // Windows may tell a hidden window only when it is shown that its display has another scale. So it is still on its way.
        self.set_out(at);
        self.hide_from_others(super::hides_from_others()); // before it can be seen
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(self.0, SW_SHOWNOACTIVATE) };
        put_right(at, self.bounds(), |at| self.put(at));
        if keyboard {
            self.take_keyboard();
        }
    }

    /// An older Windows refuses, and then it is seen like every other window.
    fn hide_from_others(&self, hide: bool) {
        let who_sees_it = match hide {
            true => WDA_EXCLUDEFROMCAPTURE,
            false => WDA_NONE,
        };
        // SAFETY: our own window.
        let _ = unsafe { SetWindowDisplayAffinity(self.0, who_sees_it) };
    }

    pub fn take_keyboard(&self) {
        // SAFETY: these calls take any window, also one that is gone.
        unsafe {
            let front = GetForegroundWindow();
            if front != self.0 {
                BEFORE.store(front.0 as isize, Ordering::Relaxed);
            }
            BAR.store(self.0.0 as isize, Ordering::Relaxed);
            // Allowed, because the person just pressed our shortcut or clicked on us.
            let _ = SetForegroundWindow(self.0);
        }
    }

    /// The window stays where it is, and typing goes to the app in front again.
    pub fn give_keyboard_back(&self) {
        let before = HWND(BEFORE.swap(0, Ordering::Relaxed) as *mut c_void);
        // SAFETY: as above. If the person went elsewhere by themselves, they stay there.
        unsafe {
            if GetForegroundWindow() == self.0 && can_be_seen(before) {
                let _ = SetForegroundWindow(before);
            }
        }
    }

    /// The app below gets every click, as if this window were not there.
    pub fn let_clicks_through(&self) {
        let through = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
        // SAFETY: only changes styles of our own window.
        unsafe {
            let style = GetWindowLongPtrW(self.0, GWL_EXSTYLE);
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, style | through);
        }
    }

    /// GPUI does that itself when it brings a window to the front.
    pub fn restore(&self) {}

    pub fn hide(&self) {
        self.give_keyboard_back();
        // SAFETY: our own window.
        let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
    }

    pub fn place(&self, at: Bounds<Pixels>) {
        self.set_out(at);
        put_right(at, self.bounds(), |at| self.put(at));
    }

    fn set_out(&self, at: Bounds<Pixels>) {
        // SAFETY: takes any window, also one that is gone.
        let now = scale(unsafe { GetDpiForWindow(self.0) });
        self.put(arriving(at, now, scale_at(at).unwrap_or(now)));
    }

    fn put(&self, at: Bounds<Pixels>) {
        // SAFETY: our own window. If it fails, the window stays where it was.
        let _ = unsafe {
            SetWindowPos(
                self.0,
                Some(HWND_TOPMOST),
                round(at.left()),
                round(at.top()),
                round(at.size.width),
                round(at.size.height),
                SWP_NOACTIVATE,
            )
        };
    }

    /// Whether the person works in this window now, or did until the bar took the keyboard.
    pub fn is_in_front(&self) -> bool {
        if !can_be_seen(self.0) {
            return false;
        }
        // SAFETY: only asks which window has the keyboard.
        let front = unsafe { GetForegroundWindow() }.0 as isize;
        let this = self.0.0 as isize;
        let is_the_bar = front != 0 && front == BAR.load(Ordering::Relaxed);
        front == this || is_the_bar && BEFORE.load(Ordering::Relaxed) == this
    }

    /// The top left corner.
    pub fn corner(&self) -> Option<Point<Pixels>> {
        Some(self.bounds()?.origin)
    }

    fn bounds(&self) -> Option<Bounds<Pixels>> {
        let mut frame = RECT::default();
        // SAFETY: writes into `frame` only.
        unsafe { GetWindowRect(self.0, &mut frame) }.ok()?;
        Some(bounds(frame))
    }

    /// Windows draws no shadow around a window that can be seen through.
    pub fn renew_shadow(&self) {}
}

/// Not if it is gone, hidden or minimized. Windows would give the keyboard to a minimized one as well.
fn can_be_seen(window: HWND) -> bool {
    // SAFETY: these calls take any window, also one that is gone.
    unsafe { IsWindowVisible(window).as_bool() && !IsIconic(window).as_bool() }
}

/// The first display first. The numbers are those of GPUI.
pub fn numbered_displays() -> Vec<(u64, Display)> {
    unsafe extern "system" fn add(monitor: HMONITOR, _: HDC, _: *mut RECT, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the list below, and the system calls this only until `EnumDisplayMonitors` returns.
        let found = unsafe { &mut *(found.0 as *mut Vec<(bool, u64, Display)>) };
        let number = monitor.0 as u64;
        found.extend(display(monitor).map(|(first, display)| (first, number, display)));
        true.into()
    }
    let mut found: Vec<(bool, u64, Display)> = Vec::new();
    let list = LPARAM(&raw mut found as isize);
    // SAFETY: `found` lives longer than this call.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add), list) };
    found.sort_by_key(|(first, ..)| !first);
    let numbered = found
        .into_iter()
        .map(|(_, number, display)| (number, display));
    numbered.collect()
}

fn display(monitor: HMONITOR) -> Option<(bool, Display)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut dpi, mut same) = (96, 96);
    // SAFETY: both write only into the values above, whose size is given.
    unsafe {
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut same);
    }
    let display = Display {
        area: bounds(info.rcWork),
        all: bounds(info.rcMonitor),
        scale: scale(dpi),
    };
    Some((info.dwFlags & MONITORINFOF_PRIMARY != 0, display))
}

fn scale(dpi: u32) -> f32 {
    dpi as f32 / 96.0
}

/// Of the display that most of this place is on.
fn scale_at(place: Bounds<Pixels>) -> Option<f32> {
    let place = RECT {
        left: round(place.left()),
        top: round(place.top()),
        right: round(place.right()),
        bottom: round(place.bottom()),
    };
    // SAFETY: only reads `place`.
    let monitor = unsafe { MonitorFromRect(&place, MONITOR_DEFAULTTONEAREST) };
    display(monitor).map(|(_, display)| display.scale)
}

pub fn pointer() -> Point<Pixels> {
    let mut pointer = POINT::default();
    // SAFETY: writes into `pointer` only.
    let _ = unsafe { GetCursorPos(&mut pointer) };
    at(pointer.x, pointer.y)
}

/// Where the pointer was when the message came that is being worked on now. If openctrl was busy, it may have moved on since.
pub fn pointer_then() -> Point<Pixels> {
    // SAFETY: takes nothing and only reads what Windows noted with the message.
    from_message(unsafe { GetMessagePos() })
}

/// Two numbers in one. On a display to the left of the first one or above it, they are below zero.
fn from_message(both: u32) -> Point<Pixels> {
    let side = |half: u32| i32::from(half as u16 as i16);
    at(side(both), side(both >> 16))
}

/// Whether the person holds the main button of the mouse down right now.
pub fn is_pressed() -> bool {
    // SAFETY: both only read a state.
    unsafe {
        // Windows means the button itself here, also for a person who has swapped them.
        let is_swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        let main = if is_swapped { VK_RBUTTON } else { VK_LBUTTON };
        GetAsyncKeyState(main.0.into()) < 0
    }
}

/// Nothing while a window of openctrl has the keyboard, because nobody knows then which one they work in.
pub fn front() -> Option<Front> {
    let (mut process, mut place) = (0, RECT::default());
    // SAFETY: both write only into the values above, and any number of a window is allowed.
    let window = unsafe {
        let window = GetForegroundWindow();
        GetWindowThreadProcessId(window, Some(&mut process));
        GetWindowRect(window, &mut place).ok()?;
        window
    };
    (process != std::process::id()).then(|| Front {
        window: window.0.addr() as u64,
        place: bounds(place),
    })
}

/// Another number as soon as the person has clicked, scrolled or typed, in any app. Ask several times a second: Windows only
/// tells when the last input was. If the pointer has not moved since the last question, it was something else than a movement.
pub fn touches() -> u32 {
    static TOUCHES: AtomicU32 = AtomicU32::new(0);
    static LAST: Mutex<(u32, POINT)> = Mutex::new((0, POINT { x: 0, y: 0 }));
    let mut input = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    let mut pointer = POINT::default();
    // SAFETY: both write only into the values above, whose size is given.
    unsafe {
        let _ = GetLastInputInfo(&mut input);
        let _ = GetCursorPos(&mut pointer);
    }
    let mut last = LAST.lock().unwrap_or_else(PoisonError::into_inner);
    let before = std::mem::replace(&mut *last, (input.dwTime, pointer));
    if before.0 != input.dwTime && before.1 == pointer {
        TOUCHES.fetch_add(1, Ordering::Relaxed);
    }
    TOUCHES.load(Ordering::Relaxed)
}

/// Always the same, because Windows only tells when the last input was, and not what it was.
pub fn scrolls() -> u32 {
    0
}

/// The accent colour, only if the person chose one.
pub fn chosen_accent() -> Option<Rgba> {
    let settings = UISettings::new().ok()?;
    let color = settings.GetColorValue(UIColorType::Accent).ok()?;
    let part = |part: u8| f32::from(part) / 255.0;
    let color = Rgba {
        r: part(color.R),
        g: part(color.G),
        b: part(color.B),
        a: 1.0,
    };
    // The blue that every new computer has.
    let untouched = [rgb(0x0078d4), rgb(0x0078d7)];
    (!untouched.contains(&color)).then_some(color)
}

/// Windows counts in whole pixels.
fn round(side: Pixels) -> i32 {
    f32::from(side).round() as i32
}

fn bounds(it: RECT) -> Bounds<Pixels> {
    Bounds::from_corners(at(it.left, it.top), at(it.right, it.bottom))
}

fn at(x: i32, y: i32) -> Point<Pixels> {
    point(px(x as f32), px(y as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, GetWindowDisplayAffinity, SW_SHOWMINNOACTIVE,
        WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW,
    };
    use windows::core::w;

    fn a_window() -> HWND {
        let (kind, title) = (w!("STATIC"), w!("openctrl test"));
        let style = WS_OVERLAPPEDWINDOW;
        // SAFETY: the window belongs to this thread, and whoever asked for it takes it away.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                kind,
                title,
                style,
                0,
                0,
                200,
                100,
                None,
                None,
                None,
                None,
            )
        };
        window.unwrap()
    }

    #[test]
    fn others_see_a_window_on_a_shared_screen_only_if_they_may() {
        let window = a_window();
        for (hide, expected) in [(true, WDA_EXCLUDEFROMCAPTURE), (false, WDA_NONE)] {
            Panel(window).hide_from_others(hide);
            let mut now = u32::MAX;
            // SAFETY: the window is there, and `now` is a valid place for the answer.
            unsafe { GetWindowDisplayAffinity(window, &mut now) }.unwrap();
            assert_eq!(now, expected.0, "{hide}");
        }
        // SAFETY: it belongs to this thread.
        unsafe { DestroyWindow(window) }.unwrap();
    }

    #[test]
    fn the_pointer_of_a_message_can_be_left_of_the_first_display_and_above_it() {
        assert_eq!(from_message(0x0190_02bc), at(700, 400));
        assert_eq!(from_message(0xffff_fb50), at(-1200, -1));
    }

    /// "Minimize this window", and then "close this window" is for the one that they see now.
    #[test]
    fn a_window_that_nobody_sees_is_not_the_one_in_front() {
        // SAFETY: the window belongs to this thread, and is gone at the end.
        unsafe {
            let window = a_window();
            assert!(!can_be_seen(window), "hidden");
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            assert!(can_be_seen(window));
            let _ = ShowWindow(window, SW_SHOWMINNOACTIVE);
            assert!(!can_be_seen(window), "minimized");
            DestroyWindow(window).unwrap();
            assert!(!can_be_seen(window), "gone");
        }
    }
}
