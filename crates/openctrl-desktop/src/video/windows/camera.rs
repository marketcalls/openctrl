//! The cameras, through the same part of Windows that reads videos.
//!
//! <https://learn.microsoft.com/en-us/windows/win32/medfound/audio-video-capture-in-media-foundation>

use super::decode::{Frame, Shape, two};
use super::media::{Media, Place, function, library, made};
use super::{Trouble, trouble};
use crate::video::colors::Colors;
use crate::video::{Picture, fitting};
use std::ffi::c_void;
use std::ptr;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::{
    IMFActivate, IMFMediaSource, IMFMediaType, IMFSample, IMFSourceReader, IMFSourceReaderEx,
    MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
    MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE,
    MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFMediaType_Video, MFSampleExtension_DeviceTimestamp,
    MFVideoFormat_MJPG, MFVideoFormat_NV12,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::core::{Error, GUID, HRESULT, Interface, PWSTR, s, w};

/// No camera has more formats, and a broken one must not keep openctrl busy.
const MOST_FORMATS: u32 = 1_000;
/// So often in a row it may give nothing.
const MOST_NOTHINGS: u32 = 1_000;

/// Why a camera does not work.
#[derive(Debug)]
pub enum Failed {
    /// None is connected, or not this one.
    NotThere,
    /// As Windows says it.
    Windows(Error),
    Other(Trouble),
}

impl From<Error> for Failed {
    fn from(error: Error) -> Failed {
        Failed::Windows(error)
    }
}

impl From<Trouble> for Failed {
    fn from(trouble: Trouble) -> Failed {
        Failed::Other(trouble)
    }
}

/// As the documentation of the system describes them. Some editions have no cameras, so nothing is linked.
struct Functions {
    all: unsafe extern "system" fn(*mut c_void, *mut *mut Option<IMFActivate>, *mut u32) -> HRESULT,
    reader: unsafe extern "system" fn(*mut c_void, *mut c_void, Place) -> HRESULT,
}

impl Functions {
    fn load() -> Option<Functions> {
        // SAFETY: only takes libraries from the folder of the system, and they stay for ever. The type of each function is the one
        // above, which is that of the documentation.
        unsafe {
            let devices = library(w!("mf.dll"))?;
            let reading = library(w!("mfreadwrite.dll"))?;
            Some(Functions {
                all: function(devices, s!("MFEnumDeviceSources"))?,
                reader: function(reading, s!("MFCreateSourceReaderFromMediaSource"))?,
            })
        }
    }

    fn get() -> Result<&'static Functions, Trouble> {
        static ALL: OnceLock<Option<Functions>> = OnceLock::new();
        ALL.get_or_init(Functions::load)
            .as_ref()
            .ok_or(Trouble::Missing)
    }
}

/// A camera that is connected. Nothing of it is open.
pub struct Found {
    /// Stays the same when it is plugged in again.
    pub id: String,
    pub name: String,
}

/// All of them, in the order of Windows. Turns none on and asks nobody.
pub fn all() -> Result<Vec<Found>, Failed> {
    let media = Media::start()?;
    let all = list(&media)?;
    Ok(all.into_iter().map(|it| it.0).collect())
}

fn list(media: &Media) -> Result<Vec<(Found, IMFActivate)>, Failed> {
    let functions = Functions::get()?;
    let wanted = media.attributes()?;
    let (mut list, mut count) = (ptr::null_mut(), 0);
    let mut found = Vec::new();
    // SAFETY: the system writes a list of so many objects, each of which is taken over once, and the list is given back once.
    unsafe {
        wanted.SetGUID(
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
            &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
        )?;
        (functions.all)(wanted.as_raw(), &mut list, &mut count).ok()?;
        if list.is_null() {
            return Ok(found);
        }
        for at in 0..count as usize {
            let camera = list.add(at).read();
            found.extend(camera.and_then(|camera| {
                let id = MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK;
                let id = text(&camera, &id)?;
                let name = text(&camera, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME);
                let name = name.unwrap_or_else(|| "Camera".into());
                Some((Found { id, name }, camera))
            }));
        }
        CoTaskMemFree(Some(list.cast()));
    }
    Ok(found)
}

fn text(camera: &IMFActivate, key: &GUID) -> Option<String> {
    let (mut place, mut length) = (PWSTR::null(), 0);
    // SAFETY: the system writes a text, which is copied and given back once.
    unsafe {
        camera
            .GetAllocatedString(key, &mut place, &mut length)
            .ok()?;
        let text = place.to_string();
        CoTaskMemFree(Some(place.0.cast()));
        text.ok().filter(|it| !it.is_empty())
    }
}

/// One of the formats that a camera has.
#[derive(Clone, Copy, Debug)]
pub struct Format {
    pub number: u32,
    pub width: u32,
    pub height: u32,
    /// Pictures a second.
    pub rate: f32,
    /// How the pictures are encoded.
    pub coding: GUID,
}

/// A camera that is on until this is dropped. Belongs to one thread.
pub struct Camera {
    reader: IMFSourceReader,
    /// In the format that was chosen each picture is a photo, before Windows turns it into the usual form.
    sends_photos: bool,
    shape: Option<Rc<Shape>>,
    media: Media,
}

const STREAM: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

/// A picture as it came.
pub struct Came {
    frame: Frame,
    /// When the camera took it, in the units of the system and by its clock. Many cameras do not say it.
    pub stamp: Option<u64>,
}

impl Came {
    /// For this moment of a video, and in this size.
    pub fn picture(&self, time: Duration, size: (u32, u32)) -> Result<Picture, Failed> {
        Ok(self.frame.picture(time, size)?)
    }

    /// A size for the video that has its shape.
    pub fn size(&self) -> (u32, u32) {
        let (_, _, width, height) = self.frame.shape.seen;
        fitting(width as u32, height as u32)
    }
}

impl Camera {
    /// Without an id it is the first one. The light beside the camera may go on here.
    pub fn open(id: Option<&str>) -> Result<Camera, Failed> {
        let media = Media::start()?;
        let mut all = list(&media)?.into_iter();
        let found = match id {
            Some(id) => all.find(|it| it.0.id == id),
            None => all.next(),
        };
        let (_, found) = found.ok_or(Failed::NotThere)?;
        let wishes = media.wishes()?;
        let functions = Functions::get()?;
        // SAFETY: both objects live during the call, and the system writes a reader to the place. It turns the camera off when it is
        // given back.
        let reader: IMFSourceReader = unsafe {
            let source: IMFMediaSource = found.ActivateObject()?;
            let (camera, wishes) = (source.as_raw(), wishes.as_raw());
            made(|place| (functions.reader)(camera, wishes, place)).inspect_err(|_| {
                let _ = source.Shutdown(); // nobody else would turn it off
            })?
        };
        // SAFETY: numbers of the system. Some cameras have more than one stream.
        unsafe {
            let all = MF_SOURCE_READER_ALL_STREAMS.0 as u32;
            reader.SetStreamSelection(all, false)?;
            reader.SetStreamSelection(STREAM, true)?;
        }
        Ok(Camera {
            reader,
            sends_photos: false,
            shape: None,
            media,
        })
    }

    fn native(&self, number: u32) -> Result<IMFMediaType, Failed> {
        // SAFETY: only reads. After the last one it is an error.
        Ok(unsafe { self.reader.GetNativeMediaType(STREAM, number) }?)
    }

    pub fn formats(&self) -> Vec<Format> {
        let all = (0..MOST_FORMATS).map_while(|number| Some((number, self.native(number).ok()?)));
        let all = all.filter_map(|(number, kind)| {
            let (width, height) = two(&kind, &MF_MT_FRAME_SIZE)?;
            let (pictures, seconds) = two(&kind, &MF_MT_FRAME_RATE).unwrap_or((0, 1));
            // SAFETY: only reads.
            let coding = unsafe { kind.GetGUID(&MF_MT_SUBTYPE) }.ok()?;
            Some(Format {
                number,
                width,
                height,
                rate: pictures as f32 / seconds.max(1) as f32,
                coding,
            })
        });
        all.collect()
    }

    /// Lets the camera send this format, and Windows turn it into the usual form.
    pub fn choose(&mut self, format: &Format) -> Result<(), Failed> {
        let native = self.native(format.number)?;
        let wanted = self.media.kind(MFMediaType_Video, MFVideoFormat_NV12)?;
        self.shape = None;
        self.sends_photos = format.coding == MFVideoFormat_MJPG;
        // SAFETY: kinds of the system and of the camera.
        unsafe {
            let reader: IMFSourceReaderEx = self.reader.cast()?;
            reader.SetNativeMediaType(STREAM, &native)?;
            // Or Windows may take another format of the camera that is nearer to the usual form.
            for key in [MF_MT_FRAME_SIZE, MF_MT_FRAME_RATE] {
                if let Ok(both) = native.GetUINT64(&key) {
                    wanted.SetUINT64(&key, both)?;
                }
            }
            self.reader.SetCurrentMediaType(STREAM, None, &wanted)?;
        }
        Ok(())
    }

    /// Waits for the next picture, for as long as the camera takes.
    pub fn next(&mut self) -> Result<Came, Failed> {
        for _ in 0..MOST_NOTHINGS {
            let (mut flags, mut content) = (0, None::<IMFSample>);
            // SAFETY: the system writes to the places during the call, and what it leaves there is ours.
            unsafe {
                self.reader.ReadSample(
                    STREAM,
                    0,
                    None,
                    Some(&mut flags),
                    None,
                    Some(&mut content),
                )?;
            }
            let has = |flag: i32| flags & flag as u32 != 0;
            if has(MF_SOURCE_READERF_ERROR.0) || has(MF_SOURCE_READERF_ENDOFSTREAM.0) {
                return Err(Failed::NotThere);
            }
            if has(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0) {
                self.shape = None;
            }
            let Some(content) = content else {
                continue; // the camera only says that there is none yet
            };
            let shape = self.shape()?;
            // SAFETY: only reads.
            let stamp = unsafe { content.GetUINT64(&MFSampleExtension_DeviceTimestamp) }.ok();
            let frame = Frame { content, shape };
            return Ok(Came { frame, stamp });
        }
        Err(Failed::NotThere)
    }

    fn shape(&mut self) -> Result<Rc<Shape>, Failed> {
        if let Some(shape) = &self.shape {
            return Ok(shape.clone());
        }
        // SAFETY: only reads.
        let kind = unsafe { self.reader.GetCurrentMediaType(STREAM) }.map_err(trouble)?;
        let unsaid = |rows| Colors::of_camera(self.sends_photos, rows);
        let shape = Rc::new(Shape::of(&kind, unsaid).ok_or(Trouble::Unreadable)?);
        Ok(self.shape.insert(shape).clone())
    }
}
