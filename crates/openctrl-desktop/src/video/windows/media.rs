//! Finds the part of Windows that knows videos, and makes its small things. openctrl has to start on a Windows without it, too. So
//! nothing here is linked: it is only looked for when somebody wants a video.

use super::{Trouble, to_time, trouble};
use std::ffi::c_void;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use std::{ptr, slice};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFByteStream, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSourceReader,
    MF_ACCESSMODE_READ, MF_BYTESTREAM_CONTENT_TYPE, MF_FILE_ACCESSMODE, MF_FILE_FLAGS,
    MF_FILE_OPENMODE, MF_FILEFLAGS_NONE, MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE,
    MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_VERSION,
    MFSTARTUP_LITE,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{GUID, HRESULT, HSTRING, Interface, PCSTR, PCWSTR, s, w};

/// Where the system writes the object that it made.
pub(super) type Place = *mut *mut c_void;

/// As the documentation of the system describes them.
struct Functions {
    start: unsafe extern "system" fn(u32, u32) -> HRESULT,
    stop: unsafe extern "system" fn() -> HRESULT,
    attributes: unsafe extern "system" fn(Place, u32) -> HRESULT,
    media_type: unsafe extern "system" fn(Place) -> HRESULT,
    sample: unsafe extern "system" fn(Place) -> HRESULT,
    buffer: unsafe extern "system" fn(u32, Place) -> HRESULT,
    file: unsafe extern "system" fn(
        MF_FILE_ACCESSMODE,
        MF_FILE_OPENMODE,
        MF_FILE_FLAGS,
        PCWSTR,
        Place,
    ) -> HRESULT,
    reader: unsafe extern "system" fn(*mut c_void, *mut c_void, Place) -> HRESULT,
}

impl Functions {
    fn load() -> Option<Functions> {
        // SAFETY: only takes libraries from the folder of the system, and they stay for ever. The type of each function is the one
        // above, which is that of the documentation.
        unsafe {
            let base = library(w!("mfplat.dll"))?;
            let reading = library(w!("mfreadwrite.dll"))?;
            Some(Functions {
                start: function(base, s!("MFStartup"))?,
                stop: function(base, s!("MFShutdown"))?,
                attributes: function(base, s!("MFCreateAttributes"))?,
                media_type: function(base, s!("MFCreateMediaType"))?,
                sample: function(base, s!("MFCreateSample"))?,
                buffer: function(base, s!("MFCreateMemoryBuffer"))?,
                file: function(base, s!("MFCreateFile"))?,
                reader: function(reading, s!("MFCreateSourceReaderFromByteStream"))?,
            })
        }
    }
}

/// # Safety
/// Loading runs code of the library.
pub(super) unsafe fn library(name: PCWSTR) -> Option<HMODULE> {
    // SAFETY: as promised.
    unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()
}

/// # Safety
/// `F` is a pointer to a function, and of exactly the type that this one has.
pub(super) unsafe fn function<F: Copy>(library: HMODULE, name: PCSTR) -> Option<F> {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: the library stays, and all pointers to functions have the same size.
    unsafe {
        let found = GetProcAddress(library, name)?;
        Some(std::mem::transmute_copy(&found))
    }
}

/// The part of the system, which runs as long as somebody has one of these. In a struct it comes after everything that was made with
/// it, because the fields go in this order.
pub struct Media(&'static Functions);

impl Media {
    pub fn start() -> Result<Media, Trouble> {
        static ALL: OnceLock<Option<Functions>> = OnceLock::new();
        crate::microphone::prepare(); // makes objects of the system possible on every thread
        let all = ALL.get_or_init(Functions::load);
        let all = all.as_ref().ok_or(Trouble::Missing)?;
        // SAFETY: numbers of the system. The system counts how often it was started, and it is stopped as often.
        unsafe { (all.start)(MF_VERSION, MFSTARTUP_LITE) }
            .ok()
            .map_err(trouble)?;
        Ok(Media(all))
    }

    /// What is encoded in which way. `major` is pictures or sound.
    pub fn kind(&self, major: GUID, minor: GUID) -> Result<IMFMediaType, Trouble> {
        // SAFETY: the system writes an object of this type to the place, and only takes names.
        unsafe {
            let kind: IMFMediaType = made(|place| (self.0.media_type)(place))?;
            kind.SetGUID(&MF_MT_MAJOR_TYPE, &major).map_err(trouble)?;
            kind.SetGUID(&MF_MT_SUBTYPE, &minor).map_err(trouble)?;
            Ok(kind)
        }
    }

    /// With a copy of these bytes.
    pub fn buffer(&self, bytes: &[u8]) -> Result<IMFMediaBuffer, Trouble> {
        let length = u32::try_from(bytes.len()).map_err(|_| Trouble::TooLarge)?;
        let buffer = self.room(length)?;
        // SAFETY: there is room for all bytes, and nobody else has the memory while it is locked.
        unsafe {
            let mut place = ptr::null_mut();
            buffer.Lock(&mut place, None, None).map_err(trouble)?;
            ptr::copy_nonoverlapping(bytes.as_ptr(), place, bytes.len());
            buffer.Unlock().map_err(trouble)?;
            buffer.SetCurrentLength(length).map_err(trouble)?;
        }
        Ok(buffer)
    }

    /// With nothing in it yet.
    pub fn room(&self, length: u32) -> Result<IMFMediaBuffer, Trouble> {
        // SAFETY: the system writes an object of this type to the place.
        unsafe { made(|place| (self.0.buffer)(length, place)) }
    }

    /// Something that begins at this time and lasts so long. Neither may be missing for an encoder.
    pub fn sample(
        &self,
        content: &IMFMediaBuffer,
        time: Duration,
        length: Duration,
    ) -> Result<IMFSample, Trouble> {
        // SAFETY: the system writes an object of this type to the place, and keeps the content.
        unsafe {
            let sample: IMFSample = made(|place| (self.0.sample)(place))?;
            sample.AddBuffer(content).map_err(trouble)?;
            sample.SetSampleTime(to_time(time)).map_err(trouble)?;
            let length = to_time(length).max(1);
            sample.SetSampleDuration(length).map_err(trouble)?;
            Ok(sample)
        }
    }

    /// With room for some things that belong together.
    pub fn attributes(&self) -> Result<IMFAttributes, Trouble> {
        // SAFETY: the system writes an object of this type to the place.
        unsafe { made(|place| (self.0.attributes)(place, 2)) }
    }

    /// For everybody who reads pictures: the system also gives their usual form if a decoder has only another one.
    pub fn wishes(&self) -> Result<IMFAttributes, Trouble> {
        let wishes = self.attributes()?;
        // SAFETY: a name and a number of the system.
        unsafe { wishes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1) }
            .map_err(trouble)?;
        Ok(wishes)
    }

    /// Ready to read this file. The system would take a part of some names for something else, so it gets the open file.
    pub fn reader(&self, file: &Path) -> Result<IMFSourceReader, Trouble> {
        let name = HSTRING::from(file);
        // SAFETY: the name lives during the call, and the system writes an object of the right type to each place.
        unsafe {
            let bytes: IMFByteStream = made(|place| {
                let (access, mode) = (MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST);
                (self.0.file)(
                    access,
                    mode,
                    MF_FILEFLAGS_NONE,
                    PCWSTR(name.as_ptr()),
                    place,
                )
            })?;
            // Without a name the system has to be told what it is.
            if is_mp4(file)
                && let Ok(about) = bytes.cast::<IMFAttributes>()
            {
                let _ = about.SetString(&MF_BYTESTREAM_CONTENT_TYPE, w!("video/mp4")); // or it looks into the file
            }
            let wishes = self.wishes()?;
            made(|place| (self.0.reader)(bytes.as_raw(), wishes.as_raw(), place))
        }
    }
}

impl Drop for Media {
    fn drop(&mut self) {
        // SAFETY: once for each time that it was started.
        let _ = unsafe { (self.0.stop)() };
    }
}

/// # Safety
/// If the call succeeds, it has written an object of this type to the place.
pub(super) unsafe fn made<T: Interface>(make: impl FnOnce(Place) -> HRESULT) -> Result<T, Trouble> {
    let mut place = ptr::null_mut();
    make(&mut place).ok().map_err(trouble)?;
    match place.is_null() {
        true => Err(Trouble::Broken("Windows made nothing".into())),
        // SAFETY: as promised, and it is ours.
        false => Ok(unsafe { T::from_raw(place) }),
    }
}

fn is_mp4(file: &Path) -> bool {
    let ending = file.extension().unwrap_or_default();
    ["mp4", "m4v", "mov"]
        .iter()
        .any(|it| ending.eq_ignore_ascii_case(it))
}

/// What the system keeps about something under this name, if it keeps bytes there.
pub fn bytes(kind: &IMFMediaType, key: &GUID) -> Option<Vec<u8>> {
    // SAFETY: the system writes no more bytes than there is room for.
    unsafe {
        let length = kind.GetBlobSize(key).ok()?;
        let mut bytes = vec![0; length as usize];
        kind.GetBlob(key, &mut bytes, None).ok()?;
        Some(bytes)
    }
}

/// All bytes of a sample, one after the other.
pub fn read<T>(sample: &IMFSample, read: impl FnOnce(&[u8]) -> T) -> Result<T, Trouble> {
    // SAFETY: the system says how many bytes there are, and they stay where they are until they are unlocked.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().map_err(trouble)?;
        let (mut place, mut length) = (ptr::null_mut(), 0);
        buffer
            .Lock(&mut place, None, Some(&mut length))
            .map_err(trouble)?;
        let result = match place.is_null() {
            true => read(&[]),
            false => read(slice::from_raw_parts(place, length as usize)),
        };
        buffer.Unlock().map_err(trouble)?;
        Ok(result)
    }
}
