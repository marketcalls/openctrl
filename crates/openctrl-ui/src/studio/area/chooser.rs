//! What is chosen, for all windows together, and how their points become those of the core.

use super::Wanted;
use super::devices::Devices;
use crate::home::Preferences;
use crate::place::Display;
use gpui::{Bounds, Context, Entity, EventEmitter, Pixels, Point, point, px, size};
use openctrl_core::film::Source;
use openctrl_core::screen::Place;
use openctrl_core::taking::Shown;
use openctrl_core::taking::choose::{Choice, Done, Kind, Order, Screen};

/// What came of the mouse or a key, for the studio.
pub enum Wants {
    Take,
    Leave,
    /// Why nothing happened.
    Word(String),
    /// Somebody has to find out what can be recorded.
    Look,
}

impl EventEmitter<Wants> for Chooser {}

const SOUNDS: [Source; 2] = [Source::Voice, Source::Computer];

pub struct Chooser {
    pub choice: Choice,
    /// Only for a video.
    pub(super) devices: Devices,
    pub preferences: Entity<Preferences>,
    /// In the order of their numbers. Each has a window.
    displays: Vec<Display>,
    /// The place in the list of the one that has the bar for taking.
    with_bar: usize,
    touched: usize,
}

impl Chooser {
    /// Nothing if the system and the camera do not know the same displays, because then nobody knows what would be in the picture.
    pub(super) fn new(
        displays: &[Display],
        pointer: Point<Pixels>,
        shown: &Shown,
        wanted: &Wanted,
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
        let (screens, windows) = (screens.collect(), &shown.windows);
        let choice = match wanted {
            Wanted::Picture(take) => Choice::new(screens, with_bar, windows, take),
            Wanted::Video(record) => Choice::of_video(screens, with_bar, windows, record),
        };
        Some(Chooser {
            choice,
            devices: Devices::default(),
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

    /// What would come of it now. Otherwise why nothing would.
    pub(super) fn wanted(&self) -> Result<Wanted, String> {
        match self.choice.is_video() {
            true => self.choice.record().map(Wanted::Video),
            false => self.choice.take().map(Wanted::Picture),
        }
    }

    /// Whether this will be in the video: the person wants it, and nothing is known that speaks against it.
    pub fn records_with(&self, source: Source) -> bool {
        self.choice.with().has(source) && self.devices.refusal(source).is_none()
    }

    /// Why nothing of it would be recorded, as far as anybody knows. Only sound needs one of its sounds, and everything else the screen.
    pub(super) fn refusal(&self) -> Option<String> {
        if !self.choice.is_only_sound() {
            return self.devices.refusal(Source::Screen).map(str::to_owned);
        }
        let with = self.choice.with();
        let wanted = SOUNDS.into_iter().filter(|source| with.has(*source));
        let refusals: Option<Vec<_>> = wanted.map(|it| self.devices.refusal(it)).collect();
        refusals
            .filter(|all| !all.is_empty())
            .map(|all| all.join(". "))
    }

    /// For what was said. Whoever asks sees to it that the picture is taken.
    pub fn follow(&mut self, orders: &[Order], cx: &mut Context<Self>) -> Done {
        self.is_touched();
        cx.notify();
        let done = self.choice.give(orders);
        let with = self.choice.with();
        for order in orders {
            match order {
                Order::With(source, _) if with.has(*source) => self.devices.names(*source),
                Order::Preset(_) => self.devices.names_all(with),
                _ => {}
            }
        }
        // It may have turned them on by itself, and without them there is nothing at all.
        let is_named =
            |order: &Order| matches!(order, Order::Kind(Kind::OnlySound) | Order::Preset(_));
        if self.choice.is_only_sound() && orders.iter().any(is_named) {
            let sounds = SOUNDS.into_iter().filter(|source| with.has(*source));
            sounds.for_each(|source| self.devices.names(source));
        }
        self.looks(cx);
        done
    }

    /// Asks for a look if there is anything to find out.
    pub fn looks(&mut self, cx: &mut Context<Self>) {
        if !self.choice.is_video() {
            return;
        }
        if !self.devices.is_known() {
            let with = self.choice.with();
            self.devices.names_all(with);
        }
        if !self.devices.is_known() || self.devices.has_new_names() {
            cx.emit(Wants::Look);
        }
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
