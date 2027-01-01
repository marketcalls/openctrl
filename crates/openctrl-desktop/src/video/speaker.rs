//! The loudspeaker that the person chose in the system. It asks for sound when it needs some, and says when that is heard.

use super::{RATE, Trouble};
use crate::microphone::Converter;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, ErrorKind, FromSample, OutputCallbackInfo, SampleFormat, SizedSample};
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

/// Fills two channels with [`RATE`] samples a second. The time is how long it takes until the first one is heard.
pub(super) trait Fill: FnMut(&mut [f32], Duration) + Send + 'static {}
impl<F: FnMut(&mut [f32], Duration) + Send + 'static> Fill for F {}

pub(super) enum Speaker {
    Real {
        stream: cpal::Stream,
        is_lost: Arc<AtomicBool>,
    },
    /// A computer without one. The time has to go on there, too.
    Nobody { is_over: Arc<AtomicBool> },
}

/// So long it waits for a device that does not answer.
const ANSWER: Duration = Duration::from_secs(3);
/// How often the one that does not exist asks for sound.
const TICK: Duration = Duration::from_millis(10);

impl Speaker {
    /// Plays at once. `lost` is called when it is gone and another one is needed.
    pub fn open(fill: impl Fill, lost: impl Fn() + Send + 'static) -> Result<Speaker, Trouble> {
        #[cfg(target_os = "windows")]
        crate::microphone::prepare();
        let broken = |error: cpal::Error| Trouble::Broken(error.to_string());
        let device = cpal::default_host().default_output_device();
        let device = device.ok_or_else(|| Trouble::Broken("there is no loudspeaker".into()))?;
        // In the format that it has, because `cpal` would change it for all other apps too.
        let config = device.default_output_config().map_err(broken)?;
        let mut mouth = Mouth::new(fill, config.sample_rate(), usize::from(config.channels()));
        let format = config.sample_format();
        let give = Mouth::giver(format)
            .ok_or_else(|| Trouble::Broken(format!("unknown format {format}")))?;
        let is_lost = Arc::new(AtomicBool::new(false));
        let tell = is_lost.clone();
        let stream = device.build_output_stream_raw(
            config.config(),
            format,
            move |out: &mut Data, about: &OutputCallbackInfo| {
                let time = about.timestamp();
                let delay = time.playback.checked_duration_since(time.callback);
                give(&mut mouth, out, delay.unwrap_or_default());
            },
            move |error| {
                let goes_on = [
                    ErrorKind::Xrun,
                    ErrorKind::RealtimeDenied,
                    ErrorKind::DeviceChanged,
                ];
                if !goes_on.contains(&error.kind()) {
                    tell.store(true, Ordering::Release);
                    lost();
                }
            },
            Some(ANSWER),
        );
        let stream = stream.map_err(broken)?;
        stream.play().map_err(broken)?;
        Ok(Speaker::Real { stream, is_lost })
    }

    /// Nobody hears anything, and the time goes on as if somebody did.
    pub fn nobody(mut fill: impl Fill) -> Speaker {
        let is_over = Arc::new(AtomicBool::new(false));
        let stop = is_over.clone();
        let tick = move || {
            let (began, mut given) = (Instant::now(), 0_u64);
            while !stop.load(Ordering::Acquire) {
                let due = (began.elapsed().as_secs_f64() * f64::from(RATE)) as u64;
                // After the computer slept, nobody wants to hear the whole night at once.
                let count = (due - given).min(u64::from(RATE) / 10);
                given = due;
                fill(&mut vec![0.0; count as usize * 2], Duration::ZERO);
                thread::sleep(TICK);
            }
        };
        // Without a thread it stands still, and there is nothing to hear that could be missed.
        let _ = thread::Builder::new()
            .name("no loudspeaker".into())
            .spawn(tick);
        Speaker::Nobody { is_over }
    }

    pub fn is_real(&self) -> bool {
        matches!(self, Speaker::Real { .. })
    }

    pub fn is_lost(&self) -> bool {
        match self {
            Speaker::Real { is_lost, .. } => is_lost.load(Ordering::Acquire),
            Speaker::Nobody { .. } => false,
        }
    }

    /// While it stands still, the system can switch the device off.
    pub fn stand_still(&self, still: bool) {
        if let Speaker::Real { stream, is_lost } = self {
            let done = match still {
                true => stream.pause(),
                false => stream.play(),
            };
            if done.is_err() {
                is_lost.store(true, Ordering::Release);
            }
        }
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        if let Speaker::Nobody { is_over } = self {
            is_over.store(true, Ordering::Release);
        }
    }
}

/// Brings the sound into the form that the device wants.
struct Mouth<F> {
    fill: F,
    rate: u32,
    channels: usize,
    /// For each side, if the device has another number of samples a second.
    converters: Option<[Converter; 2]>,
    ready: VecDeque<[f32; 2]>,
    block: Vec<f32>,
}

/// So many samples go through a converter at once.
const PIECE: usize = 480;

type Give<F> = fn(&mut Mouth<F>, &mut Data, Duration);

impl<F: Fill> Mouth<F> {
    fn new(fill: F, rate: u32, channels: usize) -> Mouth<F> {
        let converter = || Converter::between(RATE, rate);
        Mouth {
            fill,
            rate: rate.max(1),
            channels: channels.max(1),
            converters: (rate != RATE).then(|| [converter(), converter()]),
            ready: VecDeque::new(),
            block: Vec::new(),
        }
    }

    fn giver(format: SampleFormat) -> Option<Give<F>> {
        fn give<F: Fill, T: SizedSample + FromSample<f32>>(
            mouth: &mut Mouth<F>,
            out: &mut Data,
            delay: Duration,
        ) {
            if let Some(out) = out.as_slice_mut::<T>() {
                mouth.give(out, delay);
            }
        }
        Some(match format {
            SampleFormat::I16 => give::<F, i16>,
            SampleFormat::I24 => give::<F, cpal::I24>,
            SampleFormat::I32 => give::<F, i32>,
            SampleFormat::U8 => give::<F, u8>,
            SampleFormat::U16 => give::<F, u16>,
            SampleFormat::F32 => give::<F, f32>,
            SampleFormat::F64 => give::<F, f64>,
            _ => return None,
        })
    }

    fn give<T: SizedSample + FromSample<f32>>(&mut self, out: &mut [T], delay: Duration) {
        let frames = out.len() / self.channels;
        self.make_ready(frames, delay);
        for frame in out.chunks_mut(self.channels) {
            let [left, right] = self.ready.pop_front().unwrap_or_default();
            match frame {
                [one] => *one = T::from_sample((left + right) / 2.0),
                [first, second, others @ ..] => {
                    *first = T::from_sample(left);
                    *second = T::from_sample(right);
                    others.fill(T::from_sample(0.0));
                }
                [] => {}
            }
        }
    }

    fn make_ready(&mut self, frames: usize, delay: Duration) {
        while self.ready.len() < frames {
            let later = self.ready.len() as f64 / f64::from(self.rate);
            let wanted = match self.converters {
                Some(_) => PIECE,
                None => frames - self.ready.len(),
            };
            self.block.resize(wanted * 2, 0.0);
            (self.fill)(&mut self.block, delay + Duration::from_secs_f64(later));
            let sound = self.block.as_chunks::<2>().0;
            let Some(converters) = &mut self.converters else {
                self.ready.extend(sound);
                continue;
            };
            let mut sides = [Vec::new(), Vec::new()];
            for (side, converter) in converters.iter_mut().enumerate() {
                let one: Vec<f32> = sound.iter().map(|it| it[side]).collect();
                converter.convert(&one, &mut sides[side]);
            }
            let [left, right] = &sides;
            self.ready
                .extend(left.iter().zip(right).map(|it| [*it.0, *it.1]));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// Counts up, and says for when.
    fn counting() -> impl Fill {
        let mut count = 0;
        move |out: &mut [f32], _: Duration| {
            for frame in out.as_chunks_mut::<2>().0 {
                *frame = [count as f32 / 1e6, 0.5];
                count += 1;
            }
        }
    }

    #[test]
    fn the_usual_device_gets_the_sound_as_it_is() {
        let mut mouth = Mouth::new(counting(), RATE, 2);
        let mut out = [0.0_f32; 1_000];
        mouth.give(&mut out, Duration::ZERO);
        mouth.give(&mut out, Duration::ZERO);
        assert_eq!((out[0], out[1], out[998]), (500.0 / 1e6, 0.5, 999.0 / 1e6));
    }

    #[test]
    fn one_channel_hears_both_sides_and_many_hear_it_in_front() {
        let mut mouth = Mouth::new(counting(), RATE, 1);
        let mut out = [9_i16; 4];
        mouth.give(&mut out, Duration::ZERO);
        assert!(out.iter().all(|it| it.abs_diff(8_192) < 3), "{out:?}");
        let mut mouth = Mouth::new(counting(), RATE, 6);
        let mut out = [9.0_f32; 12];
        mouth.give(&mut out, Duration::ZERO);
        assert_eq!(out[6..], [1.0 / 1e6, 0.5, 0.0, 0.0, 0.0, 0.0]);
        // No room, and a device that says it has no channels
        mouth.give(&mut [0.0_f32; 0], Duration::ZERO);
        Mouth::new(counting(), RATE, 0).give(&mut out, Duration::ZERO);
    }

    #[test]
    fn another_device_asks_for_as_much_as_it_plays() {
        for rate in [44_100, 96_000, 8_000] {
            let (send, asked) = channel();
            let fill = move |out: &mut [f32], delay: Duration| {
                out.fill(0.25);
                send.send((out.len() / 2, delay)).unwrap();
            };
            let mut mouth = Mouth::new(fill, rate, 2);
            let mut out = vec![0.0_f32; 1_024];
            let seconds = 20;
            for _ in 0..rate as usize * seconds / 512 {
                mouth.give(&mut out, Duration::from_millis(50));
            }
            assert!(out.iter().all(|it| (it - 0.25).abs() < 1e-3), "{rate}");
            let asked: Vec<(usize, Duration)> = asked.try_iter().collect();
            let all: usize = asked.iter().map(|it| it.0).sum();
            assert!(
                all.abs_diff(RATE as usize * seconds) < 4_000,
                "{rate}: {all}"
            );
            // What is asked for later in the same piece is heard later.
            let delays = asked.iter().map(|it| it.1.as_millis());
            assert!(
                delays
                    .clone()
                    .all(|it| it >= 50 && it < 50 + 1_024 * 1_000 / u128::from(rate))
            );
            assert!(rate > 48_000 || delays.max() > Some(50));
        }
    }

    #[test]
    fn without_a_loudspeaker_the_time_goes_on() {
        let (send, asked) = channel();
        let fill = move |out: &mut [f32], _: Duration| {
            let _ = send.send(out.len() / 2);
        };
        let began = Instant::now();
        let speaker = Speaker::nobody(fill);
        let mut count = 0;
        while count < RATE as usize / 5 {
            count += asked.recv_timeout(Duration::from_secs(20)).unwrap();
        }
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(190), "{took:?} is too fast");
        assert!(!speaker.is_lost());
        drop(speaker);
        while asked.recv_timeout(Duration::from_secs(20)).is_ok() {}
    }
}
