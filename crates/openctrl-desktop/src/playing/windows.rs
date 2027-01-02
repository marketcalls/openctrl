//! Windows gives the sound of a process and of all that it started. Its manual promises this from Windows 11 on, and an older one
//! may refuse.

use super::family;
use crate::microphone::{self, Converter, one_channel};
use crate::windows::apps::parents;
use openctrl_core::screen::{Running, Trouble};
use std::mem::ManuallyDrop;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, E_UNEXPECTED, HANDLE};
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_EVENTCALLBACK, AUDCLNT_STREAMFLAGS_LOOPBACK, AUDIOCLIENT_ACTIVATION_PARAMS,
    AUDIOCLIENT_ACTIVATION_PARAMS_0, AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
    AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS, ActivateAudioInterfaceAsync,
    IActivateAudioInterfaceAsyncOperation, IActivateAudioInterfaceCompletionHandler,
    IActivateAudioInterfaceCompletionHandler_Impl, IAudioCaptureClient, IAudioClient,
    PROCESS_LOOPBACK_MODE, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
    VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, WAVE_FORMAT_PCM, WAVEFORMATEX,
};
use windows::Win32::System::Com::BLOB;
use windows::Win32::System::Com::StructuredStorage::{
    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{HRESULT, IUnknown, Interface, Ref, Result, implement};

/// For the answer of the system.
const LIMIT: Duration = Duration::from_secs(5);
/// After so long the thread looks whether anybody still wants the sound, also when nothing plays.
const LOOK_UP: u32 = 200;

/// The format in the system's own example. Which others it takes for this is written nowhere.
const ITS_RATE: u32 = 44_100;
const CHANNELS: u16 = 2;
const BYTES: u16 = 2;
/// For how long the system keeps what nobody has read yet, in units of 100 billionths of a second.
const KEPT: i64 = 2_000_000;

pub struct Stream(Arc<AtomicBool>);

impl Drop for Stream {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub fn open(app: &Running, tell: Sender<Vec<f32>>) -> std::result::Result<Stream, Trouble> {
    microphone::prepare();
    let process = root(app.pid);
    let is_over = Arc::new(AtomicBool::new(false));
    let stream = Stream(is_over.clone());
    let (began, has_begun) = channel();
    // Everything about the sound stays on one thread.
    let listen = move || match Capture::start(process) {
        Ok(capture) => {
            if began.send(None).is_ok() {
                capture.run(&tell, &is_over);
            }
        }
        Err(error) => {
            let _ = began.send(Some(error.code()));
        }
    };
    let failed = |why: String| Trouble::Failed(why);
    let thread = thread::Builder::new().name("playing".into());
    thread
        .spawn(listen)
        .map_err(|error| failed(error.to_string()))?;
    match has_begun.recv_timeout(LIMIT) {
        Ok(None) => Ok(stream),
        Ok(Some(code)) => Err(failed(format!("{CANNOT} ({:#010x})", code.0))),
        Err(_) => Err(failed(CANNOT.into())),
    }
}

const CANNOT: &str =
    "This Windows does not give openctrl the sound of one app, so it cannot listen here.";

/// A browser plays from another process than the one that its window belongs to, and both come from the same first one.
pub(crate) fn root(process: u32) -> u32 {
    let Some(file) = microphone::file(process) else {
        return process;
    };
    let parents = parents();
    let parent = |pid: u32| parents.iter().find(|it| it.0 == pid).map(|it| it.1);
    let is_same = |pid: u32| microphone::file(pid).as_ref() == Some(&file);
    family::root(process, parent, is_same)
}

struct Capture {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    event: Event,
}

impl Capture {
    fn start(process: u32) -> Result<Capture> {
        let client = activate(process, PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE)?;
        let block = CHANNELS * BYTES;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS,
            nSamplesPerSec: ITS_RATE,
            nAvgBytesPerSec: ITS_RATE * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: BYTES * 8,
            cbSize: 0,
        };
        let flags = AUDCLNT_STREAMFLAGS_LOOPBACK
            | AUDCLNT_STREAMFLAGS_EVENTCALLBACK
            | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
        // SAFETY: the format lives during the call, and the event as long as the client that uses it.
        unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, KEPT, 0, &format, None)?;
            let event = Event(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(event.0)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Capture {
                client,
                capture,
                event,
            })
        }
    }

    /// Ends when nobody wants the sound any more, or when the system gives no more.
    fn run(&self, tell: &Sender<Vec<f32>>, is_over: &AtomicBool) {
        let mut converter = Converter::new(ITS_RATE);
        while !is_over.load(Ordering::Relaxed) {
            // SAFETY: the event is open as long as `self`.
            unsafe { WaitForSingleObject(self.event.0, LOOK_UP) };
            let Ok(sound) = self.read() else {
                return;
            };
            let mut converted = Vec::new();
            converter.convert(&one_channel(&sound, usize::from(CHANNELS)), &mut converted);
            if !converted.is_empty() && tell.send(converted).is_err() {
                return;
            }
        }
    }

    /// Everything that is there.
    fn read(&self) -> Result<Vec<i16>> {
        let mut sound = Vec::new();
        // SAFETY: the system says how many frames lie at the place that it gives, and gets each packet back once.
        unsafe {
            while self.capture.GetNextPacketSize()? > 0 {
                let (mut place, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                self.capture
                    .GetBuffer(&mut place, &mut frames, &mut flags, None, None)?;
                let count = frames as usize * usize::from(CHANNELS);
                let is_silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                match is_silent || place.is_null() {
                    true => sound.resize(sound.len() + count, 0),
                    false => {
                        let samples = std::slice::from_raw_parts(place.cast::<[u8; 2]>(), count);
                        sound.extend(samples.iter().map(|it| i16::from_le_bytes(*it)));
                    }
                }
                self.capture.ReleaseBuffer(frames)?;
            }
        }
        Ok(sound)
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        // SAFETY: a stream that has stopped by itself only gives an error.
        let _ = unsafe { self.client.Stop() };
    }
}

/// Of the system, to wait for.
pub(crate) struct Event(pub HANDLE);

impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: nobody else has it.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// Gives the sound of this process and of all that it started, or everything except that.
pub(crate) fn activate(process: u32, mode: PROCESS_LOOPBACK_MODE) -> Result<IAudioClient> {
    // On the heap, because the system may still read it when the time is over.
    let mut wish = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: mode,
            },
        },
    });
    // Dropping it would give the wish back to the system, which never owned it.
    let wrapped = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: (&raw mut *wish).cast(),
                    },
                },
            }),
        },
    });
    let (send, receive) = channel();
    let done: IActivateAudioInterfaceCompletionHandler = Done(send).into();
    // SAFETY: all of it is valid during the call, and the wish also after it.
    let _operation = unsafe {
        ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
            &IAudioClient::IID,
            Some(&raw const *wrapped),
            &done,
        )?
    };
    match receive.recv_timeout(LIMIT) {
        Ok(client) => client.map(|it| it.0),
        Err(_) => {
            Box::leak(wish);
            Err(E_UNEXPECTED.into())
        }
    }
}

/// From the thread of the system to ours.
struct Client(IAudioClient);

// SAFETY: this part of the system is made for use from every thread that `prepare` made ready for it, and only one has it.
unsafe impl Send for Client {}

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(Sender<Result<Client>>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(
        &self,
        operation: Ref<IActivateAudioInterfaceAsyncOperation>,
    ) -> Result<()> {
        let client = operation.ok().and_then(client);
        let _ = self.0.send(client.map(Client)); // whoever asked may have given up
        Ok(())
    }
}

fn client(operation: &IActivateAudioInterfaceAsyncOperation) -> Result<IAudioClient> {
    let (mut result, mut client) = (HRESULT(0), None::<IUnknown>);
    // SAFETY: both are valid places for the answers.
    unsafe { operation.GetActivateResult(&mut result, &mut client)? };
    result.ok()?;
    client.ok_or(E_UNEXPECTED)?.cast()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microphone::RATE;
    use windows::Win32::Media::Audio::{
        PlaySoundW, SND_ASYNC, SND_LOOP, SND_MEMORY, waveOutGetNumDevs,
    };
    use windows::core::PCWSTR;

    #[test]
    fn the_wish_is_as_long_as_in_the_header_of_the_system() {
        assert_eq!(size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>(), 12);
    }

    #[test]
    fn a_process_of_which_nothing_is_known_stands_for_itself() {
        assert_eq!(root(u32::MAX), u32::MAX);
        let own = std::process::id();
        assert_ne!(root(own), 0);
    }

    /// One second of a tone, as a file in memory.
    fn tone() -> Vec<u8> {
        let sample = |at: u32| {
            let angle = at as f32 / ITS_RATE as f32 * 440.0 * std::f32::consts::TAU;
            (angle.sin() * f32::from(i16::MAX) * 0.2) as i16
        };
        let sound: Vec<u8> = (0..ITS_RATE)
            .flat_map(|at| sample(at).to_le_bytes())
            .collect();
        let length = sound.len() as u32;
        [
            b"RIFF".to_vec(),
            (36 + length).to_le_bytes().to_vec(),
            b"WAVEfmt ".to_vec(),
            16_u32.to_le_bytes().to_vec(),
            [1_u16, 1].map(u16::to_le_bytes).concat(),
            [ITS_RATE, ITS_RATE * 2].map(u32::to_le_bytes).concat(),
            [2_u16, 16].map(u16::to_le_bytes).concat(),
            b"data".to_vec(),
            length.to_le_bytes().to_vec(),
            sound,
        ]
        .concat()
    }

    /// Here this process is the app. The computers that test every change have no speakers, and a tone goes nowhere then. What is
    /// left there is that the system opens the stream and gives silence.
    #[test]
    #[ignore = "plays a tone, and needs speakers"]
    fn on_screen_the_sound_of_one_process_arrives_until_it_ends() {
        let app = Running {
            name: "Test".into(),
            id: String::new(),
            pid: std::process::id(),
        };
        let playing = crate::playing::Playing::of(&app).unwrap();
        let file = tone();
        // SAFETY: the file lives until the tone is stopped below.
        let play = |file: PCWSTR| unsafe {
            PlaySoundW(file, None, SND_MEMORY | SND_ASYNC | SND_LOOP).ok()
        };
        play(PCWSTR(file.as_ptr().cast())).unwrap();
        let heard = playing.next(Duration::from_secs(2));
        play(PCWSTR::null()).unwrap();
        let heard = heard.unwrap();
        let loudest = heard.iter().fold(0.0_f32, |most, it| most.max(it.abs()));
        // SAFETY: it takes nothing and only counts.
        if unsafe { waveOutGetNumDevs() } == 0 {
            println!("NOT TESTED: this computer has no speakers, so no tone could arrive.");
            assert!(loudest < 0.001, "{loudest}");
            return;
        }
        assert!((0.05..0.3).contains(&loudest), "{loudest}");
        assert!(heard.len() > RATE as usize / 2, "{}", heard.len());
        let _ = playing.next(Duration::from_secs(1));
        let rest = playing.next(Duration::from_secs(1)).unwrap();
        assert!(rest.iter().all(|it| it.abs() < 0.001));
    }
}
