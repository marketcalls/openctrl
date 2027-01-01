//! What is in the pieces that the system gives while it records.

use crate::video::from_time;
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsBigEndian, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved, kAudioFormatLinearPCM,
};
use objc2_core_foundation::{
    CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
};
use objc2_core_graphics::CGRectMakeWithDictionaryRepresentation;
use objc2_core_media::{
    CMAudioFormatDescriptionGetStreamBasicDescription, CMClock, CMSampleBuffer,
};
use objc2_core_video::CVPixelBuffer;
use objc2_foundation::NSString;
use objc2_screen_capture_kit::{
    SCFrameStatus, SCStreamFrameInfoContentRect, SCStreamFrameInfoDisplayTime,
    SCStreamFrameInfoScaleFactor, SCStreamFrameInfoStatus,
};
use openctrl_core::screen::Place;
use std::ptr::NonNull;
use std::time::Duration;

/// What the system says about a picture of the screen, or about that there is no new one.
pub(super) struct About {
    pub status: SCFrameStatus,
    /// When the screen looked like this, by the clock of the system.
    pub stamp: Option<Duration>,
    /// Where in the picture something is, in pixels.
    pub content: Option<Place>,
}

type Entries = CFDictionary<CFString, CFType>;

/// Nothing if this is no piece of the screen.
pub(super) fn about(piece: &CMSampleBuffer) -> Option<About> {
    // SAFETY: documented as a list with one dictionary for each picture, with texts as keys.
    let list = unsafe {
        let list = piece.sample_attachments_array(false)?;
        CFRetained::cast_unchecked::<CFArray<Entries>>(list)
    };
    let entries = list.get(0)?;
    // SAFETY: constants of the system.
    let (status, time, rect, factor) = unsafe {
        (
            SCStreamFrameInfoStatus,
            SCStreamFrameInfoDisplayTime,
            SCStreamFrameInfoContentRect,
            SCStreamFrameInfoScaleFactor,
        )
    };
    let factor = number(&entries, factor).and_then(|it| it.as_f64());
    let rect = entry(&entries, rect).and_then(|it| rect_of(&it));
    Some(About {
        status: SCFrameStatus(number(&entries, status)?.as_isize()?),
        stamp: number(&entries, time)
            .and_then(|it| it.as_i64())
            .and_then(stamp),
        // The system says where it is in points, and how many pixels of the picture are one:
        // https://developer.apple.com/documentation/screencapturekit/scstreamframeinfo/contentrect
        content: rect.zip(factor).map(|(rect, factor)| pixels(rect, factor)),
    })
}

fn entry(entries: &Entries, name: &NSString) -> Option<CFRetained<CFType>> {
    entries.get(name.as_ref())
}

fn number(entries: &Entries, name: &NSString) -> Option<CFRetained<CFNumber>> {
    entry(entries, name)?.downcast::<CFNumber>().ok()
}

fn rect_of(entry: &CFType) -> Option<CGRect> {
    let entry = entry.downcast_ref::<CFDictionary>()?;
    let mut rect = CGRect::ZERO;
    // SAFETY: `rect` is a valid place for the answer, and the system says whether it could read the dictionary.
    let known = unsafe { CGRectMakeWithDictionaryRepresentation(Some(entry), &mut rect) };
    known.then_some(rect)
}

fn pixels(rect: CGRect, factor: f64) -> Place {
    let pixels = |points: f64| (points * factor) as f32;
    Place {
        x: pixels(rect.origin.x),
        y: pixels(rect.origin.y),
        width: pixels(rect.size.width),
        height: pixels(rect.size.height),
    }
}

/// From the ticks of the computer, which are not the same on every Mac, to the time that [`stamp`](super::stamp) gives.
fn stamp(ticks: i64) -> Option<Duration> {
    // SAFETY: only computes with a number.
    from_time(unsafe { CMClock::make_host_time_from_system_units(u64::try_from(ticks).ok()?) })
}

/// The pixels of a picture. Nothing if there are none, as when nothing has changed.
pub(super) fn picture(piece: &CMSampleBuffer) -> Option<CFRetained<CVPixelBuffer>> {
    // SAFETY: only reads, and what it gives is kept.
    unsafe { piece.image_buffer() }
}

/// When the first sample was heard, by the clock of the system, and the sound with two channels beside each other, unless it has
/// another form than the one that openctrl asked for. Nothing if there is no sound in it.
pub(super) fn sound(piece: &CMSampleBuffer, rate: u32) -> Option<(Duration, Option<Vec<f32>>)> {
    // SAFETY: what these give belongs to the piece, which lives during this call. The system writes as many bytes as there is room.
    unsafe {
        let time = from_time(piece.presentation_time_stamp())?;
        let format = piece.format_description()?;
        let format = *CMAudioFormatDescriptionGetStreamBasicDescription(&format).as_ref()?;
        let data = piece.data_buffer()?;
        let mut samples = vec![0.0_f32; data.data_length() / size_of::<f32>()];
        let length = size_of_val(samples.as_slice());
        let first = NonNull::new(samples.as_mut_ptr())?.cast();
        if samples.is_empty() || data.copy_data_bytes(0, length, first) != 0 {
            return None;
        }
        Some((time, two_channels(&format, &samples, rate)))
    }
}

fn two_channels(
    format: &AudioStreamBasicDescription,
    samples: &[f32],
    rate: u32,
) -> Option<Vec<f32>> {
    let has = |flag| format.mFormatFlags & flag != 0;
    let is_plain = format.mFormatID == kAudioFormatLinearPCM
        && format.mBitsPerChannel == 32
        && has(kAudioFormatFlagIsFloat)
        && !has(kAudioFormatFlagIsBigEndian);
    if !is_plain || format.mSampleRate != f64::from(rate) {
        return None;
    }
    let channels = format.mChannelsPerFrame as usize;
    match (channels, has(kAudioFormatFlagIsNonInterleaved)) {
        (1, _) => Some(samples.iter().flat_map(|it| [*it, *it]).collect()),
        (2, false) => Some(samples.to_vec()),
        // All of the left one, and then all of the right one.
        (2, true) => {
            let (left, right) = samples.split_at(samples.len() / 2);
            let both = left.iter().zip(right);
            Some(both.flat_map(|(left, right)| [*left, *right]).collect())
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_audio_types::kAudioFormatFlagIsPacked;
    use objc2_core_foundation::{CGPoint, CGSize};

    fn format(channels: u32, flags: u32) -> AudioStreamBasicDescription {
        AudioStreamBasicDescription {
            mSampleRate: 48_000.0,
            mFormatID: kAudioFormatLinearPCM,
            mFormatFlags: flags | kAudioFormatFlagIsPacked,
            mBytesPerPacket: 4,
            mFramesPerPacket: 1,
            mBytesPerFrame: 4,
            mChannelsPerFrame: channels,
            mBitsPerChannel: 32,
            mReserved: 0,
        }
    }

    #[test]
    fn every_order_of_the_channels_becomes_left_beside_right() {
        const FLOAT: u32 = kAudioFormatFlagIsFloat;
        const APART: u32 = FLOAT | kAudioFormatFlagIsNonInterleaved;
        let read =
            |channels, flags| two_channels(&format(channels, flags), &[0.1, 0.2, 0.3, 0.4], 48_000);
        assert_eq!(read(2, APART), Some(vec![0.1, 0.3, 0.2, 0.4]));
        assert_eq!(read(2, FLOAT), Some(vec![0.1, 0.2, 0.3, 0.4]));
        let twice = vec![0.1, 0.1, 0.2, 0.2, 0.3, 0.3, 0.4, 0.4];
        assert_eq!(read(1, FLOAT), Some(twice));
        // Whatever this is, it would only be noise, or too fast.
        assert_eq!(read(6, APART), None);
        assert_eq!(read(2, 0), None);
        assert_eq!(two_channels(&format(2, FLOAT), &[0.1; 4], 44_100), None);
    }

    /// Otherwise a picture would be hours away from its sound on some computers.
    #[test]
    fn the_ticks_of_the_computer_are_the_time_of_the_clock() {
        unsafe extern "C" {
            fn mach_absolute_time() -> u64;
        }
        // SAFETY: only reads a clock.
        let now = || unsafe { mach_absolute_time() }.cast_signed();
        let before = crate::film::mac::stamp();
        let ticks = stamp(now()).unwrap();
        let after = crate::film::mac::stamp();
        let hair = Duration::from_micros(1);
        assert!(
            before <= ticks + hair && ticks <= after + hair,
            "{before:?} {ticks:?} {after:?}"
        );
        assert_eq!(stamp(-1), None);
    }

    #[test]
    fn points_become_pixels() {
        let rect = CGRect::new(CGPoint::new(10.0, 0.5), CGSize::new(700.0, 500.5));
        let place = pixels(rect, 2.0);
        assert_eq!((place.x, place.y), (20.0, 1.0));
        assert_eq!((place.width, place.height), (1_400.0, 1_001.0));
    }
}
