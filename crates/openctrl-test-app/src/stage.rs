//! `--stage`: a window for videos. A test can read in every picture of a video when it was drawn, and do something with the window
//! while it is recorded.
//!
//! At the top is the time in two rows of squares, black for 0 and white for 1. The second row says the opposite of the first, so nobody
//! takes a picture for a whole one that is made of two. Below it is the same for people: a clock, a text that changes and a circle that
//! goes round.
//!
//! It does what it reads line by line, and it ends when nobody can write to it any more, so no window stays behind after a test that
//! broke down:
//!
//! | Line | What happens |
//! |---|---|
//! | `place 100 50 800 600` | The left and the upper edge, the width and the height, all with the title |
//! | `front` | It comes to the front |
//! | `put away` | It goes into the Dock |
//! | `bring back` | It comes out of it |
//! | `hide` | Nobody sees it any more, as with an app that keeps a window that the person has closed |
//! | `close` | The window is gone, and the app goes on |

use crate::mac::{report_about, sound_of};
use mach2::mach_time::{mach_absolute_time, mach_timebase_info};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate,
    NSApplicationPresentationOptions, NSBackingStoreType, NSBezierPath, NSColor, NSFont,
    NSFontAttributeName, NSForegroundColorAttributeName, NSRectFill, NSScreen, NSSound,
    NSStringDrawing, NSView, NSWindow, NSWindowStyleMask,
};
use objc2_foundation::{
    NSDictionary, NSNotification, NSObjectProtocol, NSPoint, NSRect, NSRunLoop,
    NSRunLoopCommonModes, NSSize, NSString, NSTimer,
};
use std::cell::{Cell, RefCell};
use std::io::BufRead;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// How many squares a row has, and how large each of them is in points.
const BITS: u32 = 24;
const SQUARE: f64 = 20.0;
/// As often as most displays show something new.
const EACH: f64 = 1.0 / 60.0;
/// So many seconds are between two beeps, and so long one of them lasts.
const BEEPS: f64 = 5.0;
const BEEP: f64 = 0.2;
/// Longer than any test.
const LENGTH: u32 = 400;

#[derive(Clone, Copy)]
pub struct Wishes {
    /// Nothing but one color, so that a test finds this window in a picture at once. It comes over the others without becoming the app
    /// in front, because then the Dock and the menu bar would come, and nobody knows what is on them.
    pub plain: bool,
    /// Over the whole display, without the Dock and the menu bar. The windows of other apps are behind it.
    pub everywhere: bool,
    /// A quiet beep every five seconds, and as long as one hears it, a white square in the lower right corner.
    pub beeps: bool,
}

struct Parts {
    wishes: Wishes,
    window: RefCell<Option<Retained<NSWindow>>>,
    view: RefCell<Option<Retained<Drawn>>>,
    lines: Receiver<String>,
}

struct Shown {
    plain: bool,
    beeps: Option<Retained<NSSound>>,
    /// In thousandths of a second since the computer was started, without its sleep.
    now: Cell<u64>,
}

define_class!(
    // SAFETY: NSView may be subclassed, and this type has no Drop.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Shown]
    struct Drawn;

    impl Drawn {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            true
        }

        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _: NSRect) {
            self.draw();
        }
    }
);

impl Drawn {
    fn new(wishes: Wishes, main: MainThreadMarker) -> Retained<Drawn> {
        let this = Drawn::alloc(main).set_ivars(Shown {
            plain: wishes.plain,
            beeps: wishes.beeps.then(beeps).flatten(),
            now: Cell::new(0),
        });
        // SAFETY: the usual way to create a view.
        unsafe { msg_send![super(this), init] }
    }

    fn draw(&self) {
        let all = self.bounds();
        if self.ivars().plain {
            return fill(all, [1.0, 0.0, 1.0]);
        }
        // Neither black nor white, so that nobody takes the edge of the title for two squares.
        fill(all, [0.62, 0.72, 0.66]);
        let now = self.ivars().now.get();
        for bit in 0..BITS {
            let is_one = now >> bit & 1 == 1;
            let left = SQUARE * f64::from(bit + 1);
            for (row, is_white) in [(1.0, is_one), (2.0, !is_one)] {
                let color = [f64::from(u8::from(is_white)); 3];
                fill(rect(left, SQUARE * row, SQUARE, SQUARE), color);
            }
        }
        let seconds = now / 1_000;
        let clock = format!(
            "{:02}:{:02}.{:03}",
            seconds / 60 % 60,
            seconds % 60,
            now % 1_000
        );
        write(&clock, (SQUARE, 70.0), 90.0);
        let words = ["Apples", "Bread", "Cheese", "Dates", "Eggs"];
        let word = words[(seconds % words.len() as u64) as usize];
        write(
            &format!("{word} and the small letters below: illness, 0O, rn m"),
            (SQUARE, 190.0),
            13.0,
        );
        let turn = (now % 2_000) as f64 / 2_000.0 * std::f64::consts::TAU;
        let (x, y) = (250.0 + 120.0 * turn.cos(), 340.0 + 90.0 * turn.sin());
        NSColor::colorWithSRGBRed_green_blue_alpha(0.1, 0.3, 0.9, 1.0).setFill();
        NSBezierPath::bezierPathWithOvalInRect(rect(x - 25.0, y - 25.0, 50.0, 50.0)).fill();
        if let Some(beeps) = &self.ivars().beeps {
            let is_loud = beeps.currentTime() % BEEPS < BEEP;
            let corner = rect(
                all.size.width - 120.0,
                all.size.height - 120.0,
                100.0,
                100.0,
            );
            fill(corner, [f64::from(u8::from(is_loud)); 3]);
        }
    }
}

fn fill(place: NSRect, [red, green, blue]: [f64; 3]) {
    NSColor::colorWithSRGBRed_green_blue_alpha(red, green, blue, 1.0).setFill();
    NSRectFill(place);
}

fn write(text: &str, (x, y): (f64, f64), size: f64) {
    let (font, color) = (NSFont::systemFontOfSize(size), NSColor::blackColor());
    // SAFETY: both names belong to what stands beside them.
    unsafe {
        let look = NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[font.as_ref() as &AnyObject, color.as_ref()],
        );
        NSString::from_str(text).drawAtPoint_withAttributes(NSPoint::new(x, y), Some(&look));
    }
}

/// Plays from now on.
fn beeps() -> Option<Retained<NSSound>> {
    const RATE: u32 = 8_000;
    let sample = |at: u32| {
        let time = f64::from(at) / f64::from(RATE);
        let loud = if time % BEEPS < BEEP { 0.05 } else { 0.0 };
        (time * 1_000.0 * std::f64::consts::TAU).sin() * loud
    };
    let sound = sound_of(RATE, (0..RATE * LENGTH).map(|at| sample(at) as f32))?;
    sound.play().then_some(sound)
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct Stage;

    unsafe impl NSObjectProtocol for Stage {}

    unsafe impl NSApplicationDelegate for Stage {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            self.open();
        }
    }

    impl Stage {
        #[unsafe(method(tick:))]
        fn tick(&self, _: &NSTimer) {
            loop {
                match self.ivars().lines.try_recv() {
                    Ok(line) => self.does(&line),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => std::process::exit(0),
                }
            }
            if let Some(view) = &*self.ivars().view.borrow() {
                view.ivars().now.set(now());
                view.setNeedsDisplay(true);
            }
        }
    }
);

impl Stage {
    fn open(&self) {
        let (main, wishes) = (self.mtm(), self.ivars().wishes);
        let screen = NSScreen::mainScreen(main).map(|it| it.frame());
        let (frame, style) = match screen.filter(|_| wishes.everywhere) {
            Some(screen) => (screen, NSWindowStyleMask::Borderless),
            None => (
                rect(200.0, 200.0, 800.0, 500.0),
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Resizable
                    | NSWindowStyleMask::Miniaturizable,
            ),
        };
        // SAFETY: the window is kept in `Parts`, and releasing it on close is turned off below.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                frame,
                style,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: only this value owns the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("openctrl stage"));
        let view = Drawn::new(wishes, main);
        window.setContentView(Some(&view));
        match wishes.plain {
            true => window.orderFrontRegardless(),
            false => {
                #[allow(deprecated)] // the newer call may leave the app in the background
                NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
                window.makeKeyAndOrderFront(None);
            }
        }
        self.ivars().view.replace(Some(view));
        self.ivars().window.replace(Some(window));
        if wishes.everywhere {
            // As long as it is the app in front.
            NSApplication::sharedApplication(main).setPresentationOptions(
                NSApplicationPresentationOptions::HideDock
                    | NSApplicationPresentationOptions::HideMenuBar,
            );
        }
        // SAFETY: the target lives as long as the app and has this method.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                EACH,
                self,
                sel!(tick:),
                None,
                true,
            )
        };
        // Also while somebody changes the size of the window.
        // SAFETY: only a name of the system.
        unsafe { NSRunLoop::currentRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        report_about("focused", "Stage", None);
    }

    fn does(&self, line: &str) {
        let Some(window) = self.ivars().window.borrow().clone() else {
            return;
        };
        match line.split(' ').collect::<Vec<_>>()[..] {
            ["front"] => window.orderFrontRegardless(),
            ["put", "away"] => window.miniaturize(None),
            ["bring", "back"] => window.deminiaturize(None),
            ["hide"] => window.orderOut(None),
            ["close"] => {
                window.close();
                // The system forgets it as soon as nobody has it any more.
                self.ivars().view.take();
                self.ivars().window.take();
            }
            ["place", ref sides @ ..] => {
                let sides: Vec<f64> = sides.iter().filter_map(|it| it.parse().ok()).collect();
                let screen = NSScreen::screens(self.mtm()).firstObject();
                if let (&[x, y, width, height], Some(screen)) = (&sides[..], screen) {
                    // The system counts from the lower edge of the first display.
                    let y = screen.frame().size.height - y - height;
                    window.setFrame_display(rect(x, y, width, height), true);
                }
            }
            _ => {}
        }
        report_about("did", line, None);
    }
}

/// By the clock that the system writes on its pictures, too.
fn now() -> u64 {
    let mut base = mach_timebase_info { numer: 1, denom: 1 };
    // SAFETY: the system writes into a place that is ours, and reads a clock.
    let ticks = unsafe {
        mach_timebase_info(&raw mut base);
        mach_absolute_time()
    };
    (u128::from(ticks) * u128::from(base.numer) / u128::from(base.denom) / 1_000_000) as u64
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub fn run(wishes: Wishes) {
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    let (send, lines) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                return;
            }
        }
    });
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let this = Stage::alloc(main).set_ivars(Parts {
        wishes,
        window: RefCell::new(None),
        view: RefCell::new(None),
        lines,
    });
    // SAFETY: the usual way to create an object.
    let stage: Retained<Stage> = unsafe { msg_send![super(this), init] };
    app.setDelegate(Some(ProtocolObject::from_ref(&*stage)));
    app.run();
}
