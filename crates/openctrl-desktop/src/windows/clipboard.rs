//! Puts a text on the clipboard for a moment, and gives back what the person had there. That is kept in memory as it is. Nobody looks at it,
//! and it is never logged or sent.

use super::watch::listen;
use std::ptr::copy_nonoverlapping;
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, IsHungAppWindow, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::{HSTRING, w};

/// In bytes. More would take too long.
const MOST: usize = 30_000_000;
/// An app that has not pasted by then has no time for keys, or never will.
const LATER: Duration = Duration::from_secs(30);
/// Another program can have the clipboard open, but only for a moment.
const TRIES: u32 = 20;
const BETWEEN: Duration = Duration::from_millis(15);

/// The history of the clipboard and other devices of the person leave out what has these marks. All of them are a number.
const PASSING: [&str; 3] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
];
/// A password manager takes a password away again after a while, and would not know its own any more if somebody put it back.
const SECRET: [&str; 3] = [PASSING[0], PASSING[1], "Clipboard Viewer Ignore"];
/// It comes into being only when somebody pastes it, by asking the app that it was copied in.
const PROMISED: &str = "DataObject";

/// What the person had there. Only given back, never looked at.
pub struct Lent {
    old: Vec<Form>,
    /// The number of the clipboard with the text of openctrl on it.
    number: u32,
}

/// One form of what was copied, with the number that Windows has for it.
type Form = (u32, Vec<u8>);

/// Nothing if what is there could not be given back. Then it stays.
pub fn lend(text: &str) -> Option<Lent> {
    // A classic field knows only this kind of line break.
    let text = text.replace('\n', "\r\n");
    let units = text.encode_utf16().chain([0]);
    let mut forms = vec![(
        u32::from(CF_UNICODETEXT.0),
        units.flat_map(u16::to_le_bytes).collect(),
    )];
    forms.extend(PASSING.map(|name| (number_of(name), vec![0; 4])));

    let open = Open::new()?;
    let old = open.all()?;
    let is_there = open.write(&forms);
    drop(open);
    let lent = Lent {
        old,
        number: number(),
    };
    if is_there {
        return Some(lent);
    }
    lent.give_back();
    None
}

impl Lent {
    /// What somebody has copied since then stays.
    pub fn give_back(self) {
        if let Some(open) = Open::new()
            && number() == self.number
        {
            open.write(&self.old);
        }
    }

    /// For an app that may still paste. Whatever is on the clipboard at that moment goes into its field.
    pub fn give_back_later(self) {
        thread::spawn(move || {
            thread::sleep(LATER);
            self.give_back();
        });
    }
}

/// Another one as soon as any app copies something.
pub fn number() -> u32 {
    // SAFETY: it has no conditions.
    unsafe { GetClipboardSequenceNumber() }
}

fn number_of(name: &str) -> u32 {
    // SAFETY: Windows copies the name.
    unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) }
}

/// While this lives, no other program can change the clipboard.
struct Open {
    /// Whatever is written needs a window that it belongs to. Nobody sees this one.
    window: HWND,
}

impl Open {
    fn new() -> Option<Open> {
        // SAFETY: a window for messages only, of a kind that Windows has itself.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        let window = window.ok()?;
        for _ in 0..TRIES {
            // SAFETY: the window is alive, and it is closed again when this ends.
            if unsafe { OpenClipboard(Some(window)) }.is_ok() {
                return Some(Open { window });
            }
            listen(BETWEEN);
        }
        // SAFETY: made above, by this thread.
        let _ = unsafe { DestroyWindow(window) };
        None
    }

    /// Nothing if one form of it cannot be kept.
    fn all(&self) -> Option<Vec<Form>> {
        // An app can make a form only when somebody asks for it, and one that hangs never does.
        // SAFETY: both only ask.
        let hangs = unsafe { GetClipboardOwner().is_ok_and(|it| IsHungAppWindow(it).as_bool()) };
        if hangs {
            return None;
        }
        let [secret, promised] = [&SECRET[..], &[PROMISED]].map(|names| {
            let numbers = names.iter().map(|it| number_of(it));
            numbers.collect::<Vec<_>>()
        });
        let mut forms = Vec::new();
        let (mut size, mut last) = (0, 0);
        loop {
            // SAFETY: the clipboard is open.
            last = unsafe { EnumClipboardFormats(last) };
            if last == 0 {
                return Some(forms);
            }
            if secret.contains(&last) || promised.contains(&last) {
                return None;
            }
            match u16::try_from(last).map(CLIPBOARD_FORMAT) {
                // Windows makes them from the picture that is kept.
                Ok(CF_BITMAP | CF_PALETTE) => continue,
                // They are no memory that could be copied.
                Ok(CF_METAFILEPICT | CF_ENHMETAFILE | CF_OWNERDISPLAY) => return None,
                Ok(CLIPBOARD_FORMAT(0x81..=0x8e | 0x200..=0x3ff)) => return None,
                _ => {}
            }
            // SAFETY: the clipboard is open, and the memory is only read while it is.
            let data = unsafe { copy_of(HGLOBAL(GetClipboardData(last).ok()?.0)) }?;
            size += data.len();
            if size > MOST {
                return None;
            }
            forms.push((last, data));
        }
    }

    /// Whether all of it is there now, and nothing else.
    fn write(&self, forms: &[Form]) -> bool {
        // SAFETY: the clipboard is open.
        if unsafe { EmptyClipboard() }.is_err() {
            return false;
        }
        forms.iter().all(|(number, data)| {
            // SAFETY: the memory is new and as large as the data. From then on it belongs to Windows, unless it was refused.
            unsafe {
                let Ok(memory) = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)) else {
                    return false;
                };
                let place = GlobalLock(memory);
                if place.is_null() {
                    let _ = GlobalFree(Some(memory));
                    return false;
                }
                copy_nonoverlapping(data.as_ptr(), place.cast(), data.len());
                let _ = GlobalUnlock(memory);
                let is_taken = SetClipboardData(*number, Some(HANDLE(memory.0))).is_ok();
                if !is_taken {
                    let _ = GlobalFree(Some(memory));
                }
                is_taken
            }
        })
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: opened and made by this thread.
        unsafe {
            let _ = CloseClipboard();
            let _ = DestroyWindow(self.window);
        }
    }
}

/// # Safety
/// The memory has to stay while this runs.
unsafe fn copy_of(memory: HGLOBAL) -> Option<Vec<u8>> {
    // SAFETY: it is locked while it is read, and no further than it goes.
    unsafe {
        let size = GlobalSize(memory);
        let place = GlobalLock(memory);
        if place.is_null() {
            return None;
        }
        let data = std::slice::from_raw_parts(place.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(data)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// As a person does it in some app.
    pub fn copy(forms: &[(&str, &[u8])]) {
        let form = |(name, data): &(&str, &[u8])| match *name {
            "text" => (u32::from(CF_UNICODETEXT.0), data.to_vec()),
            name => (number_of(name), data.to_vec()),
        };
        let forms: Vec<Form> = forms.iter().map(form).collect();
        assert!(Open::new().unwrap().write(&forms));
    }

    /// What is on it now. Without what Windows adds by itself.
    pub fn copied(name: &str) -> Option<Vec<u8>> {
        let number = match name {
            "text" => u32::from(CF_UNICODETEXT.0),
            name => number_of(name),
        };
        let open = Open::new().unwrap();
        let all = open.all().expect("something that cannot be kept");
        let form = all.into_iter().find(|it| it.0 == number);
        form.map(|it| it.1)
    }

    pub fn wide(text: &str) -> Vec<u8> {
        let units = text.encode_utf16().chain([0]);
        units.flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    #[ignore = "changes the clipboard"]
    fn everything_that_was_copied_comes_back_in_all_its_forms() {
        let words = wide("Größe 👋");
        copy(&[("HTML Format", b"<b>Gr</b>"), ("text", &words)]);
        let lent = lend("f(a)\n\tb").unwrap();
        // It carries the marks of something that passes, so nobody takes it for the person's own.
        assert!(lend("another").is_none());
        lent.give_back();
        assert_eq!(copied("text"), Some(words));
        assert_eq!(copied("HTML Format").as_deref(), Some(&b"<b>Gr</b>"[..]));

        // What somebody copies meanwhile stays.
        let lent = lend("f(a)\n\tb").unwrap();
        copy(&[("text", &wide("new"))]);
        lent.give_back();
        assert_eq!(copied("text"), Some(wide("new")));

        // A password of a password manager, and what an app would make only later.
        for mark in [SECRET[2], PROMISED] {
            copy(&[("text", &wide("sesame")), (mark, &[1])]);
            let before = number();
            assert!(lend("f(a)\nb").is_none(), "{mark}");
            assert_eq!(number(), before, "{mark}");
        }

        // An empty one is empty again.
        copy(&[]);
        lend("f(a)\nb").unwrap().give_back();
        assert_eq!(Open::new().unwrap().all(), Some(vec![]));
    }
}
