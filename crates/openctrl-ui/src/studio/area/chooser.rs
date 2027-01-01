//! What is chosen, for all windows together, and how their points become those of the core.

use crate::home::Preferences;
use crate::place::Display;
use gpui::{Bounds, Context, Entity, EventEmitter, Pixels, Point, point, px, size};
use openctrl_core::screen::Place;
use openctrl_core::taking::choose::{Choice, Done, Order, Screen};
use openctrl_core::taking::{Shown, Take};

/// What came of the mouse or a key, for the studio.
pub enum Wants {
    Take,
    Leave,
    /// Why nothing happened.
    Word(String),
}

impl EventEmitter<Wants> for Chooser {}

pub struct Chooser {
    pub choice: Choice,
    pub preferences: Entity<Preferences>,
    /// In the order of their numbers. Each has a window.
    displays: Vec<Display>,
    /// The place in the list of the one that has the bar for taking.
    with_bar: usize,
    touched: usize,
}

impl Chooser {
    /// Nothing if the system and the camera do not know the same displays, because then nobody knows what would be in the picture.
    pub fn new(
        displays: &[Display],
        pointer: Point<Pixels>,
        shown: &Shown,
        take: &Take,
        preferences: Entity<Preferences>,
    ) -> Option<Chooser> {
        let corners = shown.displays.iter().map(|it| (it.place.x, it.place.y));
        let displays = in_order(displays, &corners.collect::<Vec<_>>())?;
        let with_bar = displays.iter().position(|it| it.all.contains(&pointer));
        let with_bar = with_bar.unwrap_or(0);
        let screens = displays.iter().zip(&shown.displays);
        let screens = screens.map(|(display, seen)| Screen {
            place: place(display.all),
            unit: display.scale,
            pixels: seen.scale / display.scale,
        });
        Some(Chooser {
            choice: Choice::new(screens.collect(), with_bar, &shown.windows, take),
            preferences,
            displays,
            with_bar,
            touched: 0,
        })
    }

    pub fn displays(&self) -> &[Display] {
        &self.displays
    }

    /// The same order for what the system says later. Nothing if it is not the same displays any more.
    pub fn in_order(&self, now: &[Display]) -> Option<Vec<Display>> {
        let corners = self.displays.iter().map(|it| it.all.origin);
        let corners: Vec<_> = corners.map(|it| (it.x.into(), it.y.into())).collect();
        let now = in_order(now, &corners)?;
        let is_same = |(now, before): (&Display, &Display)| {
            now.all == before.all && (now.scale - before.scale).abs() < f32::EPSILON
        };
        // A dock that comes and goes changes nothing here.
        now.iter()
            .zip(&self.displays)
            .all(is_same)
            .then(|| self.displays.clone())
    }

    pub fn with_bar(&self) -> usize {
        self.with_bar
    }

    pub fn display_with_bar(&self) -> Option<&Display> {
        self.displays.get(self.with_bar)
    }

    /// How often the person has done something.
    pub fn touched(&self) -> usize {
        self.touched
    }

    pub fn is_touched(&mut self) {
        self.touched += 1;
    }

    /// For what was said. Whoever asks sees to it that the picture is taken.
    pub fn follow(&mut self, orders: &[Order], cx: &mut Context<Self>) -> Done {
        self.is_touched();
        cx.notify();
        self.choice.give(orders)
    }

    /// For the keys and the buttons.
    pub fn give(&mut self, orders: &[Order], cx: &mut Context<Self>) {
        let done = self.follow(orders, cx);
        self.tell(done, cx);
    }

    /// Returns the name as it is shown.
    pub fn is_kept_as(&mut self, name: &str, cx: &mut Context<Self>) -> String {
        let presets = &self.preferences.read(cx).settings().presets;
        let name = presets.find(name).map_or(name, |it| &it.name).to_owned();
        self.choice.is_kept_as(&name);
        cx.notify();
        name
    }

    fn tell(&mut self, done: Done, cx: &mut Context<Self>) {
        match done {
            Done::Yes => {}
            Done::Takes => cx.emit(Wants::Take),
            Done::Leaves => cx.emit(Wants::Leave),
            Done::No(why) => cx.emit(Wants::Word(why)),
        }
    }

    pub fn press(&mut self, at: (f32, f32), clicks: usize, cx: &mut Context<Self>) {
        self.is_touched();
        cx.notify();
        let done = self.choice.press(at, clicks);
        self.tell(done, cx);
    }

    pub fn drag(&mut self, at: (f32, f32), freely: bool, cx: &mut Context<Self>) {
        self.is_touched();
        if self.choice.is_pulled() {
            self.choice.drag(at, freely);
            cx.notify();
        }
    }

    pub fn release(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        if self.choice.is_pulled() {
            self.choice.release(at);
            cx.notify();
        }
    }

    /// A point of the window over this display, in units of the system.
    pub fn in_units(&self, screen: usize, at: Point<Pixels>) -> (f32, f32) {
        let display = &self.displays[screen];
        let at = display.all.origin + at.map(|side| side * display.scale);
        (at.x.into(), at.y.into())
    }

    /// The other way, also for what is on another display.
    pub fn in_window(&self, screen: usize, place: Place) -> Bounds<Pixels> {
        let display = &self.displays[screen];
        let side = |units: f32| px(units / display.scale);
        let Place {
            x,
            y,
            width,
            height,
        } = place;
        let corner = point(px(x), px(y)) - display.all.origin;
        Bounds::new(
            corner.map(|units| side(units.into())),
            size(side(width), side(height)),
        )
    }
}

fn place(bounds: Bounds<Pixels>) -> Place {
    Place {
        x: bounds.origin.x.into(),
        y: bounds.origin.y.into(),
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
    }
}

/// The displays with these corners, which are the same in points and in pixels.
fn in_order(displays: &[Display], corners: &[(f32, f32)]) -> Option<Vec<Display>> {
    const NEAR: f32 = 1.0;
    let with = |(x, y): &(f32, f32)| {
        let is_it = |it: &&Display| {
            let corner = it.all.origin;
            (f32::from(corner.x) - x).abs() < NEAR && (f32::from(corner.y) - y).abs() < NEAR
        };
        displays.iter().find(is_it).copied()
    };
    let all: Option<Vec<_>> = corners.iter().map(with).collect();
    all.filter(|all| !all.is_empty() && all.len() == displays.len())
}
