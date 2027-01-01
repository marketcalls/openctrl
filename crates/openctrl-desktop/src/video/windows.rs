//! Videos with the parts of Windows, which are called Media Foundation. Some editions come without them.
//!
//! Times are counted in ten millionths of a second there.

pub(crate) mod camera;
mod decode;
mod encode;
mod media;

pub use decode::{Pictures, Sounds, Source};
pub use encode::File;

use super::Trouble;
use std::time::Duration;
use windows::Win32::Foundation::{
    ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL, ERROR_MOD_NOT_FOUND, ERROR_PROC_NOT_FOUND,
    REGDB_E_CLASSNOTREG,
};
use windows::core::Error;

const PARTS: u128 = 10_000_000;

fn to_time(time: Duration) -> i64 {
    let parts = (time.as_nanos() * PARTS + 500_000_000) / 1_000_000_000;
    i64::try_from(parts).unwrap_or(i64::MAX)
}

/// A decoder can say that something lies a little before the beginning.
fn from_time(time: i64) -> Duration {
    Duration::from_nanos(u64::try_from(time).unwrap_or(0).saturating_mul(100))
}

fn trouble(error: Error) -> Trouble {
    let code = error.code();
    let is = |one: windows::Win32::Foundation::WIN32_ERROR| code == one.to_hresult();
    match () {
        _ if code == REGDB_E_CLASSNOTREG => Trouble::Missing,
        _ if is(ERROR_MOD_NOT_FOUND) || is(ERROR_PROC_NOT_FOUND) => Trouble::Missing,
        _ if is(ERROR_DISK_FULL) || is(ERROR_HANDLE_DISK_FULL) => Trouble::NoSpace,
        _ => {
            let words = error.message();
            let words = words.trim();
            let words = if words.is_empty() { "an error" } else { words };
            Trouble::Broken(format!("Windows reports {words} ({:#010X})", code.0))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_stay_what_they_are() {
        for nanoseconds in [0, 100, 33_333_300, 3_600_000_000_000] {
            let time = Duration::from_nanos(nanoseconds);
            assert_eq!(from_time(to_time(time)), time);
        }
        assert_eq!(from_time(-5), Duration::ZERO);
        assert_eq!(to_time(Duration::MAX), i64::MAX);
    }

    #[test]
    fn trouble_is_said_in_words() {
        let said = |code: windows::core::HRESULT| trouble(Error::from_hresult(code));
        assert_eq!(said(REGDB_E_CLASSNOTREG), Trouble::Missing);
        assert_eq!(said(ERROR_DISK_FULL.to_hresult()), Trouble::NoSpace);
        let other = said(windows::Win32::Media::MediaFoundation::MF_E_INVALIDMEDIATYPE);
        assert!(other.to_string().contains("0xC00D36B4"), "{other}");
    }
}
