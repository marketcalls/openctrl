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

    /// Only for trying. Where the time goes when many videos are written on a busy computer, and whether one is never closed.
    #[test]
    #[ignore = "only for trying"]
    fn ask_where_the_time_goes() {
        use crate::video::tests::{tone, writer};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::time::Instant;
        let (folder, is_over) = (Folder::new(), AtomicBool::new(false));
        let size = (320, 240);
        std::thread::scope(|scope| {
            let cores = std::thread::available_parallelism().map_or(4, usize::from);
            for _ in 0..cores * 3 {
                scope.spawn(|| {
                    let mut it = 1_u64;
                    while !is_over.load(Ordering::Relaxed) {
                        it = std::hint::black_box(it.wrapping_mul(6_364_136_223_846_793_005) + 1);
                    }
                });
            }
            let media = media::Media::start().unwrap();
            let all = Instant::now();
            for round in 0..60 {
                if all.elapsed() > Duration::from_secs(420) {
                    println!("ASK time: enough");
                    break;
                }
                let file = folder.file(&format!("{round}.mp4"));
                let (mut times, mut since) = (Vec::new(), Instant::now());
                let mut next = |what: &str| {
                    times.push(format!("{what} {:?}", since.elapsed()));
                    since = Instant::now();
                };
                let it = writer(&file, &format(size, &[2], Pace::Live)).unwrap();
                next("made");
                for index in 0..10 {
                    it.picture(numbered(index, size)).unwrap();
                    let sound = tone(440.0, 2, time_of(index), time_of(1));
                    it.sound(0, &sound).unwrap();
                }
                next("given");
                it.end(Duration::ZERO).unwrap();
                next("written");
                let (began, mut last) = (Instant::now(), None);
                while began.elapsed() < Duration::from_secs(30) {
                    last = media.reader(&file).err();
                    if last.is_none() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                next("could be read");
                drop(it);
                next("closed");
                let never =
                    last.map(|it| format!("NEVER {it}, now {:?}", media.reader(&file).err()));
                println!("ASK time {round}: {times:?} {}", never.unwrap_or_default());
            }
            is_over.store(true, Ordering::Relaxed);
        });
    }
}
