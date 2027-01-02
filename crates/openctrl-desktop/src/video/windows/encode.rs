//! Writes an MP4. The encoders are those of Windows, and the file is made by openctrl itself, because Windows would take only one
//! track of sound.

use super::media::{Media, read};
use super::{Trouble, from_time, trouble};
use crate::video::line::{Encoder, Stream};
use crate::video::mp4::{Mp4, PACKET, Sets, failed};
use crate::video::{Format, Picture, RATE, colors, samples, shape};
use openctrl_core::film::time;
use std::borrow::Cow;
use std::fs;
use std::mem::ManuallyDrop;
use std::path::Path;
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::{
    AACMFTEncoder, CMSH264EncoderMFT, CODECAPI_AVEncMPVDefaultBPictureCount,
    CODECAPI_AVEncMPVGOPSize, CODECAPI_AVEncVideoForceKeyFrame,
    ICodecAPI, IMFMediaBuffer, IMFMediaType, IMFSample, IMFTransform, MF_E_NOTACCEPTING,
    MF_E_TRANSFORM_NEED_MORE_INPUT, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MF_MT_AVG_BITRATE, MF_MT_FRAME_RATE,
    MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE, MF_MT_MPEG_SEQUENCE_HEADER, MF_MT_MPEG2_PROFILE,
    MF_MT_PIXEL_ASPECT_RATIO, MF_MT_TRANSFER_FUNCTION, MF_MT_VIDEO_NOMINAL_RANGE,
    MF_MT_VIDEO_PRIMARIES, MF_MT_YUV_MATRIX, MFAudioFormat_AAC, MFAudioFormat_PCM,
    MFMediaType_Audio, MFMediaType_Video, MFNominalRange_16_235, MFT_MESSAGE_COMMAND_DRAIN,
    MFT_MESSAGE_NOTIFY_BEGIN_STREAMING, MFT_MESSAGE_NOTIFY_END_OF_STREAM,
    MFT_MESSAGE_NOTIFY_START_OF_STREAM, MFT_OUTPUT_DATA_BUFFER, MFT_OUTPUT_STREAM_PROVIDES_SAMPLES,
    MFVideoFormat_H264, MFVideoFormat_NV12, MFVideoInterlace_Progressive, MFVideoPrimaries_BT709,
    MFVideoTransFunc_709, MFVideoTransferMatrix_BT709, eAVEncH264VProfile_High,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{GUID, Interface};

/// From each of these pictures a player can begin, so they decide how quick a jump is.
const KEYS: Duration = Duration::from_secs(2);
/// The encoder holds back some sound. So much silence pushes it out.
const SILENCE: u64 = 4 * PACKET;

pub struct File {
    out: Mp4<fs::File>,
    pictures: Transform,
    /// What can be changed while it works.
    settings: Option<ICodecAPI>,
    size: (usize, usize),
    /// How long a picture is seen if the next one comes in time.
    each: Duration,
    /// For a picture that stands still.
    last: Option<IMFMediaBuffer>,
    /// When a player can begin for the last time so far.
    key: Duration,
    sounds: Vec<Track>,
    media: Media,
}

struct Track {
    encoder: Transform,
    channels: u64,
    /// So many samples of each channel went in, and so many packets went into the file.
    samples: u64,
    packets: u64,
}

impl File {
    pub fn create(file: &Path, format: &Format) -> Result<File, Trouble> {
        File::of_size(shape::encoded(format)?, file, format)
    }

    /// Also one that is larger than openctrl makes it, so that a test can find out what Windows really takes.
    pub(super) fn of_size(size: (u32, u32), file: &Path, format: &Format) -> Result<File, Trouble> {
        let media = Media::start()?;
        let rate = format.rate.clamp(1, 120);
        let (pictures, settings) = picture_encoder(&media, size, rate)?;
        let sounds: Result<Vec<_>, _> = format
            .sounds
            .iter()
            .map(|channels| Track::new(&media, u32::from(*channels)))
            .collect();
        let sounds = sounds?;
        // Last, so that nothing is left if there is no encoder.
        let out = fs::File::create_new(file).map_err(failed)?;
        // Nothing comes before the sound, because the first packet of this encoder has the first samples in it. That is what others
        // report. The test in which a sound and a picture come together notices it if it is not so.
        let mut out = Mp4::new(out, size, &format.sounds, 0);
        out.set(pictures.sets());
        Ok(File {
            out,
            pictures,
            settings,
            size: (size.0 as usize, size.1 as usize),
            each: Duration::from_secs(1) / rate,
            last: None,
            key: Duration::ZERO,
            sounds,
            media,
        })
    }

    fn encode(&mut self, content: &IMFMediaBuffer, time: Duration) -> Result<(), Trouble> {
        if time >= self.key + KEYS {
            self.key = time;
            // The encoder counts pictures, and on a still screen they come seldom.
            set(self.settings.as_ref(), &CODECAPI_AVEncVideoForceKeyFrame, 1);
        }
        let sample = self.media.sample(content, time, self.each)?;
        let done = self.pictures.push(&sample)?;
        self.add(done)
    }

    fn add(&mut self, pictures: Vec<Packet>) -> Result<(), Trouble> {
        for picture in pictures {
            self.out.add_picture(picture.time, &picture.data)?;
        }
        Ok(())
    }
}

impl Encoder for File {
    /// It works while it is called, so it can always take more.
    fn is_ready(&mut self, _: Stream) -> Result<bool, Trouble> {
        Ok(true)
    }

    fn picture(&mut self, picture: &Picture) -> Result<(), Trouble> {
        let (width, height) = self.size;
        let has_size = (picture.width as usize, picture.height as usize) == self.size;
        let pixels = match has_size {
            true => Cow::Borrowed(&picture.pixels),
            false => {
                let mut pixels = vec![0; width * height * 4];
                shape::lay(picture, self.size, width * 4, &mut pixels);
                Cow::Owned(pixels)
            }
        };
        let content = self.media.buffer(&colors::from_bgra(&pixels, width))?;
        self.encode(&content, picture.time)?;
        self.last = Some(content);
        Ok(())
    }

    fn same_picture(&mut self, time: Duration) -> Result<(), Trouble> {
        match self.last.clone() {
            Some(content) => self.encode(&content, time),
            None => Ok(()),
        }
    }

    fn sound(&mut self, track: usize, start: u64, samples: &[f32]) -> Result<(), Trouble> {
        let Some(sound) = self.sounds.get_mut(track) else {
            return Ok(());
        };
        for packet in sound.add(&self.media, start, samples)? {
            self.out.add_sound(track, packet);
        }
        Ok(())
    }

    fn finish(&mut self, end: Duration) -> Result<(), Trouble> {
        let done = self.pictures.finish()?;
        self.add(done)?;
        for (index, track) in self.sounds.iter_mut().enumerate() {
            for packet in track.finish(&self.media)? {
                self.out.add_sound(index, packet);
            }
        }
        self.out.finish(end)
    }
}

impl Track {
    fn new(media: &Media, channels: u32) -> Result<Track, Trouble> {
        let bits = 16;
        let kind = |minor: GUID| {
            let kind = media.kind(MFMediaType_Audio, minor)?;
            put(&kind, &MF_MT_AUDIO_BITS_PER_SAMPLE, bits)?;
            put(&kind, &MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE)?;
            put(&kind, &MF_MT_AUDIO_NUM_CHANNELS, channels)?;
            Ok::<_, Trouble>(kind)
        };
        let output = kind(MFAudioFormat_AAC)?;
        // 96,000 bits a second for each channel
        let bytes = 12_000 * channels;
        put(&output, &MF_MT_AUDIO_AVG_BYTES_PER_SECOND, bytes)?;
        let encoder = create(&AACMFTEncoder)?;
        Ok(Track {
            encoder: Transform::start(media, encoder, &kind(MFAudioFormat_PCM)?, &output)?,
            channels: u64::from(channels),
            samples: 0,
            packets: 0,
        })
    }

    /// Returns the packets that got done.
    fn add(&mut self, media: &Media, start: u64, samples: &[f32]) -> Result<Vec<Vec<u8>>, Trouble> {
        let count = samples.len() as u64 / self.channels;
        if count == 0 {
            return Ok(Vec::new()); // the encoder breaks if something takes no time
        }
        let content = media.buffer(&samples::to_bytes(samples))?;
        let sample = media.sample(&content, time(start), time(count))?;
        let done = self.encoder.push(&sample)?;
        self.samples = start + count;
        self.packets += done.len() as u64;
        Ok(done.into_iter().map(|it| it.data).collect())
    }

    /// Returns the packets that are still missing, and none of the silence after them.
    fn finish(&mut self, media: &Media) -> Result<Vec<Vec<u8>>, Trouble> {
        if self.samples == 0 {
            return Ok(Vec::new());
        }
        let missing = self.samples.div_ceil(PACKET).saturating_sub(self.packets);
        let silence = vec![0.0; (SILENCE * self.channels) as usize];
        let mut done = self.add(media, self.samples, &silence)?;
        let rest = self.encoder.finish()?;
        done.extend(rest.into_iter().map(|it| it.data));
        done.truncate(missing as usize);
        Ok(done)
    }
}

fn picture_encoder(
    media: &Media,
    (width, height): (u32, u32),
    rate: u32,
) -> Result<(Transform, Option<ICodecAPI>), Trouble> {
    let kind = |minor: GUID| {
        let kind = media.kind(MFMediaType_Video, minor)?;
        put_two(&kind, &MF_MT_FRAME_SIZE, width, height)?;
        put_two(&kind, &MF_MT_FRAME_RATE, rate, 1)?;
        put_two(&kind, &MF_MT_PIXEL_ASPECT_RATIO, 1, 1)?;
        for (key, value) in [
            (MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0),
            (MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0),
            (MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0),
            (MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0),
            (MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0),
        ] {
            put(&kind, &key, value as u32)?;
        }
        Ok::<_, Trouble>(kind)
    };
    let output = kind(MFVideoFormat_H264)?;
    let bits = shape::bits_a_second(width, height, rate);
    put(&output, &MF_MT_AVG_BITRATE, bits)?;
    let encoder = create(&CMSH264EncoderMFT)?;
    let settings = encoder.cast::<ICodecAPI>().ok();
    #[cfg(test)]
    let (looks_ahead, profile) = ask::WISHES.get();
    #[cfg(not(test))]
    let (looks_ahead, profile) = (Some(0), eAVEncH264VProfile_High.0);
    if let Some(count) = looks_ahead {
        set(settings.as_ref(), &CODECAPI_AVEncMPVDefaultBPictureCount, count);
    }
    put(&output, &MF_MT_MPEG2_PROFILE, profile as u32)?;
    let pictures = rate * KEYS.as_secs() as u32;
    set(settings.as_ref(), &CODECAPI_AVEncMPVGOPSize, pictures);
    let input = kind(MFVideoFormat_NV12)?;
    Ok((Transform::start(media, encoder, &input, &output)?, settings))
}

fn create(name: &GUID) -> Result<IMFTransform, Trouble> {
    // SAFETY: a name of the system, and every encoder has this type.
    unsafe { CoCreateInstance(name, None, CLSCTX_INPROC_SERVER) }.map_err(trouble)
}

/// Without one of these a video only becomes a little larger, or a jump in it slower. So an encoder that does not know it is fine.
fn set(settings: Option<&ICodecAPI>, key: &GUID, value: u32) {
    if let Some(settings) = settings {
        // SAFETY: both live during the call.
        let _ = unsafe { settings.SetValue(key, &VARIANT::from(value)) };
    }
}

fn put(kind: &IMFMediaType, key: &GUID, value: u32) -> Result<(), Trouble> {
    // SAFETY: only keeps a number.
    unsafe { kind.SetUINT32(key, value) }.map_err(trouble)
}

fn put_two(kind: &IMFMediaType, key: &GUID, one: u32, other: u32) -> Result<(), Trouble> {
    // SAFETY: as above.
    unsafe { kind.SetUINT64(key, u64::from(one) << 32 | u64::from(other)) }.map_err(trouble)
}

/// An encoder of the system. What goes in comes out some time later.
struct Transform {
    it: IMFTransform,
    /// Where it writes to, unless it has a place of its own.
    room: Option<(IMFSample, IMFMediaBuffer)>,
}

struct Packet {
    time: Duration,
    data: Vec<u8>,
}

impl Transform {
    fn start(
        media: &Media,
        it: IMFTransform,
        input: &IMFMediaType,
        output: &IMFMediaType,
    ) -> Result<Transform, Trouble> {
        let refused = |error: windows::core::Error| {
            Trouble::Broken(format!(
                "this computer cannot write this kind of video ({:#010X})",
                error.code().0
            ))
        };
        // SAFETY: these encoders have one input and one output with the number 0. The output has to be known first.
        unsafe {
            it.SetOutputType(0, output, 0).map_err(refused)?;
            it.SetInputType(0, input, 0).map_err(refused)?;
            let wanted = it.GetOutputStreamInfo(0).map_err(trouble)?;
            let has_own = wanted.dwFlags & MFT_OUTPUT_STREAM_PROVIDES_SAMPLES.0 as u32 != 0;
            let room = match has_own {
                true => None,
                false => {
                    let room = media.room(wanted.cbSize.max(1))?;
                    Some((media.sample(&room, Duration::ZERO, Duration::ZERO)?, room))
                }
            };
            for message in [
                MFT_MESSAGE_NOTIFY_BEGIN_STREAMING,
                MFT_MESSAGE_NOTIFY_START_OF_STREAM,
            ] {
                it.ProcessMessage(message, 0).map_err(trouble)?;
            }
            Ok(Transform { it, room })
        }
    }

    /// How the pictures are to be read, if the encoder says it before the first one.
    fn sets(&self) -> Option<Sets> {
        // SAFETY: the system writes no more bytes than there is room for.
        unsafe {
            let kind = self.it.GetOutputCurrentType(0).ok()?;
            let length = kind.GetBlobSize(&MF_MT_MPEG_SEQUENCE_HEADER).ok()?;
            let mut bytes = vec![0; length as usize];
            kind.GetBlob(&MF_MT_MPEG_SEQUENCE_HEADER, &mut bytes, None)
                .ok()?;
            Sets::of(&bytes)
        }
    }

    /// Returns what got done, which may be nothing or something that went in before.
    fn push(&self, sample: &IMFSample) -> Result<Vec<Packet>, Trouble> {
        let mut done = Vec::new();
        // SAFETY: the encoder keeps the sample as long as it needs it, and nobody changes it.
        let mut taken = unsafe { self.it.ProcessInput(0, sample, 0) };
        if taken
            .as_ref()
            .is_err_and(|it| it.code() == MF_E_NOTACCEPTING)
        {
            self.take_all(&mut done)?;
            // SAFETY: as above.
            taken = unsafe { self.it.ProcessInput(0, sample, 0) };
        }
        taken.map_err(trouble)?;
        self.take_all(&mut done)?;
        Ok(done)
    }

    fn finish(&self) -> Result<Vec<Packet>, Trouble> {
        for message in [MFT_MESSAGE_NOTIFY_END_OF_STREAM, MFT_MESSAGE_COMMAND_DRAIN] {
            // SAFETY: nothing goes in any more.
            unsafe { self.it.ProcessMessage(message, 0) }.map_err(trouble)?;
        }
        let mut done = Vec::new();
        self.take_all(&mut done)?;
        Ok(done)
    }

    fn take_all(&self, done: &mut Vec<Packet>) -> Result<(), Trouble> {
        while let Some(packet) = self.take()? {
            done.push(packet);
        }
        Ok(())
    }

    /// Nothing if it needs more first.
    fn take(&self) -> Result<Option<Packet>, Trouble> {
        let room = self.room.as_ref().map(|(sample, room)| {
            // SAFETY: what was in it is read.
            let _ = unsafe { room.SetCurrentLength(0) };
            sample.clone()
        });
        let mut output = [MFT_OUTPUT_DATA_BUFFER {
            pSample: ManuallyDrop::new(room),
            ..Default::default()
        }];
        let mut status = 0;
        // SAFETY: there is as much room as the encoder wanted. What it leaves in both places is ours, and it is taken out once.
        let (result, sample) = unsafe {
            let result = self.it.ProcessOutput(0, &mut output, &mut status);
            let [output] = &mut output;
            drop(ManuallyDrop::take(&mut output.pEvents));
            (result, ManuallyDrop::take(&mut output.pSample))
        };
        match (result, sample) {
            (Err(error), _) if error.code() == MF_E_TRANSFORM_NEED_MORE_INPUT => Ok(None),
            (Err(error), _) => Err(trouble(error)),
            (Ok(()), None) => Ok(None),
            (Ok(()), Some(sample)) => {
                // SAFETY: only reads.
                let time = unsafe { sample.GetSampleTime() }.map_err(trouble)?;
                Ok(Some(Packet {
                    time: from_time(time),
                    data: read(&sample, <[u8]>::to_vec)?,
                }))
            }
        }
    }
}

#[cfg(test)]
pub(in crate::video::windows) mod ask;
