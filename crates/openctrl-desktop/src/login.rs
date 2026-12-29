//! Whether openctrl starts when the person signs in. The system keeps that, not openctrl, so the person can also change it there.

#[cfg(target_os = "macos")]
mod mac {
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    pub fn is_on() -> bool {
        // SAFETY: reads a state of this app and takes nothing.
        unsafe { SMAppService::mainAppService().status() == SMAppServiceStatus::Enabled }
    }

    /// Works only in an app bundle, because the system starts that and not a single file.
    pub fn turn(on: bool) -> Result<(), String> {
        // SAFETY: both take nothing but the service itself.
        let done = unsafe {
            let service = SMAppService::mainAppService();
            if on {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        done.map_err(|error| error.localizedDescription().to_string())
    }
}

#[cfg(target_os = "windows")]
mod windows_run {
    use super::is_switched_off;
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    #[cfg(test)]
    use windows::Win32::System::Registry::REG_BINARY;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW,
        RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    /// What Windows starts for this person after they signed in.
    const PLACE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    /// What Windows notes about that if the person switches it on or off there. Nothing in `PLACE` changes then.
    const NOTES: PCWSTR =
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run");
    const NAME: PCWSTR = w!("openctrl");

    pub fn is_on() -> bool {
        // SAFETY: only asks whether the value is there, so nothing is written.
        let found = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                PLACE,
                NAME,
                RRF_RT_REG_SZ,
                None,
                None,
                None,
            )
        };
        found.is_ok() && !is_switched_off(&note())
    }

    /// Empty if there is none.
    fn note() -> Vec<u8> {
        let mut note = vec![0; 64]; // more than Windows writes
        let mut size = note.len() as u32;
        // SAFETY: writes at most `size` bytes into `note`, and then says how many.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                NOTES,
                NAME,
                RRF_RT_REG_BINARY,
                None,
                Some(note.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        note.truncate(if read.is_ok() { size as usize } else { 0 });
        note
    }

    pub fn turn(on: bool) -> Result<(), String> {
        if !on {
            return delete(PLACE);
        }
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        // In quotes, or Windows would stop at the first space in the path.
        let command = HSTRING::from(format!("\"{}\"", program.display()));
        let bytes = (command.len() + 1) * 2; // with the zero at the end
        // SAFETY: the text lives until the call returns and is as long as stated.
        let done = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PLACE,
                NAME,
                REG_SZ.0,
                Some(command.as_ptr().cast()),
                bytes as u32,
            )
        };
        done.ok().map_err(|error| error.message())?;
        delete(NOTES) // or Windows would still leave it out
    }

    /// Nothing is wrong if it was not there.
    fn delete(place: PCWSTR) -> Result<(), String> {
        // SAFETY: takes only constant names.
        let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, place, NAME) };
        if done == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        done.ok().map_err(|error| error.message())
    }

    /// As the settings of Windows do it.
    #[cfg(test)]
    pub fn write_note(note: &[u8]) {
        // SAFETY: the bytes live until the call returns, and there are as many as stated.
        let done = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                NOTES,
                NAME,
                REG_BINARY.0,
                Some(note.as_ptr().cast()),
                note.len() as u32,
            )
        };
        done.ok().unwrap();
    }
}

#[cfg(target_os = "macos")]
pub use mac::{is_on, turn};
#[cfg(target_os = "windows")]
pub use windows_run::{is_on, turn};

/// In Windows, a person can switch off what starts with it. Then it notes a few bytes about the app. The first one is odd as long
/// as it stays off.
#[cfg(any(target_os = "windows", test))]
fn is_switched_off(note: &[u8]) -> bool {
    note.first().is_some_and(|first| first % 2 == 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_notes_what_a_person_has_switched_off() {
        for on in [&[2, 0, 0, 0][..], &[6, 0, 0, 0], &[0; 12], &[]] {
            assert!(!is_switched_off(on), "{on:?}");
        }
        for off in [&[3, 0, 0, 0, 0x80, 0x1f][..], &[7, 0, 0, 0], &[1]] {
            assert!(is_switched_off(off), "{off:?}");
        }
    }

    /// It changes a setting of the computer it runs on, so only where nobody uses it.
    #[cfg(target_os = "windows")]
    #[test]
    fn can_be_turned_on_and_off_again() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        turn(true).unwrap();
        assert!(is_on());
        // The person switches it off in Windows, and later on again here.
        windows_run::write_note(&[3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(!is_on());
        turn(true).unwrap();
        assert!(is_on());
        // They switched it off and on again in Windows.
        windows_run::write_note(&[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert!(is_on());
        turn(true).unwrap();
        turn(false).unwrap();
        assert!(!is_on());
        turn(false).unwrap();
    }
}
