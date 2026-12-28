//! The apps on this computer, and opening them and web pages.

use openctrl_core::{Address, App};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PWSTR, w};

/// Why something did not open, in the words of the system.
pub type Outcome = Result<(), String>;

/// All apps a person can open: what the Start menu lists. Takes a moment, so not on the main thread.
pub fn installed() -> Vec<App> {
    with_com(|| list().unwrap_or_default())
}

fn list() -> windows::core::Result<Vec<App>> {
    let mut apps = Vec::new();
    // SAFETY: COM is ready on this thread. `item` is only read after the system filled it.
    unsafe {
        let folder: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let items: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
        loop {
            let mut item = [None];
            let mut count = 0;
            let next = items.Next(&mut item, Some(&mut count));
            let Some(item) = item[0].take().filter(|_| next.is_ok() && count == 1) else {
                return Ok(apps);
            };
            let name = text(&item, SIGDN_NORMALDISPLAY);
            let id = text(&item, SIGDN_PARENTRELATIVEPARSING);
            if let (Some(name), Some(id)) = (name, id)
                && is_app(&name, &id)
            {
                let path = PathBuf::from(id);
                apps.push(App { name, path });
            }
        }
    }
}

/// What the Start menu knows the app by.
pub fn id(app: &Path) -> Option<String> {
    Some(app.to_str()?.to_string())
}

/// The Start menu also lists links to web pages, manuals and programs that remove others.
fn is_app(name: &str, id: &str) -> bool {
    let (name, id) = (name.to_lowercase(), id.to_lowercase());
    let not_an_app = [".url", ".txt", ".pdf", ".chm", ".html", ".htm", ".rtf"];
    !(name.starts_with("uninstall ")
        || id.contains("://")
        || not_an_app.iter().any(|end| id.ends_with(end)))
}

fn text(item: &IShellItem, kind: SIGDN) -> Option<String> {
    // SAFETY: the system allocates the text, and it is given back exactly once.
    unsafe {
        let text: PWSTR = item.GetDisplayName(kind).ok()?;
        let copy = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const c_void));
        copy
    }
}

/// Opens the app. `then` runs on another thread, once the system is done.
pub fn open(app: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    execute(format!("shell:AppsFolder\\{}", app.display()), then);
}

/// Opens the page in the browser that the person chose for that.
pub fn visit(address: &Address, then: impl FnOnce(Outcome) + Send + 'static) {
    execute(address.as_str().to_string(), then);
}

/// Can take seconds, so it gets its own thread.
fn execute(what: String, then: impl FnOnce(Outcome) + Send + 'static) {
    std::thread::spawn(move || {
        let done = with_com(|| {
            // SAFETY: all texts live until the call returns.
            unsafe {
                ShellExecuteW(
                    None,
                    w!("open"),
                    &HSTRING::from(&what),
                    None,
                    None,
                    SW_SHOWNORMAL,
                )
            }
        });
        // Everything up to 32 is an error. The system left its reason with the thread.
        then(if done.0 as usize > 32 {
            Ok(())
        } else {
            Err(windows::core::Error::from_thread().message())
        });
    });
}

fn with_com<T>(work: impl FnOnce() -> T) -> T {
    // SAFETY: every success is paired with one `CoUninitialize` on the same thread.
    unsafe {
        let ready = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let result = work();
        if ready.is_ok() {
            CoUninitialize();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_out_what_is_no_app() {
        assert!(is_app("Mail", "example.mail_8wekyb3d8bbwe!App"));
        assert!(is_app("Notes", "{6D809377}\\Notes\\notes.exe"));
        assert!(!is_app("Uninstall Notes", "{6D809377}\\Notes\\remove.exe"));
        assert!(!is_app("Notes on the web", "https://example.com/notes"));
        assert!(!is_app("Read me", "{6D809377}\\Notes\\readme.txt"));
    }

    #[test]
    fn finds_apps_on_this_computer() {
        assert!(!installed().is_empty());
    }

    #[test]
    fn says_why_an_app_did_not_open() {
        let (send, outcome) = std::sync::mpsc::channel();
        open(Path::new("there is no such app"), move |outcome| {
            let _ = send.send(outcome);
        });
        let outcome = outcome.recv_timeout(std::time::Duration::from_secs(20));
        assert!(!outcome.unwrap().unwrap_err().is_empty());
    }
}
