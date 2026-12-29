//! openctrl's own bar lies over what has to be clicked.

use super::super::points::Area;
use super::*;
use std::path::Path;
use std::thread::JoinHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GWL_EXSTYLE, GetMessageW, GetWindowLongPtrW, HWND_TOPMOST,
    MSG, PostThreadMessageW, RegisterClassW, SWP_NOACTIVATE, SetWindowPos, WINDOW_EX_STYLE,
    WM_QUIT, WNDCLASSW,
};

/// A window of this process that lies over everything, as the bar does. It has its own thread, because Windows tells it about
/// every change, and waits until it has heard that.
struct Bar {
    handle: usize,
    /// The number of its thread.
    number: u32,
    thread: Option<JoinHandle<()>>,
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    // SAFETY: Windows gets exactly what came in.
    unsafe { DefWindowProcW(window, message, first, second) }
}

impl Bar {
    fn over(area: Area) -> Bar {
        Bar::new(area, WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW)
    }

    fn new(area: Area, kind: WINDOW_EX_STYLE) -> Bar {
        let (send, made) = channel();
        let thread = thread::spawn(move || {
            system::count_in_pixels();
            let class = w!("openctrl-test-bar");
            let about = WNDCLASSW {
                lpfnWndProc: Some(on_message),
                lpszClassName: class,
                ..WNDCLASSW::default()
            };
            // SAFETY: all of it belongs to this thread. The class may be there from another test.
            unsafe {
                RegisterClassW(&about);
                let bar = CreateWindowExW(
                    kind,
                    class,
                    w!("Bar"),
                    WS_POPUP | WS_VISIBLE,
                    area.left,
                    area.top,
                    area.width(),
                    area.height(),
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                send.send((bar.0 as usize, GetCurrentThreadId())).unwrap();
                let mut message = MSG::default();
                while GetMessageW(&mut message, None, 0, 0).0 > 0 {
                    DispatchMessageW(&message);
                }
                DestroyWindow(bar).unwrap();
            }
        });
        let (handle, number) = made.recv_timeout(PATIENCE).unwrap();
        Bar {
            handle,
            number,
            thread: Some(thread),
        }
    }

    fn window(&self) -> HWND {
        HWND(self.handle as *mut _)
    }

    fn kind(&self) -> isize {
        // SAFETY: only reads a state.
        unsafe { GetWindowLongPtrW(self.window(), GWL_EXSTYLE) }
    }
}

impl Drop for Bar {
    fn drop(&mut self) {
        // SAFETY: the thread has its list of messages, because it has made a window.
        let _ = unsafe { PostThreadMessageW(self.number, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let _ = self.thread.take().map(JoinHandle::join);
    }
}

/// The pixels around the middle of this control.
fn around(bench: &Bench, control: &Control) -> Area {
    let place = control.place;
    let (x, y) = system::scale(bench.handle)
        .pixel(place.x + place.width / 2.0, place.y + place.height / 2.0);
    Area {
        left: x - 60,
        top: y - 30,
        right: x + 60,
        bottom: y + 30,
    }
}

#[test]
#[ignore = "needs a screen"]
fn the_bar_does_not_stand_in_the_way_of_the_mouse() {
    let mut bench = Bench::new();
    let look = bench.windows.look(true).unwrap();
    let line = control(&look, Role::Row, "Line 3");
    let send = control(&look, Role::Button, "Send");
    let (x, y) = (
        send.place.x + send.place.width / 2.0,
        send.place.y + send.place.height / 2.0,
    );
    let how = Click::Once;
    let mut wrong = Vec::new();
    for (covered, action, event) in [
        (send, Action::ClickAt { x, y, how }, "pressed Send"),
        (line, Action::DoubleClick(line.id), "double_clicked Lines"),
    ] {
        let area = around(&bench, covered);
        let bar = Bar::over(area);
        let before = bar.kind();
        assert_eq!(system::at(area.middle()), Some(bar.window()), "not covered");
        let result = bench.run(&look, action.clone());
        let lines = bench.rest();
        if result != Ok(None) || !lines.iter().any(|it| it == event) {
            wrong.push(format!("{action:?}: {result:?} {lines:?}"));
        }
        // Stop can be pressed again.
        if bar.kind() != before || system::at(area.middle()) != Some(bar.window()) {
            wrong.push(format!("{action:?}: the bar is not what it was"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The person has just asked with the bar, so that has the keyboard. The question is what they see in front.
#[test]
#[ignore = "needs a screen"]
fn a_question_is_read_and_not_the_window_behind_it_while_the_bar_has_the_keyboard() {
    let mut bench = Bench::new();
    assert_eq!(bench.press(Role::Button, "Ask"), Ok(None));
    bench.expect("pressed Ask");
    bench.windows.settle(LONG);
    let area = Area {
        left: 0,
        top: 0,
        right: 200,
        bottom: 40,
    };
    let bar = Bar::new(area, WS_EX_TOPMOST | WS_EX_TOOLWINDOW);
    assert_eq!(bring(bar.window(), &Signal::default()), Ok(()));
    // Not limited to one process, because the bar is not the app.
    let mut windows = Windows::new(Path::new(""));
    let look = windows.look(false).unwrap();
    let shown = look.window.as_ref().unwrap();
    assert_eq!(look.front.pid, bench.app.id());
    assert!(shown.dialog, "{shown:?}");
    assert_eq!(shown.title, "Question");
    assert_eq!(system::front_window(), Some(bar.window()));
    // Bringing the window behind it shows the question too, as Windows itself does.
    assert_eq!(bring(bench.handle, &Signal::default()), Ok(()));
    assert_ne!(system::front_window(), Some(bench.handle));
    assert_eq!(bench.press(Role::Button, "Cancel"), Ok(None));
    bench.expect("answered Cancel");
}

/// The bar of openctrl covers nothing, because it says itself which numbers there are.
#[test]
#[ignore = "needs a screen"]
fn what_another_window_covers_is_out_of_sight() {
    let other = Bench::new();
    let mut bench = Bench::new();
    let look = bench.look();
    let line = control(&look, Role::Row, "Line 3");
    let (line, area) = (line.id, around(&bench, line));
    let all: Vec<_> = look.controls.iter().map(|it| it.id).collect();
    let bar = Bar::over(area);
    let before = bar.kind();
    assert!(!bench.windows.out_of_sight(&look, &all).contains(&line));
    assert_eq!(bar.kind(), before);
    // SAFETY: only moves a window of the test.
    unsafe {
        let (width, height) = (area.width() + 400, area.height());
        let flags = SWP_NOACTIVATE;
        let top = Some(HWND_TOPMOST);
        let left = area.left - 200;
        SetWindowPos(other.handle, top, left, area.top, width, height, flags).unwrap();
    }
    assert!(bench.windows.out_of_sight(&look, &all).contains(&line));
    let send = control(&look, Role::Button, "Send").id;
    assert!(!bench.windows.out_of_sight(&look, &all).contains(&send));
}

/// What covers it would get the click.
#[test]
#[ignore = "needs a screen"]
fn a_window_of_another_app_still_stands_in_the_way() {
    let other = Bench::new();
    let mut bench = Bench::new();
    let look = bench.look();
    let line = control(&look, Role::Row, "Line 3");
    let area = around(&bench, line);
    // SAFETY: only moves a window of the test.
    unsafe {
        let (width, height) = (area.width(), area.height());
        let flags = SWP_NOACTIVATE;
        let top = Some(HWND_TOPMOST);
        SetWindowPos(other.handle, top, area.left, area.top, width, height, flags).unwrap();
    }
    let bar = Bar::over(area);
    let before = bar.kind();
    assert_eq!(system::front_window(), Some(bench.handle));
    let covered = Trouble::Failed("Something else covers it.".into());
    let result = bench.run(&look, Action::DoubleClick(line.id));
    assert_eq!(result, Err(covered));
    assert_eq!(bar.kind(), before, "also after an error");
    let lines = [bench.rest(), other.rest()].concat();
    let is_mouse = |it: &String| it.starts_with("down") || it.starts_with("double");
    assert!(!lines.iter().any(is_mouse), "{lines:?}");
}
