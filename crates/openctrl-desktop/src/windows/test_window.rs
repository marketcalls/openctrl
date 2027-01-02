//! A small window with standard controls. The tests in `on_screen` start it as a process of its own, because that is what an
//! app is. It writes a line for everything that happens to it, and ends by itself.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::system::count_in_pixels;
use std::cell::Cell;
use std::env;
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    COLOR_BTNFACE, ClientToScreen, CreateFontIndirectW, HBRUSH, HFONT,
};
use windows::Win32::UI::Controls::EM_SETSEL;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

mod drawn;
pub mod page;
mod question;
mod sheet;
mod website;

/// Says that the window is wanted, and what is special about it. Without it, a run of all tests opens no window.
const WANTED: &str = "OPENCTRL_TEST_WINDOW";
/// If a test forgets it.
const LONGEST_LIFE: u32 = 60_000;

pub const TITLE: &str = "openctrl test controls";
/// What an app is called that is made of a website.
pub const WEBSITE: &str = "openctrl test mail";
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
const TRAP: usize = 118;
const YES: usize = 120;
const SAVE: usize = 201;
const SAVE_AS: usize = 202;
const BIN: usize = 203;
const FORGET: usize = 204;
const OTHER: usize = 301;

/// The numbers of the clocks.
const END: usize = 1;
const READY: usize = 2;
const TICK: usize = 3;
const COVER: usize = 4;

/// The message for "come to the front". Unlike a clock, it does not have to wait until the app has nothing else to do.
const COME: u32 = WM_APP + 1;
/// Where a click on "Here" goes.
const HERE: [i32; 4] = [330, 250, 90, 20];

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
    (LABEL, w!("STATIC"), w!("Here"), 0, HERE),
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

/// What is special about this window, in the words of a test.
#[derive(Clone, Copy, Default)]
struct Special {
    /// A clock runs in it.
    ticking: bool,
    /// It counts the letters that are still on their way, so that it never looks the same twice.
    counting: bool,
    /// It needs 20 ms for each letter.
    slow: bool,
    /// Says nothing about letters, because that takes longer than the letters themselves.
    silent: bool,
    /// Has a field that it draws itself.
    drawn: bool,
    /// Such a field that says nothing about what is in it.
    blind: bool,
    /// Such a field that shows the letters some time after the app has got them.
    late: bool,
    /// Such a field that at least shows a caret.
    caret: bool,
    /// Below everything else is a large empty area that tells what the mouse does there.
    sheet: bool,
    /// It shows a web page, like a browser.
    page: bool,
    /// The window says that it is an app that a browser made out of a website.
    website: bool,
    /// Its fields select all of their text when they get the focus.
    eager: bool,
    /// Its fields lose their old text when somebody types.
    forgets: bool,
    /// Nothing closes it.
    stays: bool,
    /// Its button "Hang" keeps it from answering for longer than any test waits.
    hangs: bool,
    /// It asks before it closes, with a window of its own.
    asks_first: bool,
    /// The same inside its window.
    asks_inside: bool,
    /// Its list selects its first line when it gets the focus.
    chooses: bool,
    /// The same, but only once it has nothing else to do.
    chooses_later: bool,
    /// Another button covers "Here" a moment after a click on it, but within the time for a double click.
    covers: bool,
    /// A button lies in the middle of "Here", as a part of it.
    holds: bool,
    /// The letter at which another window of this app comes to the front.
    steals_at: Option<usize>,
    /// The letter at which the app asks a question.
    asks_at: Option<usize>,
}

impl Special {
    fn read(words: &str) -> Special {
        let has = |word: &str| words.split(' ').any(|it| it == word);
        let number = |name: &str| {
            let number = words.split(' ').find_map(|it| it.strip_prefix(name));
            number.map(|it| it.parse().unwrap())
        };
        Special {
            ticking: has("ticking") || has("counting"),
            counting: has("counting"),
            slow: has("slow"),
            silent: has("silent"),
            drawn: has("drawn") || has("blind") || has("late"),
            blind: has("blind"),
            late: has("late"),
            caret: has("caret"),
            sheet: has("sheet"),
            page: has("page"),
            website: has("website"),
            eager: has("eager"),
            forgets: has("forgets"),
            stays: has("stays"),
            hangs: has("hangs"),
            asks_first: has("asks_first"),
            asks_inside: has("asks_inside"),
            chooses: has("chooses"),
            chooses_later: has("chooses_later"),
            covers: has("covers"),
            holds: has("holds"),
            steals_at: number("steals_at="),
            asks_at: number("asks_at="),
        }
    }

    fn of_this_window() -> Special {
        static SPECIAL: OnceLock<Special> = OnceLock::new();
        *SPECIAL.get_or_init(|| Special::read(&env::var(WANTED).unwrap_or_default()))
    }
}

#[test]
#[ignore = "started by the tests in on_screen, in a process of its own"]
fn the_window_that_other_tests_use() {
    if env::var(WANTED).is_ok() {
        run(Special::of_this_window());
    }
}

fn say(event: &str, control: &str) {
    println!("{EVENT}{event} {control}");
}

/// The time that all processes of this computer share.
pub fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

/// Before a letter gets into a field.
fn think() {
    if Special::of_this_window().slow {
        thread::sleep(Duration::from_millis(20));
    }
}

/// A letter is in this field now.
fn took(number: usize) {
    static LETTERS: AtomicUsize = AtomicUsize::new(0);
    let special = Special::of_this_window();
    if !special.silent {
        let when = now().as_nanos().to_string();
        say("letter", &format!("{when} {}", name(number)));
    }
    let count = Some(LETTERS.fetch_add(1, Ordering::SeqCst) + 1);
    if special.steals_at == count {
        come();
    }
    if special.asks_at == count {
        ask(MB_YESNO);
    }
}

fn run(special: Special) {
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
            if special.sheet { 700 } else { 360 },
            None,
            Some(menus()),
            None,
            None,
        )
        .unwrap();
        if special.website {
            website::note_on(main);
        }
        let since = Some(Instant::now());
        WINDOW.set(Window { main, since });
        let font = usual_font();
        // Windows calls a classic field with several lines a document. A browser has none beside its page.
        let shown = CONTROLS
            .iter()
            .filter(|it| !special.page || it.0 != MESSAGE);
        for drawn in shown {
            draw(main, drawn, font);
        }
        if special.holds {
            let here = FindWindowExW(Some(main), None, w!("STATIC"), w!("Here")).unwrap();
            draw(
                here,
                &(TRAP, w!("BUTTON"), w!("Trap"), BUTTON, [35, 0, 20, 20]),
                font,
            );
        }
        if special.drawn {
            drawn::register(special);
            let place = [470, 215, 160, 50];
            draw(
                main,
                &(drawn::DRAWN, drawn::CLASS, w!(""), BUTTON, place),
                font,
            );
        }
        if special.sheet {
            sheet::register();
            let place = [10, 330, 600, 280];
            draw(main, &(0, sheet::CLASS, w!(""), 0, place), font);
        }
        if special.page {
            page::register();
            let place = [330, 276, 300, 28];
            draw(main, &(0, page::CLASS, w!(""), 0, place), font);
        }
        for number in 1..=40 {
            add(main, LINES, LB_ADDSTRING, &format!("Line {number}"));
        }
        for color in ["Red", "Green", "Blue"] {
            add(main, COLOR, CB_ADDSTRING, color);
        }
        SendMessageW(part(main, COLOR), CB_SETCURSEL, None, None);
        SetTimer(Some(main), END, LONGEST_LIFE, None);
        if special.ticking {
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
        )
        .unwrap();
        let font = WPARAM(font.0 as usize);
        SendMessageW(part, WM_SETFONT, Some(font), None);
        let listens = |by: *const (), itself: &AtomicUsize| {
            let before = SetWindowLongPtrW(part, GWLP_WNDPROC, by as isize);
            itself.store(before as usize, Ordering::SeqCst);
        };
        match class.to_string().unwrap().as_str() {
            "EDIT" => listens(on_letter as *const (), &FIELD_ITSELF),
            "LISTBOX" => listens(on_list as *const (), &LIST_ITSELF),
            _ => {}
        }
    }
}

/// What Windows does with a message to the list.
static LIST_ITSELF: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn on_list(
    list: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    if message == WM_KEYDOWN {
        say("key", name(LINES));
    }
    let itself = LIST_ITSELF.load(Ordering::SeqCst);
    let special = Special::of_this_window();
    // SAFETY: Windows gave this function when it was asked for it, and gets exactly what came in. The rest is about the list.
    unsafe {
        let itself = std::mem::transmute::<usize, WNDPROC>(itself);
        let answer = CallWindowProcW(itself, list, message, first, second);
        if message == WM_SETFOCUS && special.chooses {
            SendMessageW(list, LB_SETCURSEL, None, None);
        }
        if message == WM_SETFOCUS && special.chooses_later {
            let _ = PostMessageW(Some(list), LB_SETCURSEL, WPARAM(0), LPARAM(0));
        }
        answer
    }
}

/// What Windows does with a message to a classic field. The same for all of them.
static FIELD_ITSELF: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn on_letter(
    field: HWND,
    message: u32,
    first: WPARAM,
    second: LPARAM,
) -> LRESULT {
    let itself = FIELD_ITSELF.load(Ordering::SeqCst);
    let is_letter = message == WM_CHAR && first.0 >= 0x20;
    let special = Special::of_this_window();
    if is_letter {
        think();
    }
    // SAFETY: Windows gave this function when it was asked for it, and gets exactly what came in. The rest is about a window of
    // this thread.
    let answer = unsafe {
        if is_letter && special.forgets {
            let _ = SetWindowTextW(field, w!(""));
        }
        let itself = std::mem::transmute::<usize, WNDPROC>(itself);
        let answer = CallWindowProcW(itself, field, message, first, second);
        if message == WM_SETFOCUS && special.eager {
            SendMessageW(field, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
        }
        answer
    };
    if is_letter {
        // SAFETY: only reads a number.
        took(unsafe { GetDlgCtrlID(field) } as usize);
    }
    answer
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
        TRAP => "Trap",
        drawn::DRAWN => "Drawn",
        question::QUESTION => "Save your changes?",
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
            COME => come(),
            // Escape in a field with several lines means this.
            WM_CLOSE if Special::of_this_window().stays => {}
            WM_CLOSE if Special::of_this_window().asks_first => ask(MB_OKCANCEL),
            WM_CLOSE if Special::of_this_window().asks_inside => ask_inside(main),
            DM_GETDEFID => return LRESULT((DC_HASDEFID as isize) << 16 | SEND as isize),
            WM_LBUTTONDOWN => {
                say("down", "window");
                let mut at = POINT {
                    x: i32::from(second.0 as i16),
                    y: i32::from((second.0 >> 16) as i16),
                };
                let _ = ClientToScreen(window, &mut at);
                say("at", &format!("{} {}", at.x, at.y));
                if Special::of_this_window().covers {
                    SetTimer(Some(main), COVER, 400, None);
                }
            }
            WM_LBUTTONUP => say("up", "window"),
            WM_MBUTTONUP => say("up", "middle"),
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
        (NAME | SECRET | MESSAGE | OTHER, EN_CHANGE) if !Special::of_this_window().silent => {
            say("changed", name(number));
        }
        (LINES, LBN_DBLCLK) => say("double_clicked", name(number)),
        (SAVE | SAVE_AS | BIN, _) => say("chosen", name(number)),
        (LOUD..=STEAL | TRAP, BN_CLICKED) => {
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
            ASK => ask(MB_OKCANCEL),
            HANG if Special::of_this_window().hangs => thread::sleep(Duration::from_secs(60)),
            HANG => thread::sleep(Duration::from_millis(1500)),
            REMOVE => {
                SendMessageW(part(main, LINES), LB_DELETESTRING, None, None);
            }
            LATER => {
                SetTimer(Some(main), READY, 500, None);
            }
            STEAL => {
                let main = main.0 as usize;
                thread::spawn(move || {
                    thread::sleep(Duration::from_millis(500));
                    PostMessageW(Some(HWND(main as *mut _)), COME, WPARAM(0), LPARAM(0)).unwrap();
                });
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
            COVER => {
                let _ = KillTimer(Some(main), COVER);
                draw(
                    main,
                    &(TRAP, w!("BUTTON"), w!("Trap"), BUTTON, HERE),
                    usual_font(),
                );
                let _ = SetWindowPos(part(main, TRAP), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
                say("covered", "Here");
            }
            TICK => {
                // Like a stopwatch. A number that only counts could just as well be an amount, and has to end an approval.
                let time = WINDOW.get().since.map_or(Duration::ZERO, |it| it.elapsed());
                let (seconds, parts) = (time.as_secs(), time.subsec_millis() / 10);
                let shown = match Special::of_this_window().counting {
                    true => format!("{} letters left", 100_000 - time.as_millis()),
                    false => format!("{}:{:02}.{parts:02}", seconds / 60, seconds % 60),
                };
                let _ = SetWindowTextW(part(main, CLOCK), &HSTRING::from(shown));
            }
            _ => {}
        }
    }
}

unsafe fn ask_inside(main: HWND) {
    // SAFETY: every call is about windows of this thread.
    unsafe {
        question::register();
        let font = usual_font();
        let place = [10, 170, 300, 70];
        draw(
            main,
            &(question::QUESTION, question::CLASS, w!(""), 0, place),
            font,
        );
        let asked = part(main, question::QUESTION);
        let save = (YES, w!("BUTTON"), w!("Save"), BUTTON, [10, 10, 90, 26]);
        draw(asked, &save, font);
        let _ = SetWindowPos(asked, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
    }
    say("asked", "inside");
}

/// Comes back when somebody has answered. An N is enough for No.
fn ask(buttons: MESSAGEBOX_STYLE) {
    let (question, title) = (
        w!("Delete 3 files?\nThis cannot be undone."),
        w!("Question"),
    );
    // SAFETY: the texts are constants, and the window is one of this thread.
    let answer = unsafe { MessageBoxW(Some(WINDOW.get().main), question, title, buttons) };
    let answer = match answer {
        IDOK => "OK",
        IDYES => "Yes",
        IDNO => "No",
        _ => "Cancel",
    };
    say("answered", answer);
}

/// Another window of the same app comes to the front, with a field that has the focus.
fn come() {
    // SAFETY: every call is about windows of this thread.
    unsafe {
        let (class, style) = (w!("openctrl-test-window"), WS_OVERLAPPEDWINDOW | WS_VISIBLE);
        let (title, edge) = (w!("Another window"), WINDOW_EX_STYLE(0));
        let place = (200, 200, 300, 160);
        let other = CreateWindowExW(
            edge, class, title, style, place.0, place.1, place.2, place.3, None, None, None, None,
        )
        .unwrap();
        let field = (OTHER, w!("EDIT"), w!(""), FIELD, [10, 10, 200, 24]);
        draw(other, &field, usual_font());
        let _ = SetForegroundWindow(other);
        let _ = SetFocus(Some(part(other, OTHER)));
        say("stolen", "Other");
    }
}
