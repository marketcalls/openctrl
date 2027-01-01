//! The camera, for the picture of the person in a corner of the video. It has a thread of its own, because a camera gives a picture
//! whenever it likes, and one that was pulled out may never answer again. So another thread looks whether anything still comes.

use super::between::{Bell, Running};
use super::choice::{Coding, Offer, best};
use super::system::{of_system, stamp};
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Eye;
use crate::film::{self, May, Trouble};
use crate::microphone::prepare;
use crate::video::Picture;
use crate::video::camera::{self, Camera, Failed, Format};
use openctrl_core::film::Source;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::thread;
use std::time::Duration;
use windows::Security::Authorization::AppCapabilityAccess::{
    AppCapability, AppCapabilityAccessStatus,
};
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_BUSY, ERROR_SHARING_VIOLATION};
use windows::Win32::Media::MediaFoundation::{
    MF_E_HW_MFT_FAILED_START_STREAMING, MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED,
    MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED, MFVideoFormat_I420, MFVideoFormat_IYUV,
    MFVideoFormat_MJPG, MFVideoFormat_NV12, MFVideoFormat_NV21, MFVideoFormat_RGB24,
    MFVideoFormat_RGB32, MFVideoFormat_UYVY, MFVideoFormat_YUY2, MFVideoFormat_YV12,
    MFVideoFormat_YVYU,
};
use windows::core::{Error, GUID, HSTRING};

/// So long a camera may take for the first picture. One with a cable wakes up in two or three seconds.
const PATIENCE: Duration = Duration::from_secs(10);
/// A camera that works gives something all the time.
const SILENT: Duration = Duration::from_secs(5);
const TURN: Duration = Duration::from_millis(200);
/// So many formats are tried if Windows cannot read the best one.
const TRIES: usize = 4;
/// So many pictures wait at most. Nobody needs an old one.
const WAITING: usize = 2;
/// A time of the camera that is further away from now makes no sense.
const OLD: Duration = Duration::from_secs(2);

const IN_USE: &str = "Another app uses the camera. Close it there and try again";
const UNPLUGGED: &str = "The camera is not connected any more, so the video goes on without it";
const NOTHING_CAME: &str = "The camera gives no pictures any more, so the video goes on without it";

fn not_allowed() -> Trouble {
    Trouble::NotAllowed(Source::Camera)
}

/// Whether the switches in the settings of Windows keep openctrl away from every camera. Only a clear no counts, because older
/// versions of Windows cannot answer. They say it when the camera is turned on.
fn is_switched_off() -> bool {
    let camera = AppCapability::Create(&HSTRING::from("webcam"));
    let access = camera.and_then(|it| it.CheckAccess());
    access.is_ok_and(|it| {
        it == AppCapabilityAccessStatus::DeniedByUser
            || it == AppCapabilityAccessStatus::DeniedBySystem
    })
}

/// Turns nothing on and asks nobody.
pub fn may() -> May {
    prepare();
    if is_switched_off() {
        return May::No(not_allowed().to_string());
    }
    match camera::all() {
        Ok(all) if all.is_empty() => May::No(Trouble::Missing(Source::Camera).to_string()),
        Ok(_) => May::Yes,
        // Some editions of Windows come without videos.
        Err(why) => May::No(meant(why).to_string()),
    }
}

/// Those that are connected. Turns none of them on.
pub fn cameras() -> Vec<film::Camera> {
    prepare();
    // Without an answer there are none that could be used.
    let found = camera::all().unwrap_or_default();
    let cameras = found.into_iter().enumerate().map(|(at, it)| film::Camera {
        id: it.id,
        name: it.name,
        is_default: at == 0,
    });
    cameras.collect()
}

/// Returns when the first picture is there.
pub fn open(camera: Option<&str>, pieces: &Pieces) -> Result<Eye, Trouble> {
    prepare();
    if is_switched_off() {
        return Err(not_allowed());
    }
    let bell = Arc::new(Bell::default());
    let running = Running(bell.clone());
    let (give, came) = sync_channel(WAITING);
    let (camera, clock) = (camera.map(ToOwned::to_owned), pieces.clock());
    let reads = {
        let bell = bell.clone();
        let time = move |stamp: Duration| clock.of_system(stamp);
        move || {
            prepare();
            if let Err(why) = read(camera.as_deref(), &bell, &give, time) {
                let _ = give.send(Err(why)); // nobody is there any more who wants to know
            }
        }
    };
    begin("recording camera", reads)?;
    let first = match came.recv_timeout(PATIENCE) {
        Ok(Ok(first)) => first,
        Ok(Err(why)) => return Err(meant(why)),
        Err(_) => return Err(Trouble::Failed("The camera gives no picture".into())),
    };
    let (width, height) = (first.width, first.height);
    let pieces = pieces.clone();
    begin("recording from camera", move || {
        hand_on(&came, &bell, &pieces)
    })?;
    Ok(Eye {
        opened: Box::new(running),
        width,
        height,
    })
}

fn begin(name: &str, work: impl FnOnce() + Send + 'static) -> Result<(), Trouble> {
    let thread = thread::Builder::new().name(name.into()).spawn(work);
    thread.map_err(|why| Trouble::Failed(why.to_string()))?;
    Ok(())
}

type Came = Result<Picture, Failed>;

/// Gives one picture after the other until the bell ends it.
fn read(
    camera: Option<&str>,
    bell: &Bell,
    give: &SyncSender<Came>,
    time: impl Fn(Duration) -> Option<Duration>,
) -> Result<(), Failed> {
    let mut camera = Camera::open(camera)?;
    let mut came = first(&mut camera)?;
    // All of them have the same size, also if the camera changes its mind.
    let size = came.size();
    while !bell.is_over() {
        let now = stamp();
        let said = came.stamp.and_then(|it| i64::try_from(it).ok());
        let said = said.map(of_system).filter(|it| it.abs_diff(now) < OLD);
        // What is from before the recording is wanted by nobody.
        if let Some(time) = time(said.map_or(now, |it| it.min(now))) {
            match give.try_send(Ok(came.picture(time, size)?)) {
                Ok(()) | Err(TrySendError::Full(_)) => {}
                Err(TrySendError::Disconnected(_)) => return Ok(()),
            }
        }
        came = camera.next()?;
    }
    Ok(())
}

/// In the best format that Windows can read.
fn first(camera: &mut Camera) -> Result<camera::Came, Failed> {
    let formats = camera.formats();
    let mut offers: Vec<Offer> = formats.iter().map(offer).collect();
    let mut last = Failed::NotThere;
    for _ in 0..TRIES {
        let Some(best) = best(&offers) else {
            break;
        };
        offers.retain(|it| it.number != best.number);
        let Some(format) = formats.iter().find(|it| it.number == best.number) else {
            break;
        };
        match camera.choose(format).and_then(|()| camera.next()) {
            Ok(came) => return Ok(came),
            Err(Failed::Windows(why)) if is_final(&why) => return Err(Failed::Windows(why)),
            Err(why) => last = why,
        }
    }
    Err(last)
}

fn offer(format: &Format) -> Offer {
    Offer {
        number: format.number,
        width: format.width,
        height: format.height,
        rate: format.rate,
        coding: coding(format.coding),
    }
}

fn coding(name: GUID) -> Coding {
    const PLAIN: [GUID; 10] = [
        MFVideoFormat_NV12,
        MFVideoFormat_NV21,
        MFVideoFormat_YUY2,
        MFVideoFormat_UYVY,
        MFVideoFormat_YVYU,
        MFVideoFormat_YV12,
        MFVideoFormat_I420,
        MFVideoFormat_IYUV,
        MFVideoFormat_RGB24,
        MFVideoFormat_RGB32,
    ];
    match PLAIN.contains(&name) {
        true => Coding::Plain,
        false if name == MFVideoFormat_MJPG => Coding::Photo,
        false => Coding::Other,
    }
}

/// Another format does not help.
fn is_final(why: &Error) -> bool {
    is_in_use(why) || is_unplugged(why) || why.code() == E_ACCESSDENIED
}

fn is_in_use(why: &Error) -> bool {
    let code = why.code();
    code == MF_E_HW_MFT_FAILED_START_STREAMING
        || code == MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED
        || code == ERROR_BUSY.to_hresult()
        || code == ERROR_SHARING_VIOLATION.to_hresult()
}

fn is_unplugged(why: &Error) -> bool {
    why.code() == MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED
}

/// Before the recording has begun.
fn meant(why: Failed) -> Trouble {
    match why {
        Failed::NotThere => Trouble::Missing(Source::Camera),
        Failed::Windows(why) if why.code() == E_ACCESSDENIED => not_allowed(),
        Failed::Windows(why) if is_unplugged(&why) => Trouble::Missing(Source::Camera),
        Failed::Windows(why) if is_in_use(&why) => Trouble::Failed(IN_USE.into()),
        Failed::Windows(why) => {
            Trouble::Failed(format!("The camera does not work: {}", why.message()))
        }
        Failed::Other(why) => why.into(),
    }
}

/// In the middle of a recording.
fn lost(why: Failed) -> String {
    match why {
        Failed::NotThere => UNPLUGGED.into(),
        Failed::Windows(why) if is_unplugged(&why) => UNPLUGGED.into(),
        Failed::Windows(why) if is_in_use(&why) => {
            "Another app has taken the camera, so the video goes on without it".into()
        }
        Failed::Windows(why) if why.code() == E_ACCESSDENIED => not_allowed().to_string(),
        why => format!("{}. The video goes on without the camera", meant(why)),
    }
}

/// Until nobody wants them any more, or none come.
fn hand_on(came: &Receiver<Came>, bell: &Bell, pieces: &Pieces) {
    let mut silence = Duration::ZERO;
    while !bell.is_over() {
        let words = match came.recv_timeout(TURN) {
            Ok(Ok(picture)) => {
                silence = Duration::ZERO;
                pieces.give(Piece::Camera(picture));
                continue;
            }
            Ok(Err(why)) => lost(why),
            Err(RecvTimeoutError::Timeout) if silence < SILENT => {
                silence += TURN;
                continue;
            }
            Err(_) => NOTHING_CAME.into(),
        };
        if !bell.is_over() {
            pieces.give(Piece::Lost(Source::Camera, words));
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::video;

    #[test]
    fn what_windows_says_about_a_camera_is_said_in_words() {
        let said = |code| meant(Failed::Windows(Error::from_hresult(code)));
        assert_eq!(said(E_ACCESSDENIED), Trouble::NotAllowed(Source::Camera));
        let gone = MF_E_VIDEO_RECORDING_DEVICE_INVALIDATED;
        assert_eq!(said(gone), Trouble::Missing(Source::Camera));
        for code in [
            MF_E_HW_MFT_FAILED_START_STREAMING,
            MF_E_VIDEO_RECORDING_DEVICE_PREEMPTED,
        ] {
            assert_eq!(said(code), Trouble::Failed(IN_USE.into()));
        }
        let missing = meant(Failed::Other(video::Trouble::Missing));
        assert_eq!(missing, Trouble::Video(video::Trouble::Missing));
        let words = lost(Failed::Windows(Error::from_hresult(gone)));
        assert!(words.contains("goes on without it"), "{words}");
    }

    #[test]
    fn a_format_that_nobody_knows_is_the_last_choice() {
        assert_eq!(coding(MFVideoFormat_NV12), Coding::Plain);
        assert_eq!(coding(MFVideoFormat_MJPG), Coding::Photo);
        assert_eq!(coding(GUID::zeroed()), Coding::Other);
    }
}
