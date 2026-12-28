//! A small window with standard controls. The tests in `on_screen` start it as a process of its own, because that is what an
//! app is. It writes a line for everything that happens to it, and ends by itself.

use super::system::count_in_pixels;
use std::cell::Cell;
use std::env;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_BTNFACE, CreateFontIndirectW, HBRUSH, HFONT};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

/// Says that the window is wanted, and what is special about it. Without it, a run of all tests opens no window.
const WANTED: &str = "OPENCTRL_TEST_WINDOW";
/// If a test forgets it.
const LONGEST_LIFE: u32 = 60_000;

pub const TITLE: &str = "openctrl test controls";
/// Every line of its own begins like this, because the test program writes others.
pub const EVENT: &str = "event ";

/// The same program once more, as the window.
pub fn program(special: &str) -> Command {
    let mut program = Command::new(env::current_exe().unwrap());
    program
        .args([
            "--ignored",
            "--exact",
            "windows::test_window::the_window_that_other_tests_use",
        ])
        .args(["--nocapture", "--test-threads", "1"])
        .env(WANTED, special)
        .stdout(Stdio::piped());
    program
}

const NAME: usize = 101;
const SECRET: usize = 102;
const MESSAGE: usize = 103;
const LOUD: usize = 104;
const SEND: usize = 105;
const OFF: usize = 106;
const ASK: usize = 107;
const HANG: usize = 108;
const REMOVE: usize = 109;
const LATER: usize = 110;
const STEAL: usize = 111;
const LINES: usize = 112;
const COLOR: usize = 113;
const STATUS: usize = 114;
const CLOCK: usize = 115;
const LABEL: usize = 116;
const PIN: usize = 117;
const SAVE: usize = 201;
const SAVE_AS: usize = 202;
const BIN: usize = 203;
const FORGET: usize = 204;
const OTHER: usize = 301;

/// The numbers of the clocks.
const END: usize = 1;
const READY: usize = 2;
const TICK: usize = 3;
const COME: usize = 4;

const FIELD: i32 = ES_AUTOHSCROLL | (WS_BORDER.0 | WS_TABSTOP.0) as i32;
const BUTTON: i32 = WS_TABSTOP.0 as i32;
const TEXT: i32 = ES_MULTILINE
    | ES_AUTOVSCROLL
    | ES_WANTRETURN
    | (WS_BORDER.0 | WS_TABSTOP.0 | WS_VSCROLL.0) as i32;
const LIST: i32 = LBS_NOTIFY | (WS_BORDER.0 | WS_TABSTOP.0 | WS_VSCROLL.0) as i32;

/// Number, class, text, style, and the place in the window. A label stands before the field that it names.
type Drawn = (usize, PCWSTR, PCWSTR, i32, [i32; 4]);
const CONTROLS: [Drawn; 23] = [
    (LABEL, w!("STATIC"), w!("Name"), 0, [10, 10, 90, 20]),
    (NAME, w!("EDIT"), w!(""), FIELD, [110, 8, 200, 24]),
    (LABEL, w!("STATIC"), w!("Secret word"), 0, [10, 44, 90, 20]),
    (
        SECRET,
        w!("EDIT"),
        w!("sesame"),
        FIELD | ES_PASSWORD,
        [110, 42, 200, 24],
    ),
    (LABEL, w!("STATIC"), w!("Message"), 0, [10, 78, 90, 20]),
    (MESSAGE, w!("EDIT"), w!(""), TEXT, [110, 76, 200, 90]),
    (
        LOUD,
        w!("BUTTON"),
        w!("Loud"),
        BUTTON | BS_AUTOCHECKBOX,
        [110, 176, 100, 24],
    ),
    (
        SEND,
        w!("BUTTON"),
        w!("Send"),
        BUTTON | BS_DEFPUSHBUTTON,
        [330, 8, 120, 26],
    ),
    (
        OFF,
        w!("BUTTON"),
        w!("Switched off"),
        BUTTON | WS_DISABLED.0 as i32,
        [330, 40, 120, 26],
    ),
    (ASK, w!("BUTTON"), w!("Ask"), BUTTON, [330, 72, 120, 26]),
    (HANG, w!("BUTTON"), w!("Hang"), BUTTON, [330, 104, 120, 26]),
    (
        REMOVE,
        w!("BUTTON"),
        w!("Remove first"),
        BUTTON,
        [330, 136, 120, 26],
    ),
    (
        LATER,
        w!("BUTTON"),
        w!("Later"),
        BUTTON,
        [330, 168, 120, 26],
    ),
    (
        STEAL,
        w!("BUTTON"),
        w!("Steal the focus"),
        BUTTON,
        [330, 200, 120, 26],
    ),
    (LABEL, w!("STATIC"), w!("Lines"), 0, [470, 10, 90, 20]),
    (LINES, w!("LISTBOX"), w!(""), LIST, [470, 34, 160, 170]),
    (LABEL, w!("STATIC"), w!("Color"), 0, [10, 212, 90, 20]),
    (
        COLOR,
        w!("COMBOBOX"),
        w!(""),
        BUTTON | CBS_DROPDOWNLIST,
        [110, 208, 200, 200],
    ),
    (STATUS, w!("STATIC"), w!("Waiting"), 0, [10, 250, 90, 20]),
    (CLOCK, w!("STATIC"), w!("0:00.00"), 0, [110, 250, 90, 20]),
    (LABEL, w!("STATIC"), w!("Here"), 0, [330, 250, 90, 20]),
    (LABEL, w!("STATIC"), w!("PIN"), 0, [10, 282, 90, 20]),
    (PIN, w!("EDIT"), w!("4711"), FIELD, [110, 280, 200, 24]),
];

#[derive(Clone, Copy, Default)]
struct Window {
    main: HWND,
    since: Option<Instant>,
}

thread_local! {
    static WINDOW: Cell<Window> = Cell::default();
}

#[test]
#[ignore = "started by the tests in on_screen, in a process of its own"]
fn the_window_that_other_tests_use() {
    if let Ok(special) = env::var(WANTED) {
        run(special == "ticking");
    }
}

fn say(event: &str, control: &str) {
    println!("{EVENT}{event} {control}");
}

fn run(ticking: bool) {
    count_in_pixels();
    let class = w!("openctrl-test-window");
    // SAFETY: an ordinary window with its own list of messages. All of it belongs to this thread.
    unsafe {
        let about = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as *mut _),
            ..WNDCLASSW::default()
        };
        assert_ne!(RegisterClassW(&about), 0);
        let main = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(TITLE),
            WS_OVERLAPPEDWINDOW,
            60,
            60,
            680,
            360,
            None,
            Some(menus()),
            None,
            None,
        )
        .unwrap();
        let since = Some(Instant::now());
        WINDOW.set(Window { main, since });
        let font = usual_font();
        for drawn in &CONTROLS {
            draw(main, drawn, font);
        }
        for number in 1..=40 {
            add(main, LINES, LB_ADDSTRING, &format!("Line {number}"));
        }
        for color in ["Red", "Green", "Blue"] {
            add(main, COLOR, CB_ADDSTRING, color);
        }
        SendMessageW(part(main, COLOR), CB_SETCURSEL, None, None);
        SetTimer(Some(main), END, LONGEST_LIFE, None);
        if ticking {
            SetTimer(Some(main), TICK, 50, None);
        }
        let keys = CreateAcceleratorTableW(&[ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: u16::from(b'S'),
            cmd: SAVE as u16,
        }])
        .unwrap();
        let _ = ShowWindow(main, SW_SHOW);
        let _ = SetFocus(Some(part(main, NAME)));
        say("ready", &(main.0 as usize).to_string());
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            if TranslateAcceleratorW(main, keys, &message) == 0
                && !IsDialogMessageW(main, &message).as_bool()
            {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

unsafe fn menus() -> HMENU {
    // SAFETY: the menus go to the window that is made with the first one.
    unsafe {
        let (bar, file, edit) = (
            CreateMenu().unwrap(),
            CreatePopupMenu().unwrap(),
            CreatePopupMenu().unwrap(),
        );
        let item = |menu, number: usize, text| AppendMenuW(menu, MF_STRING, number, text).unwrap();
        item(file, SAVE, w!("&Save\tCtrl+S"));
        item(file, SAVE_AS, w!("Save &As..."));
        item(edit, BIN, w!("Move to &Bin\tCtrl+Del"));
        AppendMenuW(bar, MF_POPUP, file.0 as usize, w!("&File")).unwrap();
        AppendMenuW(bar, MF_POPUP, edit.0 as usize, w!("&Edit")).unwrap();
        bar
    }
}

/// The one that apps of today use.
unsafe fn usual_font() -> HFONT {
    let size = size_of::<NONCLIENTMETRICSW>() as u32;
    let mut metrics = NONCLIENTMETRICSW {
        cbSize: size,
        ..NONCLIENTMETRICSW::default()
    };
    let (what, into) = (SPI_GETNONCLIENTMETRICS, (&raw mut metrics).cast());
    // SAFETY: `metrics` is large enough and lives until the call is back. The font is used until the process ends.
    unsafe {
        SystemParametersInfoW(what, size, Some(into), Default::default()).unwrap();
        CreateFontIndirectW(&metrics.lfMessageFont)
    }
}

unsafe fn draw(
    window: HWND,
    (number, class, text, style, [x, y, width, height]): &Drawn,
    font: HFONT,
) {
    let style = WS_CHILD | WS_VISIBLE | WINDOW_STYLE(*style as u32);
    // SAFETY: the texts are constants, and the window belongs to this thread.
    unsafe {
        let (menu, edge) = (Some(HMENU(*number as *mut _)), WINDOW_EX_STYLE(0));
        let part = CreateWindowExW(
            edge,
            *class,
            *text,
            style,
            *x,
            *y,
            *width,
            *height,
            Some(window),
            menu,
            None,
            None,
        );
        let font = WPARAM(font.0 as usize);
        SendMessageW(part.unwrap(), WM_SETFONT, Some(font), None);
    }
}

unsafe fn part(window: HWND, number: usize) -> HWND {
    // SAFETY: only looks it up.
    unsafe { GetDlgItem(Some(window), number as i32) }.unwrap()
}

unsafe fn add(window: HWND, number: usize, message: u32, text: &str) {
    let text = HSTRING::from(text);
    // SAFETY: the list copies the text during the call.
    unsafe {
        SendMessageW(
            part(window, number),
            message,
            None,
            Some(LPARAM(text.as_ptr() as isize)),
        );
    }
}

/// How a person calls it.
fn name(number: usize) -> &'static str {
    match number {
        SECRET => "Secret word",
        MESSAGE => "Message",
        NAME => "Name",
        LOUD => "Loud",
        SEND => "Send",
        ASK => "Ask",
        HANG => "Hang",
        REMOVE => "Remove first",
        LATER => "Later",
        STEAL => "Steal the focus",
        LINES => "Lines",
        COLOR => "Color",
        SAVE => "Save",
        SAVE_AS => "Save As",
        BIN => "Move to Bin",
        OTHER => "Other",
        _ => "something else",
    }
}

unsafe extern "system" fn on_message(
    window: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    let main = WINDOW.get().main;
    // SAFETY: every call is about windows of this thread.
    unsafe {
        match message {
            WM_COMMAND => on_command(main, first.0 & 0xffff, (first.0 >> 16 & 0xffff) as u32),
            WM_TIMER => on_time(main, first.0),
            DM_GETDEFID => return LRESULT((DC_HASDEFID as isize) << 16 | SEND as isize),
            WM_LBUTTONDOWN => say("down", "window"),
            WM_LBUTTONUP => say("up", "window"),
            WM_CONTEXTMENU => {
                let at = POINT {
                    x: i32::from(second.0 as i16),
                    y: i32::from((second.0 >> 16) as i16),
                };
                let menu = CreatePopupMenu().unwrap();
                AppendMenuW(menu, MF_STRING, FORGET, w!("Forget it")).unwrap();
                if TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, None, window, None).0 as usize
                    == FORGET
                {
                    say("chosen", "Forget it");
                }
            }
            WM_DESTROY if window == main => {
                say("closed", "window");
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(window, message, first, second),
        }
    }
    LRESULT(0)
}

unsafe fn on_command(main: HWND, number: usize, what: u32) {
    match (number, what) {
        (NAME | SECRET | MESSAGE | OTHER, EN_CHANGE) => say("changed", name(number)),
        (LINES, LBN_DBLCLK) => say("double_clicked", name(number)),
        (SAVE | SAVE_AS | BIN, _) => say("chosen", name(number)),
        (LOUD..=STEAL, BN_CLICKED) => {
            say("pressed", name(number));
            // SAFETY: every call is about windows of this thread.
            unsafe { pressed(main, number) };
        }
        _ => {}
    }
}

unsafe fn pressed(main: HWND, number: usize) {
    // SAFETY: every call is about windows of this thread.
    unsafe {
        match number {
            ASK => {
                let question = w!("Delete 3 files?\nThis cannot be undone.");
                let answer = MessageBoxW(Some(main), question, w!("Question"), MB_OKCANCEL);
                say("answered", if answer == IDOK { "OK" } else { "Cancel" });
            }
            HANG => thread::sleep(Duration::from_millis(1500)),
            REMOVE => {
                SendMessageW(part(main, LINES), LB_DELETESTRING, None, None);
            }
            LATER => {
                SetTimer(Some(main), READY, 500, None);
            }
            STEAL => {
                SetTimer(Some(main), COME, 500, None);
            }
            _ => {}
        }
    }
}

unsafe fn on_time(main: HWND, clock: usize) {
    // SAFETY: every call is about windows of this thread.
    unsafe {
        match clock {
            END => std::process::exit(3),
            READY => {
                let _ = KillTimer(Some(main), READY);
                let _ = SetWindowTextW(part(main, STATUS), w!("Ready"));
            }
            TICK => {
                // Like a stopwatch. A number that only counts could just as well be an amount, and has to end an approval.
                let time = WINDOW.get().since.map_or(Duration::ZERO, |it| it.elapsed());
                let (seconds, parts) = (time.as_secs(), time.subsec_millis() / 10);
                let shown = format!("{}:{:02}.{parts:02}", seconds / 60, seconds % 60);
                let _ = SetWindowTextW(part(main, CLOCK), &HSTRING::from(shown));
            }
            COME => {
                let _ = KillTimer(Some(main), COME);
                let (class, style) = (w!("openctrl-test-window"), WS_OVERLAPPEDWINDOW | WS_VISIBLE);
                let edge = WINDOW_EX_STYLE(0);
                let other = CreateWindowExW(
                    edge,
                    class,
                    w!("Another window"),
                    style,
                    200,
                    200,
                    300,
                    160,
                    None,
                    None,
                    None,
                    None,
                )
                .unwrap();
                draw(
                    other,
                    &(OTHER, w!("EDIT"), w!(""), FIELD, [10, 10, 200, 24]),
                    usual_font(),
                );
                let _ = SetForegroundWindow(other);
                let _ = SetFocus(Some(part(other, OTHER)));
                say("stolen", "Other");
            }
            _ => {}
        }
    }
}
