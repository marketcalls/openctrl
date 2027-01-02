//! One stream of what the computer plays. Windows calls it a loopback.
//!
//! <https://learn.microsoft.com/en-us/windows/win32/coreaudio/loopback-recording>

use super::mix::two_channels;
use super::system::of_system;
use crate::playing::windows::{Event, activate};
use std::time::Duration;
use windows::Win32::Foundation::E_UNEXPECTED;
use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_EVENTCALLBACK,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient,
    IAudioClient, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator,
    PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE, WAVE_FORMAT_PCM, WAVEFORMATEX,
    WAVEFORMATEXTENSIBLE, eConsole, eRender,
};
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::{KSDATAFORMAT_SUBTYPE_IEEE_FLOAT, WAVE_FORMAT_IEEE_FLOAT};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::core::Result;

/// For how long Windows keeps what nobody has read yet, in units of 100 billionths of a second. This computer can be busy.
const KEPT: i64 = 10_000_000;
const VIDEO_RATE: u32 = openctrl_core::film::RATE;

/// How the numbers of a sound lie in memory.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub rate: u32,
    pub channels: u16,
    /// Four bytes with a point, or two bytes without one.
    pub has_point: bool,
}

/// For a stream that Windows converts to this.
const WANTED: Form = Form {
    rate: VIDEO_RATE,
    channels: 2,
    has_point: true,
};
/// As in the system's own example. Which others it takes is written nowhere.
const SURE: Form = Form {
    rate: 44_100,
    channels: 2,
    has_point: false,
};

impl Form {
    fn described(self) -> WAVEFORMATEX {
        let (tag, bytes) = match self.has_point {
            true => (WAVE_FORMAT_IEEE_FLOAT, 4),
            false => (WAVE_FORMAT_PCM, 2),
        };
        let block = self.channels * bytes;
        WAVEFORMATEX {
            wFormatTag: tag as u16,
            nChannels: self.channels,
            nSamplesPerSec: self.rate,
            nAvgBytesPerSec: self.rate * u32::from(block),
            nBlockAlign: block,
            wBitsPerSample: bytes * 8,
            cbSize: 0,
        }
    }

    /// Nothing if openctrl cannot read it.
    ///
    /// # Safety
    /// `place` is a description by the system, as long as it says itself.
    unsafe fn of(place: *const WAVEFORMATEX) -> Option<Form> {
        if place.is_null() {
            return None;
        }
        // SAFETY: as promised. The longer form is only read if there is one.
        let (plain, is_point) = unsafe {
            let plain = place.read_unaligned();
            let more = usize::from(plain.cbSize) + size_of::<WAVEFORMATEX>();
            let is_longer = u32::from(plain.wFormatTag) == WAVE_FORMAT_EXTENSIBLE
                && more >= size_of::<WAVEFORMATEXTENSIBLE>();
            let kind = is_longer.then(|| {
                let longer = place.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned();
                longer.SubFormat
            });
            let is_plain_point = u32::from(plain.wFormatTag) == WAVE_FORMAT_IEEE_FLOAT;
            (
                plain,
                is_plain_point || kind == Some(KSDATAFORMAT_SUBTYPE_IEEE_FLOAT),
            )
        };
        let is_usual = is_point && plain.wBitsPerSample == 32 && plain.nChannels > 0;
        (is_usual && plain.nSamplesPerSec > 0).then_some(Form {
            rate: plain.nSamplesPerSec,
            channels: plain.nChannels,
            has_point: true,
        })
    }
}

/// What came in one piece.
pub struct Packet {
    /// When it was played, by the clock of the system. Nothing if Windows does not know.
    pub at: Option<Duration>,
    /// Something is missing before it.
    pub is_new: bool,
    /// Left and right by turns.
    pub samples: Vec<f32>,
}

/// Plays until it is dropped. Used by one thread at a time.
pub struct Stream {
    client: IAudioClient,
    capture: IAudioCaptureClient,
    event: Event,
    form: Form,
}

// SAFETY: this part of the system is made for use from every thread that `prepare` made ready for it, and only one has it. A handle
// for events belongs to the whole process.
unsafe impl Send for Stream {}

/// The one that Windows plays on when nobody says otherwise, and its name for programs. There may be none.
pub fn speaker() -> Result<(IMMDevice, String)> {
    // SAFETY: `prepare` made this part of the system ready for every thread, and the name is given back once.
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let name = device.GetId()?;
        let text = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        Ok((device, text.unwrap_or_default()))
    }
}

impl Stream {
    /// Everything that is played on any speaker, except by this process and by what it started. Its manual promises this from build
    /// 20348 on, which is a Windows for servers, and Windows 11.
    pub fn without(process: u32) -> Result<Stream> {
        let open = |form| {
            let mode = PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE;
            let client = activate(process, mode)?;
            Stream::of(client, form, true)
        };
        open(WANTED).or_else(|_| open(SURE))
    }

    /// Everything that is played on this speaker, also by openctrl. It comes as the speaker gets it, because that always works.
    pub fn of_speaker(speaker: &IMMDevice) -> Result<Stream> {
        // SAFETY: the description is read while it is there, and given back once.
        unsafe {
            let client: IAudioClient = speaker.Activate(CLSCTX_ALL, None)?;
            let mix = client.GetMixFormat()?;
            let form = Form::of(mix);
            let stream = form.map(|form| Stream::begin(client, mix, form, 0));
            CoTaskMemFree(Some(mix.cast()));
            if let Some(stream) = stream {
                return stream;
            }
            Stream::of(speaker.Activate(CLSCTX_ALL, None)?, WANTED, true)
        }
    }

    fn of(client: IAudioClient, form: Form, converts: bool) -> Result<Stream> {
        let flags = match converts {
            true => AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            false => 0,
        };
        Stream::begin(client, &form.described(), form, flags)
    }

    /// `described` is the same as `form`, as Windows wants it.
    fn begin(
        client: IAudioClient,
        described: *const WAVEFORMATEX,
        form: Form,
        flags: u32,
    ) -> Result<Stream> {
        let flags = flags | AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_EVENTCALLBACK;
        // SAFETY: the description lives during the call, and the event as long as the client that uses it.
        unsafe {
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, KEPT, 0, described, None)?;
            let event = Event(CreateEventW(None, false, false, None)?);
            client.SetEventHandle(event.0)?;
            let capture = client.GetService()?;
            client.Start()?;
            Ok(Stream {
                client,
                capture,
                event,
                form,
            })
        }
    }

    pub fn rate(&self) -> u32 {
        self.form.rate
    }

    /// Until something has come, or so long. While nothing plays, nothing comes.
    pub fn wait(&self, limit: Duration) {
        let limit = u32::try_from(limit.as_millis()).unwrap_or(1_000);
        // SAFETY: the event is open as long as `self`.
        unsafe { WaitForSingleObject(self.event.0, limit) };
    }

    /// The next piece that is there already.
    pub fn next(&self) -> Result<Option<Packet>> {
        let (mut place, mut frames, mut flags, mut time) = (std::ptr::null_mut(), 0, 0, 0);
        // SAFETY: Windows says how much lies at the place that it gives, in the form that was agreed on, and gets it back once.
        unsafe {
            if self.capture.GetNextPacketSize()? == 0 {
                return Ok(None);
            }
            (self.capture).GetBuffer(&mut place, &mut frames, &mut flags, None, Some(&mut time))?;
            let count = frames as usize * usize::from(self.form.channels);
            let has = |flag: i32| flags & flag as u32 != 0;
            let samples = match has(AUDCLNT_BUFFERFLAGS_SILENT.0) || place.is_null() {
                true => vec![0.0; count],
                false => self.samples(place, count),
            };
            self.capture.ReleaseBuffer(frames)?;
            let is_known = time > 0 && !has(AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0);
            let time = i64::try_from(time).map_err(|_| E_UNEXPECTED)?;
            Ok(Some(Packet {
                at: is_known.then(|| of_system(time)),
                is_new: has(AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY.0),
                samples: two_channels(&samples, usize::from(self.form.channels)),
            }))
        }
    }

    /// # Safety
    /// So many numbers lie at this place, in the form of this stream.
    unsafe fn samples(&self, place: *const u8, count: usize) -> Vec<f32> {
        // SAFETY: as promised. As bytes they may lie anywhere.
        unsafe {
            match self.form.has_point {
                true => {
                    let all = std::slice::from_raw_parts(place.cast::<[u8; 4]>(), count);
                    all.iter().map(|it| f32::from_le_bytes(*it)).collect()
                }
                false => {
                    let all = std::slice::from_raw_parts(place.cast::<[u8; 2]>(), count);
                    let number = |it: &[u8; 2]| f32::from(i16::from_le_bytes(*it)) / 32_768.0;
                    all.iter().map(number).collect()
                }
            }
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: a stream that has stopped by itself only gives an error.
        let _ = unsafe { self.client.Stop() };
    }
}
