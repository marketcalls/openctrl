//! The keyboard that the person uses, to press shortcuts by their character.

use super::keys::Layout;
use objc2_core_foundation::{CFData, CFString};
use std::ffi::c_void;
use std::ptr::{self, NonNull};

/// The keys that write something. The others have names.
const KEYS: std::ops::Range<u16> = 0..51;
const PLAIN: u32 = 0;
const COMMAND: u32 = 1;
const SHIFT: u32 = 2;

/// What the system calls "only show what the key would give", and "without dead keys".
const DISPLAY: u16 = 3;
const NO_DEAD_KEYS: u32 = 1;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: Option<&'static CFString>;
    fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
    fn TISGetInputSourceProperty(source: *const c_void, key: Option<&CFString>) -> *const c_void;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const c_void,
        key: u16,
        action: u16,
        held: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        most: usize,
        length: *mut usize,
        characters: *mut u16,
    ) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(object: *const c_void);
}

/// Some versions of macOS end a program that asks for the keyboard on another thread than the main one, so it is asked there.
/// Nothing if that thread is busy for too long. Then no shortcut is pressed, because it could be the wrong key.
#[cfg(not(any(test, feature = "test-support")))]
pub fn current() -> Option<Layout> {
    use block2::RcBlock;
    use objc2_foundation::{NSOperationQueue, NSThread};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    if NSThread::isMainThread_class() {
        return read();
    }
    let (send, receive) = channel();
    let ask = RcBlock::new(move || {
        let _ = send.send(read());
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&ask) };
    receive.recv_timeout(Duration::from_secs(1)).ok().flatten()
}

/// The main thread of a test does not answer, also in the tests of other crates. The version of macOS that this was tried on also
/// answers other threads, but ends the program if two of them ask at once.
#[cfg(any(test, feature = "test-support"))]
pub fn current() -> Option<Layout> {
    static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock();
    read()
}

fn read() -> Option<Layout> {
    // SAFETY: a new object, or nothing. It is released below.
    let source = NonNull::new(unsafe { TISCopyCurrentKeyboardLayoutInputSource() }.cast_mut())?;
    // SAFETY: the source is valid. The answer belongs to it.
    let data =
        unsafe { TISGetInputSourceProperty(source.as_ptr(), kTISPropertyUnicodeKeyLayoutData) };
    // SAFETY: documented to be data, or nothing, as long as the source lives.
    let data = unsafe { data.cast::<CFData>().as_ref() };
    let layout = data.map(|data| {
        let keys = [(PLAIN, false), (SHIFT, true)].into_iter();
        let keys = keys.flat_map(|(held, shift)| {
            KEYS.filter_map(move |key| Some((character(data, key, held)?, key, shift)))
        });
        let with_command = KEYS.filter_map(|key| Some((character(data, key, COMMAND)?, key)));
        Layout::new(keys).with_command(with_command)
    });
    // SAFETY: this function owns it and does not use it any more.
    unsafe { CFRelease(source.as_ptr()) };
    layout
}

fn character(layout: &CFData, key: u16, held: u32) -> Option<char> {
    let mut dead = 0;
    let mut length = 0;
    let mut units = [0u16; 4];
    // SAFETY: the data is a keyboard layout, and all other pointers lead to places of the right size.
    let error = unsafe {
        UCKeyTranslate(
            layout.byte_ptr().cast(),
            key,
            DISPLAY,
            held,
            u32::from(LMGetKbdType()),
            NO_DEAD_KEYS,
            ptr::from_mut(&mut dead),
            units.len(),
            ptr::from_mut(&mut length),
            units.as_mut_ptr(),
        )
    };
    let text = String::from_utf16(units.get(..length)?).ok()?;
    let mut characters = text.chars().filter(|it| !it.is_control());
    let only = characters.next().filter(|_| error == 0)?;
    characters.next().is_none().then_some(only)
}

#[cfg(test)]
mod tests {
    use super::super::keys::code;
    use super::*;

    #[test]
    fn every_keyboard_has_the_letters_of_the_common_shortcuts() {
        let layout = current().unwrap();
        let mut codes: Vec<_> = "acnqstvwxz1"
            .chars()
            .map(|it| code(&it.to_string(), &layout).unwrap())
            .collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), 11, "two letters on one key");
    }
}
