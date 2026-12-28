//! The shortcut that opens the bar from any app.

use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, unbounded};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use openctrl_core::hold::HoldKey;
use openctrl_core::settings::Keys;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShortcutError {
    /// With the reason that the system gave, for the log.
    Refused(String),
}

const MAC: bool = cfg!(target_os = "macos");

/// In the order in which a person can choose them.
pub const CHOICES: [Keys; 4] = [
    Keys::AltSpace,
    Keys::ControlAltSpace,
    Keys::ShiftAltSpace,
    Keys::MainShiftSpace,
];

/// For a sentence.
pub fn name(keys: Keys) -> &'static str {
    match keys {
        Keys::AltSpace if MAC => "Option + Space",
        Keys::ControlAltSpace if MAC => "Control + Option + Space",
        Keys::ShiftAltSpace if MAC => "Shift + Option + Space",
        Keys::MainShiftSpace if MAC => "Shift + Command + Space",
        Keys::AltSpace => "Alt + Space",
        Keys::ControlAltSpace => "Ctrl + Alt + Space",
        Keys::ShiftAltSpace => "Alt + Shift + Space",
        Keys::MainShiftSpace => "Ctrl + Shift + Space",
    }
}

/// For a button. A Mac has a sign for each of these keys.
pub fn short_name(keys: Keys) -> &'static str {
    match keys {
        Keys::AltSpace if MAC => "⌥ Space",
        Keys::ControlAltSpace if MAC => "⌃⌥ Space",
        Keys::ShiftAltSpace if MAC => "⌥⇧ Space",
        Keys::MainShiftSpace if MAC => "⇧⌘ Space",
        keys => name(keys),
    }
}

/// A key that is held to speak.
pub fn hold_name(key: HoldKey) -> &'static str {
    match key {
        HoldKey::RightCommand if MAC => "Right Command",
        HoldKey::RightAlt if MAC => "Right Option",
        HoldKey::RightControl if MAC => "Right Control",
        HoldKey::RightCommand => "Right Windows key",
        HoldKey::RightAlt => "Right Alt",
        HoldKey::RightControl => "Right Ctrl",
        HoldKey::Shortcut(keys) => name(keys),
    }
}

/// What the settings need of the system. Tests bring their own.
pub trait Shortcuts {
    /// From now on these keys open the bar. If the system refuses them, the ones from before still do.
    fn choose(&mut self, keys: Keys) -> Result<(), ShortcutError>;

    /// Another openctrl can have them.
    fn let_go(&mut self);
}

/// The shortcut works as long as this value lives.
pub struct Shortcut {
    manager: Result<GlobalHotKeyManager, String>,
    now: Option<HotKey>,
}

/// Every time the person presses it.
pub struct Presses(UnboundedReceiver<()>);

impl Presses {
    pub async fn next(&mut self) -> Option<()> {
        self.0.next().await
    }
}

impl Shortcut {
    /// Call it once, on the main thread.
    pub fn new() -> (Shortcut, Presses) {
        let (send, presses) = unbounded();
        GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                let _ = send.unbounded_send(()); // fails only while the app quits
            }
        }));
        let manager = GlobalHotKeyManager::new().map_err(|error| error.to_string());
        (Shortcut { manager, now: None }, Presses(presses))
    }
}

impl Shortcuts for Shortcut {
    fn let_go(&mut self) {
        if let (Ok(manager), Some(now)) = (&self.manager, self.now.take()) {
            let _ = manager.unregister(now); // they are free when this process ends, at the latest
        }
    }

    fn choose(&mut self, keys: Keys) -> Result<(), ShortcutError> {
        let manager = self.manager.as_ref();
        let manager = manager.map_err(|error| ShortcutError::Refused(error.clone()))?;
        let wanted = hot_key(keys);
        if self.now == Some(wanted) {
            return Ok(());
        }
        let refused = |error: global_hotkey::Error| ShortcutError::Refused(error.to_string());
        manager.register(wanted).map_err(refused)?;
        if let Some(before) = self.now.replace(wanted) {
            manager.unregister(before).map_err(refused)?;
        }
        Ok(())
    }
}

fn hot_key(keys: Keys) -> HotKey {
    let main = if MAC {
        Modifiers::META
    } else {
        Modifiers::CONTROL
    };
    let modifiers = match keys {
        Keys::AltSpace => Modifiers::ALT,
        Keys::ControlAltSpace => Modifiers::CONTROL | Modifiers::ALT,
        Keys::ShiftAltSpace => Modifiers::SHIFT | Modifiers::ALT,
        Keys::MainShiftSpace => main | Modifiers::SHIFT,
    };
    HotKey::new(Some(modifiers), Code::Space)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_choice_has_its_own_name_and_keys() {
        assert_eq!(CHOICES[0], Keys::default());
        let names: HashSet<_> = CHOICES.map(name).into();
        let short: HashSet<_> = CHOICES.map(short_name).into();
        let keys: HashSet<_> = CHOICES.map(|keys| hot_key(keys).id()).into();
        assert_eq!((names.len(), short.len(), keys.len()), (4, 4, 4));
    }
}
