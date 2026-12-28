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
    use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, PCWSTR, w};

    /// What Windows starts for this person after they signed in.
    const PLACE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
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
        found.is_ok()
    }

    pub fn turn(on: bool) -> Result<(), String> {
        let done = if on {
            let program = std::env::current_exe().map_err(|error| error.to_string())?;
            // In quotes, or Windows would stop at the first space in the path.
            let command = HSTRING::from(format!("\"{}\"", program.display()));
            let bytes = (command.len() + 1) * 2; // with the zero at the end
            // SAFETY: the text lives until the call returns and is as long as stated.
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    PLACE,
                    NAME,
                    REG_SZ.0,
                    Some(command.as_ptr().cast()),
                    bytes as u32,
                )
            }
        } else {
            // SAFETY: takes only constant names.
            unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, PLACE, NAME) }
        };
        if done == ERROR_FILE_NOT_FOUND && !on {
            return Ok(());
        }
        done.ok().map_err(|error| error.message())
    }
}

#[cfg(target_os = "macos")]
pub use mac::{is_on, turn};
#[cfg(target_os = "windows")]
pub use windows_run::{is_on, turn};

/// It changes a setting of the computer it runs on, so only where nobody uses it.
#[cfg(all(test, target_os = "windows"))]
mod tests {
    use super::*;

    #[test]
    fn can_be_turned_on_and_off_again() {
        if std::env::var_os("CI").is_none() {
            return;
        }
        turn(true).unwrap();
        assert!(is_on());
        turn(false).unwrap();
        assert!(!is_on());
        turn(false).unwrap();
    }
}
