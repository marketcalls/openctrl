//! Which apps run, which one is in front, and what windows there are. Asks the system, not the apps.

use super::ax::Element;
use libc::{PROC_PIDTBSDINFO, c_int, proc_bsdinfo, proc_pidinfo, proc_pidpath};
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSPasteboard, NSPasteboardNameDrag, NSRunningApplication,
    NSWorkspace,
};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect,
};
use objc2_core_graphics::{
    CGError, CGGetDisplaysWithPoint, CGRectMakeWithDictionaryRepresentation,
    CGWindowListCopyWindowInfo, CGWindowListCreate, CGWindowListCreateDescriptionFromArray,
    CGWindowListOption, kCGNullWindowID, kCGWindowBounds, kCGWindowLayer, kCGWindowName,
    kCGWindowNumber, kCGWindowOwnerPID,
};
use objc2_foundation::{NSBundle, NSString, NSURL};
use objc2_uniform_type_identifiers::UTType;
use openctrl_core::drawing::Spot;
use openctrl_core::screen::{Place, Running, visible};
use std::collections::HashMap;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::{process, ptr};

/// A window as the system lists it, from the front to the back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listed {
    pub number: u32,
    pub pid: u32,
    /// 0 for ordinary windows. Menus, panels and alerts are above.
    pub layer: i64,
    pub place: Place,
}

/// Bars and other things that are no window of their own are smaller.
pub const SMALLEST: f32 = 60.0;

pub fn is_on_a_display((x, y): Spot) -> bool {
    #[cfg(test)]
    if let Some(displays) = super::fake::displays() {
        let holds = |it: &Place| {
            (it.x..it.x + it.width).contains(&x) && (it.y..it.y + it.height).contains(&y)
        };
        return displays.iter().any(holds);
    }
    let mut count = 0;
    let point = CGPoint::new(x.into(), y.into());
    // SAFETY: `count` is a valid place for the answer, and without a list the system only counts.
    let error = unsafe { CGGetDisplaysWithPoint(point, 0, ptr::null_mut(), &mut count) };
    count > 0 || error != CGError::Success
}

/// Has the keyboard while the pointer is over on a tablet or on another computer. It shows nothing on this Mac, so whoever speaks
/// to it means the app that they see here.
const FOR_ANOTHER_DEVICE: &str = "com.apple.universalcontrol";

/// Whether a person can work in this app. In openctrl itself they cannot, because its bar only floats above the app in front.
pub fn is_worked_in(pid: u32) -> bool {
    pid != process::id() && bundle(pid).as_deref() != Some(FOR_ANOTHER_DEVICE)
}

/// Its id as the system knows it, without reading any file.
pub fn bundle(pid: u32) -> Option<String> {
    #[cfg(test)]
    if let Some(app) = super::fake::running(pid) {
        return Some(app.id);
    }
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid.cast_signed())?;
    Some(app.bundleIdentifier()?.to_string())
}

/// The app that has the keyboard.
pub fn front_pid() -> Option<u32> {
    let us = process::id();
    // A dialog of the system belongs to a process that never becomes the front app but takes the keys.
    if let Some(pid) = keyboard_pid().filter(|pid| is_worked_in(*pid)) {
        return Some(pid);
    }
    // This answer can be old if no event loop runs, so the app has to confirm it.
    let shown = active_pid();
    let mut asked = Vec::new();
    let listed: Vec<_> = windows().into_iter().filter(|it| it.layer == 0).collect();
    let mut others = shown.into_iter().chain(listed.iter().map(|it| it.pid));
    let front = others.find(|pid| {
        let new = *pid != us && !asked.contains(pid);
        asked.push(*pid);
        new && is_front(*pid)
    });
    // Then the person means the next one behind it.
    let is_window = |it: &&Listed| it.place.width >= SMALLEST && it.place.height >= SMALLEST;
    let mut next = listed.iter().filter(is_window).map(|it| it.pid);
    front.or_else(|| next.find(|pid| *pid != us).filter(|_| is_none_active()))
}

fn keyboard_pid() -> Option<u32> {
    let app = Element::whole_system().one("AXFocusedApplication");
    app.and_then(|it| it.pid())
}

/// Whether a window of openctrl itself has the keyboard, or another device. With the settings of openctrl no app is in front then,
/// but with its bar one still is.
fn is_none_active() -> bool {
    let active = keyboard_pid().or_else(active_pid);
    active.is_some_and(|pid| !is_worked_in(pid))
}

/// Whether that keeps this app from being the one in front.
pub fn is_kept_behind(pid: u32) -> bool {
    !is_front(pid) && is_none_active()
}

/// The app that the system calls the active one.
fn active_pid() -> Option<u32> {
    #[cfg(test)]
    if super::fake::is_on() {
        return None;
    }
    let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
    Some(app.processIdentifier().cast_unsigned())
}

pub fn is_front(pid: u32) -> bool {
    Element::app(pid).flag("AXFrontmost") == Some(true)
}

/// All that are on the screen now.
pub fn windows() -> Vec<Listed> {
    #[cfg(test)]
    if let Some(windows) = super::fake::windows() {
        return windows;
    }
    let windows = described(CGWindowListOption::OptionOnScreenOnly);
    windows.filter_map(|window| listed(&window)).collect()
}

/// The titles of the windows on the screen, by the number of the window. Nothing without the permission to record the screen.
pub fn titles() -> HashMap<u32, String> {
    #[cfg(test)]
    if super::fake::is_on() {
        return HashMap::new();
    }
    let titles = windows_with_titles().into_iter();
    titles
        .map(|(window, title)| (window.number, title))
        .collect()
}

/// Both with one question, for somebody who asks ten times a second.
pub fn windows_with_titles() -> Vec<(Listed, String)> {
    let windows = described(CGWindowListOption::OptionOnScreenOnly);
    let both = |it: CFRetained<About>| Some((listed(&it)?, title(&it).unwrap_or_default()));
    windows.filter_map(both).collect()
}

/// Also those on other desktops, those that are put away, and those that were never shown yet.
pub fn windows_everywhere() -> Vec<Listed> {
    let windows = described(CGWindowListOption::OptionAll);
    windows.filter_map(|it| listed(&it)).collect()
}

/// These windows, as far as there are any with such a number, wherever they are.
pub fn windows_with(numbers: &[u32]) -> Vec<(Listed, String)> {
    let mut all: Vec<*const c_void> = numbers
        .iter()
        .map(|it| ptr::without_provenance(*it as usize))
        .collect();
    // SAFETY: the system wants the numbers themselves where a list otherwise has pointers, so nothing is kept alive or freed, and
    // the list copies them: https://developer.apple.com/documentation/coregraphics/cgwindowlistcreatedescriptionfromarray(_:)
    let numbers =
        unsafe { CFArray::new(None, all.as_mut_ptr(), all.len().cast_signed(), ptr::null()) };
    // SAFETY: a list of numbers, as it was made above.
    let list = unsafe { CGWindowListCreateDescriptionFromArray(numbers.as_deref()) };
    let both = |it: CFRetained<About>| Some((listed(&it)?, title(&it).unwrap_or_default()));
    entries(list).filter_map(both).collect()
}

/// Only the numbers of the windows on the screen, which takes the system much less time.
pub fn window_numbers() -> Vec<u32> {
    let option = CGWindowListOption::OptionOnScreenOnly;
    let Some(list) = CGWindowListCreate(option, kCGNullWindowID) else {
        return Vec::new();
    };
    // SAFETY: documented as a list with the numbers themselves where there are pointers otherwise, and no index is beyond its end.
    let number = |index| unsafe { list.value_at_index(index) }.addr() as u32;
    (0..list.count()).map(number).collect()
}

/// What the system says about a window.
type About = CFDictionary<CFString, CFType>;

/// From the front to the back.
fn described(option: CGWindowListOption) -> impl Iterator<Item = CFRetained<About>> {
    entries(CGWindowListCopyWindowInfo(option, kCGNullWindowID))
}

fn entries(list: Option<CFRetained<CFArray>>) -> impl Iterator<Item = CFRetained<About>> {
    list.into_iter().flat_map(|list| {
        // SAFETY: documented as a list of dictionaries with texts as keys.
        let list = unsafe { CFRetained::cast_unchecked::<CFArray<About>>(list) };
        list.to_vec()
    })
}

fn title(window: &About) -> Option<String> {
    // SAFETY: a constant of the system.
    let title = window.get(unsafe { kCGWindowName })?;
    Some(title.downcast_ref::<CFString>()?.to_string())
}

fn count(window: &About, key: &CFString) -> Option<i64> {
    window.get(key)?.downcast_ref::<CFNumber>()?.as_i64()
}

fn listed(window: &About) -> Option<Listed> {
    // SAFETY: constants of the system.
    let (number, pid, layer, bounds) = unsafe {
        (
            kCGWindowNumber,
            kCGWindowOwnerPID,
            kCGWindowLayer,
            kCGWindowBounds,
        )
    };
    let count = |key| count(window, key);
    let bounds = window.get(bounds)?;
    let mut rect = CGRect::ZERO;
    // SAFETY: the system describes the place of a window with such a dictionary, and `rect` is a valid place for the answer.
    let known = unsafe {
        CGRectMakeWithDictionaryRepresentation(bounds.downcast_ref::<CFDictionary>(), &mut rect)
    };
    known.then_some(Listed {
        number: u32::try_from(count(number)?).ok()?,
        pid: u32::try_from(count(pid)?).ok()?,
        layer: count(layer)?,
        place: Place {
            x: rect.origin.x as f32,
            y: rect.origin.y as f32,
            width: rect.size.width as f32,
            height: rect.size.height as f32,
        },
    })
}

/// The app with this process. One that has just started can be missing from the system's list. Then its files tell who it is.
pub fn running(pid: u32) -> Running {
    #[cfg(test)]
    if let Some(app) = super::fake::running(pid) {
        return app;
    }
    let listed = NSRunningApplication::runningApplicationWithProcessIdentifier(pid.cast_signed());
    let text = |it: Option<objc2::rc::Retained<NSString>>| it.map(|it| it.to_string());
    let name = listed.as_ref().and_then(|it| text(it.localizedName()));
    let id = listed.as_ref().and_then(|it| text(it.bundleIdentifier()));
    let program = program(pid);
    let files = program.as_deref().and_then(app_of);
    let (file_name, file_id) = files.map_or((None, None), |app| describe(&app));
    let path = program.map_or(String::new(), |it| it.to_string_lossy().into_owned());
    let own_name = Path::new(&path)
        .file_name()
        .map(|it| it.to_string_lossy().into_owned());
    Running {
        name: visible(&name.or(file_name).or(own_name).unwrap_or_default()),
        // A program without an app around it has no other name that nobody else can take.
        id: id.or(file_id).unwrap_or(path),
        pid,
    }
}

/// Name and id of the app in this folder.
pub fn describe(app: &Path) -> (Option<String>, Option<String>) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&app.to_string_lossy()));
    let id = NSBundle::bundleWithURL(&url).and_then(|it| it.bundleIdentifier());
    let name = app.file_stem().map(|it| it.to_string_lossy().into_owned());
    (name, id.map(|it| it.to_string()))
}

/// The file that this process runs.
pub fn program(pid: u32) -> Option<PathBuf> {
    #[cfg(test)]
    if super::fake::is_on() {
        return super::fake::program(pid);
    }
    let mut buffer = [0u8; 4096];
    // SAFETY: the pointer and the length describe the same buffer.
    let length = unsafe {
        proc_pidpath(
            pid.cast_signed(),
            buffer.as_mut_ptr().cast(),
            buffer.len() as u32,
        )
    };
    let path = buffer.get(..usize::try_from(length).ok()?)?;
    (!path.is_empty()).then(|| PathBuf::from(String::from_utf8_lossy(path).into_owned()))
}

/// The outermost app that this program is part of.
pub fn app_of(program: &Path) -> Option<PathBuf> {
    let folders = program.ancestors().skip(1);
    let apps = folders.filter(|it| it.extension().is_some_and(|end| end == "app"));
    apps.last().map(Path::to_path_buf)
}

/// The innermost one. A helper can be an app of its own inside of another one.
fn own_app_of(program: &Path) -> Option<&Path> {
    let mut folders = program.ancestors().skip(1);
    folders.find(|it| it.extension().is_some_and(|end| end == "app"))
}

/// Where an app really is. The folder of apps can hold a link to it, and a program that runs only tells the real place.
pub fn real_place(app: &Path) -> PathBuf {
    app.canonicalize().unwrap_or_else(|_| app.into())
}

/// When the process began. A number of a process is used again later, but not with the same start.
pub fn started(pid: u32) -> Option<u64> {
    #[cfg(test)]
    if let Some(started) = super::fake::started(pid) {
        return started;
    }
    // SAFETY: only numbers, for which zero is a valid value.
    let mut info: proc_bsdinfo = unsafe { std::mem::zeroed() };
    let size = size_of::<proc_bsdinfo>() as c_int;
    // SAFETY: the pointer and the size describe the same place.
    let filled = unsafe {
        proc_pidinfo(
            pid.cast_signed(),
            PROC_PIDTBSDINFO,
            0,
            (&raw mut info).cast(),
            size,
        )
    };
    (filled == size).then_some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
}

/// All apps that say they can open web pages, by folder.
pub fn browsers() -> Vec<PathBuf> {
    #[cfg(test)]
    if let Some(browsers) = super::fake::browsers() {
        return browsers;
    }
    let Some(page) = NSURL::URLWithString(&NSString::from_str("https://example.com")) else {
        return Vec::new();
    };
    let apps = NSWorkspace::sharedWorkspace().URLsForApplicationsToOpenURL(&page);
    apps.iter()
        .filter_map(|url| Some(PathBuf::from(url.path()?.to_string())))
        .collect()
}

/// Whether this process belongs to one of these browsers.
pub fn is_one_of(pid: u32, browsers: &[PathBuf]) -> bool {
    let app = program(pid).and_then(|it| app_of(&it));
    app.is_some_and(|it| browsers.contains(&it))
}

/// The browser that opens a page if nobody says which.
pub fn chosen_browser() -> Option<PathBuf> {
    let page = NSURL::URLWithString(&NSString::from_str("https://example.com"))?;
    let app = NSWorkspace::sharedWorkspace().URLForApplicationToOpenURL(&page)?;
    Some(PathBuf::from(app.path()?.to_string()))
}

/// The apps that open files with this ending. The one that opens them if nobody says which is the first.
pub fn for_files(ending: &str) -> Vec<PathBuf> {
    let Some(kind) = UTType::typeWithFilenameExtension(&NSString::from_str(ending)) else {
        return Vec::new();
    };
    let workspace = NSWorkspace::sharedWorkspace();
    let chosen = workspace.URLForApplicationToOpenContentType(&kind);
    let all = workspace.URLsForApplicationsToOpenContentType(&kind);
    let mut apps = Vec::new();
    for url in chosen.into_iter().chain(all.iter()) {
        let app = url.path().map(|it| PathBuf::from(it.to_string()));
        apps.extend(app.filter(|it| !apps.contains(it)));
    }
    apps
}

/// Another number as soon as any app begins to drag something that can go to other windows and apps.
pub fn drags() -> isize {
    #[cfg(test)]
    if let Some(drags) = super::fake::drags() {
        return drags;
    }
    // SAFETY: a constant of the system.
    NSPasteboard::pasteboardWithName(unsafe { NSPasteboardNameDrag }).changeCount()
}

/// Another number as soon as any app copies something.
pub fn copies() -> isize {
    NSPasteboard::generalPasteboard().changeCount()
}

/// Asks the app to quit, as its own menu does. Gives back whether it took the request.
pub fn quit(pid: u32) -> Option<bool> {
    #[cfg(test)]
    if let Some(quit) = super::fake::quit(pid) {
        return Some(quit);
    }
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid.cast_signed())?;
    Some(app.terminate())
}

/// Ends the app without asking it. Gives back whether the system took the request.
pub fn end(pid: u32) -> Option<bool> {
    #[cfg(test)]
    if let Some(ended) = super::fake::end(pid) {
        return Some(ended);
    }
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid.cast_signed())?;
    Some(app.forceTerminate())
}

/// Of everything that runs as an app or shows a window.
fn pids() -> Vec<u32> {
    #[cfg(test)]
    if let Some(pids) = super::fake::pids() {
        return pids;
    }
    let mut pids: Vec<u32> = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .iter()
        .map(|app| app.processIdentifier().cast_unsigned())
        .collect();
    for window in windows() {
        if window.layer == 0 && !pids.contains(&window.pid) {
            pids.push(window.pid);
        }
    }
    pids
}

/// The process that shows the window to open or save a file in which this control has the keyboard. Each app gets one of its own for
/// that from the system. macOS 26 says that what is in such a window belongs to the app, but a key for the app never gets there, not even
/// Escape. So the one that shows it is the one that names the same control.
pub fn panel_with(focus: &Element) -> Option<u32> {
    let names = |pid: &u32| Element::app(*pid).one("AXFocusedUIElement");
    let mut panels = with_id(PANELS).into_iter();
    panels.find(|pid| names(pid).as_ref() == Some(focus))
}

const PANELS: &str = "com.apple.appkit.xpc.openAndSavePanelService";

/// Every process with this id, also one that has just started.
fn with_id(id: &str) -> Vec<u32> {
    #[cfg(test)]
    if let Some(pids) = super::fake::pids() {
        let is_it = |pid: &u32| running(*pid).id == id;
        return pids.into_iter().filter(is_it).collect();
    }
    let id = NSString::from_str(id);
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&id);
    apps.iter()
        .map(|it| it.processIdentifier().cast_unsigned())
        .collect()
}

/// The apps that a person can switch to, also those that show no window right now.
pub fn apps() -> Vec<u32> {
    #[cfg(test)]
    if let Some(pids) = super::fake::pids() {
        return pids;
    }
    let mut apps = NSWorkspace::sharedWorkspace()
        .runningApplications()
        .to_vec();
    apps.retain(|app| app.activationPolicy() == NSApplicationActivationPolicy::Regular);
    apps.iter()
        .map(|app| app.processIdentifier().cast_unsigned())
        .collect()
}

/// All running apps with this name, whatever the case of its letters.
pub fn running_apps(name: &str) -> Vec<Running> {
    let apps = pids().into_iter().map(running);
    apps.filter(|app| app.name.to_lowercase() == name.to_lowercase())
        .collect()
}

/// The same for the app at this place, because it can call itself something else when it runs.
pub fn running_from(app: &Path) -> Vec<Running> {
    let (place, pids) = (real_place(app), pids());
    let is_it = |pid: &u32| program(*pid).is_some_and(|it| own_app_of(&it) == Some(&place));
    let found: Vec<_> = pids.iter().copied().filter(is_it).map(running).collect();
    let id = describe(app).1.filter(|_| found.is_empty());
    let Some(id) = id else { return found };
    // Another copy of it.
    let apps = pids.into_iter().map(running);
    apps.filter(|it| it.id == id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_belongs_to_the_app_around_it() {
        let helper = "/Applications/Mail.app/Contents/Helpers/Sub.app/Contents/MacOS/Sub";
        assert_eq!(
            app_of(Path::new(helper)),
            Some(PathBuf::from("/Applications/Mail.app"))
        );
        assert_eq!(app_of(Path::new("/usr/bin/true")), None);
    }

    /// Only the list of the system is read, and nothing of what the windows show. A computer without a screen has none.
    #[test]
    fn the_same_windows_can_be_asked_for_in_every_way() {
        let numbers = window_numbers();
        let known = windows_with(&numbers);
        for (window, _) in &known {
            assert!(numbers.contains(&window.number), "{window:?}");
        }
        // Windows open and close meanwhile, and each list is from another moment.
        assert!(known.len() * 10 >= numbers.len() * 8, "{}", known.len());
        let everywhere = windows_everywhere();
        assert!(everywhere.len() * 10 >= numbers.len() * 8);
        assert_eq!(windows_with(&[]), []);
        assert_eq!(windows_with(&[u32::MAX]), []);
    }

    #[test]
    fn a_program_that_the_system_does_not_list_still_has_a_name() {
        // This test itself is no app, just like an app that has only just started.
        let us = running(process::id());
        assert!(us.name.starts_with("openctrl_desktop"), "{}", us.name);
        assert!(us.id.ends_with(&us.name));
        assert_eq!(us.pid, process::id());
        assert_eq!(running(i32::MAX.cast_unsigned()).name, "");
    }

    #[test]
    fn the_start_tells_two_processes_with_the_same_number_apart() {
        let start = started(process::id());
        assert!(start.is_some());
        assert_eq!(start, started(process::id()));
        assert_eq!(started(i32::MAX.cast_unsigned()), None);
    }

    #[test]
    fn every_mac_has_a_browser() {
        let browsers = browsers();
        assert!(!browsers.is_empty());
        assert!(browsers.contains(&chosen_browser().unwrap()));
        let (name, id) = describe(&chosen_browser().unwrap());
        assert!(name.is_some() && id.is_some());
    }
}
