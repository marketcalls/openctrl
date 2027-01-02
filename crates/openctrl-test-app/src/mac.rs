use mach2::mach_time::mach_absolute_time;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, ProtocolObject};
use objc2::{AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType,
    NSControlTextEditingDelegate, NSSound, NSTextField, NSTextFieldDelegate, NSWindow,
    NSWindowCollectionBehavior, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{
    NSData, NSNotification, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use std::cell::OnceCell;
use std::io::Write;

struct Parts {
    full_screen: bool,
    window: OnceCell<Retained<NSWindow>>,
    field: OnceCell<Retained<NSTextField>>,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and this type has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launched(&self, _: &NSNotification) {
            self.open();
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowDidBecomeKey:))]
        fn became_key(&self, _: &NSNotification) {
            report("focused", None);
        }

        #[unsafe(method(windowDidEnterFullScreen:))]
        fn entered_full_screen(&self, _: &NSNotification) {
            report("full_screen", None);
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn left_full_screen(&self, _: &NSNotification) {
            report("left_full_screen", None);
        }
    }

    unsafe impl NSControlTextEditingDelegate for Delegate {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, _: &NSNotification) {
            if let Some(field) = self.ivars().field.get() {
                report(
                    "changed",
                    Some(field.stringValue().to_string().chars().count()),
                );
            }
        }
    }

    unsafe impl NSTextFieldDelegate for Delegate {}
);

impl Delegate {
    fn new(full_screen: bool, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Parts {
            full_screen,
            window: OnceCell::new(),
            field: OnceCell::new(),
        });
        // SAFETY: the usual way to create an object.
        unsafe { msg_send![super(this), init] }
    }

    fn open(&self) {
        let main = self.mtm();
        let frame = NSRect::new(NSPoint::new(200.0, 200.0), NSSize::new(420.0, 120.0));
        // SAFETY: the window is kept in `Parts`, and releasing it on close is turned off below.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(main),
                frame,
                NSWindowStyleMask::Titled
                    | NSWindowStyleMask::Closable
                    | NSWindowStyleMask::Resizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: only this value owns the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str("openctrl test app"));
        window.setCollectionBehavior(NSWindowCollectionBehavior::FullScreenPrimary);
        window.setDelegate(Some(ProtocolObject::from_ref(self)));

        let field = NSTextField::textFieldWithString(&NSString::new(), main);
        field.setFrame(NSRect::new(
            NSPoint::new(20.0, 48.0),
            NSSize::new(380.0, 24.0),
        ));
        // SAFETY: the delegate lives as long as the app.
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(self))) };
        if let Some(content) = window.contentView() {
            content.addSubview(&field);
        }
        window.setInitialFirstResponder(Some(&field));

        let window = self.ivars().window.get_or_init(|| window);
        self.ivars().field.get_or_init(|| field);
        #[allow(deprecated)] // the newer call may leave the app in the background
        NSApplication::sharedApplication(main).activateIgnoringOtherApps(true);
        window.makeKeyAndOrderFront(None);
        if self.ivars().full_screen {
            window.toggleFullScreen(None);
        }
    }
}

fn report(event: &str, chars: Option<usize>) {
    write(event, "", chars);
}

/// With the name of the control, which is always one that this app gave it.
pub fn report_about(event: &str, control: &str, chars: Option<usize>) {
    write(event, &format!(r#","control":"{control}""#), chars);
}

fn write(event: &str, about: &str, chars: Option<usize>) {
    // SAFETY: only reads a clock.
    let ticks = unsafe { mach_absolute_time() };
    let chars = chars.map_or(String::new(), |count| format!(r#","chars":{count}"#));
    let mut out = std::io::stdout().lock();
    // Nobody listening is not a problem for a test app.
    let _ = writeln!(
        out,
        r#"{{"event":"{event}","ticks":{ticks}{about}{chars}}}"#
    );
    let _ = out.flush();
}

/// A sound in one channel, from numbers between -1 and 1. Nothing if the system does not take it.
pub fn sound_of(rate: u32, samples: impl Iterator<Item = f32>) -> Option<Retained<NSSound>> {
    let sound = samples.flat_map(|it| ((it * f32::from(i16::MAX)) as i16).to_le_bytes());
    let sound: Vec<u8> = sound.collect();
    let length = sound.len() as u32;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + length).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    // Plain numbers in one channel.
    file.extend([1_u16, 1].map(u16::to_le_bytes).concat());
    file.extend([rate, rate * 2].map(u32::to_le_bytes).concat());
    file.extend([2_u16, 16].map(u16::to_le_bytes).concat());
    file.extend(b"data");
    file.extend(length.to_le_bytes());
    file.extend(sound);
    NSSound::initWithData(NSSound::alloc(), &NSData::with_bytes(&file))
}

/// One second of a tone that begins and ends in the same place, again and again.
fn play_tone() -> Option<Retained<NSSound>> {
    const RATE: u32 = 48_000;
    const TONE: f32 = 440.0;
    let angle = |at: u32| at as f32 / RATE as f32 * TONE * std::f32::consts::TAU;
    let sound = sound_of(RATE, (0..RATE).map(|at| angle(at).sin() * 0.2))?;
    sound.setLoops(true);
    sound.play().then_some(sound)
}

pub fn run(full_screen: bool, with_tone: bool) {
    let main = MainThreadMarker::new().expect("main runs on the main thread");
    let app = NSApplication::sharedApplication(main);
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    let delegate = Delegate::new(full_screen, main);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    let _tone = with_tone.then(play_tone); // plays as long as somebody has it
    app.run();
}
