//! A finished recording for tests, written straight into its files. Every picture shows its number, and every sound is one tone, so
//! whatever is in the wrong place is noticed. Nothing of the computer is in it.

use crate::video::tests::{Folder, format, numbered, time_of, tone, writer};
use crate::video::{Pace, Picture};
use openctrl_core::film::{End, Kind, Millis, Recorded, Recording, Tracks};
use std::time::Duration;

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
            end: Some(End::Stopped),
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
        let writer = writer(
            &recording.screen(),
            &format(self.size, &channels, Pace::Patient),
        )?;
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
                writer.picture(numbered(index, self.size)).unwrap();
            }
        }
        writer
            .finish(Duration::from_secs(self.seconds.into()))
            .unwrap();
        Some(())
    }
}

/// Each second has a color of its own, see [`camera_color`].
fn write_camera(recording: &Recording, seconds: u32) -> Option<()> {
    let writer = writer(&recording.camera(), &format(CAMERA, &[], Pace::Patient))?;
    for index in 0..seconds * RATE {
        let [blue, green, red] = camera_color(index / RATE);
        let (width, height) = CAMERA;
        let picture = Picture {
            time: time_of(index),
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
