//! A finished recording for tests, written straight into its files. Every picture shows its number, and every sound is one tone, so
//! whatever is in the wrong place is noticed. Nothing of the computer is in it.

use crate::video::tests::{Folder, format, numbered, time_of, tone, writer};
use crate::video::{Pace, Picture, Reader};
use openctrl_core::film::{End, Kind, Millis, Recorded, Recording, Tracks};
use std::path::Path;
use std::time::{Duration, Instant};
use std::{fs, thread};

/// In each second of the screen.
pub const RATE: u32 = 30;
pub const SIZE: (u32, u32) = (320, 240);
pub const CAMERA: (u32, u32) = (160, 120);
/// Of my voice, on one channel, and of the computer, on two.
pub const VOICE: f64 = 440.0;
pub const COMPUTER: f64 = 1_000.0;

pub struct Sample {
    pub seconds: u32,
    pub size: (u32, u32),
    pub tracks: Tracks,
    /// Only every so manieth picture of the screen is there, as if it stood still in between.
    pub each: u32,
    /// Every sound is heard only in the first tenth of each second.
    pub beats: bool,
    /// Written as it happens, and the computer stands still after that many seconds at the latest. Some of it is on the disk then, and
    /// the end of that is missing.
    pub crashes_after: Option<u32>,
}

impl Default for Sample {
    fn default() -> Sample {
        Sample {
            seconds: 6,
            size: SIZE,
            tracks: Tracks {
                voice: true,
                computer: true,
                ..Tracks::default()
            },
            each: 1,
            beats: false,
            crashes_after: None,
        }
    }
}

impl Sample {
    /// Nothing if this computer has no part for videos, which is said.
    pub fn record(&self, folder: &Folder) -> Option<Recording> {
        let recorded = Recorded {
            kind: Kind::Screen,
            began: [2030, 1, 2, 3, 4, 5],
            width: self.size.0,
            height: self.size.1,
            tracks: self.tracks,
            length: Millis(u64::from(self.seconds) * 1_000),
            end: self.crashes_after.is_none().then_some(End::Stopped),
            ..Recorded::default()
        };
        let recording = Recording::create(&folder.file("recordings"), recorded).unwrap();
        recording.write().unwrap();
        self.write_screen(&recording)?;
        if self.tracks.camera {
            write_camera(&recording, self.seconds)?;
        }
        Some(recording)
    }

    fn write_screen(&self, recording: &Recording) -> Option<()> {
        let channels = self.tracks.channels();
        let pace = match self.crashes_after {
            Some(_) => Pace::Live,
            None => Pace::Patient,
        };
        let writer = writer(&recording.screen(), &format(self.size, &channels, pace))?;
        let tones = [(self.tracks.voice, VOICE), (self.tracks.computer, COMPUTER)];
        let tones = tones.iter().filter(|it| it.0).zip(&channels);
        for index in 0..self.seconds * RATE {
            let (from, to) = (time_of(index), time_of(index + 1));
            for (track, ((_, hertz), channels)) in tones.clone().enumerate() {
                let mut tone = tone(*hertz, *channels, from, to - from);
                if self.beats && index % RATE >= RATE / 10 {
                    tone.samples.fill(0.0);
                }
                writer.sound(track, &tone).unwrap();
            }
            if index.is_multiple_of(self.each) {
                let mut picture = numbered(index, self.size);
                picture.time = Millis::whole(picture.time); // as the recorder writes it
                writer.picture(picture).unwrap();
            }
            if self.crashes_after.is_some() {
                thread::sleep(Duration::from_millis(5)); // six times as fast as it happens
            }
            if Some(index + 1) == self.crashes_after.map(|it| it * RATE) {
                let left = what_is_there(&recording.screen());
                drop(writer);
                fs::write(recording.screen(), left).unwrap();
                return Some(());
            }
        }
        writer
            .finish(Duration::from_secs(self.seconds.into()))
            .unwrap();
        Some(())
    }
}

/// As soon as at least a second of it can be read.
fn what_is_there(file: &Path) -> Vec<u8> {
    let since = Instant::now();
    let copy = file.with_extension("copy.mp4");
    loop {
        let mut bytes = fs::read(file).unwrap();
        bytes.truncate(bytes.len().saturating_sub(700));
        fs::write(&copy, &bytes).unwrap();
        let reader = Reader::open(&copy);
        if reader.is_ok_and(|it| it.about().length > Duration::from_secs(1)) {
            fs::remove_file(copy).unwrap();
            return bytes;
        }
        assert!(since.elapsed() < Duration::from_secs(120));
        thread::sleep(Duration::from_millis(50));
    }
}

/// Each second has a color of its own, see [`camera_color`].
fn write_camera(recording: &Recording, seconds: u32) -> Option<()> {
    let writer = writer(&recording.camera(), &format(CAMERA, &[], Pace::Patient))?;
    for index in 0..seconds * RATE {
        let [blue, green, red] = camera_color(index / RATE);
        let (width, height) = CAMERA;
        let picture = Picture {
            time: Millis::whole(time_of(index)),
            width,
            height,
            pixels: [blue, green, red, 255].repeat((width * height) as usize),
        };
        writer.picture(picture).unwrap();
    }
    writer.finish(Duration::from_secs(seconds.into())).unwrap();
    Some(())
}

/// Blue, green and red of the camera in this second.
pub fn camera_color(second: u32) -> [u8; 3] {
    [[200, 40, 40], [40, 200, 40], [40, 40, 200]][second as usize % 3]
}
