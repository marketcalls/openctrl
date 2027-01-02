//! The camera, also a phone that serves as one. Its pictures go to a file of their own, so they never wait for those of the screen.
//!
//! A camera has a clock of its own. The system knows how it goes beside that of the computer, so each picture gets the time at which it
//! was taken, and nobody counts pictures.

use super::lookout::begin;
use super::sample;
use crate::film::pieces::{Piece, Pieces};
use crate::film::source::Eye;
use crate::film::{Camera, Trouble};
use crate::microphone::{Permission, ask_for, permission_for};
use crate::video::{Picture, copied, from_time};
use dispatch2::DispatchQueue;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_av_foundation::{
    AVCaptureConnection, AVCaptureDevice, AVCaptureDeviceDiscoverySession, AVCaptureDeviceInput,
    AVCaptureDevicePosition, AVCaptureDeviceTypeBuiltInWideAngleCamera,
    AVCaptureDeviceTypeContinuityCamera, AVCaptureDeviceTypeExternal, AVCaptureOutput,
    AVCaptureSession, AVCaptureSessionPreset1280x720, AVCaptureSessionPresetHigh,
    AVCaptureVideoDataOutput, AVCaptureVideoDataOutputSampleBufferDelegate, AVMediaTypeVideo,
};
use objc2_core_media::{CMClock, CMSampleBuffer, CMSyncConvertTime, CMTime};
use objc2_core_video::{kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA};
use objc2_foundation::{
    NSArray, NSDictionary, NSNumber, NSObject, NSObjectProtocol, NSString, ns_string,
};
use openctrl_core::film::Source;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The size of a picture at most. It becomes a small one in a corner.
const MOST: (u32, u32) = (1280, 720);
/// A little less than a thirtieth of a second, because the times tremble. Of a camera with 60 pictures every second one goes.
const BETWEEN: Duration = Duration::from_millis(28);
/// A phone takes some seconds until it gives its first picture.
const PATIENCE: Duration = Duration::from_secs(8);
/// A camera that works gives pictures all the time.
const SILENT: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(250);

/// All that are connected. Turns none of them on.
pub(super) fn list() -> Vec<Camera> {
    autoreleasepool(|_| {
        let default = offered().map(|it| id(&it));
        let all = devices();
        all.iter()
            .map(|it| Camera {
                id: id(it),
                // SAFETY: only reads a text.
                name: unsafe { it.localizedName() }.to_string(),
                is_default: Some(id(it)) == default,
            })
            .collect()
    })
}

fn devices() -> Vec<Retained<AVCaptureDevice>> {
    // SAFETY: constants of the system, and lists that only are read.
    unsafe {
        let kinds = NSArray::from_slice(&[
            AVCaptureDeviceTypeBuiltInWideAngleCamera,
            AVCaptureDeviceTypeExternal,
            AVCaptureDeviceTypeContinuityCamera,
        ]);
        let found =
            AVCaptureDeviceDiscoverySession::discoverySessionWithDeviceTypes_mediaType_position(
                &kinds,
                AVMediaTypeVideo,
                AVCaptureDevicePosition::Unspecified,
            );
        found.devices().to_vec()
    }
}

/// The one that the system takes if nobody chooses. That can be a phone that lies beside the computer.
fn offered() -> Option<Retained<AVCaptureDevice>> {
    // SAFETY: only asks. The kind is a constant of the system.
    unsafe {
        let usual = || AVCaptureDevice::defaultDeviceWithMediaType(AVMediaTypeVideo?);
        AVCaptureDevice::systemPreferredCamera().or_else(usual)
    }
}

fn id(device: &AVCaptureDevice) -> String {
    // SAFETY: only reads a text.
    unsafe { device.uniqueID() }.to_string()
}

pub(super) fn permission() -> Permission {
    // SAFETY: a constant of the system.
    permission_for(unsafe { AVMediaTypeVideo })
}

/// Lets the system ask the person, and gives the answer on some other thread. Asks nothing if it has asked before.
pub(super) fn ask(answer: impl Fn(Permission) + Send + 'static) {
    // SAFETY: a constant of the system.
    ask_for(
        unsafe { AVMediaTypeVideo },
        ns_string!("NSCameraUsageDescription"),
        answer,
    );
}

pub(super) fn open(wanted: Option<&str>, pieces: &Pieces) -> Result<Eye, Trouble> {
    if permission() != Permission::Allowed {
        return Err(Trouble::NotAllowed(Source::Camera));
    }
    let (tell, began) = channel();
    let (end, ended) = channel();
    let (wanted, pieces) = (wanted.map(str::to_owned), pieces.clone());
    begin("recording camera", move || {
        autoreleasepool(|_| keep(wanted.as_deref(), &pieces, &tell, &ended));
    })?;
    match began.recv_timeout(PATIENCE) {
        Ok(Ok((width, height))) => Ok(Eye {
            opened: Box::new(end),
            width,
            height,
        }),
        Ok(Err(why)) => Err(why),
        // The thread notices that nobody wants it any more, and turns the camera off.
        Err(_) => Err(no_picture()),
    }
}

fn no_picture() -> Trouble {
    Trouble::Failed("The camera gives no picture".into())
}

type Began = Result<(u32, u32), Trouble>;

/// Has the camera until nobody wants it any more. To turn it on and off takes a second, and nobody waits for the second of them.
fn keep(wanted: Option<&str>, pieces: &Pieces, tell: &Sender<Began>, ended: &Receiver<()>) {
    let device = match wanted {
        Some(wanted) => devices().into_iter().find(|it| id(it) == wanted),
        None => offered(),
    };
    let Some(device) = device else {
        let _ = tell.send(Err(match wanted {
            Some(_) => Trouble::Failed("The camera that you chose is not connected".into()),
            None => Trouble::Missing(Source::Camera),
        }));
        return;
    };
    let taking = Arc::new(Taking::new(pieces.clone(), tell.clone()));
    let camera = match On::new(&device, &taking) {
        Ok(camera) => camera,
        Err(why) => {
            let _ = tell.send(Err(Trouble::Failed(format!(
                "The camera does not work: {why}"
            ))));
            return;
        }
    };
    // Nothing is ever sent there. It only ends.
    while ended.recv_timeout(TICK) == Err(RecvTimeoutError::Timeout) {
        // SAFETY: only reads two answers.
        let (is_there, is_on) = unsafe { (device.isConnected(), camera.session.isRunning()) };
        let (has_begun, silent) = taking.silent();
        let why = match () {
            _ if !is_there => "The camera is not connected any more",
            _ if !is_on => "The system has turned the camera off",
            _ if has_begun && silent > SILENT => "The camera gives no pictures any more",
            _ => continue,
        };
        // Whoever still waits for the first picture hears it, and otherwise the recording does.
        match has_begun {
            true => pieces.give(Piece::Lost(Source::Camera, why.into())),
            false => drop(tell.send(Err(Trouble::Failed(why.into())))),
        }
        return;
    }
}

/// A camera that is on. Turns it off when it is dropped, which takes a moment.
struct On {
    session: Retained<AVCaptureSession>,
    output: Retained<AVCaptureVideoDataOutput>,
    _lens: Retained<Lens>,
}

impl On {
    fn new(device: &AVCaptureDevice, taking: &Arc<Taking>) -> Result<On, String> {
        let pictures = taking.clone();
        let lens = Lens::new(Box::new(move |piece| pictures.comes(piece)));
        let queue = DispatchQueue::new("openctrl.camera", None);
        // SAFETY: all objects are valid, and each is asked whether it fits before it is added, as the manual wants. The pictures come
        // on a queue that does one after the other.
        let on = unsafe {
            let input = AVCaptureDeviceInput::deviceInputWithDevice_error(device)
                .map_err(|why| why.localizedDescription().to_string())?;
            let session = AVCaptureSession::new();
            let output = AVCaptureVideoDataOutput::new();
            session.beginConfiguration();
            let is_possible = session.canAddInput(&input) && {
                session.addInput(&input);
                session.canAddOutput(&output)
            };
            if is_possible {
                session.addOutput(&output);
                let presets = [AVCaptureSessionPreset1280x720, AVCaptureSessionPresetHigh];
                let preset = presets
                    .into_iter()
                    .find(|it| session.canSetSessionPreset(it));
                if let Some(preset) = preset {
                    session.setSessionPreset(preset);
                }
                output.setVideoSettings(Some(&settings()));
                output.setAlwaysDiscardsLateVideoFrames(true);
                let lens = ProtocolObject::from_ref(&*lens);
                output.setSampleBufferDelegate_queue(Some(lens), Some(&queue));
            }
            session.commitConfiguration();
            if !is_possible {
                return Err("another app keeps it for itself".into());
            }
            On {
                session,
                output,
                _lens: lens,
            }
        };
        // SAFETY: takes nothing. It returns when the camera runs, or when it cannot.
        unsafe { on.session.startRunning() };
        // SAFETY: only reads which clock writes the times.
        taking.lock().clock = unsafe { on.session.synchronizationClock() }.map(Ticks);
        Ok(on)
    }
}

impl Drop for On {
    fn drop(&mut self) {
        // SAFETY: without a listener the queue is not needed. Nothing comes any more after the second one.
        unsafe {
            self.output.setSampleBufferDelegate_queue(None, None);
            self.session.stopRunning();
        }
    }
}

fn settings() -> Retained<NSDictionary<NSString, AnyObject>> {
    // SAFETY: a constant of the system.
    let key: &NSString = unsafe { kCVPixelBufferPixelFormatTypeKey }.as_ref();
    let kind: Retained<AnyObject> = NSNumber::new_u32(kCVPixelFormatType_32BGRA).into();
    NSDictionary::from_retained_objects(&[key], &[kind])
}

/// The clock of the camera.
struct Ticks(Retained<CMClock>);

// SAFETY: nobody changes it, the system counts its owners on every thread, and every thread may read it.
unsafe impl Send for Ticks {}

/// The pictures that come.
struct Taking {
    pieces: Pieces,
    /// Whoever waits for the size of the first picture.
    tell: Sender<Began>,
    now: Mutex<Now>,
}

struct Now {
    clock: Option<Ticks>,
    /// Of every picture that is given.
    size: Option<(u32, u32)>,
    last: Option<Duration>,
    came: Instant,
}

impl Taking {
    fn new(pieces: Pieces, tell: Sender<Began>) -> Taking {
        Taking {
            pieces,
            tell,
            now: Mutex::new(Now {
                clock: None,
                size: None,
                last: None,
                came: Instant::now(),
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether pictures came at all, and how long ago the last one was.
    fn silent(&self) -> (bool, Duration) {
        let now = self.lock();
        (now.size.is_some(), now.came.elapsed())
    }

    fn comes(&self, piece: &CMSampleBuffer) {
        let mut now = self.lock();
        now.came = Instant::now();
        // SAFETY: only reads a number of a piece that lives during this call.
        let time = unsafe { piece.presentation_time_stamp() };
        let time = now
            .clock
            .as_ref()
            .and_then(|it| from_time(of_computer(time, &it.0)));
        let Some(at) = time.and_then(|it| self.pieces.clock().of_system(it)) else {
            return;
        };
        if now.last.is_some_and(|last| at < last + BETWEEN) {
            return;
        }
        let Some(picture) = sample::picture(piece).and_then(|it| copied(&it, at)) else {
            return;
        };
        now.last = Some(at);
        let size = match now.size {
            Some(size) => size,
            None => {
                let size = within(MOST, (picture.width, picture.height));
                now.size = Some(size);
                let _ = self.tell.send(Ok(size)); // whoever waited may have given up
                size
            }
        };
        drop(now);
        self.pieces.give(Piece::Camera(fitted(picture, size)));
    }
}

/// The same moment by the clock of the computer.
fn of_computer(time: CMTime, clock: &CMClock) -> CMTime {
    // SAFETY: both clocks live during this call.
    unsafe { CMSyncConvertTime(time, clock, &CMClock::host_time_clock()) }
}

/// The largest size of this shape that fits, with even numbers, and no larger than it is.
fn within(most: (u32, u32), size: (u32, u32)) -> (u32, u32) {
    let smaller = smaller(size, most).min(1.0);
    let side = |pixels: u32| ((f64::from(pixels) * smaller) as u32 / 2 * 2).max(SHORTEST);
    (side(size.0), side(size.1))
}

/// By how much a picture of this size has to shrink or grow to touch two sides of the other one from inside.
fn smaller(size: (u32, u32), other: (u32, u32)) -> f64 {
    let by = |own: u32, other: u32| f64::from(other) / f64::from(own.max(1));
    by(size.0, other.0).min(by(size.1, other.1))
}

/// No encoder was tried with less.
const SHORTEST: u32 = 64;

/// The picture in this size. Its shape stays, and what is left over is black: a phone that is turned gives pictures of another shape.
fn fitted(picture: Picture, size: (u32, u32)) -> Picture {
    let old = (picture.width, picture.height);
    if old == size {
        return picture;
    }
    let scale = smaller(old, size);
    let across = Steps::new(old.0, size.0, scale);
    let down = Steps::new(old.1, size.1, scale);
    let row = old.0 as usize * 4;
    let mut pixels = vec![0; size.0 as usize * size.1 as usize * 4];
    let rows = pixels.chunks_exact_mut(size.0 as usize * 4);
    for (row_of_new, step) in rows.zip(down.0) {
        let Some((above, below, part)) = step else {
            continue;
        };
        let (above, below) = (
            &picture.pixels[above * row..][..row],
            &picture.pixels[below * row..][..row],
        );
        for (new, step) in row_of_new.as_chunks_mut::<4>().0.iter_mut().zip(&across.0) {
            let Some((left, right, beside)) = *step else {
                continue;
            };
            for (color, new) in new.iter_mut().enumerate() {
                let between =
                    |row: &[u8]| mixed(row[left * 4 + color], row[right * 4 + color], beside);
                let (above, below) = (between(above), between(below));
                *new = (above + (below - above) * part).round() as u8;
            }
        }
    }
    Picture {
        time: picture.time,
        width: size.0,
        height: size.1,
        pixels,
    }
}

fn mixed(one: u8, other: u8, part: f32) -> f32 {
    f32::from(one) + (f32::from(other) - f32::from(one)) * part
}

/// For each pixel of the new side the two of the old one between which it lies, and how far it is from the first one. Nothing where the
/// new one stays empty.
struct Steps(Vec<Option<(usize, usize, f32)>>);

impl Steps {
    fn new(old: u32, new: u32, scale: f64) -> Steps {
        let empty = (f64::from(new) - f64::from(old) * scale) / 2.0;
        let last = f64::from(old.max(1) - 1);
        let step = |pixel: u32| {
            let place = (f64::from(pixel) + 0.5 - empty) / scale;
            if !(0.0..f64::from(old)).contains(&place) {
                return None;
            }
            let place = (place - 0.5).clamp(0.0, last);
            let first = place as usize;
            Some((first, (first + 1).min(last as usize), place.fract() as f32))
        };
        Steps((0..new).map(step).collect())
    }
}

type Comes = Box<dyn Fn(&CMSampleBuffer) + Send + Sync>;

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[name = "OpenctrlLens"]
    #[ivars = Comes]
    struct Lens;

    unsafe impl NSObjectProtocol for Lens {}

    // SAFETY: the method takes what the system passes to it.
    unsafe impl AVCaptureVideoDataOutputSampleBufferDelegate for Lens {
        #[unsafe(method(captureOutput:didOutputSampleBuffer:fromConnection:))]
        fn comes(&self, _: &AVCaptureOutput, piece: &CMSampleBuffer, _: &AVCaptureConnection) {
            (self.ivars())(piece);
        }
    }
);

impl Lens {
    fn new(comes: Comes) -> Retained<Lens> {
        let lens = Lens::alloc().set_ivars(comes);
        // SAFETY: `init` of NSObject takes nothing and returns the object.
        unsafe { msg_send![super(lens), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::clock::Clock;
    use crate::film::mac::{made_up, stamp};

    #[test]
    fn a_picture_fits_into_the_largest_size() {
        assert_eq!(within(MOST, (1_920, 1_080)), (1_280, 720));
        assert_eq!(within(MOST, (1_280, 720)), (1_280, 720));
        assert_eq!(within(MOST, (640, 480)), (640, 480));
        assert_eq!(
            within(MOST, (1_080, 1_920)),
            (404, 720),
            "a phone on its side"
        );
        assert_eq!(within(MOST, (641, 481)), (640, 480));
        assert_eq!(within(MOST, (1, 9_000)), (64, 720));
    }

    fn of(size: (u32, u32), color: [u8; 4]) -> Picture {
        Picture {
            time: Duration::from_millis(5),
            width: size.0,
            height: size.1,
            pixels: color.repeat(size.0 as usize * size.1 as usize),
        }
    }

    #[test]
    fn a_picture_of_another_shape_gets_black_sides() {
        const RED: [u8; 4] = [0, 0, 255, 255];
        let picture = fitted(of((100, 200), RED), (200, 100));
        assert_eq!((picture.width, picture.height), (200, 100));
        assert_eq!(picture.time, Duration::from_millis(5));
        let pixel = |x: usize, y: usize| &picture.pixels[(y * 200 + x) * 4..][..4];
        for y in [0, 50, 99] {
            assert_eq!(pixel(100, y), RED, "{y}");
            assert_eq!(pixel(80, y), RED, "{y}");
            assert_eq!(pixel(60, y)[..3], [0, 0, 0], "{y}");
            assert_eq!(pixel(140, y)[..3], [0, 0, 0], "{y}");
        }
        let same = of((200, 100), RED);
        assert_eq!(fitted(same.clone(), (200, 100)).pixels, same.pixels);
    }

    /// The camera of a test writes the time of the computer on its pictures, as most real ones do.
    #[test]
    fn pictures_come_with_their_time_and_at_most_thirty_a_second() {
        const BLUE: [u8; 4] = [255, 0, 0, 255];
        let pieces = Pieces::new(Clock::start());
        let (tell, began) = channel();
        let taking = Taking::new(pieces.clone(), tell);
        let first = stamp();
        taking.comes(&made_up::picture(first, (1_280, 720), BLUE));
        assert!(
            pieces.next(Duration::ZERO).is_none(),
            "nobody knows its clock"
        );
        // SAFETY: only gives the clock of the computer.
        let clock = unsafe { Retained::from(CMClock::host_time_clock()) };
        taking.lock().clock = Some(Ticks(clock));
        let mut given = Vec::new();
        for number in 0..60_u32 {
            let at = first + Duration::from_secs(1) * number / 60;
            taking.comes(&made_up::picture(at, (1_280, 720), BLUE));
            while let Some(Piece::Camera(picture)) = pieces.next(Duration::ZERO) {
                assert_eq!((picture.width, picture.height), (1_280, 720));
                assert_eq!(picture.pixels[..4], BLUE);
                let wanted = pieces.clock().of_system(at).unwrap();
                assert!(picture.time.abs_diff(wanted) < Duration::from_micros(10));
                given.push(picture.time);
            }
        }
        assert_eq!(given.len(), 30);
        assert_eq!(began.try_recv(), Ok(Ok((1_280, 720))));
        assert!(began.try_recv().is_err(), "only once");
    }

    /// Without these macOS refuses the camera and asks nobody, and no other test would notice it.
    #[test]
    fn the_app_says_why_it_wants_the_camera() {
        const RIGHTS: &str = include_str!("../../../../../packaging/macos/entitlements.plist");
        const APP: &str = include_str!("../../../../../scripts/bundle-macos.sh");
        assert!(RIGHTS.contains("<key>com.apple.security.device.camera</key><true/>"));
        assert!(APP.contains("<key>NSCameraUsageDescription</key>"));
        assert!(APP.contains("<key>NSCameraUseContinuityCameraDeviceType</key><true/>"));
    }

    /// Opens nothing, so nobody is asked for a permission. Most computers of the checks have none.
    #[test]
    fn the_list_can_be_read_without_a_permission() {
        let all = list();
        println!("{} cameras", all.len());
        assert!(all.iter().filter(|it| it.is_default).count() <= 1);
        assert!(
            all.iter()
                .all(|it| !it.id.is_empty() && !it.name.is_empty())
        );
    }

    /// Look into the camera for three seconds. Its pictures are thrown away at once.
    #[test]
    #[ignore = "turns on the camera"]
    fn a_real_camera_gives_pictures_with_the_right_times() {
        let pieces = Pieces::new(Clock::start());
        let eye = open(None, &pieces).unwrap();
        let end = pieces.clock().now() + Duration::from_secs(3);
        let (mut count, mut late) = (0, Duration::ZERO);
        while pieces.clock().now() < end {
            if let Some(Piece::Camera(picture)) = pieces.next(Duration::from_millis(100)) {
                assert_eq!((picture.width, picture.height), (eye.width, eye.height));
                late = late.max(pieces.clock().now().saturating_sub(picture.time));
                count += 1;
            }
        }
        println!(
            "{count} pictures of {} x {}, {late:?} late at most",
            eye.width, eye.height
        );
        assert!((20..=95).contains(&count), "{count}");
        assert!(late < Duration::from_millis(700), "{late:?}");
    }
}
