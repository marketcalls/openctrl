//! Processes, their windows and their names.

use super::apps::parents;
use super::monitors::Monitor;
use super::names::{self, Traits, is_app_window, is_app_window_anywhere, program_id, program_name};
use super::points::{Area, Scale};
use super::same::Shown;
use super::solid;
use super::uia::{ABOVE_US, from_rect};
use openctrl_core::screen::{InFront, Running, Trouble, visible};
use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::process;
use windows::Win32::Foundation::{
    CloseHandle, E_ACCESSDENIED, FILETIME, HANDLE, HWND, LPARAM, POINT, PROPERTYKEY, RECT,
    WIN32_ERROR,
};
use windows::Win32::Graphics::Dwm::{
    DWM_CLOAKED_SHELL, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWINDOWATTRIBUTE,
    DwmGetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GDI_REGION_TYPE, GetMonitorInfoW, GetWindowRgnBox, HDC, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromPoint,
    MonitorFromWindow,
};
use windows::Win32::Security::{
    GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TOKEN_MANDATORY_LABEL,
    TOKEN_QUERY, TokenIntegrityLevel,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::{
    GetApplicationUserModelId, GetPackageFamilyName, GetPackageFullName, GetPackagePathByFullName,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_VALUE_TYPE, RRF_RT_REG_SZ,
    RegCloseKey, RegEnumKeyExW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, QueryFullProcessImageNameW,
    TerminateProcess,
};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetThreadDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME,
    AssocQueryStringW, IVirtualDesktopManager, VirtualDesktopManager,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, GA_ROOT, GA_ROOTOWNER, GW_OWNER, GWL_EXSTYLE, GWL_STYLE,
    GetAncestor, GetClassNameW, GetForegroundWindow, GetLastActivePopup,
    GetLayeredWindowAttributes, GetWindow, GetWindowDisplayAffinity, GetWindowLongPtrW,
    GetWindowRect, GetWindowThreadProcessId, InternalGetWindowText, IsHungAppWindow, IsIconic,
    IsWindow, IsWindowVisible, LAYERED_WINDOW_ATTRIBUTES_FLAGS, LWA_ALPHA, WS_EX_APPWINDOW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WindowFromPoint,
};
use windows::core::{BOOL, GUID, HSTRING, PCWSTR, PWSTR, w};

/// What the safety rules know openctrl by, on every system. They let nothing touch it.
const OWN: &str = "io.github.marketcalls.openctrl";

/// From now on every place on this thread is in real pixels, whatever the app around it asked for. Otherwise Windows gives a
/// program that knows nothing of scaling other numbers than UI Automation does.
pub fn count_in_pixels() {
    // SAFETY: changes only this thread. Every supported version of Windows knows this kind of counting.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// All windows that belong to no other one, from the front to the back.
pub fn windows() -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    let place = LPARAM(&raw mut found as isize);
    // SAFETY: `add` gets the place of the list, which lives until the call returns.
    let _ = unsafe { EnumWindows(Some(add), place) };
    found
}

/// All windows inside this one.
pub fn windows_in(window: HWND) -> Vec<HWND> {
    let mut found: Vec<HWND> = Vec::new();
    let place = LPARAM(&raw mut found as isize);
    // SAFETY: `add` gets the place of the list, which lives until the call returns.
    let _ = unsafe { EnumChildWindows(Some(window), Some(add), place) };
    found
}

unsafe extern "system" fn add(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: both callers pass the place of a list that only they use.
    unsafe { &mut *(found.0 as *mut Vec<HWND>) }.push(window);
    true.into()
}

/// The window in front, as a person sees it. If that is only the invisible page of an app, it is the window of this app.
pub fn front_window() -> Option<HWND> {
    foreground().map(|it| around_the_page(it).unwrap_or(it))
}

/// The window in front, as Windows counts it.
pub fn foreground() -> Option<HWND> {
    // SAFETY: takes nothing and only reads a state.
    let window = unsafe { GetForegroundWindow() };
    (!window.is_invalid()).then_some(window)
}

/// The app window that this window with a page is a part of. Some apps paint their page themselves, and the page has a window of its
/// own besides that, without an owner. It is invisible and lies exactly in the one of the app. It comes to the front if something on
/// the page gets the focus through the interface for screen readers.
pub fn around_the_page(page: HWND) -> Option<HWND> {
    if !is_invisible(page) {
        return None;
    }
    let (_, process) = thread_and_process(page);
    let program = program_id(&program(process)?);
    if !names::shows_pages(&program) {
        return None;
    }
    let mut below = windows().into_iter().skip_while(|it| *it != page).skip(1);
    let window = below.find(|it| is_app_window(&traits(*it)))?;
    let (starter, areas) = (starter(process)?, (outer(page)?, outer(window)?));
    names::is_page_of(&program, starter, areas.0, app_of(window), areas.1).then_some(window)
}

/// The process that started this one, if it still runs. This is asked before every letter, and it never changes, so the last answer
/// is kept.
fn starter(pid: u32) -> Option<u32> {
    thread_local! {
        static LAST: Cell<Option<((u32, u64), u32)>> = const { Cell::new(None) };
    }
    let this = (pid, started(pid)?);
    if let Some((_, starter)) = LAST.get().filter(|(it, _)| *it == this) {
        return Some(starter);
    }
    let (_, starter) = parents().into_iter().find(|(it, _)| *it == pid)?;
    // Otherwise it has ended, and another process got its number.
    let was_there = started(starter)? <= this.1;
    was_there.then(|| {
        LAST.set(Some((this, starter)));
        starter
    })
}

pub fn in_front(window: HWND) -> InFront {
    InFront {
        pid: app_of(window),
        window: number(window),
    }
}

/// The window that a click on this pixel would reach.
pub fn at((x, y): (i32, i32)) -> Option<HWND> {
    // SAFETY: only reads a state.
    let window = unsafe { WindowFromPoint(POINT { x, y }) };
    (!window.is_invalid()).then(|| root(window))
}

pub fn is_on_a_display((x, y): (i32, i32)) -> bool {
    // SAFETY: only reads a state.
    let display = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) };
    !display.is_invalid()
}

pub fn exists(window: HWND) -> bool {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { IsWindow(Some(window)) }.as_bool()
}

pub fn is_visible(window: HWND) -> bool {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { IsWindowVisible(window) }.as_bool()
}

pub fn is_minimized(window: HWND) -> bool {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { IsIconic(window) }.as_bool()
}

pub fn is_enabled(window: HWND) -> bool {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { IsWindowEnabled(window) }.as_bool()
}

pub fn owner(window: HWND) -> Option<HWND> {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { GetWindow(window, GW_OWNER) }.ok()
}

/// The window that this one is a part of, or itself.
pub fn root(window: HWND) -> HWND {
    // SAFETY: only reads a state, and any number is allowed.
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    if root.is_invalid() { window } else { root }
}

/// The window of the app that this one belongs to, over as many others as there are in between, or itself.
pub fn root_owner(window: HWND) -> Option<HWND> {
    // SAFETY: only reads a state, and any number is allowed.
    let owner = unsafe { GetAncestor(window, GA_ROOTOWNER) };
    (!owner.is_invalid()).then_some(owner)
}

/// The number that stands for a window outside of this module.
pub fn number(window: HWND) -> u64 {
    window.0.addr() as u64
}

pub fn style(window: HWND) -> u32 {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { GetWindowLongPtrW(window, GWL_STYLE) as u32 }
}

/// Its thread and its process.
pub fn thread_and_process(window: HWND) -> (u32, u32) {
    let mut pid = 0;
    // SAFETY: only reads a state, and `pid` is a valid place for the answer.
    let thread = unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
    (thread, pid)
}

/// What the system has noted as its title. Asks not the app, which may hang.
pub fn title(window: HWND) -> String {
    let mut text = [0; 512];
    // SAFETY: only reads a state, and Windows is told how long `text` is.
    let length = unsafe { InternalGetWindowText(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

pub fn class(window: HWND) -> String {
    let mut text = [0; 256];
    // SAFETY: only reads a state, and Windows is told how long `text` is.
    let length = unsafe { GetClassNameW(window, &mut text) };
    String::from_utf16_lossy(&text[..usize::try_from(length).unwrap_or(0)])
}

pub fn traits(window: HWND) -> Traits {
    // SAFETY: only reads a state, and any number is allowed.
    let kind = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 };
    let has = |one: u32| kind & one != 0;
    Traits {
        visible: is_visible(window),
        cloaked: is_cloaked(window),
        elsewhere: false,
        has_owner: owner(window).is_some(),
        is_tool: has(WS_EX_TOOLWINDOW.0),
        never_active: has(WS_EX_NOACTIVATE.0),
        is_app: has(WS_EX_APPWINDOW.0),
        titled: !title(window).is_empty(),
        class: class(window),
    }
}

/// Whether its app has not listened to Windows for some seconds.
pub fn is_hung(window: HWND) -> bool {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { IsHungAppWindow(window) }.as_bool()
}

/// Whether nobody can see this window, because all of it is transparent.
pub fn is_invisible(window: HWND) -> bool {
    let (mut alpha, mut told) = (u8::MAX, LAYERED_WINDOW_ATTRIBUTES_FLAGS::default());
    // SAFETY: both are valid places for the answers.
    let has_any =
        unsafe { GetLayeredWindowAttributes(window, None, Some(&mut alpha), Some(&mut told)) };
    has_any.is_ok() && told & LWA_ALPHA == LWA_ALPHA && alpha == 0
}

/// Whether Windows shows the window nowhere, although it counts as visible.
pub fn is_cloaked(window: HWND) -> bool {
    about::<u32>(window, DWMWA_CLOAKED).is_some_and(|it| it != 0)
}

/// Whether the window is on another virtual desktop of the person. Windows hides the window of an app from the store that a
/// person has closed in much the same way, so all of these signs have to be there. If in doubt it is not.
pub fn is_elsewhere(window: HWND) -> bool {
    if about::<u32>(window, DWMWA_CLOAKED) != Some(DWM_CLOAKED_SHELL) {
        return false;
    }
    // SAFETY: only asks. Without COM on this thread there is only an error.
    unsafe {
        let desktops: Result<IVirtualDesktopManager, _> =
            CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL);
        desktops.is_ok_and(|it| {
            let is_here = it.IsWindowOnCurrentVirtualDesktop(window);
            let desktop = it.GetWindowDesktopId(window);
            is_here.is_ok_and(|it| !it.as_bool()) && desktop.is_ok_and(|it| it != GUID::zeroed())
        })
    }
}

/// The question that this window waits for, or the window itself. A classic question is a window of its own and switches off the
/// one that it belongs to.
pub fn asking(window: HWND) -> HWND {
    if is_enabled(window) {
        return window;
    }
    // SAFETY: a window that is gone only gives an error.
    let last = unsafe { GetLastActivePopup(window) };
    if is_visible(last) { last } else { window }
}

/// `T` has to be the type that Windows gives for this.
fn about<T: Default>(window: HWND, what: DWMWINDOWATTRIBUTE) -> Option<T> {
    let mut value = T::default();
    let place = (&raw mut value).cast::<c_void>();
    let size = size_of::<T>() as u32;
    // SAFETY: `place` is valid for `size` bytes, and Windows refuses if that is not what it wants to write.
    unsafe { DwmGetWindowAttribute(window, what, place, size) }.ok()?;
    Some(value)
}

/// As Windows counts it, with the invisible borders.
pub fn outer(window: HWND) -> Option<Area> {
    let mut area = RECT::default();
    // SAFETY: `area` is a valid place for the answer.
    unsafe { GetWindowRect(window, &mut area) }.ok()?;
    Some(from_rect(area))
}

/// As a person sees it.
pub fn seen(window: HWND) -> Option<Area> {
    let frame = about::<RECT>(window, DWMWA_EXTENDED_FRAME_BOUNDS).map(from_rect);
    frame.filter(|it| !it.is_empty()).or_else(|| outer(window))
}

pub fn display(window: HWND) -> HMONITOR {
    // SAFETY: only reads a state, and any number is allowed.
    unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) }
}

/// All of a display, and the part without the task bar.
pub fn areas(display: HMONITOR) -> Option<(Area, Area)> {
    let mut about = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: `about` is a valid place for the answer and says how large it is.
    let known = unsafe { GetMonitorInfoW(display, &mut about) }.as_bool();
    known.then(|| (from_rect(about.rcMonitor), from_rect(about.rcWork)))
}

/// How the display that this window is on counts. See `points`.
pub fn scale(window: HWND) -> Scale {
    scale_of(display(window))
}

fn scale_of(display: HMONITOR) -> Scale {
    let (mut across, mut down) = (0, 0);
    // SAFETY: both are valid places for the answer.
    let asked = unsafe { GetDpiForMonitor(display, MDT_EFFECTIVE_DPI, &mut across, &mut down) };
    let factor = if asked.is_ok() && across > 0 {
        across as f32 / 96.0
    } else {
        1.0
    };
    let corner = areas(display).map_or((0, 0), |(all, _)| (all.left, all.top));
    Scale { corner, factor }
}

/// All displays, the main one first.
pub fn monitors() -> Vec<Monitor> {
    let mut found: Vec<HMONITOR> = Vec::new();
    let place = LPARAM(&raw mut found as isize);
    // SAFETY: `add_display` gets the place of the list, which lives until the call returns.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(add_display), place) };
    let monitors = found.into_iter().filter_map(|it| {
        let (area, _) = areas(it)?;
        let scale = scale_of(it);
        Some(Monitor { area, scale })
    });
    let mut monitors: Vec<Monitor> = monitors.collect();
    // Windows counts from the top left corner of the main one.
    monitors.sort_by_key(|it| (it.area.left, it.area.top) != (0, 0));
    monitors
}

unsafe extern "system" fn add_display(
    display: HMONITOR,
    _: HDC,
    _: *mut RECT,
    found: LPARAM,
) -> BOOL {
    // SAFETY: `monitors` passes the place of a list that only it uses.
    unsafe { &mut *(found.0 as *mut Vec<HMONITOR>) }.push(display);
    true.into()
}

/// Whether nothing behind this window can be seen through it in a picture, as far as Windows knows.
pub fn is_solid(window: HWND) -> bool {
    let (mut shape, mut affinity) = (RECT::default(), 0);
    let (mut alpha, mut told) = (0, LAYERED_WINDOW_ATTRIBUTES_FLAGS::default());
    // SAFETY: only reads states. Any number is allowed for a window, and the rest are valid places for the answers. A window that says
    // for each pixel how thin it is gives an error for all of it.
    let (style, form, wants, layer) = unsafe {
        (
            GetWindowLongPtrW(window, GWL_EXSTYLE) as u32,
            GetWindowRgnBox(window, &mut shape),
            GetWindowDisplayAffinity(window, &mut affinity),
            GetLayeredWindowAttributes(window, None, Some(&mut alpha), Some(&mut told)),
        )
    };
    solid::is_solid(&solid::About {
        style,
        has_shape: form != GDI_REGION_TYPE(0),
        affinity: wants.is_ok().then_some(affinity),
        alpha: (layer.is_ok() && told == LWA_ALPHA).then_some(alpha),
    })
}

/// A handle that is closed again.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: opened by this program and closed once.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn open(pid: u32) -> Option<Owned> {
    // SAFETY: only asks. A process that does not exist gives an error.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) };
    process.ok().map(Owned)
}

/// The file that runs in this process.
pub fn program(pid: u32) -> Option<String> {
    let process = open(pid)?;
    let mut path = vec![0; 32_768];
    let mut length = path.len() as u32;
    let place = PWSTR(path.as_mut_ptr());
    // SAFETY: `place` is valid for `length` characters.
    unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, place, &mut length) }
        .ok()?;
    Some(String::from_utf16_lossy(path.get(..length as usize)?))
}

/// The id of an app from the store, if this process is really a program of its package.
fn store_id(pid: u32) -> Option<String> {
    let process = open(pid)?;
    // SAFETY: each place is valid for the length that is given with it.
    let (id, family, package) = unsafe {
        (
            long_text(|length, place| GetApplicationUserModelId(process.0, length, Some(place)))?,
            long_text(|length, place| GetPackageFamilyName(process.0, length, Some(place)))?,
            long_text(|length, place| GetPackageFullName(process.0, length, Some(place)))?,
        )
    };
    // SAFETY: as above.
    let folder = long_text(|length, place| unsafe {
        GetPackagePathByFullName(&HSTRING::from(&package), length, Some(place))
    })?;
    let of_family = id.split('!').next()?.eq_ignore_ascii_case(&family);
    let is_it = of_family && names::is_in_package(&program(pid)?, &folder, &package);
    (is_it && names::is_from_store(&id)).then_some(id)
}

/// Lets a function of the system fill a text. Nothing if it fails or if there is none.
fn long_text(fill: impl Fn(&mut u32, PWSTR) -> WIN32_ERROR) -> Option<String> {
    let mut text = [0; 1024];
    let mut length = text.len() as u32;
    let error = fill(&mut length, PWSTR(text.as_mut_ptr()));
    let end = text.iter().position(|it| *it == 0)?;
    (error.is_ok() && end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}

/// What an app has noted on its window for the task bar: which entry of the Start menu it belongs to, and what it is called.
const ENTRY: u32 = 5;
const CALLED: u32 = 4;

fn noted(window: HWND, pid: u32) -> Option<String> {
    let what = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
        pid,
    };
    // SAFETY: only asks. The text is copied before the value is given back.
    let text = unsafe {
        let about: IPropertyStore = SHGetPropertyStoreForWindow(window).ok()?;
        about.GetValue(&what).ok()?.to_string()
    };
    Some(text).filter(|it| !it.is_empty())
}

/// The entry of the Start menu that a window says it belongs to, in small letters. Empty if it says none, as most do.
pub fn entry(window: HWND) -> String {
    noted(window, ENTRY).unwrap_or_default().to_lowercase()
}

/// What the frame around an app from the store says about it. The app itself can be asleep, and then nothing of it is inside.
fn framed_id(frame: HWND) -> Option<String> {
    noted(frame, ENTRY).filter(|it| names::is_from_store(it))
}

/// What a person calls an app that a browser made out of a website. Not its title, which the website can change at any time.
fn website_name(window: HWND) -> Option<String> {
    // One with this sign is no name, but says where to find it.
    let called = noted(window, CALLED).filter(|it| !it.starts_with('@'))?;
    Some(visible(&called)).filter(|it| !it.is_empty())
}

/// When this process began. Another one can get the same number later.
pub fn started(pid: u32) -> Option<u64> {
    let process = open(pid)?;
    let [mut began, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: all four are valid places for the answers.
    unsafe { GetProcessTimes(process.0, &mut began, &mut ended, &mut kernel, &mut user) }.ok()?;
    let has_ended = ended.dwLowDateTime != 0 || ended.dwHighDateTime != 0;
    let time = u64::from(began.dwHighDateTime) << 32 | u64::from(began.dwLowDateTime);
    (!has_ended).then_some(time)
}

/// How much Windows trusts a process. Higher for those that run as administrator.
fn trust(pid: u32) -> Option<u32> {
    let process = open(pid)?;
    let mut token = HANDLE::default();
    // SAFETY: `token` is a valid place for the answer.
    unsafe { OpenProcessToken(process.0, TOKEN_QUERY, &mut token) }.ok()?;
    let token = Owned(token);
    // Aligned for the numbers and places in it, and large enough for every answer.
    let mut answer = [0_u64; 16];
    let (place, size) = (answer.as_mut_ptr(), size_of_val(&answer) as u32);
    let mut length = 0;
    // SAFETY: `place` is valid for `size` bytes. The answer begins with a label, whose place lies in the same answer, and the
    // last number of an id for trust is the level.
    unsafe {
        let place = Some(place.cast::<c_void>());
        GetTokenInformation(token.0, TokenIntegrityLevel, place, size, &mut length).ok()?;
        let label = &*answer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
        let count = *GetSidSubAuthorityCount(label.Label.Sid);
        Some(*GetSidSubAuthority(
            label.Label.Sid,
            u32::from(count).checked_sub(1)?,
        ))
    }
}

/// Whether Windows keeps openctrl away from this process, because it may do more than openctrl itself.
pub fn is_above_us(pid: u32) -> bool {
    match (trust(pid), trust(process::id())) {
        (Some(other), Some(ours)) => other > ours,
        // A process that may not even be asked, of another person or of the system. One that is gone is no reason to complain.
        (None, _) => program(pid).is_none() && !is_gone(pid),
        (Some(_), None) => false,
    }
}

/// Ends the program without asking it.
pub fn end(pid: u32) -> Result<(), Trouble> {
    // SAFETY: only this process is ended, and the handle is closed afterwards.
    let ended = unsafe {
        OpenProcess(PROCESS_TERMINATE, false, pid)
            .and_then(|process| TerminateProcess(Owned(process).0, 1))
    };
    ended.map_err(|error| match error.code() {
        E_ACCESSDENIED => Trouble::OutOfReach(ABOVE_US.into()),
        _ => Trouble::Failed("Windows did not end the app.".into()),
    })
}

pub fn is_gone(pid: u32) -> bool {
    use windows::Win32::Foundation::E_INVALIDARG;
    // SAFETY: only asks.
    match unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) } {
        Ok(process) => {
            drop(Owned(process));
            started(pid).is_none()
        }
        Err(error) => error.code() == E_INVALIDARG,
    }
}

/// Whether this process belongs to openctrl.
pub fn is_own(pid: u32) -> bool {
    pid == process::id()
}

/// Names that take a moment to find out.
#[derive(Default)]
pub struct Programs {
    names: HashMap<String, String>,
}

impl Programs {
    /// The app that shows this window. An empty id means that nobody knows, and then the safety rules ask.
    pub fn of(&mut self, window: HWND) -> Running {
        let app = self.running(app_of(window));
        match class(window).as_str() {
            // Windows says that such a window belongs to the program inside, which can be any.
            CONSOLE if !is_own(app.pid) => Running {
                id: "conhost.exe".into(),
                ..app
            },
            FRAME if app.id.is_empty() => Running {
                id: framed_id(window).unwrap_or_default().to_lowercase(),
                name: title(window),
                ..app
            },
            _ if names::is_made_of_a_website(&entry(window), &app.id) => Running {
                name: website_name(window).unwrap_or(app.name),
                ..app
            },
            _ => app,
        }
    }

    pub fn running(&mut self, pid: u32) -> Running {
        let path = program(pid).unwrap_or_default();
        let id = match store_id(pid) {
            _ if is_own(pid) => OWN.into(),
            Some(id) => id.to_lowercase(),
            None => program_id(&path),
        };
        // It only draws the frame around other apps and never is the app itself.
        let id = Some(id).filter(|it| it != "applicationframehost.exe");
        let id = id.unwrap_or_default();
        let name = self
            .names
            .entry(path)
            .or_insert_with_key(|path| said_by(path));
        Running {
            name: name.clone(),
            id,
            pid,
        }
    }
}

/// What the makers of a program wrote into it as its name.
pub fn said_by(path: &str) -> String {
    let described = description(path).map(|it| visible(&it));
    let described = described.filter(|it| !it.is_empty());
    described.unwrap_or_else(|| program_name(path))
}

fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: every place is valid for the size that is given with it, and what `VerQueryValueW` points to lies in `about`.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 {
            return None;
        }
        let mut about = vec![0_u8; size as usize];
        let place = about.as_mut_ptr().cast::<c_void>();
        GetFileVersionInfoW(&path, None, size, place).ok()?;
        let (mut found, mut length) = (std::ptr::null_mut::<c_void>(), 0);
        let languages = w!("\\VarFileInfo\\Translation");
        if !VerQueryValueW(place, languages, &mut found, &mut length).as_bool() || length < 4 {
            return None;
        }
        let [language, letters] = found.cast::<[u16; 2]>().read_unaligned();
        let name = HSTRING::from(format!(
            "\\StringFileInfo\\{language:04x}{letters:04x}\\FileDescription"
        ));
        let known = VerQueryValueW(place, &name, &mut found, &mut length).as_bool();
        if !known || length < 2 {
            return None;
        }
        PCWSTR(found.cast::<u16>()).to_string().ok()
    }
}

/// The process of the app that shows this window. Apps from the store are shown inside a window that belongs to the system.
pub fn app_of(window: HWND) -> u32 {
    let (_, pid) = thread_and_process(window);
    if class(window) != FRAME {
        return pid;
    }
    let mut inside = windows_in(window)
        .into_iter()
        .map(|it| thread_and_process(it).1);
    inside.find(|it| *it != pid && *it != 0).unwrap_or(pid)
}

/// A window of the system around an app from the store.
pub const FRAME: &str = "ApplicationFrameWindow";
/// A window of the system around a program that writes only lines of text.
pub const CONSOLE: &str = "ConsoleWindowClass";

/// What a person calls the windows of the apps, from the front to the back. Only those on this virtual desktop.
pub fn app_windows() -> Vec<HWND> {
    let mut windows = windows();
    windows.retain(|it| is_app_window(&traits(*it)));
    windows
}

/// The same with those on the other virtual desktops, which come last.
pub fn app_windows_anywhere() -> Vec<HWND> {
    let mut windows = windows();
    windows.retain(|it| {
        let traits = traits(*it);
        is_app_window_anywhere(&Traits {
            elsewhere: traits.cloaked && is_elsewhere(*it),
            ..traits
        })
    });
    windows.sort_by_key(|it| is_cloaked(*it));
    windows
}

/// The same again, with what is known about the app of each. Without openctrl's own.
pub fn shown(programs: &mut Programs) -> Vec<Shown<HWND>> {
    let mut windows = app_windows_anywhere();
    windows.retain(|it| !is_own(app_of(*it)));
    let about = |window: HWND| {
        let inside = programs.running(app_of(window));
        Shown {
            window,
            app: programs.of(window),
            entry: entry(window),
            inside: inside.id,
            program: inside.name,
            file: program(app_of(window)).unwrap_or_default(),
        }
    };
    windows.into_iter().map(about).collect()
}

/// Something about the program that opens web pages.
fn for_pages(what: ASSOCSTR) -> Option<String> {
    let mut text = vec![0; 1024];
    let mut length = text.len() as u32;
    // SAFETY: the place is valid for `length` characters.
    unsafe {
        let place = Some(PWSTR(text.as_mut_ptr()));
        AssocQueryStringW(
            ASSOCF_NONE,
            what,
            w!("https"),
            w!("open"),
            place,
            &mut length,
        )
        .ok()
        .ok()?;
    }
    let end = text.iter().position(|it| *it == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}

/// The browser that the person chose, without a process.
pub fn chosen_browser() -> Running {
    let program = for_pages(ASSOCSTR_EXECUTABLE);
    // An app from the store is started by Windows. A program that is started itself can call itself anything.
    let starts_itself = |it: &String| program_id(it) != "launchwinapp.exe";
    let from_store = match program.as_ref().is_some_and(starts_itself) {
        true => None,
        false => for_pages(ASSOCSTR_APPID).filter(|it| names::is_from_store(it)),
    };
    let id = from_store.map(|it| it.to_lowercase());
    let name = for_pages(ASSOCSTR_FRIENDLYAPPNAME).map(|name| visible(&name));
    Running {
        name: name
            .or_else(|| program.as_deref().map(said_by))
            .unwrap_or_default(),
        id: id
            .or_else(|| program.as_deref().map(program_id))
            .unwrap_or_default(),
        pid: 0,
    }
}

/// Its file, unless it is an app from the store.
pub fn browser_program() -> Option<String> {
    for_pages(ASSOCSTR_EXECUTABLE)
}

/// Says which processes are browsers.
#[derive(Default)]
pub struct Browsers(Option<Vec<String>>);

impl Browsers {
    pub fn has(&mut self, pid: u32) -> bool {
        let all = self.0.get_or_insert_with(browsers);
        program(pid).is_some_and(|it| all.contains(&program_id(&it)))
    }

    /// From now on the program that runs in this process is the only browser.
    #[cfg(test)]
    pub fn only(pid: u32) -> Browsers {
        Browsers(program(pid).map(|it| vec![program_id(&it)]))
    }
}

/// The files of all programs that said to Windows that they open web pages.
fn browsers() -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for hive in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        for list in [
            "SOFTWARE\\Clients\\StartMenuInternet",
            "SOFTWARE\\WOW6432Node\\Clients\\StartMenuInternet",
        ] {
            for client in keys_in(hive, list) {
                let command = value(hive, &format!("{list}\\{client}\\shell\\open\\command"), "");
                found.extend(command.as_deref().and_then(program_in));
            }
        }
        for about in values_in(hive, "SOFTWARE\\RegisteredApplications") {
            let handler = value(hive, &format!("{about}\\URLAssociations"), "https");
            let Some(handler) = handler else { continue };
            let command = format!("SOFTWARE\\Classes\\{handler}\\shell\\open\\command");
            let command = value(hive, &command, "");
            found.extend(command.as_deref().and_then(program_in));
        }
    }
    found.extend(for_pages(ASSOCSTR_EXECUTABLE).as_deref().map(program_id));
    found.retain(|it| !it.is_empty());
    found.sort_unstable();
    found.dedup();
    found
}

/// The program at the beginning of a command, such as `"C:\folder\browser.exe" -- "%1"`.
fn program_in(command: &str) -> Option<String> {
    let command = command.trim();
    let path = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => {
            let end = command.to_lowercase().find(".exe")? + 4;
            command.get(..end)?
        }
    };
    Some(program_id(path))
}

pub fn value(hive: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (HSTRING::from(key), HSTRING::from(name));
    let mut text = vec![0_u16; 2048];
    let mut size = size_of_val(text.as_slice()) as u32;
    let place = Some(text.as_mut_ptr().cast::<c_void>());
    // SAFETY: the place is valid for `size` bytes.
    let error = unsafe {
        RegGetValueW(
            hive,
            &key,
            &name,
            RRF_RT_REG_SZ,
            None,
            place,
            Some(&mut size),
        )
    };
    error.ok().ok()?;
    let end = text.iter().position(|it| *it == 0)?;
    Some(String::from_utf16_lossy(&text[..end]))
}

struct Key(HKEY);

impl Key {
    fn open(hive: HKEY, key: &str) -> Option<Key> {
        let mut opened = HKEY::default();
        // SAFETY: `opened` is a valid place for the answer.
        let error =
            unsafe { RegOpenKeyExW(hive, &HSTRING::from(key), None, KEY_READ, &mut opened) };
        error.is_ok().then_some(Key(opened))
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: opened by this program and closed once.
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

fn keys_in(hive: HKEY, key: &str) -> Vec<String> {
    let Some(key) = Key::open(hive, key) else {
        return Vec::new();
    };
    let next = |index| {
        let mut name = [0; 256];
        let mut length = name.len() as u32;
        let place = Some(PWSTR(name.as_mut_ptr()));
        // SAFETY: the place is valid for `length` characters.
        let error =
            unsafe { RegEnumKeyExW(key.0, index, place, &mut length, None, None, None, None) };
        error
            .is_ok()
            .then(|| String::from_utf16_lossy(&name[..length as usize]))
    };
    (0..500).map_while(next).collect()
}

/// The texts in a key, without their names.
fn values_in(hive: HKEY, path: &str) -> Vec<String> {
    let Some(key) = Key::open(hive, path) else {
        return Vec::new();
    };
    let next = |index| {
        let mut name = [0; 256];
        let mut length = name.len() as u32;
        let place = Some(PWSTR(name.as_mut_ptr()));
        let mut kind = REG_VALUE_TYPE::default().0;
        // SAFETY: the places are valid for the length that is given.
        let error = unsafe {
            RegEnumValueW(
                key.0,
                index,
                place,
                &mut length,
                None,
                Some(&mut kind),
                None,
                None,
            )
        };
        error
            .is_ok()
            .then(|| String::from_utf16_lossy(&name[..length as usize]))
    };
    let names = (0..500).map_while(next);
    names.filter_map(|it| value(hive, path, &it)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_known_and_counts_as_openctrl() {
        let pid = process::id();
        assert!(program(pid).unwrap().to_lowercase().ends_with(".exe"));
        assert_eq!(Programs::default().running(pid).id, OWN);
        assert!(started(pid).is_some() && !is_gone(pid));
        assert!(!is_above_us(pid));
    }

    #[test]
    fn a_process_that_does_not_exist_is_gone_and_not_above_us() {
        assert!(is_gone(u32::MAX - 3));
        assert!(!is_above_us(u32::MAX - 3));
        assert_eq!(program(u32::MAX - 3), None);
    }

    #[test]
    fn the_program_is_found_in_a_command() {
        let with_marks = "\"C:\\Program Files\\Web\\Browser.exe\" -- \"%1\"";
        assert_eq!(program_in(with_marks).as_deref(), Some("browser.exe"));
        assert_eq!(program_in("C:\\Web\\b.exe %1").as_deref(), Some("b.exe"));
        assert_eq!(program_in("nothing"), None);
    }

    /// Without this list, a page would count as an ordinary window.
    #[test]
    fn windows_knows_which_programs_are_browsers() {
        assert!(!browsers().is_empty());
        let chosen = chosen_browser();
        assert!(!chosen.id.is_empty(), "{chosen:?}");
    }

    #[test]
    fn a_program_of_windows_says_its_name() {
        let explorer = value(
            HKEY_LOCAL_MACHINE,
            "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion",
            "SystemRoot",
        );
        let path = format!("{}\\explorer.exe", explorer.unwrap());
        assert!(description(&path).is_some());
        assert_eq!(said_by("C:\\nowhere\\My Notes.exe"), "My Notes");
    }

    #[test]
    fn the_first_display_has_a_place_for_windows() {
        // No window at all counts as one on the nearest display.
        let (all, free) = areas(display(HWND::default())).unwrap();
        assert!(!all.is_empty() && !free.is_empty());
        assert!(scale(HWND::default()).factor >= 1.0);
    }
}
