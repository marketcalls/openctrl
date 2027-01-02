//! The pictures of a window, a display or an area, as the system gives them, without the pointer.
//!
//! On a display the system leaves out whole apps and single windows. An app that has to stay out goes as a whole, because then the
//! windows that it opens later are in no picture either, from their first moment on. Everything else has to wait for a new filter, and
//! from the moment in which one is wanted until the system has taken it there are no pictures (`filters.rs`).

use super::filters::{Filters, Left, Owned};
use super::lookout::begin;
use super::still::Stills;
use super::stream::{BY_THE_PERSON, Calls, Stopped, Stream};
use super::subject::{moved, whole};
use super::watch::Watch;
use super::{may_see, sample};
use crate::film::Trouble;
use crate::film::pieces::{Frame, Piece, Pieces};
use crate::film::source::{Screen, Subject};
use crate::mac::closed::Itself;
use crate::mac::system;
use crate::playing::content;
use crate::video::copied;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGDirectDisplayID, CGDisplayBounds, CGDisplayIsActive, CGError, CGGetActiveDisplayList,
    kCGColorSpaceSRGB,
};
use objc2_core_media::{CMSampleBuffer, CMTime};
use objc2_core_video::{CVPixelBuffer, kCVPixelFormatType_32BGRA};
use objc2_foundation::NSArray;
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCFrameStatus, SCRunningApplication, SCShareableContent,
    SCStreamConfiguration, SCStreamOutputType, SCWindow,
};
use openctrl_core::film::Source;
use openctrl_core::screen::Place;
use openctrl_core::taking::Of;
use std::process;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// So often it sees whether a picture that stands still is due, and whether a filter that failed can be tried again.
const TICK: Duration = Duration::from_millis(100);
/// So often it sees whether something is missing in the video that may be in it.
const TOO_MANY: Duration = Duration::from_millis(500);
/// The system refuses a filter now and then, for example if a window closes at that moment.
const AGAIN: Duration = Duration::from_millis(300);
const TRIES: u32 = 10;
/// So many pictures the system has ready. One of them is kept here, and two are on their way.
const DEPTH: isize = 5;

pub(super) fn open(subject: &Subject, pieces: &Pieces) -> Result<Box<dyn Screen>, Trouble> {
    may_see(Source::Screen)?;
    let target = Target::of(subject)?;
    let content = content().ok_or_else(|| failed("macOS does not answer"))?;
    let left = choose(&content, &[]);
    let filter = target.filter(&content, &left).ok_or_else(gone)?;
    let size = (subject.width, subject.height);
    let drawing = Drawing::new(pieces, size, left, move || target.place());
    let drawing = Arc::new(drawing);
    let wishes = wishes(subject, target);
    let calls = calls(&drawing, target);
    let stream = Stream::open(&filter, &wishes, SCStreamOutputType::Screen, calls);
    // It may have been closed a moment ago.
    let stream = stream.map_err(|why| match target.is_there() {
        true => failed(&why),
        false => gone(),
    })?;
    let watch = Watch::open(pieces, move || still_there(target))?;
    let (wish, wished) = channel();
    let keeper = Keeper {
        drawing: drawing.clone(),
        target,
        stream,
        must_go: Vec::new(),
        try_at: None,
        tries: 0,
        next: Instant::now(),
        was_too_many: false,
        _watch: watch,
    };
    begin("recording filter", move || keeper.keep(&wished))?;
    Ok(Box::new(Drawn {
        drawing,
        target,
        wish,
    }))
}

fn failed(why: &str) -> Trouble {
    Trouble::Failed(format!("The screen cannot be recorded: {why}"))
}

fn gone() -> Trouble {
    Trouble::Missing(Source::Screen)
}

/// What the system is asked for, in its own numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Window(u32),
    /// The display, where it was, and the part of it that is recorded.
    Display(CGDirectDisplayID, Place, Place),
}

impl Target {
    fn of(subject: &Subject) -> Result<Target, Trouble> {
        if let Of::Window(number) = subject.of {
            return u32::try_from(number)
                .map(Target::Window)
                .map_err(|_| gone());
        }
        let holds = |all: Place| {
            let middle = (
                subject.place.x + subject.place.width / 2.0,
                subject.place.y + subject.place.height / 2.0,
            );
            all.has(middle.0, middle.1)
        };
        let mut displays = displays().into_iter().map(|it| (it, bounds(it)));
        let (display, place) = displays.find(|it| holds(it.1)).ok_or_else(gone)?;
        Ok(Target::Display(display, place, subject.place))
    }

    /// Where it is now, in points of the screen. Nothing if it is not there any more, or became something else.
    fn place(self) -> Option<Place> {
        match self {
            Target::Window(number) => {
                let window = system::windows_with(&[number]).into_iter().next()?;
                Some(window.0.place)
            }
            Target::Display(display, was, part) => {
                CGDisplayIsActive(display).then(|| moved(part, was, bounds(display)))?
            }
        }
    }

    /// A window on another desktop or in the Dock is still there. Nobody sees it, so there are only no pictures of it.
    fn is_there(self) -> bool {
        autoreleasepool(|_| self.place().is_some())
    }

    /// What the system is to draw. Nothing if it does not know it any more.
    fn filter(
        self,
        content: &SCShareableContent,
        left: &Left,
    ) -> Option<Retained<SCContentFilter>> {
        // SAFETY: only reads lists and numbers of the content, and gives valid objects to new ones.
        unsafe {
            match self {
                Target::Window(number) => {
                    let windows = content.windows();
                    let window = windows.iter().find(|it| it.windowID() == number)?;
                    let filter = SCContentFilter::alloc();
                    Some(SCContentFilter::initWithDesktopIndependentWindow(
                        filter, &window,
                    ))
                }
                Target::Display(number, ..) => {
                    let displays = content.displays();
                    let display = displays.iter().find(|it| it.displayID() == number)?;
                    Some(of_display(content, &display, left))
                }
            }
        }
    }
}

/// Says again and again whether it is still there. A window that was closed is not, although the system still has it.
fn still_there(target: Target) -> impl FnMut() -> bool {
    let mut itself = Itself::default();
    move || {
        autoreleasepool(|_| {
            let Target::Window(number) = target else {
                return target.is_there();
            };
            let window = system::windows_with(&[number]).into_iter().next();
            window.is_some_and(|(window, title)| {
                let is_seen = system::window_numbers().contains(&number);
                !itself.was_closed(&window, &title, is_seen)
            })
        })
    }
}

/// Everything on this display without some apps and windows, with the desktop and the menu bar.
fn of_display(
    content: &SCShareableContent,
    display: &SCDisplay,
    left: &Left,
) -> Retained<SCContentFilter> {
    // SAFETY: only reads lists and numbers of the content, and gives valid objects to a new one.
    unsafe {
        let (apps, windows) = (content.applications(), content.windows());
        let is_out = |it: &Retained<SCRunningApplication>| {
            left.apps.contains(&it.processID().cast_unsigned())
        };
        let apps: Vec<_> = apps.iter().filter(is_out).collect();
        // None of an app that is left out: the same list would bring those back.
        let is_out = |it: &Retained<SCWindow>| left.windows.contains(&it.windowID().into());
        let windows: Vec<_> = windows.iter().filter(is_out).collect();
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            &NSArray::from_retained_slice(&apps),
            &NSArray::from_retained_slice(&windows),
        )
    }
}

/// As the system lists it: its number, its process, and whether one sees it.
type Known = (u64, u32, bool);

fn choose(content: &SCShareableContent, must_go: &[u64]) -> Left {
    // SAFETY: only reads lists and numbers.
    let (apps, windows): (Vec<u32>, Vec<Known>) = unsafe {
        let apps = content.applications();
        let pid = |it: &SCRunningApplication| it.processID().cast_unsigned();
        let windows = content.windows();
        let known = |it: Retained<SCWindow>| {
            let app = it.owningApplication()?;
            Some((it.windowID().into(), pid(&app), it.isOnScreen()))
        };
        (
            apps.iter().map(|it| pid(&it)).collect(),
            windows.iter().filter_map(known).collect(),
        )
    };
    chosen(&apps, &windows, must_go, process::id())
}

/// An app goes as a whole if everything that one sees of it has to go, and openctrl always does.
fn chosen(apps: &[u32], windows: &[Known], must_go: &[u64], own: u32) -> Left {
    let goes = |it: &Known| must_go.contains(&it.0);
    let is_whole = |app: &&u32| {
        let mut of_app = windows.iter().filter(|it| it.1 == **app);
        let may_stay = of_app.clone().any(|it| it.2 && !goes(it));
        **app == own || !may_stay && of_app.any(goes)
    };
    let apps = apps.iter().filter(is_whole).copied().collect();
    let mut left = Left {
        apps,
        ..Left::default()
    };
    let windows = windows
        .iter()
        .filter(|it| goes(it) && !left.apps.contains(&it.1));
    left.windows = windows.map(|it| it.0).collect();
    left
}

fn displays() -> Vec<CGDirectDisplayID> {
    let (mut numbers, mut count) = ([0; 16], 0);
    // SAFETY: the system writes at most as many numbers as there is room for, and how many it wrote.
    let error =
        unsafe { CGGetActiveDisplayList(numbers.len() as u32, numbers.as_mut_ptr(), &mut count) };
    let count = if error == CGError::Success { count } else { 0 };
    numbers.into_iter().take(count as usize).collect()
}

fn bounds(display: CGDirectDisplayID) -> Place {
    let bounds = CGDisplayBounds(display);
    Place {
        x: bounds.origin.x as f32,
        y: bounds.origin.y as f32,
        width: bounds.size.width as f32,
        height: bounds.size.height as f32,
    }
}

fn wishes(subject: &Subject, target: Target) -> Retained<SCStreamConfiguration> {
    // SAFETY: only sets numbers of a new object. The name of the colors is a constant of the system, which lives forever.
    unsafe {
        let wishes = SCStreamConfiguration::new();
        wishes.setWidth(subject.width as usize);
        wishes.setHeight(subject.height as usize);
        wishes.setPixelFormat(kCVPixelFormatType_32BGRA);
        // Those that every video has. The display can show more.
        wishes.setColorSpaceName(kCGColorSpaceSRGB);
        wishes.setMinimumFrameInterval(CMTime::new(1, subject.rate.max(1).cast_signed()));
        wishes.setQueueDepth(DEPTH);
        wishes.setShowsCursor(false);
        wishes.setIgnoreShadowsSingleWindow(true);
        match target {
            // A window that becomes smaller keeps its letters at the same size, and the rest of the picture stays empty. One that
            // becomes larger is made to fit.
            Target::Window(_) => wishes.setScalesToFit(false),
            Target::Display(_, whole, part) => {
                wishes.setScalesToFit(true);
                wishes.setSourceRect(CGRect::new(
                    CGPoint::new(f64::from(part.x - whole.x), f64::from(part.y - whole.y)),
                    CGSize::new(f64::from(part.width), f64::from(part.height)),
                ));
            }
        }
        wishes
    }
}

fn calls(drawing: &Arc<Drawing>, target: Target) -> Calls {
    let (comes, stops) = (drawing.clone(), drawing.clone());
    Calls {
        comes: Box::new(move |piece| comes.comes(piece)),
        stopped: Box::new(move |why| {
            // The system can be faster than the one who watches over the window.
            let why = match why {
                Stopped::ByThePerson => BY_THE_PERSON.into(),
                Stopped::Because(_) if !target.is_there() => {
                    stops.pieces.give(Piece::Gone);
                    return;
                }
                Stopped::Because(why) => format!("The system has ended it: {why}"),
            };
            stops.pieces.give(Piece::Lost(Source::Screen, why));
        }),
    }
}

/// What the system has in its memory, and nobody writes into it any more.
struct Pixels(CFRetained<CVPixelBuffer>);

// SAFETY: the system counts its owners on every thread, and uses the memory again only when nobody has it any more.
unsafe impl Send for Pixels {}

/// The pictures that come.
struct Drawing {
    pieces: Pieces,
    size: (u32, u32),
    /// Where the window or the part of the display is now, in points of the screen.
    place: Box<dyn Fn() -> Option<Place> + Send + Sync>,
    now: Mutex<Now>,
}

struct Now {
    filters: Filters,
    stills: Stills,
    newest: Option<(Pixels, Place)>,
}

impl Drawing {
    fn new(
        pieces: &Pieces,
        size: (u32, u32),
        left: Left,
        place: impl Fn() -> Option<Place> + Send + Sync + 'static,
    ) -> Drawing {
        Drawing {
            pieces: pieces.clone(),
            size,
            place: Box::new(place),
            now: Mutex::new(Now {
                filters: Filters::new(left),
                stills: Stills::default(),
                newest: None,
            }),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn comes(&self, piece: &CMSampleBuffer) {
        let clock = self.pieces.clock();
        let Some(about) = sample::about(piece) else {
            return;
        };
        let Some(at) = about.stamp.and_then(|it| clock.of_system(it)) else {
            return;
        };
        match about.status {
            SCFrameStatus::Complete | SCFrameStatus::Started => {
                let pixels = sample::picture(piece).map(Pixels);
                // By the list of the system, because nobody says from which corner of the screen the stream counts.
                let place = (self.place)().zip(about.content);
                let place = place.and_then(|(place, content)| whole(self.size, content, place));
                // Without its place nobody could paint anything over, and nobody knows where the pointer is in it. The one before is
                // over all the same.
                let mut now = self.lock();
                now.newest = pixels.zip(place);
                match now.newest {
                    Some(_) => now.stills.new_one(at),
                    None => now.stills.nothing(),
                }
                drop(now);
                self.give(at);
            }
            SCFrameStatus::Idle if self.lock().stills.same(at) => self.give(at),
            SCFrameStatus::Blank | SCFrameStatus::Suspended | SCFrameStatus::Stopped => {
                let mut now = self.lock();
                now.stills.nothing();
                now.newest = None;
            }
            _ => {}
        }
    }

    /// The newest picture, as the screen looked at this moment too.
    fn give(&self, at: Duration) {
        let now = self.lock();
        if now.filters.is_changing(at) {
            return;
        }
        let Some((drawn, (pixels, place))) = now.stills.taken().zip(now.newest.as_ref()) else {
            return;
        };
        let Some(without) = now.filters.without(drawn) else {
            return;
        };
        let (pixels, place) = (Pixels(pixels.0.clone()), *place);
        drop(now); // to copy it takes some thousandths of a second
        let picture = copied(&pixels.0, at);
        // The system gives the size that it was asked for, and whoever writes the video relies on that.
        if let Some(picture) = picture.filter(|it| (it.width, it.height) == self.size) {
            self.pieces.give(Piece::Screen(Frame {
                picture,
                drawn,
                place,
                without,
            }));
        }
    }
}

/// What the recording has in its hand. Everything ends when it lets go.
struct Drawn {
    drawing: Arc<Drawing>,
    target: Target,
    wish: Sender<Vec<u64>>,
}

impl Screen for Drawn {
    fn leave_out(&mut self, windows: &[u64]) {
        // Nothing else is in the pictures of a window, and if it has to go itself, they are painted over.
        if let Target::Window(_) = self.target {
            return;
        }
        let owned = owned(windows);
        let mut now = self.drawing.lock();
        now.filters.know(&owned);
        if !now.filters.holds(&owned) {
            now.filters.wanted(self.drawing.pieces.clock().now());
        }
        drop(now);
        let _ = self.wish.send(windows.to_vec()); // without the thread the stream has ended
    }
}

/// Of those that are still there.
fn owned(windows: &[u64]) -> Vec<Owned> {
    let numbers = windows.iter().filter_map(|it| u32::try_from(*it).ok());
    let windows = system::windows_with(&numbers.collect::<Vec<_>>()).into_iter();
    windows.map(|it| (it.0.number.into(), it.0.pid)).collect()
}

/// Keeps the filter up to date, on a thread of its own, because the system takes its time for it.
struct Keeper {
    drawing: Arc<Drawing>,
    target: Target,
    stream: Stream,
    must_go: Vec<u64>,
    /// When the filter is made anew. Nothing if it is right.
    try_at: Option<Instant>,
    tries: u32,
    /// When it is looked again whether too many windows are missing. Two looks have to say so, because between the one who looks at
    /// the windows and this one a window can come.
    next: Instant,
    was_too_many: bool,
    _watch: Watch,
}

impl Keeper {
    fn keep(mut self, wished: &Receiver<Vec<u64>>) {
        loop {
            match wished.recv_timeout(TICK) {
                Ok(windows) => {
                    self.must_go = windows;
                    // Only the last wish counts.
                    self.must_go = wished.try_iter().last().unwrap_or(self.must_go);
                    let owned = owned(&self.must_go);
                    if !self.drawing.lock().filters.holds(&owned) {
                        self.try_at = Some(Instant::now());
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let is_lost = autoreleasepool(|_| {
                self.stand_still();
                self.bring_back();
                self.renew().is_err()
            });
            if is_lost {
                return;
            }
        }
    }

    /// The same picture again if the system says nothing.
    fn stand_still(&self) {
        let now = self.drawing.pieces.clock().now();
        let due = self.drawing.lock().stills.silence(now);
        if let Some(at) = due {
            self.drawing.give(at);
        }
    }

    /// A browser with a hidden page was left out as a whole, and now it has another window.
    fn bring_back(&mut self) {
        if matches!(self.target, Target::Window(_)) || Instant::now() < self.next {
            return;
        }
        self.next = Instant::now() + TOO_MANY;
        let shown = system::windows().into_iter();
        let shown: Vec<Owned> = shown.map(|it| (it.number.into(), it.pid)).collect();
        let filters = &self.drawing.lock().filters;
        let is_too_many = filters.too_many(&shown, &self.must_go, process::id());
        if is_too_many && self.was_too_many {
            self.try_at.get_or_insert_with(Instant::now);
        }
        self.was_too_many = is_too_many;
    }

    /// An error if it does not work at all. Then there are no pictures any more, and the person is told.
    fn renew(&mut self) -> Result<(), ()> {
        if self.try_at.is_none_or(|at| Instant::now() < at) {
            return Ok(());
        }
        match self.change() {
            Ok(()) => (self.try_at, self.tries) = (None, 0),
            Err(why) => {
                self.try_at = Some(Instant::now() + AGAIN);
                self.tries += 1;
                if self.tries >= TRIES {
                    let why = format!(
                        "openctrl cannot keep hidden windows out of the video any more: {why}"
                    );
                    self.drawing.pieces.give(Piece::Lost(Source::Screen, why));
                    return Err(());
                }
            }
        }
        Ok(())
    }

    fn change(&self) -> Result<(), String> {
        let content = content().ok_or("macOS does not answer")?;
        let left = choose(&content, &self.must_go);
        let filter = self.target.filter(&content, &left);
        let filter = filter.ok_or("what is recorded is not there any more")?;
        let clock = self.drawing.pieces.clock();
        self.drawing.lock().filters.wanted(clock.now());
        self.stream.update(&filter)?;
        self.drawing.lock().filters.taken(clock.now(), left);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::clock::Clock;
    use crate::film::mac::{made_up, stamp};
    use openctrl_core::film::Kind;
    use std::cell::RefCell;

    const OWN: u32 = 1;

    fn left(apps: &[u32], windows: &[u64]) -> Left {
        Left {
            apps: apps.iter().copied().collect(),
            windows: windows.iter().copied().collect(),
        }
    }

    #[test]
    fn a_hidden_app_goes_as_a_whole_and_of_a_browser_only_one_window() {
        let apps = [OWN, 30, 40, 50];
        let windows = [
            (3, OWN, true),
            (7, 30, true),
            (70, 30, false),
            (8, 40, true),
            (80, 40, true),
            (9, 50, true),
        ];
        let chosen = |must_go: &[u64]| chosen(&apps, &windows, must_go, OWN);
        assert_eq!(chosen(&[]), left(&[OWN], &[]));
        assert_eq!(chosen(&[3, 7, 70]), left(&[OWN, 30], &[]));
        assert_eq!(chosen(&[7]), left(&[OWN, 30], &[]), "the other is not seen");
        assert_eq!(chosen(&[8]), left(&[OWN], &[8]));
        assert_eq!(chosen(&[8, 80]), left(&[OWN, 40], &[]));
        assert_eq!(
            chosen(&[99]),
            left(&[OWN], &[]),
            "the system does not know it"
        );
    }

    /// What the system would refuse at run time is noticed here. Nothing is recorded.
    #[test]
    fn the_system_takes_the_wishes() {
        let place = Place {
            x: 110.0,
            y: 20.0,
            width: 400.0,
            height: 200.0,
        };
        let display = Place {
            x: 100.0,
            y: 0.0,
            width: 1_000.0,
            height: 700.0,
        };
        let subject = Subject {
            of: Of::Area(place),
            kind: Kind::Area,
            app: openctrl_core::screen::Running::default(),
            title: String::new(),
            place,
            width: 800,
            height: 400,
            rate: 30,
        };
        let area = wishes(&subject, Target::Display(1, display, place));
        let window = wishes(&subject, Target::Window(7));
        // SAFETY: only reads numbers.
        unsafe {
            assert_eq!((area.width(), area.height()), (800, 400));
            assert!(!area.showsCursor() && !window.showsCursor());
            assert_eq!(area.pixelFormat(), kCVPixelFormatType_32BGRA);
            assert_eq!(area.sourceRect().origin, CGPoint::new(10.0, 20.0));
            assert!(area.scalesToFit() && !window.scalesToFit());
            let between = area.minimumFrameInterval();
            assert_eq!((between.value, between.timescale), (1, 30));
        }
    }

    const SIZE: (usize, usize) = (80, 60);
    const RED: [u8; 4] = [0, 0, 255, 255];
    const BLUE: [u8; 4] = [255, 0, 0, 255];

    /// A made-up system that gives pictures of a window with 40 x 30 points, with two pixels for each.
    struct Stage {
        drawing: Drawing,
        /// When the recording began, by the clock of the system.
        began: Duration,
        given: RefCell<Vec<Frame>>,
    }

    impl Stage {
        fn new() -> Stage {
            let pieces = Pieces::new(Clock::start());
            let place = Place {
                x: 100.0,
                y: 50.0,
                width: 40.0,
                height: 30.0,
            };
            let size = (SIZE.0 as u32, SIZE.1 as u32);
            Stage {
                // The clock began a little earlier.
                began: stamp(),
                drawing: Drawing::new(&pieces, size, left(&[OWN], &[]), move || Some(place)),
                given: RefCell::default(),
            }
        }

        fn system(&self, status: SCFrameStatus, at: u64, color: [u8; 4]) {
            let content = CGRect::new(CGPoint::ZERO, CGSize::new(40.0, 30.0));
            let at = self.began + Duration::from_millis(at);
            self.drawing
                .comes(&made_up::screen(status, at, SIZE, color, content));
            while let Some(piece) = self.drawing.pieces.next(Duration::ZERO) {
                let Piece::Screen(frame) = piece else {
                    panic!("nobody gives anything else");
                };
                self.given.borrow_mut().push(frame);
            }
        }

        /// The color and the time in thousandths of a second, about as it was given.
        fn given(&self) -> Vec<([u8; 4], u128)> {
            let frames = self.given.take();
            let color = |it: &Frame| it.picture.pixels[..4].try_into().unwrap();
            let all = frames.iter();
            all.map(|it| (color(it), it.picture.time.as_millis() / 50 * 50))
                .collect()
        }

        fn clock(&self, at: u64) -> Duration {
            let clock = self.drawing.pieces.clock();
            clock
                .of_system(self.began + Duration::from_millis(at))
                .unwrap()
        }
    }

    #[test]
    fn the_same_picture_comes_again_until_there_is_nothing_to_see() {
        let stage = Stage::new();
        stage.system(SCFrameStatus::Complete, 110, RED);
        let frame = stage.given.borrow_mut().pop().unwrap();
        assert_eq!((frame.picture.width, frame.picture.height), (80, 60));
        assert_eq!((frame.place.x, frame.place.width), (100.0, 40.0));
        stage.system(SCFrameStatus::Idle, 210, BLUE);
        assert_eq!(stage.given(), []);
        stage.system(SCFrameStatus::Idle, 610, BLUE);
        assert_eq!(
            stage.given(),
            [(RED, 600)],
            "nothing has changed until then"
        );
        stage.system(SCFrameStatus::Blank, 660, BLUE);
        stage.system(SCFrameStatus::Idle, 1_610, BLUE);
        assert_eq!(stage.given(), []);
        stage.system(SCFrameStatus::Complete, 1_710, BLUE);
        assert_eq!(stage.given(), [(BLUE, 1_700)]);
    }

    /// Something has changed since the last one, and nobody can say what. It can be a window that has to be hidden.
    #[test]
    fn after_a_picture_that_cannot_be_used_the_old_one_does_not_come_again() {
        let stage = Stage::new();
        stage.system(SCFrameStatus::Complete, 110, RED);
        assert_eq!(stage.given(), [(RED, 100)]);
        let at = stage.began + Duration::from_millis(210);
        let nowhere = made_up::screen(SCFrameStatus::Complete, at, SIZE, BLUE, CGRect::ZERO);
        stage.drawing.comes(&nowhere);
        stage.system(SCFrameStatus::Idle, 810, BLUE);
        assert_eq!(stage.given(), []);
        stage.system(SCFrameStatus::Complete, 910, BLUE);
        assert_eq!(stage.given(), [(BLUE, 900)]);
    }

    #[test]
    fn while_the_filter_changes_there_are_no_pictures() {
        let stage = Stage::new();
        let filters = |act: &dyn Fn(&mut Filters)| act(&mut stage.drawing.lock().filters);
        stage.system(SCFrameStatus::Complete, 110, RED);
        assert!(stage.given.take()[0].without.is_empty());
        filters(&|it| it.know(&[(7, 30)]));
        filters(&|it| it.wanted(stage.clock(200)));
        stage.system(SCFrameStatus::Complete, 210, RED);
        stage.system(SCFrameStatus::Idle, 810, RED);
        filters(&|it| it.taken(stage.clock(900), left(&[OWN, 30], &[])));
        stage.system(SCFrameStatus::Complete, 910, RED);
        assert_eq!(stage.given(), []);
        stage.system(SCFrameStatus::Complete, 1_010, BLUE);
        let frame = stage.given.borrow_mut().pop().unwrap();
        assert_eq!(frame.without, [7]);
        assert_eq!(frame.picture.pixels[..4], BLUE);
    }

    /// The window fills only half of the picture in each direction, and the rest belongs to the picture all the same.
    #[test]
    fn the_empty_part_of_the_picture_has_a_place_too() {
        let stage = Stage::new();
        let content = CGRect::new(CGPoint::ZERO, CGSize::new(20.0, 15.0));
        let at = stage.began + Duration::from_millis(100);
        let piece = made_up::screen(SCFrameStatus::Complete, at, SIZE, RED, content);
        stage.drawing.comes(&piece);
        let Some(Piece::Screen(frame)) = stage.drawing.pieces.next(Duration::ZERO) else {
            panic!("no picture");
        };
        assert_eq!((frame.place.width, frame.place.height), (80.0, 60.0));
        // Of a size that nobody asked for, the writer would make a mess.
        let other = made_up::screen(SCFrameStatus::Complete, at, (64, 64), RED, content);
        stage.drawing.comes(&other);
        assert!(stage.drawing.pieces.next(Duration::ZERO).is_none());
    }
}
