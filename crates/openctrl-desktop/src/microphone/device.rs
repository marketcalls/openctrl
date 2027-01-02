//! The real microphones of this computer.

use super::recording::{Device, Event, Heard, Recorder};
use super::{Microphone, Permission, Trouble, convert, permission, system};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Data, ErrorKind, FromSample, SampleFormat, SizedSample};
use std::fmt;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

/// All microphones that are connected. Opens none of them. It asks the system about each one, so not on the UI thread.
pub fn list() -> Result<Vec<Microphone>, Trouble> {
    system::prepare();
    let host = cpal::default_host();
    let default = host.default_input_device();
    let default = default.and_then(|device| device.id().ok());
    let devices = host.input_devices().map_err(|error| trouble(&error))?;
    let known = devices.filter_map(|device| {
        let id = device.id().ok()?;
        let (name, kind) = system::describe(&device, id.id())?;
        Some(Microphone {
            is_default: default.as_ref() == Some(&id),
            id: id.id().to_owned(),
            name,
            kind,
        })
    });
    Ok(known.collect())
}

/// The first sound of a wireless headset can take two seconds.
const PATIENCE: Duration = Duration::from_secs(3);

/// Turns the microphone with this id on, until the recording is dropped. Does not ask the person: that is `ask`. It can take a
/// second, so not on the UI thread.
pub fn record(id: &str) -> Result<Recording, Trouble> {
    if permission() != Permission::Allowed {
        return Err(Trouble::NotAllowed);
    }
    system::prepare();
    let real = Real { id: id.to_owned() };
    Recorder::start(real, PATIENCE).map(Recording)
}

/// A microphone that is on. Whoever has it reads it in a loop, because the sound waits in memory until then.
pub struct Recording(Recorder<Real>);

impl Recording {
    /// Waits for the next event, but not longer than `limit`. After `Event::Ended` the same comes again at once.
    pub fn next(&mut self, limit: Duration) -> Option<Event> {
        self.0.next(limit)
    }

    /// Whether anything but plain silence came. Only from then on it is true to tell the person to speak.
    pub fn hears(&self) -> bool {
        self.0.hears()
    }

    /// Turns the microphone off and gives the sound that `next` has not given yet.
    pub fn finish(self) -> Vec<f32> {
        self.0.finish()
    }
}

impl fmt::Debug for Recording {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Recording")
    }
}

struct Real {
    id: String,
}

/// So long it waits for a device that does not answer.
const ANSWER: Duration = Duration::from_secs(3);

impl Device for Real {
    type Stream = cpal::Stream;

    fn open(&self, tell: Sender<Heard>) -> Result<(cpal::Stream, u32), Trouble> {
        let tell_trouble = tell.clone();
        let sound = move |samples, _, ago| {
            let now = Instant::now();
            let since = now.checked_sub(ago).unwrap_or(now);
            let _ = tell.send(Heard::Sound(samples, since));
        };
        let interrupted = move |heard| {
            let _ = tell_trouble.send(heard);
        };
        listen(&self.id, sound, interrupted)
    }
}

/// Opens this microphone, and also says how many samples a second it delivers. A thread of the system calls both, so they must not
/// wait for anything. `sound` gets one channel, and when its first sample was heard, by the clock with which the system writes times:
/// that of `CMClock` on a Mac, and of `QueryPerformanceCounter` on Windows. The last one is how long ago that was.
pub(crate) fn listen(
    id: &str,
    sound: impl Fn(Vec<f32>, Duration, Duration) + Send + 'static,
    interrupted: impl Fn(Heard) + Send + 'static,
) -> Result<(cpal::Stream, u32), Trouble> {
    let host = cpal::default_host();
    // Never "the default device": the system would quietly go on with another one if that changes. And only a microphone,
    // because from a loudspeaker `cpal` records what the computer plays.
    let mut devices = host.input_devices().map_err(|error| trouble(&error))?;
    let is_this = |device: &cpal::Device| device.id().is_ok_and(|it| it.id() == id);
    let device = devices.find(is_this).ok_or(Trouble::Gone)?;
    // In the format that it has, because `cpal` would change it for all other apps too.
    let config = device
        .default_input_config()
        .map_err(|error| trouble(&error))?;
    let format = config.sample_format();
    let read = reader(format).ok_or_else(|| Trouble::Broken(format!("unknown format {format}")))?;
    let channels = usize::from(config.channels());
    let stream = device.build_input_stream_raw(
        config.config(),
        format,
        move |data, info| {
            let time = info.timestamp();
            let heard = time
                .capture
                .checked_duration_since(cpal::StreamInstant::ZERO);
            let ago = time.callback.checked_duration_since(time.capture);
            let samples = read(data, channels);
            sound(samples, heard.unwrap_or_default(), ago.unwrap_or_default());
        },
        move |error| {
            if let Some(heard) = interruption(&error) {
                interrupted(heard);
            }
        },
        Some(ANSWER),
    );
    let stream = stream.map_err(|error| trouble(&error))?;
    stream.play().map_err(|error| trouble(&error))?;
    Ok((stream, config.sample_rate()))
}

type Reader = fn(&Data, usize) -> Vec<f32>;

fn reader(format: SampleFormat) -> Option<Reader> {
    fn read<T: SizedSample>(data: &Data, channels: usize) -> Vec<f32>
    where
        f32: FromSample<T>,
    {
        convert::one_channel(data.as_slice::<T>().unwrap_or_default(), channels)
    }
    Some(match format {
        SampleFormat::I8 => read::<i8>,
        SampleFormat::I16 => read::<i16>,
        SampleFormat::I24 => read::<cpal::I24>,
        SampleFormat::I32 => read::<i32>,
        SampleFormat::U8 => read::<u8>,
        SampleFormat::U16 => read::<u16>,
        SampleFormat::F32 => read::<f32>,
        SampleFormat::F64 => read::<f64>,
        _ => return None,
    })
}

/// What an error during a recording means. Nothing if the sound goes on.
fn interruption(error: &cpal::Error) -> Option<Heard> {
    match error.kind() {
        ErrorKind::Xrun | ErrorKind::RealtimeDenied => None,
        ErrorKind::StreamInvalidated | ErrorKind::DeviceChanged => Some(Heard::Changed),
        _ => Some(Heard::Ended(trouble(error))),
    }
}

/// How Windows says that the switch for the microphone is off. `cpal` hands it on only as a part of the text.
const DENIED: &str = "(os error -2147024891)";

fn trouble(error: &cpal::Error) -> Trouble {
    let message = error.message().unwrap_or_default();
    match error.kind() {
        ErrorKind::PermissionDenied => Trouble::NotAllowed,
        _ if message.contains(DENIED) => Trouble::NotAllowed,
        ErrorKind::DeviceNotAvailable => Trouble::Gone,
        ErrorKind::DeviceBusy => Trouble::Busy,
        _ => Trouble::Broken(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microphone::{Why, ask, choose};
    use std::sync::mpsc::channel;

    #[test]
    fn a_refusal_by_the_system_leads_to_the_settings_and_not_to_an_error() {
        // As `cpal` builds it from the number of the system. The words before it are in the language of the computer.
        let refused = std::io::Error::from_raw_os_error(-2_147_024_891);
        let refused = cpal::Error::with_message(ErrorKind::BackendError, refused.to_string());
        assert_eq!(trouble(&refused), Trouble::NotAllowed);
        let refused = cpal::Error::from(ErrorKind::PermissionDenied);
        assert_eq!(trouble(&refused), Trouble::NotAllowed);
        let other = cpal::Error::with_message(ErrorKind::BackendError, "no driver");
        assert!(matches!(trouble(&other), Trouble::Broken(why) if why.contains("no driver")));
    }

    #[test]
    fn a_short_gap_does_not_end_the_recording() {
        assert!(interruption(&ErrorKind::Xrun.into()).is_none());
        assert!(interruption(&ErrorKind::RealtimeDenied.into()).is_none());
        let changed = interruption(&ErrorKind::StreamInvalidated.into());
        assert!(matches!(changed, Some(Heard::Changed)));
        let gone = interruption(&ErrorKind::DeviceNotAvailable.into());
        assert!(matches!(gone, Some(Heard::Ended(Trouble::Gone))));
    }

    /// Opens nothing, so nobody is asked for a permission. The computers of CI may have no microphone at all.
    #[test]
    fn the_list_can_be_read_without_a_permission() {
        let all = list();
        assert!(
            all.is_ok() || cfg!(windows),
            "a server may have no sound at all: {all:?}"
        );
        let all = all.unwrap_or_default();
        assert!(
            all.iter()
                .filter(|microphone| microphone.is_default)
                .count()
                <= 1
        );
        for (index, microphone) in all.iter().enumerate() {
            assert!(!microphone.id.is_empty() && !microphone.name.is_empty());
            let twice = all[index + 1..]
                .iter()
                .any(|other| other.id == microphone.id);
            assert!(!twice, "an id has to be the only one of its kind");
        }
        assert_eq!(choose(&all, None).is_some(), !all.is_empty());
    }

    #[test]
    fn a_microphone_that_is_not_there_is_gone() {
        let real = Real {
            id: "no such microphone".into(),
        };
        let (tell, _heard) = channel();
        let trouble = real.open(tell).err().expect("not there");
        assert!(matches!(trouble, Trouble::Gone | Trouble::Broken(_)));
    }

    /// Speak while it runs, pull out the headset, or switch the microphone off in the settings. Nothing is kept:
    /// `cargo test -p openctrl-desktop --lib -- --ignored --nocapture what_the_microphone_hears`
    #[test]
    #[ignore = "turns on the microphone, and the system asks for the permission"]
    fn what_the_microphone_hears() {
        println!("the system says: {:?}", permission());
        if permission() == Permission::NotAsked {
            let (send, answer) = channel();
            ask(move |permission| send.send(permission).unwrap());
            println!("the person says: {:?}", answer.recv().unwrap());
        }
        let all = list().unwrap();
        for microphone in &all {
            println!("{:?} default: {}", microphone.kind, microphone.is_default);
        }
        let choice = choose(&all, None).expect("a microphone");
        println!("takes {:?}, {:?}", choice.microphone.kind, choice.why);
        assert_ne!(choice.why, Why::Wanted);
        let start = Instant::now();
        let mut recording = record(&choice.microphone.id).unwrap();
        println!("open after {:?}", start.elapsed());
        let (mut samples, mut first) = (0, None);
        while start.elapsed() < Duration::from_secs(10) {
            match recording.next(Duration::from_millis(100)) {
                Some(Event::Sound {
                    samples: some,
                    level,
                    ..
                }) => {
                    if recording.hears() && first.is_none() {
                        first = Some(start.elapsed());
                        println!("hears something after {first:?}");
                    }
                    samples += some.len();
                    println!("{}", "#".repeat((level * 60.0) as usize));
                }
                Some(Event::Ended(trouble)) => {
                    println!("{trouble}");
                    break;
                }
                other => println!("{other:?}"),
            }
        }
        samples += recording.finish().len();
        println!("{:.2} s of sound", samples as f32 / convert::RATE as f32);
    }
}
