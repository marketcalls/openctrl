//! A stream of the system: of pictures of the screen, or of the sound of the computer. Everything about the calls that both need is
//! here.

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread, DefinedClass, define_class, msg_send};
use objc2_core_media::CMSampleBuffer;
use objc2_foundation::{NSError, NSObject, NSObjectProtocol};
use objc2_screen_capture_kit::{
    SCContentFilter, SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamErrorCode,
    SCStreamOutput, SCStreamOutputType,
};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

/// For each answer of the system.
const LIMIT: Duration = Duration::from_secs(5);

/// What the system calls, on a thread of its own. Whatever they do has to be over soon, because the next piece waits for it.
pub(super) struct Calls {
    pub comes: Box<dyn Fn(&CMSampleBuffer) + Send + Sync>,
    /// The stream has ended by itself.
    pub stopped: Box<dyn Fn(Stopped) + Send + Sync>,
}

/// Why a stream has ended.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Stopped {
    /// In the menu of the system that shows that the screen is recorded. Then nothing may begin again by itself.
    ByThePerson,
    Because(String),
}

pub(super) const BY_THE_PERSON: &str = "You stopped it in the menu bar of the system";

/// Runs until it is dropped.
pub(super) struct Stream {
    stream: Retained<SCStream>,
    listener: Retained<Listener>,
}

// SAFETY: the system calls streams from several threads itself, and its manual lets every thread start, change and stop one. The
// listener only holds what may go to other threads.
unsafe impl Send for Stream {}

impl Drop for Stream {
    fn drop(&mut self) {
        // The system still calls both until it has stopped.
        let kept = (self.stream.clone(), self.listener.clone());
        let stopped = RcBlock::new(move |_: *mut NSError| {
            let _ = &kept;
        });
        // SAFETY: the block owns what it keeps.
        unsafe { self.stream.stopCaptureWithCompletionHandler(Some(&stopped)) };
    }
}

impl Stream {
    /// Begins at once. The error is in the words of the system.
    pub fn open(
        filter: &SCContentFilter,
        wishes: &SCStreamConfiguration,
        kind: SCStreamOutputType,
        calls: Calls,
    ) -> Result<Stream, String> {
        let listener = Listener::new(kind, calls);
        let queue = DispatchQueue::new("openctrl.film", None);
        // SAFETY: all objects are valid, and the stream keeps what it needs of them. `Stream` keeps the rest.
        let stream = unsafe {
            let delegate = ProtocolObject::from_ref(&*listener);
            let stream = SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                filter,
                wishes,
                Some(delegate),
            );
            let output = ProtocolObject::from_ref(&*listener);
            stream
                .addStreamOutput_type_sampleHandlerQueue_error(output, kind, Some(&queue))
                .map_err(|error| said(&error))?;
            stream
        };
        let stream = Stream { stream, listener };
        let (done, began) = answer();
        // SAFETY: the block owns everything it uses, and a sender may be used on any thread.
        unsafe { stream.stream.startCaptureWithCompletionHandler(Some(&done)) };
        wait(&began).map(|()| stream)
    }

    /// From some moment before this returns, the pictures follow the new filter.
    pub fn update(&self, filter: &SCContentFilter) -> Result<(), String> {
        let (done, updated) = answer();
        // SAFETY: as above.
        unsafe {
            self.stream
                .updateContentFilter_completionHandler(filter, Some(&done));
        }
        wait(&updated)
    }
}

type Done = RcBlock<dyn Fn(*mut NSError)>;

fn answer() -> (Done, Receiver<Option<String>>) {
    let (send, receive) = channel();
    let done = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system passes nothing or an object that lives during this call.
        let error = unsafe { error.as_ref() };
        let _ = send.send(error.map(said)); // whoever asked may have given up
    });
    (done, receive)
}

fn wait(answer: &Receiver<Option<String>>) -> Result<(), String> {
    match answer.recv_timeout(LIMIT) {
        Ok(None) => Ok(()),
        Ok(Some(why)) => Err(why),
        Err(_) => Err("macOS does not answer".into()),
    }
}

fn said(error: &NSError) -> String {
    error.localizedDescription().to_string()
}

struct Told {
    kind: SCStreamOutputType,
    calls: Calls,
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this one has no destructor.
    #[unsafe(super(NSObject))]
    #[name = "OpenctrlFilm"]
    #[ivars = Told]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    // SAFETY: the method takes what the system passes to it.
    unsafe impl SCStreamOutput for Listener {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn comes(&self, _: &SCStream, piece: &CMSampleBuffer, kind: SCStreamOutputType) {
            let told = self.ivars();
            if kind == told.kind {
                (told.calls.comes)(piece);
            }
        }
    }

    // SAFETY: as above.
    unsafe impl SCStreamDelegate for Listener {
        #[unsafe(method(stream:didStopWithError:))]
        fn stopped(&self, _: &SCStream, error: &NSError) {
            let why = match error.code() == SCStreamErrorCode::UserStopped.0 {
                true => Stopped::ByThePerson,
                false => Stopped::Because(said(error)),
            };
            (self.ivars().calls.stopped)(why);
        }
    }
);

impl Listener {
    fn new(kind: SCStreamOutputType, calls: Calls) -> Retained<Listener> {
        let listener = Listener::alloc().set_ivars(Told { kind, calls });
        // SAFETY: `init` of NSObject takes nothing and returns the object.
        unsafe { msg_send![super(listener), init] }
    }
}
