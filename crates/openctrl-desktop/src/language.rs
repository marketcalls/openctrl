//! The language that the person chose for their computer.

#[cfg(target_os = "macos")]
use objc2_foundation::NSLocale;
#[cfg(target_os = "windows")]
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};

/// As a code such as "hi-IN".
#[cfg(target_os = "macos")]
pub fn of_system() -> Option<String> {
    let first = NSLocale::preferredLanguages().firstObject()?;
    Some(first.to_string())
}

/// As a code such as "hi-IN".
#[cfg(target_os = "windows")]
pub fn of_system() -> Option<String> {
    const LONGEST: usize = 85; // as the system says, with the zero at the end
    let mut name = [0; LONGEST];
    // SAFETY: the system writes no more than fits.
    let written = unsafe {
        let language = u32::from(GetUserDefaultUILanguage());
        LCIDToLocaleName(language, Some(&mut name), 0)
    };
    let length = usize::try_from(written).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(&name[..length])).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_computer_has_a_language() {
        let code = of_system().unwrap();
        let base = code.split('-').next().unwrap();
        assert!((2..=3).contains(&base.len()), "{code}");
    }
}
