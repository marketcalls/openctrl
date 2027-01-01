//! Which app Windows takes for a page on the web.

use super::names::{self, program_id};
use super::system::said_by;
use openctrl_core::screen::{Running, visible};
use windows::Win32::UI::Shell::{
    ASSOCF_NONE, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME,
    AssocQueryStringW,
};
use windows::core::{PWSTR, w};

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Without it, a page would count as an ordinary window.
    #[test]
    fn windows_knows_the_browser_that_the_person_chose() {
        let chosen = chosen_browser();
        assert!(!chosen.id.is_empty(), "{chosen:?}");
    }
}
