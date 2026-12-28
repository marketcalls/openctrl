//! The shortcut that opens the bar from any app.

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    /// With the reason that the system gave, for the log.
    Refused(String),
}

pub const NAME: &str = if cfg!(target_os = "macos") {
    "Option + Space"
} else {
    "Alt + Space"
};

/// The shortcut works as long as this value lives.
pub struct Shortcut {
    presses: UnboundedReceiver<()>,
    _manager: GlobalHotKeyManager,
}

impl Shortcut {
    /// Call it once, on the main thread.
    pub fn register() -> Result<Shortcut, ShortcutError> {
        let refused = |error: global_hotkey::Error| ShortcutError::Refused(error.to_string());
        let manager = GlobalHotKeyManager::new().map_err(refused)?;
        let (send, presses) = unbounded();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let _ = send.unbounded_send(()); // fails only while the app quits
            }
        }));
        manager
            .register(HotKey::new(Some(Modifiers::ALT), Code::Space))
            .map_err(refused)?;
        Ok(Shortcut {
            presses,
            _manager: manager,
        })
    }

    /// A method and not the field, so that whoever waits for a press also keeps the shortcut.
    pub async fn pressed(&mut self) -> Option<()> {
        self.presses.next().await
    }
}
