//! Videos with the parts of the Mac.

mod decode;
mod encode;

pub use decode::{Pictures, Sounds, Source, copied};
pub use encode::File;

use super::Trouble;
use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{AVAssetTrack, AVFoundationErrorDomain};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsFloat, kAudioFormatFlagIsPacked,
    kAudioFormatLinearPCM,
};
use objc2_core_foundation::CFString;
use objc2_core_media::{CMAudioFormatDescriptionGetStreamBasicDescription, CMTime, CMTimeFlags};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSPOSIXErrorDomain, NSString, NSURL};
use std::path::Path;
use std::time::Duration;

/// Times in a video are counted in these parts of a second. Every usual number of pictures a second fits into it evenly.
const PARTS: i32 = 90_000;

fn to_time(time: Duration) -> CMTime {
    let nanoseconds = u64::from(time.subsec_nanos()) * PARTS as u64;
    let parts = (nanoseconds + 500_000_000) / 1_000_000_000;
    let seconds = time.as_secs().min(u64::from(u32::MAX)) * PARTS as u64;
    // SAFETY: only makes a number.
    unsafe { CMTime::new((seconds + parts) as i64, PARTS) }
}

/// Nothing if it is no time at all, or before the beginning.
pub fn from_time(time: CMTime) -> Option<Duration> {
    let is_number = time.flags.contains(CMTimeFlags::Valid)
        && !time.flags.intersects(CMTimeFlags::ImpliedValueFlagsMask);
    let (value, scale) = (
        u64::try_from(time.value).ok()?,
        u64::try_from(time.timescale).ok()?,
    );
    if !is_number || scale == 0 {
        return None;
    }
    let rest = value % scale * 1_000_000_000 / scale;
    Some(Duration::new(value / scale, rest as u32))
}

/// Sound as openctrl has it: numbers with a point, and the channels of one moment beside each other.
fn plain_sound(rate: u32, channels: u32) -> AudioStreamBasicDescription {
    AudioStreamBasicDescription {
        mSampleRate: f64::from(rate),
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked,
        mBytesPerPacket: 4 * channels,
        mFramesPerPacket: 1,
        mBytesPerFrame: 4 * channels,
        mChannelsPerFrame: channels,
        mBitsPerChannel: 32,
        mReserved: 0,
    }
}

/// How many channels a track of sound has.
fn channels(track: &AVAssetTrack) -> Option<u32> {
    // SAFETY: a track of sound only has descriptions of sound, and they live as long as the list.
    unsafe {
        let descriptions = track.formatDescriptions();
        let first = descriptions.firstObject()?;
        let first = Retained::as_ptr(&first).cast();
        let format = CMAudioFormatDescriptionGetStreamBasicDescription(&*first);
        format.as_ref().map(|it| it.mChannelsPerFrame)
    }
}

type Settings = NSDictionary<NSString, AnyObject>;

/// A name of a setting that the system does not know is left out.
fn settings<const N: usize>(
    all: [(Option<&NSString>, Retained<AnyObject>); N],
) -> Retained<Settings> {
    let known = all
        .into_iter()
        .filter_map(|(key, value)| Some((key?, value)));
    let (keys, values): (Vec<_>, Vec<_>) = known.unzip();
    NSDictionary::from_retained_objects(&keys, &values)
}

fn number(number: u32) -> Retained<AnyObject> {
    NSNumber::new_u32(number).into()
}

fn yes_or_no(answer: bool) -> Retained<AnyObject> {
    NSNumber::new_bool(answer).into()
}

fn words(words: Option<&'static NSString>) -> Retained<AnyObject> {
    words.map_or_else(NSString::new, Message::retain).into()
}

fn key(name: &'static CFString) -> Option<&'static NSString> {
    Some(name.as_ref())
}

fn place(file: &Path) -> Result<Retained<NSURL>, Trouble> {
    NSURL::from_file_path(file).ok_or_else(|| Trouble::Broken("the file has no usable name".into()))
}

/// What an error of the system means.
fn trouble(error: Option<&NSError>) -> Trouble {
    const DISK_FULL: isize = -11807;
    const COCOA_DISK_FULL: isize = 640;
    const NO_SPACE: isize = 28;
    let Some(error) = error else {
        return Trouble::Broken("the system does not say why".into());
    };
    let domain = error.domain();
    // SAFETY: only reads a name of the system.
    let of_videos = unsafe { AVFoundationErrorDomain };
    let is_full = match error.code() {
        DISK_FULL => of_videos.is_some_and(|it| *domain == *it),
        COCOA_DISK_FULL => domain.to_string() == "NSCocoaErrorDomain",
        // SAFETY: as above.
        NO_SPACE => *domain == *unsafe { NSPOSIXErrorDomain },
        _ => false,
    };
    if is_full {
        return Trouble::NoSpace;
    }
    let below = error.underlyingErrors();
    if below
        .iter()
        .any(|it| trouble(Some(&it)) == Trouble::NoSpace)
    {
        return Trouble::NoSpace;
    }
    Trouble::Broken(error.localizedDescription().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_survives_the_way_to_the_system_and_back() {
        for nanoseconds in [0, 33_333_333, 1_000_000_000, 86_399_999_999_999] {
            let time = Duration::from_nanos(nanoseconds);
            let back = from_time(to_time(time)).unwrap();
            assert!(back.abs_diff(time) < Duration::from_micros(12), "{time:?}");
        }
        assert!(from_time(to_time(Duration::MAX)).is_some());
    }

    #[test]
    fn what_is_no_time_is_noticed() {
        // SAFETY: only makes numbers.
        let (before, never, infinite) = unsafe {
            use objc2_core_media::{kCMTimeInvalid, kCMTimePositiveInfinity};
            (CMTime::new(-1, 30), kCMTimeInvalid, kCMTimePositiveInfinity)
        };
        assert_eq!([before, never, infinite].map(from_time), [None; 3]);
    }

    #[test]
    fn a_full_disk_is_said_in_plain_words() {
        let error = |domain: &NSString, code| NSError::new(code, domain);
        // SAFETY: only reads names of the system.
        let (posix, videos) = unsafe { (NSPOSIXErrorDomain, AVFoundationErrorDomain.unwrap()) };
        assert_eq!(trouble(Some(&error(posix, 28))), Trouble::NoSpace);
        assert_eq!(trouble(Some(&error(videos, -11807))), Trouble::NoSpace);
        assert!(matches!(
            trouble(Some(&error(posix, 2))),
            Trouble::Broken(_)
        ));
        assert!(matches!(trouble(None), Trouble::Broken(_)));
    }
}
