//! Holds a real key on the Windows computer of CI. In a program of its own, because tests run at the same time as others in
//! theirs, and those may type.
#![cfg(target_os = "windows")]

use openctrl_core::hold::{Cancel, Change, End, HoldKey};
use openctrl_desktop::hold::HoldWatch;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_F24, VK_RCONTROL,
};

const SOON: Duration = Duration::from_secs(5);

/// False if this computer lets nobody press keys, such as one without a desktop.
fn press(key: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> bool {
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: key,
                dwFlags: flags,
                ..KEYBDINPUT::default()
            },
        },
    };
    // SAFETY: the system only reads it, and the size is the right one.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) == 1 }
}

fn down() -> bool {
    press(VK_RCONTROL, KEYEVENTF_EXTENDEDKEY)
}

fn up() -> bool {
    press(VK_RCONTROL, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)
}

fn next(told: &Receiver<Change>) -> Change {
    told.recv_timeout(SOON)
        .expect("the watcher tells something")
}

/// Only one test, because there is only one keyboard.
#[test]
fn a_real_key_is_noticed() {
    if std::env::var_os("CI").is_none() {
        eprintln!("not done: it presses keys, so only on a computer that nobody uses");
        return;
    }
    let (send, told) = channel();
    let watch = HoldWatch::start(&[HoldKey::RightControl], move |_, change| {
        let _ = send.send(change);
    });
    let watch = watch.expect("a watcher");
    if !up() {
        eprintln!("not done: this computer lets nobody press keys");
        return;
    }

    // A tap
    assert!(down() && up());
    assert!(told.recv_timeout(Duration::from_millis(600)).is_err());

    // Held, and let go
    assert!(down());
    let start = Instant::now();
    assert_eq!(next(&told), Change::Begin);
    assert!(start.elapsed() >= Duration::from_millis(200));
    // Longer than it takes to ask the system whether the key is still down
    assert!(told.recv_timeout(Duration::from_millis(700)).is_err());
    assert!(up());
    assert_eq!(next(&told), Change::End(End::Released));

    // A shortcut, with a key that no keyboard has
    assert!(down() && press(VK_F24, KEYBD_EVENT_FLAGS(0)));
    assert!(press(VK_F24, KEYEVENTF_KEYUP));
    assert!(told.recv_timeout(Duration::from_millis(600)).is_err());
    assert!(up());

    // Another key while speaking
    assert!(down());
    assert_eq!(next(&told), Change::Begin);
    assert!(press(VK_F24, KEYBD_EVENT_FLAGS(0)) && press(VK_F24, KEYEVENTF_KEYUP));
    assert_eq!(next(&told), Change::Cancel(Cancel::OtherKey));
    assert!(up());

    // The watcher ends while somebody speaks
    assert!(down());
    assert_eq!(next(&told), Change::Begin);
    let start = Instant::now();
    assert!(watch.is_watching());
    drop(watch);
    assert!(start.elapsed() < Duration::from_secs(1), "ends at once");
    assert_eq!(next(&told), Change::End(End::Lost));
    assert!(up());
    thread::sleep(Duration::from_millis(50));
    assert!(told.try_recv().is_err(), "nobody listens any more");
}
