//! The other way, which only exists on a Mac: the system hands over pictures that stay where the graphics chip has them.

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{AVAssetReader, AVAssetReaderTrackOutput, AVMediaTypeVideo, AVURLAsset};
use objc2_core_foundation::CFRetained;
use objc2_core_video::{
    CVPixelBuffer, kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};
use std::collections::VecDeque;
use std::path::Path;
use std::sync::mpsc::{Receiver, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

pub struct Buffer(pub CFRetained<CVPixelBuffer>);

// SAFETY: nobody writes into it, and counting who still needs it works on every thread.
unsafe impl Send for Buffer {}

pub struct Surfaces {
    coming: Receiver<(Duration, Buffer)>,
    waiting: VecDeque<(Duration, Buffer)>,
    began: Option<Instant>,
    length: Duration,
    missed: u64,
    is_over: bool,
}

impl Surfaces {
    pub fn open(file: &Path) -> Result<Surfaces, String> {
        let (send, coming) = sync_channel(4);
        let length = openctrl_desktop::video::Reader::open(file)
            .map_err(|trouble| trouble.to_string())?
            .about()
            .length;
        let file = file.to_owned();
        thread::spawn(move || {
            let Some(output) = read(&file) else {
                return println!("The video cannot be read.");
            };
            // SAFETY: only this thread has the output.
            while let Some(piece) = unsafe { output.1.copyNextSampleBuffer() } {
                // SAFETY: only reads.
                let (time, buffer) =
                    unsafe { (piece.output_presentation_time_stamp(), piece.image_buffer()) };
                let Some(buffer) = buffer else {
                    continue;
                };
                let time = Duration::from_secs_f64(time.value as f64 / f64::from(time.timescale));
                if send.send((time, Buffer(buffer))).is_err() {
                    return;
                }
            }
        });
        Ok(Surfaces {
            coming,
            waiting: VecDeque::new(),
            began: None,
            length,
            missed: 0,
            is_over: false,
        })
    }

    pub fn play(&mut self) -> Duration {
        self.began = Some(Instant::now());
        self.length
    }

    pub fn time(&self) -> Duration {
        self.began.map_or(Duration::ZERO, |it| it.elapsed())
    }

    pub fn due(&mut self) -> Option<(Duration, Buffer)> {
        while self.waiting.len() < 4
            && let Ok(next) = self.coming.try_recv()
        {
            self.waiting.push_back(next);
        }
        let now = self.time();
        let count = self.waiting.iter().take_while(|it| it.0 <= now).count();
        let last = self.waiting.drain(..count).next_back();
        self.missed += count.saturating_sub(1) as u64;
        self.is_over = last.is_none() && now > self.length;
        last
    }

    pub fn until_next(&self) -> Option<Duration> {
        let next = self
            .waiting
            .front()
            .map(|it| it.0.saturating_sub(self.time()));
        (!self.is_over).then(|| next.unwrap_or(Duration::from_millis(8)))
    }

    pub fn missed(&self) -> u64 {
        self.missed
    }
}

fn read(file: &Path) -> Option<(Retained<AVAssetReader>, Retained<AVAssetReaderTrackOutput>)> {
    // SAFETY: only reads the file, and everything is set before it starts.
    unsafe {
        let asset = AVURLAsset::URLAssetWithURL_options(&*NSURL::from_file_path(file)?, None);
        #[allow(deprecated)]
        let track = asset.tracksWithMediaType(AVMediaTypeVideo?).firstObject()?;
        let key: &NSString = kCVPixelBufferPixelFormatTypeKey.as_ref();
        let kind = NSNumber::new_u32(kCVPixelFormatType_420YpCbCr8BiPlanarFullRange);
        let kind: Retained<AnyObject> = kind.into();
        let wanted = NSDictionary::from_retained_objects(&[key], &[kind]);
        let output = AVAssetReaderTrackOutput::initWithTrack_outputSettings(
            AVAssetReaderTrackOutput::alloc(),
            &track,
            Some(&wanted),
        );
        output.setAlwaysCopiesSampleData(false);
        let reader = AVAssetReader::assetReaderWithAsset_error(&asset).ok()?;
        reader.addOutput(&output);
        reader.startReading().then_some((reader, output))
    }
}
