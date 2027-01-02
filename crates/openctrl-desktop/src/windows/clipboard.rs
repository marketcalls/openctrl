//! Puts a text or a picture on the clipboard, for good if the person wants to copy it, or for a moment to paste it. Then it gives back
//! what the person had there. That is kept in memory as it is. Nobody looks at it, and it is never logged or sent.
//!
//! Only if the person says that openctrl is to use what they copied, such as a key, its words are read.

use super::bitmap::Bitmap;
use super::watch::listen;
use crate::keep::{Lease, NotCopied, Stays, What};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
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
/// The same while a picture lies there. Nobody waits for the next letter then, and often it was a picture before, too.
const MOST_WITH_A_PICTURE: usize = 200_000_000;
/// The name under which apps look for a whole file with a picture.
const PNG: &str = "PNG";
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
    /// The number of the clipboard with that.
    before: Number,
    /// And with the text of openctrl on it.
    number: Number,
}

/// Another one as soon as any app copies something.
pub type Number = u32;

/// One form of what was copied, with the number that Windows has for it.
type Form = (u32, Vec<u8>);

/// Nothing if what is there could not be given back. Then it stays.
pub fn lend(text: &str) -> Option<Lent> {
    lend_forms(words(text), MOST).ok()
}

/// The same with a picture or a file.
pub fn lend_for_paste(what: What) -> Result<Lent, Stays> {
    let forms = forms(what).ok_or(Stays::Failed)?;
    lend_forms(forms, MOST_WITH_A_PICTURE)
}

/// Another one instead of what still lies there from openctrl.
pub fn lend_instead(before: Lent, what: What) -> Result<Lent, Stays> {
    let (Some(forms), Some(open)) = (forms(what), Open::new()) else {
        before.give_back_later();
        return Err(Stays::Failed);
    };
    put(open, (before.old, before.before), forms)
}

fn forms(what: What) -> Option<Vec<Form>> {
    match what {
        What::Picture(png) => picture(png),
        What::File(file) => Some(place(file)),
    }
}

/// The person wants to have it there.
pub fn copy_picture(png: &[u8]) -> bool {
    picture(png).is_some_and(|forms| Open::new().is_some_and(|it| it.write(&forms)))
}

pub fn copy_words(text: &str) -> bool {
    Open::new().is_some_and(|it| it.write(&words(text)))
}

/// The file itself, and not what it is called. It is read when somebody pastes it.
pub fn copy_file(file: &Path) -> bool {
    Open::new().is_some_and(|it| it.write(&place(file)))
}

/// Where a file is, as all apps take it: a list with one name in it.
fn place(file: &Path) -> Vec<Form> {
    /// Of what stands before the names, in bytes.
    const HEAD: u32 = 20;
    // Where the names begin, a point and a kind that only count when something is dragged, and that the letters have two bytes.
    let head = [HEAD, 0, 0, 0, 1].into_iter().flat_map(u32::to_le_bytes);
    // The name ends with one zero, and the list with another one.
    let names = file.as_os_str().encode_wide().chain([0, 0]);
    let all = head.chain(names.flat_map(u16::to_le_bytes)).collect();
    vec![(u32::from(CF_HDROP.0), all)]
}

/// What the person copied, if it is words.
pub fn words_there() -> Result<(String, Number), NotCopied> {
    // While it is open, nobody can copy anything else.
    let open = Open::new().ok_or(NotCopied::Closed)?;
    Ok((open.words()?, number()))
}

/// What somebody has copied since then stays.
pub fn take_away(copied: Number) -> bool {
    Open::new().is_some_and(|it| number() != copied || it.write(&[]))
}

fn words(text: &str) -> Vec<Form> {
    // A classic field knows only this kind of line break.
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    let units = text.encode_utf16().chain([0]);
    let units = units.flat_map(u16::to_le_bytes).collect();
    vec![(u32::from(CF_UNICODETEXT.0), units)]
}

/// The best one first, because many apps take the first one that they know.
fn picture(png: &[u8]) -> Option<Vec<Form>> {
    /// A longer page would need hundreds of megabytes in each form.
    const MOST_PIXELS: u64 = 50_000_000;
    let bitmap = Bitmap::read(png)?;
    let (width, height) = bitmap.size();
    let mut forms = vec![(number_of(PNG), png.to_vec())];
    if u64::from(width) * u64::from(height) <= MOST_PIXELS {
        forms.push((u32::from(CF_DIBV5.0), bitmap.with_opacity()?));
    }
    forms.push((u32::from(CF_DIB.0), bitmap.flat()?));
    Some(forms)
}

fn lend_forms(forms: Vec<Form>, most: usize) -> Result<Lent, Stays> {
    let open = Open::new().ok_or(Stays::Failed)?;
    let old = open.all(most).ok_or(Stays::CannotComeBack)?;
    // While it is open, nobody can copy anything else.
    let before = number();
    put(open, (old, before), forms)
}

fn put(
    open: Open,
    (old, before): (Vec<Form>, Number),
    mut forms: Vec<Form>,
) -> Result<Lent, Stays> {
    forms.extend(PASSING.map(|name| (number_of(name), vec![0; 4])));
    let is_there = open.write(&forms);
    drop(open);
    let lent = Lent {
        old,
        before,
        number: number(),
    };
    if is_there {
        return Ok(lent);
    }
    let _ = lent.give_back();
    Err(Stays::Failed)
}

impl Lent {
    /// For an app that may still fetch the picture before.
    fn give_back_later(self) {
        thread::spawn(move || {
            thread::sleep(LATER);
            self.give_back();
        });
    }
}

impl Lease for Lent {
    type Number = Number;

    fn is_there(&self) -> bool {
        number() == self.number
    }

    fn before(&self) -> Number {
        self.before
    }

    fn forget(&mut self) {
        self.old.clear();
    }

    fn give_back(self) -> Option<Number> {
        let open = Open::new().filter(|_| number() == self.number)?;
        open.write(&self.old);
        drop(open);
        Some(number())
    }
}

pub fn number() -> Number {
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
    fn all(&self, most: usize) -> Option<Vec<Form>> {
        if its_app_hangs() {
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
            if size > most {
                return None;
            }
            forms.push((last, data));
        }
    }

    fn words(&self) -> Result<String, NotCopied> {
        let kind = u32::from(CF_UNICODETEXT.0);
        // SAFETY: only asks.
        if unsafe { IsClipboardFormatAvailable(kind) }.is_err() {
            return Err(NotCopied::Nothing);
        }
        if its_app_hangs() {
            return Err(NotCopied::Closed);
        }
        // SAFETY: the clipboard is open, and the memory is only read while it is.
        let data = unsafe {
            let memory = GetClipboardData(kind).map_err(|_| NotCopied::Closed)?;
            copy_of(HGLOBAL(memory.0)).ok_or(NotCopied::Closed)?
        };
        let units = data.as_chunks::<2>().0.iter();
        // The memory can be larger than the text, which ends with the first zero.
        let units: Vec<_> = units
            .map(|it| u16::from_le_bytes(*it))
            .take_while(|it| *it != 0)
            .collect();
        Ok(String::from_utf16_lossy(&units))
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

/// An app can make a form only when somebody asks for it, and one that hangs never does.
fn its_app_hangs() -> bool {
    // SAFETY: both only ask.
    unsafe { GetClipboardOwner().is_ok_and(|it| IsHungAppWindow(it).as_bool()) }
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

    /// What is on it now in this form. [`Open::all`] would not say it while openctrl lends something: that carries the marks of something
    /// that passes, and what carries one is never kept.
    pub fn copied(name: &str) -> Option<Vec<u8>> {
        let number = match name {
            "text" => u32::from(CF_UNICODETEXT.0),
            name => number_of(name),
        };
        let _open = Open::new().unwrap();
        // SAFETY: the clipboard is open, and the memory is only read while it is.
        unsafe { copy_of(HGLOBAL(GetClipboardData(number).ok()?.0)) }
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
        assert_eq!(Open::new().unwrap().all(MOST), Some(vec![]));
    }

    /// A key that they copied. A password manager marks it, and they said themselves that openctrl is to use it.
    #[test]
    #[ignore = "changes the clipboard"]
    fn words_are_read_and_taken_away_when_the_person_says_so() {
        copy(&[("text", &wide("first")), (SECRET[2], &[1])]);
        let (read, first) = words_there().unwrap();
        assert_eq!(read, "first");
        assert!(take_away(first));
        assert_eq!(words_there().err(), Some(NotCopied::Nothing));
        copy(&[("text", &wide("second"))]);
        // It is a later one, so it was not about this.
        assert!(take_away(first));
        assert_eq!(words_there().unwrap().0, "second");
        copy(&[(PNG, FOUR)]);
        assert_eq!(words_there().err(), Some(NotCopied::Nothing));
    }

    /// Two red pixels and two that nobody sees.
    const FOUR: &[u8] = include_bytes!("../mac/clipboard/four.png");

    #[test]
    fn a_picture_has_all_forms_that_apps_know() {
        let forms = picture(FOUR).unwrap();
        let numbers: Vec<_> = forms.iter().map(|it| it.0).collect();
        assert_eq!(numbers, [number_of(PNG), 17, 8]);
        assert_eq!(forms[0].1, FOUR);
        assert!(picture(b"no picture").is_none());
    }

    /// As a mail does it that somebody pastes into.
    #[test]
    fn a_file_is_there_as_the_file_that_it_is() {
        use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
        let file = r"C:\Videos\Our cabin – größer 100%.mp4";
        let all = &place(Path::new(file))[0].1;
        let mut name = [0; 260];
        // SAFETY: the memory is made like that of the clipboard, and freed once after it was read.
        let (count, length) = unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, all.len()).unwrap();
            copy_nonoverlapping(all.as_ptr(), GlobalLock(memory).cast(), all.len());
            let _ = GlobalUnlock(memory);
            let list = HDROP(memory.0);
            let count = DragQueryFileW(list, u32::MAX, None);
            let length = DragQueryFileW(list, 0, Some(&mut name));
            let _ = GlobalFree(Some(memory));
            (count, length)
        };
        assert_eq!(count, 1);
        assert_eq!(String::from_utf16_lossy(&name[..length as usize]), file);
    }

    #[test]
    fn a_line_break_is_not_doubled() {
        let text = &words("a\nb\r\nc")[0].1;
        assert_eq!(*text, wide("a\r\nb\r\nc"));
    }

    #[test]
    #[ignore = "changes the clipboard"]
    fn a_picture_comes_and_goes() {
        copy(&[("text", &wide("mine"))]);
        let first = lend_for_paste(What::Picture(FOUR)).unwrap();
        assert_eq!(copied(PNG).as_deref(), Some(FOUR));
        let second = lend_instead(first, What::Picture(FOUR)).unwrap();
        assert!(second.is_there());
        second.give_back();
        assert_eq!(copied("text"), Some(wide("mine")));
        assert!(copy_picture(FOUR));
        assert_eq!(copied(PNG).as_deref(), Some(FOUR));
        assert!(copy_words("two\nlines"));
        assert_eq!(copied("text"), Some(wide("two\r\nlines")));
    }
}
