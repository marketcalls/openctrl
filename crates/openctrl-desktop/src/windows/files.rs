//! What the items in the file manager really are. It hides the endings of files, so on the screen a program can look like a
//! document. The file manager itself is asked, and nothing is opened or read.

use super::apps::{own, with_com};
use super::system::class;
use crate::seen::files::{Item, WINDOWS, any_runs, ending, runs};
use crate::seen::words::tidy;
use std::sync::mpsc::channel;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, IDispatch, IServiceProvider};
use windows::Win32::System::SystemServices::{SFGAO_FLAGS, SFGAO_FOLDER, SFGAO_LINK, SFGAO_STREAM};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{
    AssocIsDangerous, CSIDL_DESKTOP, IFolderView, IShellBrowser, IShellItem, IShellItemArray,
    IShellWindows, IWebBrowserApp, SID_STopLevelBrowser, SIGDN, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SVGIO_ALLVIEW, SVGIO_SELECTION, SWC_DESKTOP, SWFO_NEEDDISPATCH,
    ShellWindows,
};
use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
use windows::core::{HSTRING, Interface, Result};

/// The program of the file manager and the desktop.
pub const FILE_MANAGER: &str = "explorer.exe";
/// Until then the person waits for nothing. Without an answer nobody knows.
const LIMIT: Duration = Duration::from_secs(1);
/// As long as the names of rows are at most.
const LONGEST_NAME: usize = 200;

#[derive(Clone, Debug)]
pub enum Which {
    /// All that have this name on the screen. There can be several, such as `setup.txt` and `setup.exe`.
    Called(String),
    /// Everything that is selected, with its names on the screen, if they are known.
    Selected(Vec<String>),
}

/// Whether opening this in the window of the file manager runs something.
pub fn runs_something(window: HWND, which: Which) -> Option<bool> {
    let (send, answer) = channel();
    let window = window.0 as usize;
    // The file manager can hang, and a call to it cannot be given up.
    thread::spawn(move || {
        let end = Instant::now() + LIMIT;
        let window = HWND(window as *mut _);
        let _ = send.send(with_com(|| ask(window, &which, end)));
    });
    answer.recv_timeout(LIMIT).ok().flatten()
}

fn ask(window: HWND, which: &Which, end: Instant) -> Option<bool> {
    let mut all = Vec::new();
    // Every tab is a folder of its own.
    for view in views(window).ok()? {
        // SAFETY: COM is ready on this thread, here and in the functions below.
        let items = |of| unsafe { view.Items::<IShellItemArray>(of) };
        match which {
            Which::Called(name) => {
                let items = list(&items(SVGIO_ALLVIEW).ok()?, end)?;
                all.extend(items.iter().filter(|it| it.is_called(name)).map(File::runs));
            }
            // It is an error if there are none.
            Which::Selected(names) => {
                let items = items(SVGIO_SELECTION).ok();
                let items = items.map_or(Some(Vec::new()), |it| list(&it, end))?;
                if names
                    .iter()
                    .all(|name| items.iter().any(|it| it.is_called(name)))
                {
                    all.extend(items.iter().map(File::runs));
                }
            }
        }
    }
    any_runs(&all)
}

/// The folders that this window shows. Those in hidden tabs are left out.
fn views(window: HWND) -> Result<Vec<IFolderView>> {
    // SAFETY: as above.
    unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        if matches!(class(window).as_str(), "Progman" | "WorkerW") {
            let place = VARIANT::from(CSIDL_DESKTOP as i32);
            let (nothing, mut handle) = (VARIANT::default(), 0);
            let desktop = windows.FindWindowSW(
                &place,
                &nothing,
                SWC_DESKTOP,
                &mut handle,
                SWFO_NEEDDISPATCH,
            )?;
            return Ok(view(&desktop)?.into_iter().collect());
        }
        let mut views = Vec::new();
        for number in 0..windows.Count()? {
            // One that closes at this moment is no longer there.
            let Ok(shown) = windows.Item(&VARIANT::from(number)) else {
                continue;
            };
            let handle = shown.cast::<IWebBrowserApp>().and_then(|it| it.HWND());
            if handle.is_ok_and(|it| it.0 == window.0 as isize) {
                views.extend(view(&shown)?);
            }
        }
        Ok(views)
    }
}

/// Nothing if it is in a tab that is hidden.
fn view(shown: &IDispatch) -> Result<Option<IFolderView>> {
    // SAFETY: as above.
    unsafe {
        let browser: IShellBrowser = shown
            .cast::<IServiceProvider>()?
            .QueryService(&SID_STopLevelBrowser)?;
        let view = browser.QueryActiveShellView()?;
        match IsWindowVisible(view.GetWindow()?).as_bool() {
            true => view.cast().map(Some),
            false => Ok(None),
        }
    }
}

struct File {
    item: Item,
    /// With its ending.
    whole: String,
    shown: String,
}

/// Nothing if the time is over before all are known.
fn list(items: &IShellItemArray, end: Instant) -> Option<Vec<File>> {
    // SAFETY: as above.
    unsafe {
        let mut files = Vec::new();
        for number in 0..items.GetCount().ok()? {
            if Instant::now() > end {
                return None;
            }
            files.push(File::of(&items.GetItemAt(number).ok()?));
        }
        Some(files)
    }
}

impl File {
    fn of(item: &IShellItem) -> File {
        // SAFETY: as above. The system allocates the texts, and each is given back exactly once.
        let name = |kind: SIGDN| unsafe { own(item.GetDisplayName(kind).ok()?) };
        let asked = SFGAO_FLAGS(SFGAO_FOLDER.0 | SFGAO_STREAM.0 | SFGAO_LINK.0);
        // SAFETY: as above.
        let said = unsafe { item.GetAttributes(asked) }.unwrap_or_default();
        let is = |flag: SFGAO_FLAGS| said.0 & flag.0 != 0;
        File {
            // A packed folder is a file as well.
            item: match (is(SFGAO_FOLDER) && !is(SFGAO_STREAM), is(SFGAO_LINK)) {
                (true, _) => Item::Folder,
                (false, true) => Item::Link,
                (false, false) => Item::File,
            },
            whole: name(SIGDN_PARENTRELATIVEPARSING).unwrap_or_default(),
            shown: name(SIGDN_NORMALDISPLAY).unwrap_or_default(),
        }
    }

    /// Whether this can be its name on the screen, with or without the ending.
    fn is_called(&self, name: &str) -> bool {
        let without = self.whole.rsplit_once('.').map(|it| it.0);
        let names = [Some(self.whole.as_str()), Some(&self.shown), without];
        let name = name.to_lowercase();
        let mut names = names.into_iter().flatten();
        names.any(|it| tidy(it, LONGEST_NAME).to_lowercase() == name)
    }

    fn runs(&self) -> Option<bool> {
        runs(self.item, &self.whole, WINDOWS).or_else(|| {
            let ending = HSTRING::from(format!(".{}", ending(&self.whole)?));
            // SAFETY: only compares the text with a list.
            let is_dangerous = unsafe { AssocIsDangerous(&ending) };
            is_dangerous.as_bool().then_some(true)
        })
    }
}
