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
    use crate::video::line::Encoder;
    use crate::video::tests::{Folder, format, not_tried, number, numbered, time_of};
    use crate::video::{Pace, Reader};

    /// The first two are the largest that openctrl makes. Nobody has written down whether Windows can do more, such as an upright
    /// screen in all its pixels, so this says it.
    #[test]
    #[ignore = "takes long, and says what this Windows can do"]
    fn how_large_a_video_windows_writes_and_reads() {
        const PICTURES: u32 = 60;
        let folder = Folder::new();
        let try_it = |size: (u32, u32)| {
            let file = folder.file(&format!("{}x{}.mp4", size.0, size.1));
            let mut writes = File::of_size(size, &file, &format(size, &[], Pace::Patient))?;
            for index in 0..PICTURES {
                writes.picture(&numbered(index, size))?;
            }
            writes.finish(time_of(PICTURES))?;
            drop(writes); // Windows reads no video that somebody still has open to write it
            let about = Reader::open(&file)?.about().clone();
            let last = Reader::open(&file)?.picture_at(time_of(PICTURES - 1))?;
            Ok::<_, Trouble>((about.width, about.height, number(&last, size)))
        };
        let promised = [(3_840, 2_160), (1_296, 2_304)];
        let more = [
            (4_096, 2_304),
            (1_440, 2_560),
            (2_160, 3_840),
            (2_304, 4_096),
        ];
        for size in promised.into_iter().chain(more) {
            let went = try_it(size);
            println!("{size:?}: {went:?}");
            if went == Err(Trouble::Missing) {
                return not_tried();
            }
            let is_right = went == Ok((size.0, size.1, PICTURES - 1));
            assert!(is_right || more.contains(&size), "{size:?}: {went:?}");
        }
    }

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

    /// Only for trying.
    #[test]
    #[ignore = "a question"]
    fn ask_how_long_a_file_stays_open() {
        use crate::video::tests::{tone, writer};
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::Instant;
        let folder = Folder::new();
        for size in [(320, 240), (1_920, 1_080)] {
            for round in 0..40 {
                let file = folder.file(&format!("{} {round}.mp4", size.0));
                let it = writer(&file, &format(size, &[2], Pace::Live)).unwrap();
                for index in 0..30 {
                    it.picture(numbered(index, size)).unwrap();
                    let sound = tone(440.0, 2, time_of(index), time_of(1));
                    it.sound(0, &sound).unwrap();
                }
                it.finish(Duration::ZERO).unwrap();
                let since = Instant::now();
                let media = media::Media::start().unwrap();
                let first = media.reader(&file).err().map(|it| it.to_string());
                // As Windows opens it: nobody else may write.
                let mut open = std::fs::File::options();
                let open = open.read(true).share_mode(1);
                let mut count = 0;
                while open.open(&file).is_err() {
                    count += 1;
                    std::thread::sleep(Duration::from_micros(200));
                }
                let time = since.elapsed();
                drop(it);
                let after = media.reader(&file).err().map(|it| it.to_string());
                if first.is_some() || count > 0 || after.is_some() {
                    println!(
                        "ASK {size:?} {round}: {first:?}, free after {time:?} ({count}), then {after:?}"
                    );
                }
            }
        }
    }
}
