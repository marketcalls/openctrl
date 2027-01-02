//! Writes an MP4.

use super::{PARTS, place, plain_sound, settings, to_time, trouble, words, yes_or_no};
use super::{Settings, number};
use crate::video::line::{Encoder, Stream};
use crate::video::{Format, Pace, Picture, RATE, Trouble, shape};
use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus,
    AVFileTypeMPEG4, AVMediaType, AVMediaTypeAudio, AVMediaTypeVideo,
    AVVideoAllowFrameReorderingKey, AVVideoAverageBitRateKey, AVVideoCodecKey,
    AVVideoCodecTypeH264, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimariesKey,
    AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey,
    AVVideoHeightKey, AVVideoMaxKeyFrameIntervalDurationKey, AVVideoProfileLevelH264HighAutoLevel,
    AVVideoProfileLevelKey, AVVideoTransferFunction_ITU_R_709_2, AVVideoTransferFunctionKey,
    AVVideoWidthKey, AVVideoYCbCrMatrix_ITU_R_709_2, AVVideoYCbCrMatrixKey,
};
use objc2_avf_audio::{AVEncoderBitRateKey, AVFormatIDKey, AVNumberOfChannelsKey, AVSampleRateKey};
use objc2_core_audio_types::kAudioFormatMPEG4AAC;
use objc2_core_foundation::CFRetained;
use objc2_core_media::{
    CMAudioFormatDescription, CMAudioFormatDescriptionCreate, CMBlockBuffer, CMSampleBuffer,
    CMSampleTimingInfo, CMTime, kCMBlockBufferAssureMemoryNowFlag, kCMTimeInvalid, kCMTimeZero,
};
use objc2_core_video::{
    CVAttachmentMode, CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferGetHeight, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
    CVPixelBufferPool, CVPixelBufferUnlockBaseAddress, kCVImageBufferColorPrimaries_ITU_R_709_2,
    kCVImageBufferColorPrimariesKey, kCVImageBufferTransferFunction_ITU_R_709_2,
    kCVImageBufferTransferFunctionKey, kCVImageBufferYCbCrMatrix_ITU_R_709_2,
    kCVImageBufferYCbCrMatrixKey, kCVPixelBufferHeightKey, kCVPixelBufferIOSurfacePropertiesKey,
    kCVPixelBufferPixelFormatTypeKey, kCVPixelBufferWidthKey, kCVPixelFormatType_32BGRA,
};
use objc2_foundation::NSDictionary;
use std::path::Path;
use std::ptr::{self, NonNull};
use std::sync::mpsc::channel;
use std::time::Duration;

/// After this time a file that nobody finished can be read up to here.
const PIECE: Duration = Duration::from_secs(1);
/// So long the system may take to complete the file.
const LIMIT: Duration = Duration::from_secs(50);

pub struct File {
    writer: Retained<AVAssetWriter>,
    picture: Retained<AVAssetWriterInput>,
    pictures: Retained<AVAssetWriterInputPixelBufferAdaptor>,
    pool: Retained<CVPixelBufferPool>,
    /// For a picture that stands still.
    last: Option<CFRetained<CVPixelBuffer>>,
    size: (usize, usize),
    sounds: Vec<Track>,
}

struct Track {
    input: Retained<AVAssetWriterInput>,
    format: CFRetained<CMAudioFormatDescription>,
    channels: usize,
}

impl File {
    pub fn create(file: &Path, format: &Format) -> Result<File, Trouble> {
        autoreleasepool(|_| File::begin(file, format))
    }

    fn begin(file: &Path, format: &Format) -> Result<File, Trouble> {
        let size = shape::encoded(format)?;
        let is_live = format.pace == Pace::Live;
        // SAFETY: names and numbers of the system. Every setting is checked before it is used.
        unsafe {
            let kind = AVFileTypeMPEG4.ok_or(Trouble::Unreadable)?;
            let writer = AVAssetWriter::assetWriterWithURL_fileType_error(&*place(file)?, kind)
                .map_err(|error| trouble(Some(&error)))?;
            let wanted = picture_settings(format, size);
            let picture = add(&writer, AVMediaTypeVideo, &wanted)?;
            picture.setMediaTimeScale(PARTS);
            let pictures = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
                &picture,
                Some(&pixels(size)),
            );
            let mut sounds = Vec::new();
            for channels in &format.sounds {
                let wanted = sound_settings(u32::from(*channels));
                sounds.push(Track {
                    input: add(&writer, AVMediaTypeAudio, &wanted)?,
                    format: sound_format(u32::from(*channels))?,
                    channels: usize::from(*channels),
                });
            }
            if is_live {
                writer.setMovieFragmentInterval(to_time(PIECE));
            }
            if !writer.startWriting() {
                return Err(trouble(writer.error().as_deref()));
            }
            writer.startSessionAtSourceTime(kCMTimeZero);
            let pool = pictures.pixelBufferPool();
            Ok(File {
                pool: pool.ok_or_else(|| trouble(writer.error().as_deref()))?,
                writer,
                picture,
                pictures,
                last: None,
                size: (size.0 as usize, size.1 as usize),
                sounds,
            })
        }
    }

    fn why(&self) -> Trouble {
        // SAFETY: only reads.
        trouble(unsafe { self.writer.error() }.as_deref())
    }

    /// The system ends the program if something comes after an error.
    fn check(&self) -> Result<(), Trouble> {
        // SAFETY: only reads.
        match unsafe { self.writer.status() } {
            AVAssetWriterStatus::Writing => Ok(()),
            _ => Err(self.why()),
        }
    }

    fn write(&self, pixels: &CVPixelBuffer, time: Duration) -> Result<(), Trouble> {
        self.check()?;
        // SAFETY: the system said that it is ready, and it keeps the pixels as long as it needs them.
        let taken = unsafe {
            self.pictures
                .appendPixelBuffer_withPresentationTime(pixels, to_time(time))
        };
        taken.then_some(()).ok_or_else(|| self.why())
    }

    fn pixels(&self, picture: &Picture) -> Result<CFRetained<CVPixelBuffer>, Trouble> {
        let mut pixels = ptr::null_mut();
        // SAFETY: the system writes one object to the place, and it is ours.
        let pixels = unsafe {
            CVPixelBufferPool::create_pixel_buffer(None, &self.pool, NonNull::from(&mut pixels));
            NonNull::new(pixels).map(|it| CFRetained::from_raw(it))
        };
        let pixels = pixels.ok_or_else(|| self.why())?;
        fill(&pixels, picture, self.size)?;
        Ok(pixels)
    }
}

impl Encoder for File {
    fn is_ready(&mut self, stream: Stream) -> Result<bool, Trouble> {
        self.check()?;
        let input = match stream {
            Stream::Picture => Some(&self.picture),
            Stream::Sound(track) => self.sounds.get(track).map(|it| &it.input),
        };
        // SAFETY: only reads.
        Ok(input.is_some_and(|it| unsafe { it.isReadyForMoreMediaData() }))
    }

    fn picture(&mut self, picture: &Picture) -> Result<(), Trouble> {
        autoreleasepool(|_| {
            let pixels = self.pixels(picture)?;
            self.write(&pixels, picture.time)?;
            self.last = Some(pixels);
            Ok(())
        })
    }

    fn same_picture(&mut self, time: Duration) -> Result<(), Trouble> {
        autoreleasepool(|_| match &self.last {
            Some(pixels) => self.write(pixels, time),
            None => Ok(()),
        })
    }

    fn sound(&mut self, track: usize, start: u64, samples: &[f32]) -> Result<(), Trouble> {
        self.check()?;
        let Some(track) = self.sounds.get(track) else {
            return Ok(());
        };
        autoreleasepool(|_| {
            let sound = track.sound(start, samples)?;
            // SAFETY: the system said that it is ready, and it keeps the sound as long as it needs it.
            let taken = unsafe { track.input.appendSampleBuffer(&sound) };
            taken.then_some(()).ok_or_else(|| self.why())
        })
    }

    fn finish(&mut self, end: Duration) -> Result<(), Trouble> {
        self.check()?;
        autoreleasepool(|_| {
            let (send, done) = channel();
            let complete = RcBlock::new(move || {
                let _ = send.send(()); // whoever asked may have given up
            });
            // SAFETY: nothing is written any more, and the block owns what it uses.
            unsafe {
                self.writer.endSessionAtSourceTime(to_time(end));
                self.picture.markAsFinished();
                for track in &self.sounds {
                    track.input.markAsFinished();
                }
                self.writer.finishWritingWithCompletionHandler(&complete);
            }
            done.recv_timeout(LIMIT).map_err(|_| Trouble::TooSlow)?;
            // SAFETY: only reads.
            match unsafe { self.writer.status() } {
                AVAssetWriterStatus::Completed => Ok(()),
                _ => Err(self.why()),
            }
        })
    }
}

impl Track {
    fn sound(&self, start: u64, samples: &[f32]) -> Result<CFRetained<CMSampleBuffer>, Trouble> {
        let broken =
            |status: i32| Trouble::Broken(format!("the system refused the sound ({status})"));
        let first = NonNull::from(samples).cast();
        let (bytes, count) = (size_of_val(samples), samples.len() / self.channels);
        let (mut block, mut sound) = (ptr::null_mut(), ptr::null_mut());
        // SAFETY: the system makes room for as many bytes as there are, copies them, and writes one object to each place, which is
        // ours then.
        unsafe {
            let status = CMBlockBuffer::create_with_memory_block(
                None,
                ptr::null_mut(),
                bytes,
                None,
                ptr::null(),
                0,
                bytes,
                kCMBlockBufferAssureMemoryNowFlag,
                NonNull::from(&mut block),
            );
            let block = NonNull::new(block).ok_or_else(|| broken(status))?;
            let block = CFRetained::from_raw(block);
            let status = CMBlockBuffer::replace_data_bytes(first, &block, 0, bytes);
            if status != 0 {
                return Err(broken(status));
            }
            let time = CMSampleTimingInfo {
                duration: CMTime::new(1, RATE as i32),
                presentationTimeStamp: CMTime::new(start as i64, RATE as i32),
                decodeTimeStamp: kCMTimeInvalid,
            };
            let size = self.channels * size_of::<f32>();
            let status = CMSampleBuffer::create_ready(
                None,
                Some(&block),
                Some(&self.format),
                count as isize,
                1,
                &time,
                1,
                &size,
                NonNull::from(&mut sound),
            );
            let sound = NonNull::new(sound).ok_or_else(|| broken(status))?;
            Ok(CFRetained::from_raw(sound))
        }
    }
}

/// # Safety
/// The settings are the ones for this kind.
unsafe fn add(
    writer: &AVAssetWriter,
    kind: Option<&AVMediaType>,
    settings: &Settings,
) -> Result<Retained<AVAssetWriterInput>, Trouble> {
    let refused = || Trouble::Broken("this computer cannot write this kind of video".into());
    let kind = kind.ok_or_else(refused)?;
    // SAFETY: the system would end the program because of a setting that it does not know, so it is asked before.
    unsafe {
        if !writer.canApplyOutputSettings_forMediaType(Some(settings), kind) {
            return Err(refused());
        }
        let input =
            AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(kind, Some(settings));
        // Also when something finished is saved. Otherwise the system takes no picture before it has much more of the sound, and
        // whoever gives it both in turn would wait for ever.
        input.setExpectsMediaDataInRealTime(true);
        if !writer.canAddInput(&input) {
            return Err(refused());
        }
        writer.addInput(&input);
        Ok(input)
    }
}

fn picture_settings(format: &Format, (width, height): (u32, u32)) -> Retained<Settings> {
    let rate = format.rate.clamp(1, 120);
    // SAFETY: only reads names of the system.
    unsafe {
        let how = settings([
            (
                AVVideoAverageBitRateKey,
                number(shape::bits_a_second(width, height, rate)),
            ),
            (AVVideoExpectedSourceFrameRateKey, number(rate)),
            // From each of these a player can begin, so they decide how quick a jump is.
            (AVVideoMaxKeyFrameIntervalDurationKey, number(2)),
            (AVVideoAllowFrameReorderingKey, yes_or_no(false)),
            (
                AVVideoProfileLevelKey,
                words(AVVideoProfileLevelH264HighAutoLevel),
            ),
        ]);
        let colors = settings([
            (
                AVVideoColorPrimariesKey,
                words(AVVideoColorPrimaries_ITU_R_709_2),
            ),
            (
                AVVideoTransferFunctionKey,
                words(AVVideoTransferFunction_ITU_R_709_2),
            ),
            (AVVideoYCbCrMatrixKey, words(AVVideoYCbCrMatrix_ITU_R_709_2)),
        ]);
        settings([
            (AVVideoCodecKey, words(AVVideoCodecTypeH264)),
            (AVVideoWidthKey, number(width)),
            (AVVideoHeightKey, number(height)),
            (AVVideoCompressionPropertiesKey, how.into()),
            (AVVideoColorPropertiesKey, colors.into()),
        ])
    }
}

fn sound_settings(channels: u32) -> Retained<Settings> {
    // SAFETY: only reads names of the system.
    unsafe {
        settings([
            (AVFormatIDKey, number(kAudioFormatMPEG4AAC)),
            (AVSampleRateKey, number(RATE)),
            (AVNumberOfChannelsKey, number(channels)),
            (AVEncoderBitRateKey, number(96_000 * channels)),
        ])
    }
}

fn pixels((width, height): (u32, u32)) -> Retained<Settings> {
    let nothing: Retained<NSDictionary<AnyObject, AnyObject>> = NSDictionary::new();
    // SAFETY: only reads names of the system.
    unsafe {
        settings([
            (
                super::key(kCVPixelBufferPixelFormatTypeKey),
                number(kCVPixelFormatType_32BGRA),
            ),
            (super::key(kCVPixelBufferWidthKey), number(width)),
            (super::key(kCVPixelBufferHeightKey), number(height)),
            // So that the encoder in the hardware gets the pixels without one more copy.
            (
                super::key(kCVPixelBufferIOSurfacePropertiesKey),
                nothing.into(),
            ),
        ])
    }
}

fn sound_format(channels: u32) -> Result<CFRetained<CMAudioFormatDescription>, Trouble> {
    let mut plain = plain_sound(RATE, channels);
    let mut format = ptr::null();
    // SAFETY: the description lives during the call, and the system writes one object to the place, which is ours then.
    unsafe {
        let status = CMAudioFormatDescriptionCreate(
            None,
            NonNull::from(&mut plain),
            0,
            ptr::null(),
            0,
            ptr::null(),
            None,
            NonNull::from(&mut format),
        );
        let format = NonNull::new(format.cast_mut());
        let format = format.map(|it| CFRetained::from_raw(it));
        format.ok_or_else(|| Trouble::Broken(format!("the system refused the sound ({status})")))
    }
}

fn fill(pixels: &CVPixelBuffer, picture: &Picture, size: (usize, usize)) -> Result<(), Trouble> {
    let flags = CVPixelBufferLockFlags(0);
    // SAFETY: nobody else has the pixels yet. The system says how many bytes a row has, and the memory stays where it is until it is
    // unlocked.
    unsafe {
        let status = CVPixelBufferLockBaseAddress(pixels, flags);
        let first = CVPixelBufferGetBaseAddress(pixels).cast::<u8>();
        if status != 0 || first.is_null() {
            let why = format!("there is no memory for a picture ({status})");
            return Err(Trouble::Broken(why));
        }
        let line = CVPixelBufferGetBytesPerRow(pixels);
        let length = line * CVPixelBufferGetHeight(pixels);
        let into = std::slice::from_raw_parts_mut(first, length);
        shape::lay(picture, size, line, into);
        CVPixelBufferUnlockBaseAddress(pixels, flags);
        // The colors stay the numbers that they are. Otherwise the system would convert them on the way into the file.
        for (key, value) in [
            (
                kCVImageBufferColorPrimariesKey,
                kCVImageBufferColorPrimaries_ITU_R_709_2,
            ),
            (
                kCVImageBufferTransferFunctionKey,
                kCVImageBufferTransferFunction_ITU_R_709_2,
            ),
            (
                kCVImageBufferYCbCrMatrixKey,
                kCVImageBufferYCbCrMatrix_ITU_R_709_2,
            ),
        ] {
            pixels.set_attachment(key, value, CVAttachmentMode::ShouldPropagate);
        }
    }
    Ok(())
}
