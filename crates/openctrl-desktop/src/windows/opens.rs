//! Which app Windows takes for a page on the web or for a file, and handing a file to exactly one of them.

use super::apps::{Outcome, own, with_com};
use super::names::{self, program_id, program_name};
use super::system::said_by;
use openctrl_core::screen::{Running, visible};
use std::collections::HashSet;
use std::path::Path;
use windows::Win32::System::Com::IDataObject;
use windows::Win32::UI::Shell::{
    ASSOC_FILTER_RECOMMENDED, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NONE, ASSOCSTR, ASSOCSTR_APPID,
    ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, BHID_DataObject,
    IAssocHandler, IShellItem, SHAssocEnumHandlers, SHCreateItemFromParsingName,
};
use windows::core::{HSTRING, PWSTR, w};

/// What the addresses of pages begin with.
const PAGES: &str = "https";

/// Something about the program that Windows takes for this kind: the beginning of an address, or the ending of a file with its dot.
fn about(kind: &str, what: ASSOCSTR) -> Option<String> {
    let flags = match kind.starts_with('.') {
        // Otherwise Windows names the program that asks the person which one to take.
        true => ASSOCF_INIT_IGNOREUNKNOWN,
        false => ASSOCF_NONE,
    };
    let kind = HSTRING::from(kind);
    let mut text = vec![0; 1024];
    let mut length = text.len() as u32;
    // SAFETY: the place is valid for `length` characters.
    unsafe {
        let place = Some(PWSTR(text.as_mut_ptr()));
        AssocQueryStringW(flags, what, &kind, w!("open"), place, &mut length)
            .ok()
            .ok()?;
    }
    let end = text.iter().position(|it| *it == 0)?;
    (end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}

/// The app that the person uses for it, without a process. Without an id if there is none.
fn chosen(kind: &str) -> Running {
    let program = about(kind, ASSOCSTR_EXECUTABLE);
    // An app from the store is started by Windows. A program that is started itself can call itself anything.
    let starts_itself = |it: &String| program_id(it) != "launchwinapp.exe";
    let from_store = match program.as_ref().is_some_and(starts_itself) {
        true => None,
        false => about(kind, ASSOCSTR_APPID).filter(|it| names::is_from_store(it)),
    };
    let id = from_store.map(|it| it.to_lowercase());
    let name = about(kind, ASSOCSTR_FRIENDLYAPPNAME).map(|name| visible(&name));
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

/// The browser that the person chose, without a process.
pub fn chosen_browser() -> Running {
    chosen(PAGES)
}

/// Its file, unless it is an app from the store.
pub fn browser_program() -> Option<String> {
    about(PAGES, ASSOCSTR_EXECUTABLE)
}

/// Every app that said to Windows that it opens files with this ending. The one that the person uses for them is the first.
pub fn for_files(ending: &str) -> Vec<Running> {
    let kind = format!(".{ending}");
    let others = handlers(&kind).into_iter().map(|(app, _)| app);
    let mut apps: Vec<_> = [chosen(&kind)].into_iter().chain(others).collect();
    let mut known = HashSet::new();
    apps.retain(|app| !app.id.is_empty() && known.insert(app.id.clone()));
    apps
}

/// Each app with the way in which Windows gives it a file. Needs COM on this thread.
fn handlers(kind: &str) -> Vec<(Running, IAssocHandler)> {
    let mut found = Vec::new();
    // SAFETY: COM is ready on this thread. `handler` is only read after Windows filled it, and every text is given back once.
    unsafe {
        let Ok(list) = SHAssocEnumHandlers(&HSTRING::from(kind), ASSOC_FILTER_RECOMMENDED) else {
            return found;
        };
        loop {
            let (mut handler, mut count) = ([None], 0);
            let next = list.Next(&mut handler, Some(&mut count));
            let Some(handler) = handler[0].take().filter(|_| next.is_ok() && count == 1) else {
                return found;
            };
            let handler: IAssocHandler = handler;
            let place = handler.GetName().ok().and_then(|it| own(it));
            let name = handler.GetUIName().ok().and_then(|it| own(it));
            if let Some(place) = place {
                found.push((app_at(&place, name), handler));
            }
        }
    }
}

/// `place` is the file of a program, or the id of an app from the store.
fn app_at(place: &str, name: Option<String>) -> Running {
    let name = name.map(|it| visible(&it)).filter(|it| !it.is_empty());
    Running {
        name: name.unwrap_or_else(|| program_name(place)),
        id: match names::is_from_store(place) {
            true => place.to_lowercase(),
            false => program_id(place),
        },
        pid: 0,
    }
}

/// Whether Windows has a way to give this app such a file. Needs COM on this thread.
pub fn takes(id: &str, file: &Path) -> bool {
    handler_of(id, file).is_some()
}

fn handler_of(id: &str, file: &Path) -> Option<IAssocHandler> {
    let kind = format!(".{}", file.extension()?.to_str()?);
    let mut all = handlers(&kind).into_iter();
    all.find(|(app, _)| app.id == id).map(|(_, it)| it)
}

/// Gives the file to exactly this app, in the way that the app has told Windows. That starts one from the store, too. `then` runs on
/// another thread, once Windows is done.
pub fn hand_over(id: &str, file: &Path, then: impl FnOnce(Outcome) + Send + 'static) {
    let (id, file) = (id.to_owned(), file.to_owned());
    std::thread::spawn(move || {
        then(with_com(|| {
            let handler = handler_of(&id, &file).ok_or("Windows knows no app that opens this.")?;
            invoke(&handler, &file).map_err(|why| why.message())
        }));
    });
}

fn invoke(handler: &IAssocHandler, file: &Path) -> windows::core::Result<()> {
    // SAFETY: COM is ready on this thread, and everything here lives until the calls return.
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file), None)?;
        let file: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        handler.Invoke(&file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    /// Without it, a page would count as an ordinary window.
    #[test]
    fn windows_knows_the_browser_that_the_person_chose() {
        let chosen = chosen_browser();
        assert!(!chosen.id.is_empty(), "{chosen:?}");
    }

    /// Every Windows has an app for plain texts.
    #[test]
    fn windows_names_the_apps_for_a_kind_of_file_and_each_only_once() {
        let apps = with_com(|| for_files("txt"));
        println!("{apps:?}");
        assert!(!apps.is_empty());
        let ids: HashSet<_> = apps.iter().map(|it| &it.id).collect();
        assert_eq!(ids.len(), apps.len());
        assert!(apps.iter().all(|it| !it.name.is_empty() && it.pid == 0));
    }

    /// Windows would name the program that only asks which app to take.
    #[test]
    fn for_a_kind_that_nobody_knows_nothing_asks_which_app_to_take() {
        let apps = with_com(|| for_files("openctrl-knows-no-app"));
        println!("{apps:?}");
        assert!(!apps.iter().any(|it| it.id == "openwith.exe"));
    }

    #[test]
    fn an_app_has_the_id_that_its_window_has_later() {
        let store = "Example.Deck_8wekyb3d8bbwe!App";
        let deck = app_at(store, Some("Deck".into()));
        assert_eq!((&*deck.name, &*deck.id), ("Deck", &*store.to_lowercase()));
        let lantern = app_at("C:\\Program Files\\Lantern\\LANTERN.EXE", None);
        assert_eq!((&*lantern.name, &*lantern.id), ("LANTERN", "lantern.exe"));
    }

    #[test]
    fn an_app_that_is_not_there_gets_nothing() {
        let (send, outcome) = channel();
        let file = Path::new("C:\\nowhere\\Water.pptx");
        hand_over("no-such-app.exe", file, move |outcome| {
            let _ = send.send(outcome);
        });
        let outcome = outcome.recv_timeout(Duration::from_secs(60));
        assert!(outcome.unwrap().is_err());
        assert!(!with_com(|| takes("no-such-app.exe", file)));
    }
}
