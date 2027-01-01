//! Pieces as the system gives them, with made-up pictures.

use objc2_core_foundation::{
    CFArray, CFMutableDictionary, CFNumber, CFRetained, CFString, CFType, CGRect,
};
use objc2_core_graphics::CGRectCreateDictionaryRepresentation;
use objc2_core_media::{
    CMClock, CMSampleBuffer, CMSampleTimingInfo, CMTime,
    CMVideoFormatDescriptionCreateForImageBuffer,
};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_32BGRA,
};
use objc2_screen_capture_kit::{
    SCFrameStatus, SCStreamFrameInfoContentRect, SCStreamFrameInfoDisplayTime,
    SCStreamFrameInfoScaleFactor, SCStreamFrameInfoStatus,
};
use std::ptr::{self, NonNull};
use std::time::Duration;

/// Of one color: blue, green, red and the fourth byte.
fn pixels((width, height): (usize, usize), color: [u8; 4]) -> CFRetained<CVPixelBuffer> {
    let mut pixels = ptr::null_mut();
    // SAFETY: the place for the answer is valid. The memory stays where it is until it is unlocked, and has so many bytes in a row.
    unsafe {
        let kind = kCVPixelFormatType_32BGRA;
        let made = CVPixelBufferCreate(None, width, height, kind, None, NonNull::from(&mut pixels));
        assert_eq!(made, 0);
        let pixels = CFRetained::from_raw(NonNull::new(pixels).unwrap());
        CVPixelBufferLockBaseAddress(&pixels, CVPixelBufferLockFlags(0));
        let length = CVPixelBufferGetBytesPerRow(&pixels) * height;
        let first = CVPixelBufferGetBaseAddress(&pixels).cast::<u8>();
        let all = std::slice::from_raw_parts_mut(first, length);
        all.as_chunks_mut().0.fill(color);
        CVPixelBufferUnlockBaseAddress(&pixels, CVPixelBufferLockFlags(0));
        pixels
    }
}

fn host_time(stamp: Duration) -> CMTime {
    // SAFETY: only makes a number.
    unsafe { CMTime::new(stamp.as_nanos() as i64, 1_000_000_000) }
}

/// A picture with its time, as a camera gives it.
pub fn picture(
    stamp: Duration,
    size: (usize, usize),
    color: [u8; 4],
) -> CFRetained<CMSampleBuffer> {
    let pixels = pixels(size, color);
    let mut about = ptr::null();
    // SAFETY: a constant of the system.
    let never = unsafe { objc2_core_media::kCMTimeInvalid };
    let mut timing = CMSampleTimingInfo {
        duration: never,
        presentationTimeStamp: host_time(stamp),
        decodeTimeStamp: never,
    };
    let mut piece = ptr::null_mut();
    // SAFETY: all objects are valid, and so are the places for the answers.
    unsafe {
        let made =
            CMVideoFormatDescriptionCreateForImageBuffer(None, &pixels, NonNull::from(&mut about));
        assert_eq!(made, 0);
        let about = CFRetained::from_raw(NonNull::new(about.cast_mut()).unwrap());
        let made = CMSampleBuffer::create_ready_with_image_buffer(
            None,
            &pixels,
            &about,
            NonNull::from(&mut timing),
            NonNull::from(&mut piece),
        );
        assert_eq!(made, 0);
        CFRetained::from_raw(NonNull::new(piece).unwrap())
    }
}

/// The same with what the system says about a picture of the screen. `content` is in points, and two pixels are one.
pub fn screen(
    status: SCFrameStatus,
    stamp: Duration,
    size: (usize, usize),
    color: [u8; 4],
    content: CGRect,
) -> CFRetained<CMSampleBuffer> {
    let piece = picture(stamp, size, color);
    // SAFETY: documented as a list with one dictionary for each picture that can be changed, and with texts as keys.
    unsafe {
        let ticks = CMClock::convert_host_time_to_system_units(host_time(stamp));
        let list = piece.sample_attachments_array(true).unwrap();
        let list =
            CFRetained::cast_unchecked::<CFArray<CFMutableDictionary<CFString, CFType>>>(list);
        let entries = list.get(0).unwrap();
        let set = |name: &objc2_foundation::NSString, value: &CFType| {
            entries.set(name.as_ref(), value);
        };
        set(SCStreamFrameInfoStatus, &CFNumber::new_isize(status.0));
        set(
            SCStreamFrameInfoDisplayTime,
            &CFNumber::new_i64(ticks.cast_signed()),
        );
        set(SCStreamFrameInfoScaleFactor, &CFNumber::new_f64(2.0));
        set(
            SCStreamFrameInfoContentRect,
            &CGRectCreateDictionaryRepresentation(content),
        );
    }
    piece
}
