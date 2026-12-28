//! Listens to what changes in an app.
//!
//! Windows reports two things: changes of windows and classic controls, and, through UI Automation, changes inside of apps that
//! draw everything themselves. Both come through the same channel.

use super::quiet::Source;
use super::uia::{Element, Uia};
use std::cell::{Cell, RefCell};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::SAFEARRAY;
use windows::Win32::System::Ole::{
    SafeArrayAccessData, SafeArrayGetLBound, SafeArrayGetUBound, SafeArrayUnaccessData,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::implement;

type News = (Instant, Source);

/// The caret has moved. That is a sign that a letter has arrived, but says nothing about whether the app is done.
const CARET: Source = 0;

/// Changes that nobody has asked for yet are kept, but not without end.
const MOST_KEPT: usize = 10_000;

thread_local! {
    /// Windows gives the function below nothing to know its watch by, but always calls it on the thread that asked.
    static LISTENER: RefCell<Option<Sender<News>>> = const { RefCell::new(None) };
    /// A window or a menu is about to open, or the focus has moved.
    static COMES_UP: Cell<bool> = const { Cell::new(false) };
}

/// Ends when it is dropped. Belongs to the thread that made it, which has to [`listen`] now and then.
pub struct Watch {
    pub pid: u32,
    window: HWND,
    hooks: Vec<HWINEVENTHOOK>,
    news: Receiver<News>,
    /// Heard by somebody who only wanted to know that something changes.
    kept: RefCell<Vec<News>>,
    /// Only while the app lets itself be asked for it.
    inside: Option<(IUIAutomation, Element, Handlers)>,
}

struct Handlers {
    structure: IUIAutomationStructureChangedEventHandler,
    property: IUIAutomationPropertyChangedEventHandler,
}

/// Openings, moves, focus, menus; then what classic controls say about themselves.
const EVENTS: [(u32, u32); 3] = [
    (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MENUPOPUPEND),
    (EVENT_SYSTEM_DIALOGSTART, EVENT_SYSTEM_DIALOGEND),
    (EVENT_OBJECT_CREATE, EVENT_OBJECT_VALUECHANGE),
];

const PROPERTIES: [UIA_PROPERTY_ID; 6] = [
    UIA_NamePropertyId,
    UIA_ValueValuePropertyId,
    UIA_IsEnabledPropertyId,
    UIA_ToggleToggleStatePropertyId,
    UIA_SelectionItemIsSelectedPropertyId,
    UIA_ExpandCollapseExpandCollapseStatePropertyId,
];

impl Watch {
    pub fn new(uia: &Uia, pid: u32, window: HWND) -> Watch {
        let (send, news) = channel();
        let inside = uia.window(window).ok().and_then(|root| {
            let handlers = Handlers {
                structure: Inside(send.clone()).into(),
                property: Inside(send.clone()).into(),
            };
            // SAFETY: the handlers own what they use, and are taken off again below.
            unsafe {
                uia.raw
                    .AddStructureChangedEventHandler(
                        &root.raw,
                        TreeScope_Subtree,
                        None,
                        &handlers.structure,
                    )
                    .ok()?;
                let _ = uia.raw.AddPropertyChangedEventHandlerNativeArray(
                    &root.raw,
                    TreeScope_Subtree,
                    None,
                    &handlers.property,
                    &PROPERTIES,
                );
            }
            Some((uia.raw.clone(), root, handlers))
        });
        LISTENER.set(Some(send));
        let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
        // SAFETY: `on_event` has the right shape and uses only the thread's own channel.
        let hook = |(first, last)| unsafe {
            SetWinEventHook(first, last, None, Some(on_event), pid, 0, flags)
        };
        Watch {
            pid,
            window,
            hooks: EVENTS
                .into_iter()
                .map(hook)
                .filter(|it| !it.is_invalid())
                .collect(),
            news,
            kept: RefCell::default(),
            inside,
        }
    }

    /// Something has just changed, although nobody was listening.
    pub fn note(&self) {
        self.kept.borrow_mut().push((Instant::now(), Source::MAX));
    }

    pub fn is_for(&self, pid: u32, window: HWND) -> bool {
        self.pid == pid && self.window == window
    }

    /// Whether something has begun to open since this was asked last, or the focus has moved. An app needs some milliseconds to
    /// make a window, and until it is in front every key still seems to go to the old one.
    pub fn comes_up(&self) -> bool {
        listen(Duration::ZERO);
        COMES_UP.take();
        false
    }

    /// The changes until now, and at most one after waiting so long.
    pub fn listen(&self, wait: Duration) -> Vec<News> {
        let mut news = self.kept.take();
        let wait = if news.is_empty() {
            wait
        } else {
            Duration::ZERO
        };
        news.extend(self.hear(wait, |it| it.1 != CARET));
        news
    }

    /// Waits for the next change, also of the caret, and at most this long. Whoever listens later still gets to know of it.
    pub fn hears(&self, wait: Duration) -> bool {
        let mut news = self.hear(wait, |_| true);
        let hears = !news.is_empty();
        news.retain(|it| it.1 != CARET);
        let mut kept = self.kept.borrow_mut();
        let room = MOST_KEPT.saturating_sub(kept.len());
        kept.extend(news.into_iter().take(room));
        hears
    }

    fn hear(&self, wait: Duration, counts: impl Fn(&News) -> bool) -> Vec<News> {
        let end = Instant::now() + wait;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            // Handlers of UI Automation run on other threads and do not wake this one, so look now and then.
            listen(left.min(Duration::from_millis(15)));
            let news: Vec<_> = self.news.try_iter().filter(&counts).collect();
            if !news.is_empty() || left.is_zero() {
                return news;
            }
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        for hook in &self.hooks {
            // SAFETY: set by this thread and taken off once.
            let _ = unsafe { UnhookWinEvent(*hook) };
        }
        LISTENER.set(None);
        if let Some((raw, root, handlers)) = &self.inside {
            // SAFETY: added to the same element before.
            unsafe {
                let _ = raw.RemoveStructureChangedEventHandler(&root.raw, &handlers.structure);
                let _ = raw.RemovePropertyChangedEventHandler(&root.raw, &handlers.property);
            }
        }
    }
}

/// Lets Windows call the functions that wait on this thread, and comes back when something happened or the time is up.
pub fn listen(wait: Duration) {
    let millis = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX - 1);
    // SAFETY: waits for nothing but messages of this thread, and takes them out of its own list.
    unsafe {
        MsgWaitForMultipleObjectsEx(None, millis, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        let mut message = MSG::default();
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

unsafe extern "system" fn on_event(
    _: HWINEVENTHOOK,
    event: u32,
    window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    let is_window =
        object == OBJID_WINDOW.0 && matches!(event, EVENT_OBJECT_CREATE | EVENT_OBJECT_SHOW);
    if is_window || event == EVENT_OBJECT_FOCUS || event <= EVENT_SYSTEM_DIALOGEND {
        COMES_UP.set(true);
    }
    let is_caret = object == OBJID_CARET.0;
    let is_place = event == EVENT_OBJECT_LOCATIONCHANGE;
    // A caret comes and goes with the focus, and the pointer belongs to the person.
    if is_caret && !is_place || object == OBJID_CURSOR.0 || is_place && window.is_invalid() {
        return;
    }
    let source = match is_caret {
        true => CARET,
        false => number_of(&(window.0 as usize, object, child)),
    };
    LISTENER.with_borrow(|listener| {
        if let Some(listener) = listener {
            let _ = listener.send((Instant::now(), source));
        }
    });
}

fn number_of(what: &impl Hash) -> Source {
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    hasher.finish()
}

#[implement(
    IUIAutomationStructureChangedEventHandler,
    IUIAutomationPropertyChangedEventHandler
)]
struct Inside(Sender<News>);

impl IUIAutomationStructureChangedEventHandler_Impl for Inside_Impl {
    fn HandleStructureChangedEvent(
        &self,
        _: windows::core::Ref<IUIAutomationElement>,
        _: StructureChangeType,
        id: *const SAFEARRAY,
    ) -> windows::core::Result<()> {
        // SAFETY: the system passes a list that lives during this call.
        let _ = self
            .0
            .send((Instant::now(), number_of(&unsafe { numbers(id) })));
        Ok(())
    }
}

impl IUIAutomationPropertyChangedEventHandler_Impl for Inside_Impl {
    fn HandlePropertyChangedEvent(
        &self,
        sender: windows::core::Ref<IUIAutomationElement>,
        property: UIA_PROPERTY_ID,
        _: &VARIANT,
    ) -> windows::core::Result<()> {
        // SAFETY: only asks for a list, which is given back below by its owner.
        let id = sender
            .as_ref()
            .and_then(|it| unsafe { it.GetRuntimeId() }.ok());
        // SAFETY: the list belongs to this call.
        let numbers = id.map(|it| unsafe {
            let numbers = numbers(it);
            let _ = windows::Win32::System::Ole::SafeArrayDestroy(it);
            numbers
        });
        let source = number_of(&(numbers.unwrap_or_default(), property.0));
        let _ = self.0.send((Instant::now(), source));
        Ok(())
    }
}

/// # Safety
/// `list` is nothing or a valid list of whole numbers.
unsafe fn numbers(list: *const SAFEARRAY) -> Vec<i32> {
    if list.is_null() {
        return Vec::new();
    }
    let mut place = std::ptr::null_mut();
    // SAFETY: as promised by the caller. The numbers are copied before the list is let go.
    unsafe {
        let (Ok(first), Ok(last)) = (SafeArrayGetLBound(list, 1), SafeArrayGetUBound(list, 1))
        else {
            return Vec::new();
        };
        let count = usize::try_from(last - first + 1).unwrap_or(0).min(64);
        if SafeArrayAccessData(list, &mut place).is_err() || place.is_null() {
            return Vec::new();
        }
        let numbers = std::slice::from_raw_parts(place.cast::<i32>(), count).to_vec();
        let _ = SafeArrayUnaccessData(list);
        numbers
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listening_never_takes_longer_than_the_limit() {
        let start = Instant::now();
        listen(Duration::from_millis(50));
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
