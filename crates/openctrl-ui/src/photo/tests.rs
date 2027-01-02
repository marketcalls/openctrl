//! The window with the real editor, and an app that only writes down what it is asked for.

mod brought;
mod desk;
mod fake;
mod large;
#[cfg(target_os = "macos")]
pub mod pictures;
mod said;
mod settings;
mod speed;
mod stories;

use crate::home::Preferences;
use crate::home::tests::{FakeHome, FakeShortcuts};
use crate::photo::rows::Ways;
use crate::photo::{Fonts, PhotoWindow};
use fake::{Answers, Orders, Watched, one_color};
pub use fake::{FakeHost, sheet};
use futures::FutureExt;
use gpui::{
    AnyWindowHandle, AppContext, Modifiers, MouseButton, Pixels, Point as Place, Task,
    TestAppContext, VisualTestContext, WindowHandle, point, px, size,
};
use openctrl_core::editor::{Order, Point, Tool};
use openctrl_core::settings::{Appearance, Settings};
use openctrl_picture::{Done, Letters, Sheet};
use std::rc::Rc;
use std::sync::LazyLock;

/// The fonts of this computer, which take a moment, so all tests share them.
pub fn letters() -> Letters {
    static LETTERS: LazyLock<Letters> = LazyLock::new(Letters::new);
    LETTERS.clone()
}

/// They are there at once.
pub fn fonts() -> Fonts {
    Task::ready(Some(letters())).shared()
}

pub struct Desk {
    pub host: Rc<FakeHost>,
    orders: Orders,
    /// What the editor answers to the next orders, instead of doing them.
    answers: Answers,
    window: WindowHandle<PhotoWindow>,
}

pub fn preferences(appearance: Appearance, cx: &mut gpui::App) -> gpui::Entity<Preferences> {
    let home = FakeHome {
        first: Settings {
            appearance,
            ..Settings::default()
        },
        ..FakeHome::default()
    };
    cx.new(|_| Preferences::new(Rc::new(home), Box::new(FakeShortcuts::default())))
}

impl Desk {
    /// As large as in the design, on a display with one pixel for a point. The picture then begins at (258, 92) of the window.
    pub fn new(cx: &mut TestAppContext) -> Desk {
        Desk::with(sheet(780, 520), FakeHost::default(), cx)
    }

    pub fn with(sheet: Sheet, host: FakeHost, cx: &mut TestAppContext) -> Desk {
        Desk::open(sheet, letters(), fonts(), host, cx)
    }

    /// `letters` are what the editor begins with, before the others come.
    fn open(
        sheet: Sheet,
        letters: Letters,
        fonts: Fonts,
        host: FakeHost,
        cx: &mut TestAppContext,
    ) -> Desk {
        let (work, orders, answers) = Watched::new(sheet, letters);
        let host = Rc::new(host);
        let app = host.clone();
        let preferences = cx.update(|cx| preferences(Appearance::Light, cx));
        let window = cx.open_window(size(px(1440.0), px(900.0)), |window, cx| {
            PhotoWindow::new(Box::new(work), fonts, app, preferences, window, cx)
        });
        let window_of_it = VisualTestContext::from_window(window.into(), cx);
        window_of_it.simulate_scale_factor_change(1.0);
        window_of_it.run_until_parked();
        Desk {
            host,
            orders,
            answers,
            window,
        }
    }

    fn view(&self, cx: &mut TestAppContext) -> VisualTestContext {
        VisualTestContext::from_window(AnyWindowHandle::from(self.window), cx)
    }

    /// The orders since this was asked last.
    fn orders(&self) -> Vec<Order> {
        std::mem::take(&mut *self.orders.borrow_mut())
    }

    fn will_answer(&self, done: Done) {
        self.answers.borrow_mut().push_back(done);
    }

    fn middle(&self, name: &'static str, cx: &mut TestAppContext) -> Place<Pixels> {
        let bounds = self.view(cx).debug_bounds(name);
        bounds
            .unwrap_or_else(|| panic!("{name} is not there"))
            .center()
    }

    fn shows(&self, name: &'static str, cx: &mut TestAppContext) -> bool {
        self.view(cx).debug_bounds(name).is_some()
    }

    fn click(&self, name: &'static str, cx: &mut TestAppContext) {
        let middle = self.middle(name, cx);
        let mut view = self.view(cx);
        view.simulate_click(middle, Modifiers::default());
        view.run_until_parked();
    }

    /// For one mark. After that the mouse chooses and moves again.
    fn take(&self, tool: Tool, cx: &mut TestAppContext) {
        self.click(tool.name(), cx);
        self.orders();
    }

    /// For as many marks as somebody likes.
    fn take_for_good(&self, tool: Tool, cx: &mut TestAppContext) {
        self.take(tool, cx);
        self.take(tool, cx);
    }

    fn keys(&self, keys: &str, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_keystrokes(keys);
        view.run_until_parked();
    }

    fn write(&self, text: &str, cx: &mut TestAppContext) {
        let mut view = self.view(cx);
        view.simulate_input(text);
        view.run_until_parked();
    }

    /// Where a pixel of the picture is in the window.
    fn at(&self, x: f32, y: f32, cx: &mut TestAppContext) -> Place<Pixels> {
        let window = self.window;
        let (x, y) = window
            .update(cx, |editor, window, _| {
                editor.placed(window).on_desk(Point { x, y })
            })
            .unwrap();
        point(px(x + super::TOOLS), px(y + super::TITLE))
    }

    fn down(&self, (x, y): (f32, f32), cx: &mut TestAppContext) {
        let at = self.at(x, y, cx);
        let mut view = self.view(cx);
        view.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    }

    fn pull(&self, (x, y): (f32, f32), cx: &mut TestAppContext) {
        let at = self.at(x, y, cx);
        let mut view = self.view(cx);
        view.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    }

    fn up(&self, (x, y): (f32, f32), cx: &mut TestAppContext) {
        let at = self.at(x, y, cx);
        let mut view = self.view(cx);
        view.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        view.run_until_parked();
    }

    /// From one pixel of the picture to another, with a stop between them.
    fn drag(&self, from: (f32, f32), to: (f32, f32), cx: &mut TestAppContext) {
        self.down(from, cx);
        let middle = (f32::midpoint(from.0, to.0), f32::midpoint(from.1, to.1));
        self.pull(middle, cx);
        self.pull(to, cx);
        self.up(to, cx);
    }

    fn click_at(&self, at: (f32, f32), cx: &mut TestAppContext) {
        self.down(at, cx);
        self.up(at, cx);
    }

    fn read<R>(&self, cx: &mut TestAppContext, read: impl FnOnce(&PhotoWindow) -> R) -> R {
        self.window.read_with(cx, |editor, _| read(editor)).unwrap()
    }

    fn ways(&self, cx: &mut TestAppContext) -> Ways {
        self.read(cx, |editor| editor.ways.clone())
    }

    fn sheet(&self, cx: &mut TestAppContext) -> Sheet {
        self.read(cx, |editor| editor.work.sheet().clone())
    }

    fn hear(&self, orders: Vec<Order>, cx: &mut TestAppContext) -> Vec<Done> {
        let done = self
            .window
            .update(cx, |editor, window, cx| editor.hear(orders, window, cx));
        self.view(cx).run_until_parked();
        done.unwrap()
    }
}
