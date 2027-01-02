//! Something that is easy to find again in a picture or in a sound: a window in a color that nothing else has, and a tone. Each can
//! belong to this process, as openctrl's own, or to another one that this starts, as any other app.

use crate::video::tests::Folder;
use crate::windows::points::Area;
use crate::windows::system;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Once;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};
use std::{env, fs};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, MSG, PM_REMOVE, PeekMessageW,
    RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
    SetWindowDisplayAffinity, SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE,
    WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOPMOST,
    WS_POPUP, WS_VISIBLE,
};
use windows::core::{BOOL, w};

/// What the other process is to do. Without it, a run of all tests does nothing there.
const WANTED: &str = "OPENCTRL_TEST_FILM";
const READY: &str = "film ready";
/// If a test forgets it.
const LONGEST_LIFE: Duration = Duration::from_secs(90);
const PATIENCE: Duration = Duration::from_secs(20);

/// Also if a video has changed it a little.
pub fn is_ours(pixel: &[u8]) -> bool {
    pixel[2] > 200 && pixel[1] < 70 && (100..210).contains(&pixel[0])
}

/// How many pixels have that color.
pub fn ours(pixels: &[u8]) -> usize {
    let pixels = pixels.as_chunks::<4>().0.iter();
    pixels.filter(|it| is_ours(&it[..])).count()
}

/// Lies over everything else, and shows nothing but the color.
pub struct Colored {
    pub window: HWND,
    end: Option<Sender<()>>,
    thread: Option<thread::JoinHandle<()>>,
}

impl Colored {
    /// Of this process. It has its own thread, which listens to Windows.
    pub fn here(area: Area) -> Colored {
        let ((tell, made), (end, has_ended)) = (channel(), channel::<()>());
        let thread = thread::spawn(move || {
            let window = open(area, Does::Nothing);
            tell.send(window.0 as usize).unwrap();
            while has_ended.recv_timeout(Duration::from_millis(5)) == Err(RecvTimeoutError::Timeout)
            {
                answer();
            }
            // SAFETY: made by this thread.
            unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyWindow(window) }.unwrap();
        });
        let window = made.recv_timeout(PATIENCE).unwrap();
        Colored {
            window: HWND(window as *mut _),
            end: Some(end),
            thread: Some(thread),
        }
    }
}

impl Drop for Colored {
    fn drop(&mut self) {
        drop(self.end.take());
        let _ = self.thread.take().map(thread::JoinHandle::join);
    }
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

fn open(area: Area, does: Does) -> HWND {
    static CLASS: Once = Once::new();
    system::count_in_pixels();
    let (ours, other) = (w!("openctrl-test-colored"), w!("openctrl-test-gray"));
    CLASS.call_once(|| {
        // Blue, green and red from the left.
        for (class, color) in [(ours, 0x00A0_00FF), (other, 0x0060_6060)] {
            let about = WNDCLASSW {
                lpfnWndProc: Some(on_message),
                lpszClassName: class,
                // SAFETY: lives until the process ends, as the class does.
                hbrBackground: unsafe { CreateSolidBrush(COLORREF(color)) },
                ..WNDCLASSW::default()
            };
            // SAFETY: all of it lives during the call.
            assert_ne!(unsafe { RegisterClassW(&about) }, 0);
        }
    });
    // Those that lie over another one look like the window of a usual app, and only such a window counts as solid.
    let (class, kind) = match does {
        Does::StaysOut => (other, WS_EX_APPWINDOW),
        Does::IsGlass => (other, WS_EX_APPWINDOW | WS_EX_NOREDIRECTIONBITMAP),
        _ => (ours, WINDOW_EX_STYLE(0)),
    };
    // SAFETY: the class is there, and the window belongs to this thread.
    let window = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | kind,
            class,
            w!("openctrl test color"),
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
    };
    let window = window.unwrap();
    if does == Does::StaysOut {
        // SAFETY: a window of this thread.
        unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) }.unwrap();
    }
    answer();
    window
}

/// What Windows wants of the windows of this thread.
fn answer() {
    let mut message = MSG::default();
    // SAFETY: a valid place for the message, which is handed on as it came.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

/// What the window of another process does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    Nothing,
    /// It also goes away and comes back again and again.
    Moves,
    /// After a while nobody sees it any more, as on another virtual desktop.
    GoesElsewhere,
    /// After a while it does not answer Windows any more.
    Hangs,
    /// Lies there in another color, and leaves itself out of every picture.
    StaysOut,
    /// Lies there and shows nothing, so one sees what is behind it. Nothing in its style says that.
    IsGlass,
}

impl Does {
    const ALL: [Does; 6] = [
        Does::Nothing,
        Does::Moves,
        Does::GoesElsewhere,
        Does::Hangs,
        Does::StaysOut,
        Does::IsGlass,
    ];
}

/// What the other process is told.
fn color(area: Area, does: Does) -> String {
    let Area {
        left,
        top,
        right,
        bottom,
    } = area;
    format!("color {left} {top} {right} {bottom} {does:?}")
}

/// Another process, until it is dropped.
pub struct Other(Child);

impl Other {
    /// Shows the color there.
    pub fn colored(area: Area, does: Does) -> Other {
        let wanted = color(area, does);
        let program = env::current_exe().unwrap();
        Other::new(&program, &wanted).expect("the other process shows no window")
    }

    /// The same, standing still and as an app that is not the one of the other windows of these tests. Windows tells apps apart by the
    /// names of their programs, so this one gets a name of its own in the folder.
    pub fn of_another_app(area: Area, folder: &Folder) -> Other {
        let program = folder.file("openctrl-test-another.exe");
        fs::copy(env::current_exe().unwrap(), &program).unwrap();
        let wanted = color(area, Does::Nothing);
        Other::new(&program, &wanted).expect("the other app shows no window")
    }

    /// Nothing if it cannot play, because there is no speaker.
    pub fn with_a_tone() -> Option<Other> {
        Other::new(&env::current_exe().unwrap(), "tone")
    }

    fn new(program: &Path, wanted: &str) -> Option<Other> {
        let name = "film::windows::on_screen::colored::the_process_that_other_tests_start";
        let app = Command::new(program)
            .args(["--ignored", "--exact", name, "--nocapture"])
            .env(WANTED, wanted)
            .stdout(Stdio::piped())
            .spawn();
        let mut other = Other(app.unwrap());
        let out = other.0.stdout.take().unwrap();
        let (tell, said) = channel();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if line.contains(READY) {
                    let _ = tell.send(()); // whoever asked may have given up
                }
            }
        });
        // If it ends without a word, this is over at once.
        said.recv_timeout(PATIENCE).ok().map(|()| other)
    }

    pub fn id(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for Other {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[ignore = "started by the other tests here, in a process of its own"]
fn the_process_that_other_tests_start() {
    let Ok(wanted) = env::var(WANTED) else {
        return;
    };
    let words: Vec<&str> = wanted.split(' ').collect();
    match words[..] {
        ["tone"] => {
            let Some(_tone) = tone(440.0) else {
                return;
            };
            println!("{READY}");
            thread::sleep(LONGEST_LIFE);
        }
        ["color", left, top, right, bottom, does] => {
            let number = |it: &str| it.parse::<i32>().unwrap();
            let area = Area {
                left: number(left),
                top: number(top),
                right: number(right),
                bottom: number(bottom),
            };
            let mut all = Does::ALL.into_iter();
            let does = all.find(|it| format!("{it:?}") == does);
            let does = does.unwrap();
            let window = open(area, does);
            println!("{READY}");
            stay(window, area, does);
        }
        _ => panic!("{wanted:?}"),
    }
}

fn stay(window: HWND, area: Area, does: Does) {
    /// Whoever looks for the window finds it before.
    const A_WHILE: i32 = 100;
    let begin = Instant::now();
    let mut turn = 0;
    while begin.elapsed() < LONGEST_LIFE {
        answer();
        thread::sleep(Duration::from_millis(40));
        turn += 1;
        match does {
            Does::Nothing | Does::StaysOut | Does::IsGlass => {}
            Does::Moves => moves(window, area, turn),
            Does::GoesElsewhere if turn == A_WHILE => goes_elsewhere(window),
            Does::Hangs if turn == A_WHILE => thread::sleep(LONGEST_LIFE),
            Does::GoesElsewhere | Does::Hangs => {}
        }
    }
}

/// Moves for a while, is gone for a while, comes back at another place, and so on.
fn moves(window: HWND, area: Area, turn: i32) {
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    // SAFETY: a window of this thread.
    unsafe {
        match turn % 60 {
            at @ 1..20 => {
                let (x, y) = (area.left + at * 7, area.top + at * 3);
                SetWindowPos(window, None, x, y, 0, 0, flags).unwrap();
            }
            35 => drop(ShowWindow(window, SW_HIDE)),
            50 => drop(ShowWindow(window, SW_SHOWNOACTIVATE)),
            _ => {}
        }
    }
}

/// An app may do with its own windows what Windows does with those of the other virtual desktops.
fn goes_elsewhere(window: HWND) {
    let yes = BOOL::from(true);
    let length = size_of::<BOOL>() as u32;
    // SAFETY: a window of this thread, and the value lives during the call.
    unsafe { DwmSetWindowAttribute(window, DWMWA_CLOAK, (&raw const yes).cast(), length) }.unwrap();
}

/// Plays until it is dropped, quietly. Nothing without a speaker.
pub fn tone(hertz: f32) -> Option<cpal::Stream> {
    let device = cpal::default_host().default_output_device()?;
    let config = device.default_output_config().ok()?;
    let (rate, channels) = (config.sample_rate() as f32, usize::from(config.channels()));
    let mut count = 0_u32;
    let fill = move |samples: &mut [f32], _: &cpal::OutputCallbackInfo| {
        for both in samples.chunks_mut(channels) {
            let at = count as f32 / rate * hertz * std::f32::consts::TAU;
            both.fill(at.sin() * 0.05);
            count = (count + 1) % config.sample_rate();
        }
    };
    let stream = device.build_output_stream(config.config(), fill, |_| {}, None);
    let stream = stream.ok()?;
    stream.play().ok()?;
    Some(stream)
}
