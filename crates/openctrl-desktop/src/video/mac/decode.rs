//! Reads a video.

#[cfg(test)]
mod packets;

use super::{channels, from_time, key, number, place, settings, to_time, trouble, yes_or_no};
use crate::video::since::Since;
use crate::video::{About, Picture, RATE, Sound, Trouble};
use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2_av_foundation::{
    AVAssetImageGenerator, AVAssetReader, AVAssetReaderStatus, AVAssetReaderTrackOutput,
    AVAssetTrack, AVMediaType, AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset,
};
use objc2_avf_audio::{
    AVFormatIDKey, AVLinearPCMBitDepthKey, AVLinearPCMIsBigEndianKey, AVLinearPCMIsFloatKey,
    AVLinearPCMIsNonInterleaved, AVNumberOfChannelsKey, AVSampleRateKey,
};
use objc2_core_audio_types::kAudioFormatLinearPCM;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapInfo, CGContext, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
};
use objc2_core_media::{CMSampleBuffer, CMTime, CMTimeRange, kCMTimePositiveInfinity, kCMTimeZero};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress,
    CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress, kCVPixelBufferHeightKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSArray, NSError};
use std::path::Path;
use std::ptr::NonNull;
use std::sync::mpsc::channel;
use std::time::Duration;

/// So long the system may take to look into the file, or to find one small picture.
const LIMIT: Duration = Duration::from_secs(10);
/// If one asks the system for a part, it says that the first picture begins where the part does. So the part begins a little earlier,
/// and then the picture of the moment has its own time, unless it stands for longer than this. Two pictures usually fit into it.
const BEFORE: Duration = Duration::from_millis(70);

pub struct Source {
    asset: Retained<AVURLAsset>,
    picture: Retained<AVAssetTrack>,
    sounds: Vec<Retained<AVAssetTrack>>,
    size: (u32, u32),
}

impl Source {
    pub fn open(file: &Path) -> Result<(Source, About), Trouble> {
        autoreleasepool(|_| {
            // SAFETY: only reads the file and what the system says about it.
            unsafe {
                let asset = AVURLAsset::URLAssetWithURL_options(&*place(file)?, None);
                let picture = tracks(&asset, AVMediaTypeVideo)?.into_iter().next();
                let picture = picture.ok_or(Trouble::Unreadable)?;
                let size = picture.naturalSize();
                let size = (size.width.abs() as u32, size.height.abs() as u32);
                let length = from_time(asset.duration()).unwrap_or_default();
                if size.0 == 0 || size.1 == 0 || length.is_zero() || !picture.isDecodable() {
                    return Err(Trouble::Unreadable);
                }
                let sounds: Vec<_> = tracks(&asset, AVMediaTypeAudio)?
                    .into_iter()
                    .filter(|it| it.isDecodable())
                    .collect();
                let about = About {
                    length,
                    width: size.0,
                    height: size.1,
                    rate: picture.nominalFrameRate(),
                    sounds: sounds
                        .iter()
                        .map(|it| if channels(it) == Some(1) { 1 } else { 2 })
                        .collect(),
                };
                let source = Source {
                    asset,
                    picture,
                    sounds,
                    size,
                };
                Ok((source, about))
            }
        })
    }

    pub fn pictures(&self, from: Duration, size: (u32, u32)) -> Result<Pictures, Trouble> {
        // SAFETY: only reads names of the system.
        let kind = unsafe {
            (
                key(kCVPixelBufferPixelFormatTypeKey),
                number(kCVPixelFormatType_32BGRA),
            )
        };
        // SAFETY: as above.
        let wanted = match unsafe {
            (
                size != self.size,
                kCVPixelBufferWidthKey,
                kCVPixelBufferHeightKey,
            )
        } {
            (false, _, _) => settings([kind]),
            (true, width, height) => settings([
                kind,
                (key(width), number(size.0)),
                (key(height), number(size.1)),
            ]),
        };
        // SAFETY: the system can make pictures of this kind out of every video.
        let output = unsafe {
            AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                &self.picture,
                Some(&wanted),
            )
        };
        let frames = Frames(Run::start(
            &self.asset,
            output,
            from.saturating_sub(BEFORE),
        )?);
        Ok(Pictures(Since::new(frames, from)))
    }

    pub fn sounds(&self, track: usize, from: Duration, channels: u16) -> Result<Sounds, Trouble> {
        let track = self.sounds.get(track).ok_or(Trouble::Unreadable)?;
        // SAFETY: names of the system, and the system can make plain sound out of every track.
        let output = unsafe {
            let wanted = settings([
                (AVFormatIDKey, number(kAudioFormatLinearPCM)),
                (AVSampleRateKey, number(RATE)),
                (AVNumberOfChannelsKey, number(u32::from(channels))),
                (AVLinearPCMBitDepthKey, number(32)),
                (AVLinearPCMIsFloatKey, yes_or_no(true)),
                (AVLinearPCMIsBigEndianKey, yes_or_no(false)),
                (AVLinearPCMIsNonInterleaved, yes_or_no(false)),
            ]);
            AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
                track,
                Some(&wanted),
            )
        };
        Ok(Sounds(Run::start(&self.asset, output, from)?))
    }

    /// Some picture near this moment, which the system finds much faster than the one of the moment.
    pub fn small(&self, near: Duration, (width, height): (u32, u32)) -> Result<Picture, Trouble> {
        autoreleasepool(|_| {
            let (send, answer) = channel();
            let done = RcBlock::new(
                move |image: *mut CGImage, time: CMTime, error: *mut NSError| {
                    // SAFETY: the system passes nothing or objects that live during this call.
                    let (image, error) = unsafe { (image.as_ref(), error.as_ref()) };
                    let time = from_time(time).unwrap_or(near);
                    let picture = image.and_then(|image| drawn(image, time));
                    let _ = send.send(picture.ok_or_else(|| trouble(error)));
                },
            );
            // SAFETY: the block owns everything that it uses, and a sender may be used on any thread.
            unsafe {
                let maker = AVAssetImageGenerator::assetImageGeneratorWithAsset(&self.asset);
                maker.setMaximumSize(CGSize {
                    width: f64::from(width),
                    height: f64::from(height),
                });
                maker.setRequestedTimeToleranceBefore(kCMTimePositiveInfinity);
                maker.setRequestedTimeToleranceAfter(kCMTimeZero);
                maker.generateCGImageAsynchronouslyForTime_completionHandler(to_time(near), &done);
            }
            answer.recv_timeout(LIMIT).map_err(|_| Trouble::TooSlow)?
        })
    }
}

/// All of this kind. Nothing if the file is no video.
fn tracks(
    asset: &AVURLAsset,
    kind: Option<&AVMediaType>,
) -> Result<Vec<Retained<AVAssetTrack>>, Trouble> {
    let (send, answer) = channel();
    let done = RcBlock::new(move |tracks: *mut NSArray<AVAssetTrack>, _: *mut NSError| {
        // SAFETY: the system passes nothing or a list that lives during this call, and what is in it is kept.
        let tracks = unsafe { tracks.as_ref() };
        let tracks = tracks.map(|it| it.iter().collect()).unwrap_or_default();
        let _ = send.send(tracks); // whoever asked may have given up
    });
    let kind = kind.ok_or(Trouble::Unreadable)?;
    // SAFETY: the block owns what it uses. A track may be used on any thread, and only one has it.
    unsafe { asset.loadTracksWithMediaType_completionHandler(kind, &done) };
    answer.recv_timeout(LIMIT).map_err(|_| Trouble::TooSlow)
}

/// One way through a part of the video. Ends by itself when it is dropped.
struct Run {
    reader: Retained<AVAssetReader>,
    output: Retained<AVAssetReaderTrackOutput>,
}

impl Run {
    fn start(
        asset: &AVURLAsset,
        output: Retained<AVAssetReaderTrackOutput>,
        from: Duration,
    ) -> Result<Run, Trouble> {
        autoreleasepool(|_| {
            // SAFETY: the output belongs to this asset, and everything is set before it starts.
            unsafe {
                let reader = AVAssetReader::assetReaderWithAsset_error(asset);
                let reader = reader.map_err(|error| trouble(Some(&error)))?;
                // Nobody changes what the system gives, so it does not have to copy it.
                output.setAlwaysCopiesSampleData(false);
                if !reader.canAddOutput(&output) {
                    return Err(Trouble::Unreadable);
                }
                reader.addOutput(&output);
                reader.setTimeRange(CMTimeRange {
                    start: to_time(from),
                    duration: kCMTimePositiveInfinity,
                });
                match reader.startReading() {
                    true => Ok(Run { reader, output }),
                    false => Err(trouble(reader.error().as_deref())),
                }
            }
        })
    }

    /// Nothing at the end.
    fn next<T>(
        &self,
        read: impl Fn(&CMSampleBuffer, Duration) -> Option<T>,
    ) -> Option<Result<T, Trouble>> {
        autoreleasepool(|_| {
            // SAFETY: the reader has started, and only one thread has it.
            while let Some(piece) = unsafe { self.output.copyNextSampleBuffer() } {
                // SAFETY: only reads.
                let time = from_time(unsafe { piece.output_presentation_time_stamp() });
                // Some pieces only say that something changes.
                if let Some(content) = time.and_then(|time| read(&piece, time)) {
                    return Some(Ok(content));
                }
            }
            // SAFETY: only reads.
            match unsafe { self.reader.status() } {
                AVAssetReaderStatus::Failed => {
                    // SAFETY: as above.
                    let error = unsafe { self.reader.error() };
                    Some(Err(trouble(error.as_deref())))
                }
                _ => None,
            }
        })
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        // SAFETY: nobody waits for more.
        unsafe { self.reader.cancelReading() };
    }
}

/// The pictures as the system has them, which costs nothing.
struct Frames(Run);

type Frame = (Duration, CFRetained<CVPixelBuffer>);

impl Iterator for Frames {
    type Item = Result<Frame, Trouble>;

    fn next(&mut self) -> Option<Result<Frame, Trouble>> {
        // SAFETY: only reads.
        self.0
            .next(|piece, time| unsafe { piece.image_buffer() }.map(|it| (time, it)))
    }
}

pub struct Pictures(Since<Frames, CFRetained<CVPixelBuffer>>);

impl Iterator for Pictures {
    type Item = Result<Picture, Trouble>;

    fn next(&mut self) -> Option<Result<Picture, Trouble>> {
        let next = self.0.next()?;
        Some(next.and_then(|(time, pixels)| copied(&pixels, time).ok_or(Trouble::Unreadable)))
    }
}

pub struct Sounds(Run);

impl Iterator for Sounds {
    type Item = Result<Sound, Trouble>;

    fn next(&mut self) -> Option<Result<Sound, Trouble>> {
        self.0.next(|piece, time| {
            // SAFETY: the system writes no more bytes than there is room for, and every number is a valid one.
            unsafe {
                let data = piece.data_buffer()?;
                let bytes = data.data_length();
                let mut samples = vec![0.0_f32; bytes / size_of::<f32>()];
                let first = NonNull::from(samples.as_mut_slice()).cast();
                let status = data.copy_data_bytes(0, size_of_val(samples.as_slice()), first);
                (status == 0 && !samples.is_empty()).then_some(Sound { time, samples })
            }
        })
    }
}

/// The picture itself, because the system uses its memory again. Only for pictures with four bytes for each pixel.
pub fn copied(pixels: &CVPixelBuffer, time: Duration) -> Option<Picture> {
    let (width, height) = (
        CVPixelBufferGetWidth(pixels),
        CVPixelBufferGetHeight(pixels),
    );
    let flags = CVPixelBufferLockFlags::ReadOnly;
    // SAFETY: the system says how many bytes a row has, and the memory stays where it is until it is unlocked.
    unsafe {
        if CVPixelBufferLockBaseAddress(pixels, flags) != 0 {
            return None;
        }
        let first = CVPixelBufferGetBaseAddress(pixels)
            .cast::<u8>()
            .cast_const();
        let line = CVPixelBufferGetBytesPerRow(pixels);
        let copy = (!first.is_null()).then(|| {
            let rows = std::slice::from_raw_parts(first, line * height).chunks_exact(line);
            let mut all = Vec::with_capacity(width * height * 4);
            rows.for_each(|row| all.extend_from_slice(&row[..width * 4]));
            all
        });
        CVPixelBufferUnlockBaseAddress(pixels, flags);
        Some(Picture {
            time,
            width: width as u32,
            height: height as u32,
            pixels: copy?,
        })
    }
}

/// The bytes of a picture that the system has in a form of its own.
fn drawn(image: &CGImage, time: Duration) -> Option<Picture> {
    let (width, height) = (CGImage::width(Some(image)), CGImage::height(Some(image)));
    let mut pixels = vec![0_u8; width * height * 4];
    let order =
        CGBitmapInfo(CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::NoneSkipFirst.0);
    // SAFETY: there is room for all rows, and nobody draws any more when `pixels` is given away.
    unsafe {
        // The colors that it has already, so that the numbers stay the same as in the file.
        let colors = CGImage::color_space(Some(image));
        let context: CFRetained<CGContext> = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            colors.as_deref(),
            order.0,
        )?;
        let all = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: width as f64,
                height: height as f64,
            },
        };
        CGContext::draw_image(Some(&context), all, Some(image));
    }
    Some(Picture {
        time,
        width: width as u32,
        height: height as u32,
        pixels,
    })
}
