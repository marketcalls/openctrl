//! What Windows says about one window on the screen, as far as it matters for what must not be in the video.

use super::hidden::Seen;
use crate::windows::names::{is_app_window, is_part_of_system};
use crate::windows::points::Area;
use crate::windows::system::{self, Programs};
use crate::windows::taking::number;
use openctrl_core::screen::Running;
use openctrl_core::taking::ShownWindow;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, WS_POPUP};

/// So long the app of a window is taken for the same. Afterwards it is asked for again, because an app from the store can appear
/// later than the frame that Windows draws around it.
const FRESH: Duration = Duration::from_secs(5);
/// If nobody knows its app after this time, it counts as one that is not hidden, as in a picture.
const UNKNOWN: Duration = Duration::from_secs(5);
/// Nobody has so many open. Windows that are gone are forgotten then.
const MOST: usize = 1_000;

/// With these, Windows shows small moving pictures of other windows: to switch between them, and over the task bar. Its manual does
/// not name them, and a newer Windows may call them something else.
const SWITCHERS: [&str; 5] = [
    "MultitaskingViewFrame",
    "XamlExplorerHostIslandWindow",
    "TaskListThumbnailWnd",
    "TaskSwitcherWnd",
    "Xaml_WindowedPopupClass",
];

/// Says to which app a window belongs. To find out takes too long for every window of every look.
#[derive(Default)]
pub struct Sight {
    programs: Programs,
    /// With its thread and its process, because Windows gives the number of a closed window to a new one.
    known: HashMap<(u64, (u32, u32)), Known>,
}

struct Known {
    first: Instant,
    asked: Instant,
    app: Running,
}

impl Sight {
    /// Nothing for the desktop and the task bar.
    pub fn of(&mut self, window: HWND, area: Area) -> Option<Seen> {
        let class = system::class(window);
        if is_part_of_system(&class) {
            return None;
        }
        let (app, is_unknown) = self.app(window);
        let traits = system::traits(window);
        let is_app_window = is_app_window(&traits);
        let scale = system::scale(window);
        Some(Seen {
            window: ShownWindow {
                number: number(window),
                app,
                title: system::title(window),
                place: scale.place(area),
                is_beside: !is_app_window,
            },
            area,
            is_solid: is_app_window && system::is_solid(window),
            // https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.includesecondarywindows
            is_secondary: traits.is_tool || system::style(window) & WS_POPUP.0 != 0,
            factor: scale.factor,
            is_unknown,
            shows_others: SWITCHERS.contains(&&*class) && belongs_to_the_shell(window),
        })
    }

    /// Also says whether nobody knows it yet.
    fn app(&mut self, window: HWND) -> (Running, bool) {
        let now = Instant::now();
        if self.known.len() > MOST {
            self.known.clear();
        }
        let key = (number(window), system::thread_and_process(window));
        let old = self.known.get(&key);
        let first = old.map_or(now, |it| it.first);
        let old = old.filter(|it| !it.app.id.is_empty() && now.duration_since(it.asked) < FRESH);
        let app = match old {
            Some(known) => known.app.clone(),
            None => {
                let app = self.programs.of(window);
                let asked = now;
                let known = Known {
                    first,
                    asked,
                    app: app.clone(),
                };
                self.known.insert(key, known);
                app
            }
        };
        let is_unknown = app.id.is_empty() && now.duration_since(first) < UNKNOWN;
        (app, is_unknown)
    }
}

/// To the program that draws the desktop and the task bar.
fn belongs_to_the_shell(window: HWND) -> bool {
    // SAFETY: only reads a state. Without a desktop it gives no window, and that has no process.
    let shell = unsafe { GetShellWindow() };
    let process = |it: HWND| system::thread_and_process(it).1;
    !shell.is_invalid() && process(shell) == process(window)
}

/// Whether one can see something of it.
pub fn is_shown(window: HWND) -> bool {
    system::is_visible(window)
        && !system::is_cloaked(window)
        && !system::is_minimized(window)
        && !system::is_invisible(window)
}
