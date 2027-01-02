//! The sound comes from the same part of the Mac as openctrl's pictures of an app, and with the same permission. It belongs to a
//! stream that has a picture as well, so that one is as small and as rare as it can be, and nobody looks at it.
//!
//! The few calls that read a piece of sound are written down here, because the library for them would only be needed for these.

use super::family::is_part_of;
use crate::mac::system::program;
use crate::microphone::{Converter, Program, RATE, one_channel};
use crate::permissions::{Permission, granted};
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, DefinedClass, Encode, Encoding, RefEncode, define_class, msg_send};
use objc2_foundation::{NSArray, NSError, NSObject, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCContentFilter, SCRunningApplication, SCShareableContent, SCStream, SCStreamConfiguration,
    SCStreamDelegate, SCStreamOutput, SCStreamOutputType,
};
use openctrl_core::screen::{Running, Trouble};
use std::ffi::c_void;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// For each answer of the system.
const LIMIT: Duration = Duration::from_secs(5);

pub struct Stream {
    stream: Retained<SCStream>,
    ear: Retained<Ear>,
}

impl Drop for Stream {
    fn drop(&mut self) {
        // The system still calls both until it has stopped.
        let kept = (self.stream.clone(), self.ear.clone());
        let stopped = RcBlock::new(move |_: *mut NSError| {
            let _ = &kept;
        });
        // SAFETY: the block owns what it keeps.
        unsafe { self.stream.stopCaptureWithCompletionHandler(Some(&stopped)) };
    }
}

pub fn open(app: &Running, tell: Sender<Vec<f32>>) -> Result<Stream, Trouble> {
    if !granted(Permission::RecordScreen) {
        return Err(Trouble::NotPermitted("Screen Recording".into()));
    }
    let failed = |why: &str| Trouble::Failed(why.into());
    let content = content().ok_or(failed(NO_ANSWER))?;
    // SAFETY: only reads a list of the content.
    let displays = unsafe { content.displays() };
    let apps = with_all_parts(&content, std::slice::from_ref(app));
    let display = displays.firstObject().ok_or(failed(NO_ANSWER))?;
    if apps.is_empty() {
        return Err(failed(NO_WINDOW));
    }
    let ear = Ear::new(tell);
    let queue = DispatchQueue::new("openctrl.playing", None);
    // SAFETY: all objects are valid, and the stream keeps what it needs of them. `Stream` keeps the rest.
    let stream = unsafe {
        let filter = SCContentFilter::initWithDisplay_includingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&apps),
            &NSArray::new(),
        );
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &filter,
            &wishes(),
            Some(ProtocolObject::from_ref(&*ear)),
        );
        let output = ProtocolObject::from_ref(&*ear);
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(
                output,
                SCStreamOutputType::Audio,
                Some(&queue),
            )
            .map_err(|error| failed(&error.localizedDescription().to_string()))?;
        stream
    };
    let stream = Stream { stream, ear };
    let (began, has_begun) = channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        let error = unsafe { error.as_ref() };
        let _ = began.send(error.map(|it| it.localizedDescription().to_string()));
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
    unsafe { stream.stream.startCaptureWithCompletionHandler(Some(&done)) };
    match has_begun.recv_timeout(LIMIT) {
        Ok(None) => Ok(stream),
        Ok(Some(why)) => Err(failed(&why)),
        Err(_) => Err(failed(NO_ANSWER)),
    }
}

const NO_ANSWER: &str = "The system did not say in time what plays.";
const NO_WINDOW: &str = "The system knows no window of this app, so openctrl cannot listen to it.";

/// These apps as the system lists them, each with all programs that belong to it.
pub(crate) fn with_all_parts(
    content: &SCShareableContent,
    apps: &[Running],
) -> Vec<Retained<SCRunningApplication>> {
    let files: Vec<_> = apps.iter().map(|it| program(it.pid)).collect();
    // SAFETY: only reads a list of the content.
    let all = unsafe { content.applications() };
    let is_wanted = |other: &Retained<SCRunningApplication>| {
        let other = describe(other);
        let mut apps = apps.iter().zip(&files);
        apps.any(|(app, file)| is_part_of(app, file.as_deref(), &other, None))
    };
    all.iter().filter(is_wanted).collect()
}

fn describe(app: &SCRunningApplication) -> Program {
    // SAFETY: only reads a number and a name.
    let (pid, id) = unsafe { (app.processID().cast_unsigned(), app.bundleIdentifier()) };
    Program {
        pid,
        file: program(pid),
        id: Some(id.to_string()),
    }
}

/// What can be recorded now. Whoever asks without the permission makes the system ask the person, so look at that first. Nothing if
/// there is no answer in time.
struct Found(Retained<SCShareableContent>);

// SAFETY: nothing changes in it, and one thread after the other has it.
unsafe impl Send for Found {}

pub(crate) fn content() -> Option<Retained<SCShareableContent>> {
    let (send, receive) = channel();
    let found = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call, and longer once it is retained.
        if let Some(content) = unsafe { Retained::retain(content) } {
            let _ = send.send(Found(content)); // whoever asked may have given up
        }
    });
    // SAFETY: the block owns everything it uses, and a sender may be used on any thread. Also windows that nobody sees count,
    // because music plays on behind other windows, and what lies on the desktop, because a recording can only leave out what is in the
    // list.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, false, &found,
        );
    }
    drop(found);
    receive.recv_timeout(LIMIT).ok().map(|found| found.0)
}

fn wishes() -> Retained<SCStreamConfiguration> {
    // SAFETY: a new object, and numbers that it takes. The time is written as the system has it.
    unsafe {
        let wishes = SCStreamConfiguration::new();
        wishes.setCapturesAudio(true);
        wishes.setSampleRate(RATE as isize);
        wishes.setChannelCount(1);
        wishes.setExcludesCurrentProcessAudio(true);
        wishes.setWidth(2);
        wishes.setHeight(2);
        wishes.setShowsCursor(false);
        let _: () = msg_send![&*wishes, setMinimumFrameInterval: Time::minutes(1)];
        wishes
    }
}

/// `CMTime`
#[repr(C)]
struct Time {
    value: i64,
    scale: i32,
    flags: u32,
    epoch: i64,
}

impl Time {
    fn minutes(minutes: i64) -> Time {
        const IS_VALID: u32 = 1;
        Time {
            value: minutes * 60,
            scale: 1,
            flags: IS_VALID,
            epoch: 0,
        }
    }
}

// SAFETY: the same parts in the same order as in the header of the system, where it has no name.
unsafe impl Encode for Time {
    const ENCODING: Encoding = Encoding::Struct(
        "?",
        &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING],
    );
}

/// `CMSampleBuffer`
#[repr(C)]
struct Piece {
    _hidden: [u8; 0],
}

// SAFETY: nobody can look into it, and this is what the system calls it.
unsafe impl RefEncode for Piece {
    const ENCODING_REF: Encoding =
        Encoding::Pointer(&Encoding::Struct("opaqueCMSampleBuffer", &[]));
}

/// The beginning of `AudioStreamBasicDescription`, which is all that counts here.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Format {
    rate: f64,
    kind: u32,
    flags: u32,
    bytes_per_packet: u32,
    frames_per_packet: u32,
    bytes_per_frame: u32,
    channels: u32,
    bits: u32,
}

#[link(name = "CoreMedia", kind = "framework")]
unsafe extern "C" {
    fn CMSampleBufferGetDataBuffer(piece: *const Piece) -> *const c_void;
    fn CMSampleBufferGetFormatDescription(piece: *const Piece) -> *const c_void;
    fn CMAudioFormatDescriptionGetStreamBasicDescription(about: *const c_void) -> *const Format;
    fn CMBlockBufferGetDataLength(data: *const c_void) -> usize;
    fn CMBlockBufferCopyDataBytes(
        data: *const c_void,
        offset: usize,
        length: usize,
        into: *mut c_void,
    ) -> i32;
}

/// # Safety
/// `piece` comes from the system and lives during this call.
unsafe fn read(piece: *const Piece) -> Option<(Format, Vec<u8>)> {
    // SAFETY: everything that these give belongs to the piece. Nothing is read before it is known to be there, and the system
    // writes no more bytes than there is room for.
    unsafe {
        let about = CMSampleBufferGetFormatDescription(piece);
        let data = CMSampleBufferGetDataBuffer(piece);
        if about.is_null() || data.is_null() {
            return None;
        }
        let format = *CMAudioFormatDescriptionGetStreamBasicDescription(about).as_ref()?;
        let mut bytes = vec![0; CMBlockBufferGetDataLength(data)];
        let into = bytes.as_mut_ptr().cast();
        let status = CMBlockBufferCopyDataBytes(data, 0, bytes.len(), into);
        (status == 0).then_some((format, bytes))
    }
}

/// One channel. Nothing if it is no sound of the kind that the Mac says it sends.
fn samples(format: &Format, bytes: &[u8]) -> Option<Vec<f32>> {
    const PLAIN: u32 = u32::from_be_bytes(*b"lpcm");
    const IS_FLOAT: u32 = 1;
    const IS_BIG_ENDIAN: u32 = 1 << 1;
    /// All of the first channel, and then all of the next one.
    const ONE_AFTER_THE_OTHER: u32 = 1 << 5;
    let has = |flag: u32| format.flags & flag != 0;
    if format.kind != PLAIN || format.bits != 32 || !has(IS_FLOAT) || has(IS_BIG_ENDIAN) {
        return None;
    }
    let numbers = bytes.as_chunks::<4>().0.iter();
    let sound: Vec<f32> = numbers.map(|it| f32::from_le_bytes(*it)).collect();
    let channels = format.channels.max(1) as usize;
    let length = sound.len() / channels;
    Some(match channels > 1 && has(ONE_AFTER_THE_OTHER) {
        true => {
            let one_moment = |at: usize| (0..channels).map(move |channel| channel * length + at);
            let mixed: Vec<f32> = (0..length)
                .flat_map(one_moment)
                .map(|at| sound[at])
                .collect();
            one_channel(&mixed, channels)
        }
        false => one_channel(&sound, channels),
    })
}

struct Hears {
    /// Gone when no more sound will come.
    tell: Option<Sender<Vec<f32>>>,
    /// If the Mac does not send what it was asked for.
    converter: Option<(u32, Converter)>,
}

impl Hears {
    fn hear(&mut self, format: &Format, bytes: &[u8]) {
        let Some(sound) = samples(format, bytes) else {
            self.tell = None;
            return;
        };
        let rate = format.rate as u32;
        let sound = match rate == RATE {
            true => sound,
            false => {
                let known = self.converter.take().filter(|(from, _)| *from == rate);
                let (_, converter) = self
                    .converter
                    .insert(known.unwrap_or_else(|| (rate, Converter::new(rate))));
                let mut converted = Vec::new();
                converter.convert(&sound, &mut converted);
                converted
            }
        };
        if let Some(tell) = &self.tell {
            let _ = tell.send(sound); // nobody may listen any more
        }
    }
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[name = "OpenctrlEar"]
    #[ivars = Mutex<Hears>]
    struct Ear;

    unsafe impl NSObjectProtocol for Ear {}

    // SAFETY: the method takes what the system passes to it.
    unsafe impl SCStreamOutput for Ear {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn comes(&self, _: &SCStream, piece: *const Piece, kind: SCStreamOutputType) {
            if kind != SCStreamOutputType::Audio || piece.is_null() {
                return;
            }
            // SAFETY: the system passes a piece that lives during this call.
            if let Some((format, bytes)) = unsafe { read(piece) } {
                self.with(|it| it.hear(&format, &bytes));
            }
        }
    }

    // SAFETY: as above.
    unsafe impl SCStreamDelegate for Ear {
        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _: &SCStream, _: &NSError) {
            self.with(|it| it.tell = None);
        }
    }
);

impl Ear {
    fn new(tell: Sender<Vec<f32>>) -> Retained<Ear> {
        let ear = Ear::alloc().set_ivars(Mutex::new(Hears {
            tell: Some(tell),
            converter: None,
        }));
        // SAFETY: `init` of NSObject takes nothing and returns the object.
        unsafe { msg_send![super(ear), init] }
    }

    fn with(&self, act: impl FnOnce(&mut Hears)) {
        act(&mut self.ivars().lock().unwrap_or_else(PoisonError::into_inner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::TryRecvError;

    const PACKED: u32 = 1 | 1 << 3;
    const APART: u32 = PACKED | 1 << 5;

    fn format(rate: f64, channels: u32, flags: u32) -> Format {
        Format {
            rate,
            kind: u32::from_be_bytes(*b"lpcm"),
            flags,
            bytes_per_packet: 4,
            frames_per_packet: 1,
            bytes_per_frame: 4,
            channels,
            bits: 32,
        }
    }

    fn bytes(sound: &[f32]) -> Vec<u8> {
        sound.iter().flat_map(|it| it.to_le_bytes()).collect()
    }

    #[test]
    fn every_order_of_the_channels_becomes_one() {
        let sound = |channels, flags, numbers: &[f32]| {
            samples(&format(16_000.0, channels, flags), &bytes(numbers))
        };
        assert_eq!(sound(1, APART, &[0.5, 0.25]), Some(vec![0.5, 0.25]));
        assert_eq!(
            sound(2, PACKED, &[0.5, 0.0, 0.25, 0.75]),
            Some(vec![0.25, 0.5])
        );
        assert_eq!(
            sound(2, APART, &[0.5, 0.25, 0.0, 0.75]),
            Some(vec![0.25, 0.5])
        );
        // Whatever this is, it would only be noise.
        assert_eq!(sound(1, 1 << 2, &[0.5]), None);
        let other = Format {
            bits: 16,
            ..format(16_000.0, 1, PACKED)
        };
        assert_eq!(samples(&other, &[1, 2, 3, 4]), None);
    }

    #[test]
    fn another_rate_is_converted_and_another_kind_ends_it() {
        let (tell, sound) = channel();
        let mut hears = Hears {
            tell: Some(tell),
            converter: None,
        };
        hears.hear(&format(16_000.0, 1, PACKED), &bytes(&[0.1; 160]));
        assert_eq!(sound.try_recv(), Ok(vec![0.1; 160]));
        for _ in 0..10 {
            hears.hear(&format(48_000.0, 1, PACKED), &bytes(&[0.1; 4_800]));
        }
        let count: usize = sound.try_iter().map(|it| it.len()).sum();
        assert!((15_900..=16_000).contains(&count), "{count}");
        hears.hear(&format(16_000.0, 1, 0), &[0; 4]);
        assert_eq!(sound.try_recv(), Err(TryRecvError::Disconnected));
    }

    /// What the system would refuse at run time is noticed here. Nothing is recorded.
    #[test]
    fn the_system_takes_the_wishes_and_the_listener() {
        let wishes = wishes();
        // SAFETY: only reads numbers.
        let (hears, rate, channels) = unsafe {
            (
                wishes.capturesAudio(),
                wishes.sampleRate(),
                wishes.channelCount(),
            )
        };
        assert_eq!((hears, rate, channels), (true, RATE as isize, 1));
        // SAFETY: the same type as in the header of the system.
        let time: Time = unsafe { msg_send![&*wishes, minimumFrameInterval] };
        assert_eq!((time.value, time.scale), (60, 1));
        let (tell, sound) = channel();
        let ear = Ear::new(tell);
        ear.with(|it| it.hear(&format(16_000.0, 1, PACKED), &bytes(&[0.5])));
        assert_eq!(sound.try_recv(), Ok(vec![0.5]));
        drop(ear);
        assert_eq!(sound.try_recv(), Err(TryRecvError::Disconnected));
    }

    /// The test app plays a tone. openctrl's own sound would not come, and neither would that of the person's apps.
    #[test]
    #[ignore = "plays a tone, opens a window, and needs the permission to record the screen"]
    fn on_screen_the_sound_of_one_app_arrives_until_it_ends() {
        let mut child = std::process::Command::new(crate::mac::on_screen::program())
            .arg("--tone")
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let app = Running {
            name: "Test".into(),
            id: String::new(),
            pid: child.id(),
        };
        let playing = crate::playing::Playing::of(&app);
        let heard = playing.as_ref().map(|it| it.next(Duration::from_secs(2)));
        let _ = child.kill();
        let _ = child.wait();
        let heard = heard.expect("no stream").unwrap();
        let loudest = heard.iter().fold(0.0_f32, |most, it| most.max(it.abs()));
        assert!((0.1..0.3).contains(&loudest), "{loudest}");
        let expected = 2 * RATE as usize;
        assert!((expected / 2..expected * 2).contains(&heard.len()));
        // The rest of the tone may still be on its way.
        let playing = playing.unwrap();
        let _ = playing.next(Duration::from_secs(1));
        let rest = playing.next(Duration::from_secs(1)).unwrap_or_default();
        assert!(rest.iter().all(|it| it.abs() < 0.001));
    }
}
