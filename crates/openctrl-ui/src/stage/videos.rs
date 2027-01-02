//! The same for videos: the sign of a recording, choosing what is recorded, and the window for cutting. The recorder and the player work on
//! threads of their own and take the time that they take, so most of it waits with [`Stage::until`].

use super::Stage;
use crate::editors::on_slide;
use crate::film::FilmWindow;
use crate::overlay::Overlay;
use crate::place::Display;
use crate::quit;
use crate::studio::{AreaWindow, Sign, Studio};
use crate::voice::Moment;
use gpui::{
    AnyWindowHandle, Bounds, Modifiers, MouseButton, Pixels, Point, VisualTestContext,
    WindowHandle, point, px, size,
};
use openctrl_core::editor::{self, Area};
use openctrl_core::film::{Changes, Millis, Seen};

/// The window for cutting, high enough for everything in it.
const LARGE: (f32, f32) = (1440.0, 2000.0);
const SCREEN: (f32, f32) = (1440.0, 900.0);
const SIGN: (f32, f32) = (640.0, 140.0);

fn displays() -> Vec<Display> {
    let all = Bounds::new(Point::default(), size(px(SCREEN.0), px(SCREEN.1)));
    vec![Display {
        area: all,
        all,
        scale: 1.0,
    }]
}

fn pointer() -> Point<Pixels> {
    point(px(700.0), px(500.0))
}

/// Whatever this computer has.
pub(super) fn has_one_display(studio: &mut Studio) {
    studio.stands_on(displays, pointer);
}

impl Stage {
    /// What the ears heard without a key, one after the other. Somebody can speak to a recording while the bar is closed.
    pub fn gets(&mut self, moments: impl IntoIterator<Item = Moment>) {
        for moment in moments {
            self.overlay.update(&mut self.cx, |overlay, cx| {
                overlay.hear(moment, cx);
            });
            self.goes_on();
        }
    }

    /// "Record a video" in the menu of openctrl.
    pub fn chooses_video_in_menu(&mut self) {
        self.overlay.update(&mut self.cx, Overlay::takes_video);
        self.goes_on();
    }

    /// "Pictures and videos" there.
    pub fn shows_library_with_menu(&mut self) {
        self.overlay.update(&mut self.cx, Overlay::shows_pictures);
        self.goes_on();
    }

    /// Whether the person can see that it records.
    pub fn has_sign(&mut self) -> bool {
        self.window::<Sign>().is_some()
    }

    /// Whether somebody is to choose what is recorded.
    pub fn has_area(&mut self) -> bool {
        self.window::<AreaWindow>().is_some()
    }

    /// Whether the sign has this button now.
    pub fn sign_has(&mut self, name: &'static str) -> bool {
        let view = self.sign();
        view.is_some_and(|mut view| view.debug_bounds(name).is_some())
    }

    /// High enough for a note below its line.
    fn sign(&self) -> Option<VisualTestContext> {
        let sign = self.window::<Sign>()?;
        let view = VisualTestContext::from_window(sign.into(), &self.cx);
        view.simulate_resize(size(px(SIGN.0), px(SIGN.1)));
        view.run_until_parked();
        Some(view)
    }

    pub fn clicks_on_sign(&mut self, name: &'static str) {
        self.sign();
        self.clicks_in::<Sign>(name);
    }

    /// The bar never comes in front of the app behind it by itself.
    pub fn clicks_in_bar(&mut self, name: &'static str) {
        let bar = self.bar().expect("the bar is there");
        self.clicks_button(bar.into(), name);
    }

    pub fn clicks_in_area(&mut self, name: &'static str) {
        self.area()
            .simulate_resize(size(px(SCREEN.0), px(SCREEN.1)));
        self.clicks_in::<AreaWindow>(name);
    }

    pub fn clicks_in_cutter(&mut self, name: &'static str) {
        self.cutter()
            .simulate_resize(size(px(LARGE.0), px(LARGE.1)));
        self.clicks_in::<FilmWindow>(name);
    }

    fn clicks_in<V: gpui::Render>(&mut self, name: &'static str) {
        let window = self.window::<V>();
        let window = window.unwrap_or_else(|| panic!("no window with {name}"));
        self.clicks_button(window.into(), name);
    }

    fn clicks_button(&mut self, window: AnyWindowHandle, name: &'static str) {
        let mut view = VisualTestContext::from_window(window, &self.cx);
        view.run_until_parked();
        let button = view.debug_bounds(name);
        let button = button.unwrap_or_else(|| panic!("no {name}"));
        view.simulate_click(button.center(), Modifiers::none());
        self.goes_on();
    }

    /// Draws around an area of the screen, in its points.
    pub fn draws_area(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.area()
            .simulate_resize(size(px(SCREEN.0), px(SCREEN.1)));
        let window = self.area_window().into();
        let [from, to] = [from, to].map(|(x, y)| point(px(x), px(y)));
        self.drags(window, from, to);
    }

    fn area_window(&self) -> WindowHandle<AreaWindow> {
        self.window().expect("somebody chooses what is recorded")
    }

    /// As large as the screen, so that the mouse finds everything.
    fn area(&self) -> VisualTestContext {
        VisualTestContext::from_window(self.area_window().into(), &self.cx)
    }

    fn drags(&mut self, window: AnyWindowHandle, from: Point<Pixels>, to: Point<Pixels>) {
        let keys = Modifiers::none();
        let middle = point((from.x + to.x) / 2.0, (from.y + to.y) / 2.0);
        let mut view = VisualTestContext::from_window(window, &self.cx);
        view.simulate_mouse_move(from, None, keys);
        view.simulate_mouse_down(from, MouseButton::Left, keys);
        for place in [middle, to] {
            view.simulate_mouse_move(place, MouseButton::Left, keys);
            view.run_until_parked();
        }
        view.simulate_mouse_up(to, MouseButton::Left, keys);
        self.goes_on();
    }

    pub fn has_cutter(&mut self) -> bool {
        self.window::<FilmWindow>().is_some()
    }

    fn cutter_window(&self) -> WindowHandle<FilmWindow> {
        self.window().expect("the window for cutting is open")
    }

    fn cutter(&self) -> VisualTestContext {
        VisualTestContext::from_window(self.cutter_window().into(), &self.cx)
    }

    /// What is known there when somebody says something.
    pub fn video_seen(&mut self) -> Seen {
        let window = self.cutter_window();
        window.read_with(&self.cx, |film, _| film.seen()).unwrap()
    }

    pub fn changes(&mut self) -> Changes {
        let window = self.cutter_window();
        let changes = window.read_with(&self.cx, |film, _| film.changes().clone());
        changes.unwrap()
    }

    /// Whether nobody waits for a recording or a file any more.
    pub fn is_at_rest(&mut self) -> bool {
        !self
            .studio
            .read_with(&self.cx, |studio, _| studio.is_at_work())
    }

    /// Chooses a part with the two sliders in the settings.
    pub fn chooses_part(&mut self, from: Millis, to: Millis) {
        let length = self.video_seen().length;
        for (slider, to) in [("To", to), ("From", from)] {
            let mut view = self.cutter();
            view.simulate_resize(size(px(LARGE.0), px(LARGE.1)));
            view.run_until_parked();
            let slider = view.debug_bounds(slider).expect("the sliders are there");
            let place = on_slide(slider, to.0 as f32 / length.0 as f32);
            view.simulate_click(place, Modifiers::none());
            self.goes_on();
        }
    }

    /// Draws a box on the picture, in pixels of the recording.
    pub fn draws_on_video(&mut self, area: Area) {
        self.cutter()
            .simulate_resize(size(px(LARGE.0), px(LARGE.1)));
        let window = self.cutter_window();
        let places = window.update(&mut self.cx, |film, window, _| {
            let corners = [(area.x, area.y), (area.right(), area.bottom())];
            corners.map(|(x, y)| film.on_picture(editor::Point { x, y }, window))
        });
        let [from, to] = places.unwrap();
        self.drags(window.into(), from, to);
    }

    /// As the window of the system for closing it.
    pub fn closes_cutter(&mut self) {
        let window = self.cutter_window();
        window
            .update(&mut self.cx, |_, window, _| window.remove_window())
            .unwrap();
        self.goes_on();
    }

    /// Quits, and waits for what has to be kept before.
    pub fn quits_and_keeps(mut self) {
        self.cx.update(quit::quit);
        self.until("everything is kept", Stage::is_at_rest);
        self.cx.quit();
    }
}
