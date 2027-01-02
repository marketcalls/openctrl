//! A window without a title bar goes along with the mouse until its button is up, where the system does not do that by itself.
//!
//! No system is asked here, so the tests run on every computer.

use crate::place::{self, Display};
use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedReceiver};
use gpui::{App, Bounds, Pixels, Point, px};
use std::time::Duration;

/// So often that it looks like one movement.
const GOES_ALONG: Duration = Duration::from_millis(10);

/// A hand that clicks is never quite still, so less than that, in points, moves nothing.
const STILL: Pixels = px(4.0);

/// The real one on Windows, a pretended one in tests. Places are in units of the system.
pub trait Mouse: Send + 'static {
    /// Whether its main button is down right now.
    fn is_pressed(&self) -> bool;
    fn pointer(&self) -> Point<Pixels>;
}

/// The window that is taken along. Places are in units of the system.
pub trait Carried: 'static {
    fn is_shown(&self) -> bool;
    fn bounds(&self) -> Option<Bounds<Pixels>>;
    /// Units of the system per point, as the window counts now.
    fn scale(&self) -> f32;
    fn displays(&self) -> Vec<Display>;
    fn place(&self, at: Bounds<Pixels>);
}

/// The person has just pressed on the window. `grip` is where, in points from its top left corner.
pub fn carry(window: impl Carried, mouse: impl Mouse, grip: Point<Pixels>, cx: &App) {
    let mut held = Held::new(&window, grip);
    let mut pointers = watch(mouse, cx);
    cx.spawn(async move |_| {
        while let Some(mut pointer) = pointers.next().await {
            while let Ok(newer) = pointers.try_recv() {
                pointer = newer;
            }
            if !window.is_shown() {
                break;
            }
            held.take_along(&window, pointer);
        }
    })
    .detach();
}

/// Where the pointer is as long as the button is down, each place once.
///
/// Not on the thread of the windows: that one can be busy for a moment, and the person may have let go and moved on by then. The
/// window still belongs where they let go of it.
fn watch(mouse: impl Mouse, cx: &App) -> UnboundedReceiver<Point<Pixels>> {
    let (seen, pointers) = mpsc::unbounded();
    let clock = cx.background_executor().clone();
    let watching = async move {
        let mut last = None;
        loop {
            let pointer = mouse.pointer(); // first, so that the button was still down when it was there
            if !mouse.is_pressed() {
                return;
            }
            if last != Some(pointer) && seen.unbounded_send(pointer).is_err() {
                return; // the window is gone
            }
            last = Some(pointer);
            clock.timer(GOES_ALONG).await;
        }
    };
    cx.background_executor().spawn(watching).detach();
    pointers
}

/// How the person holds a window.
pub struct Held {
    /// In points from its top left corner.
    grip: Point<Pixels>,
    /// That of the display for which the window has its size.
    scale: f32,
    moves: bool,
}

impl Held {
    pub fn new(window: &impl Carried, grip: Point<Pixels>) -> Held {
        Held {
            grip,
            scale: window.scale(),
            moves: false,
        }
    }

    pub fn take_along(&mut self, window: &impl Carried, pointer: Point<Pixels>) {
        let Some(now) = window.bounds() else {
            return;
        };
        let way = (pointer - now.origin).map(|side| side / self.scale) - self.grip;
        self.moves |= way.x.abs().max(way.y.abs()) >= STILL;
        if !self.moves {
            return;
        }
        // Asked each time, because what the window shows can get higher or lower meanwhile.
        let size = now.size.map(|side| side / self.scale);
        let Some((to, scale)) = place::under_pointer(&window.displays(), pointer, self.grip, size)
        else {
            return;
        };
        self.scale = scale;
        if to != now {
            window.place(to);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use gpui::{TestAppContext, point, size};
    use std::sync::{Arc, Mutex};

    /// A window, a mouse and displays that are only numbers.
    #[derive(Clone)]
    pub struct Pretended(Arc<Mutex<State>>);

    struct State {
        is_pressed: bool,
        is_shown: bool,
        pointer: Point<Pixels>,
        window: Bounds<Pixels>,
        scale: f32,
        displays: Vec<Display>,
        places: usize,
    }

    impl Pretended {
        /// A bar at the top left corner of the first of these displays.
        pub fn new(displays: &[Display]) -> Pretended {
            let first = displays[0];
            let size = place::SMALLEST.map(|side| side * first.scale);
            Pretended(Arc::new(Mutex::new(State {
                is_pressed: false,
                is_shown: true,
                pointer: first.all.center(),
                window: Bounds::new(first.area.origin, size),
                scale: first.scale,
                displays: displays.to_vec(),
                places: 0,
            })))
        }

        pub fn press_at(&self, pointer: Point<Pixels>) {
            let mut state = self.0.lock().unwrap();
            (state.is_pressed, state.pointer) = (true, pointer);
        }

        pub fn move_to(&self, pointer: Point<Pixels>, cx: &TestAppContext) {
            self.0.lock().unwrap().pointer = pointer;
            goes_on(cx);
        }

        pub fn let_go(&self) {
            self.0.lock().unwrap().is_pressed = false;
        }

        pub fn hide(&self) {
            self.0.lock().unwrap().is_shown = false;
        }

        pub fn window(&self) -> Bounds<Pixels> {
            self.0.lock().unwrap().window
        }

        /// How often the window got another place since the last question.
        pub fn places(&self) -> usize {
            std::mem::take(&mut self.0.lock().unwrap().places)
        }
    }

    impl Mouse for Pretended {
        fn is_pressed(&self) -> bool {
            self.0.lock().unwrap().is_pressed
        }

        fn pointer(&self) -> Point<Pixels> {
            self.0.lock().unwrap().pointer
        }
    }

    impl Carried for Pretended {
        fn is_shown(&self) -> bool {
            self.0.lock().unwrap().is_shown
        }

        fn bounds(&self) -> Option<Bounds<Pixels>> {
            Some(self.window())
        }

        fn scale(&self) -> f32 {
            self.0.lock().unwrap().scale
        }

        fn displays(&self) -> Vec<Display> {
            self.0.lock().unwrap().displays.clone()
        }

        fn place(&self, at: Bounds<Pixels>) {
            let mut state = self.0.lock().unwrap();
            state.window = at;
            state.places += 1;
        }
    }

    /// Long enough for openctrl to look at the mouse once more.
    pub fn goes_on(cx: &TestAppContext) {
        cx.executor().advance_clock(GOES_ALONG);
        cx.run_until_parked();
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn display(left: f32, scale: f32) -> Display {
        let all = Bounds::new(at(left, 0.0), size(px(1_920.0), px(1_080.0)));
        Display {
            area: all,
            all,
            scale,
        }
    }

    const GRIP: Point<Pixels> = point(px(17.0), px(24.0));

    #[gpui::test]
    fn it_goes_along_until_the_button_is_up(cx: &mut TestAppContext) {
        let desk = Pretended::new(&[display(0.0, 1.0)]);
        desk.press_at(GRIP);
        cx.update(|cx| carry(desk.clone(), desk.clone(), GRIP, cx));
        goes_on(cx);
        desk.move_to(GRIP + at(3.0, 2.0), cx);
        assert_eq!(desk.places(), 0, "a hand that clicks is not still");
        desk.move_to(GRIP + at(9.0, 5.0), cx);
        assert_eq!(desk.window().origin, at(9.0, 5.0));
        desk.move_to(GRIP + at(8.0, 5.0), cx);
        assert_eq!(desk.window().origin, at(8.0, 5.0), "now every step counts");
        desk.move_to(GRIP + at(700.0, 400.0), cx);
        assert_eq!(desk.window().origin, at(700.0, 400.0));
        assert_eq!(desk.places(), 3);
        goes_on(cx);
        assert_eq!(desk.places(), 0, "the mouse is still");
        desk.let_go();
        desk.move_to(at(40.0, 50.0), cx);
        assert_eq!(desk.places(), 0);
    }

    /// The thread of the windows is the one of this test, so nothing is placed before it waits.
    #[gpui::test]
    fn a_busy_moment_does_not_carry_it_past_where_it_was_let_go(cx: &mut TestAppContext) {
        let desk = Pretended::new(&[display(0.0, 1.0)]);
        desk.press_at(GRIP);
        let mut pointers = cx.update(|cx| watch(desk.clone(), cx));
        goes_on(cx);
        for way in [200.0, 300.0] {
            desk.move_to(GRIP + at(way, 0.0), cx);
        }
        desk.let_go();
        desk.move_to(at(1_500.0, 900.0), cx);
        let mut seen = Vec::new();
        while let Ok(pointer) = pointers.try_recv() {
            seen.push(pointer);
        }
        let expected = [0.0, 200.0, 300.0].map(|way| GRIP + at(way, 0.0));
        assert_eq!(seen, expected);
    }

    #[gpui::test]
    fn what_is_not_on_the_screen_any_more_is_not_taken_along(cx: &mut TestAppContext) {
        let desk = Pretended::new(&[display(0.0, 1.0)]);
        desk.press_at(GRIP);
        cx.update(|cx| carry(desk.clone(), desk.clone(), GRIP, cx));
        desk.move_to(GRIP + at(30.0, 0.0), cx);
        assert_eq!(desk.places(), 1);
        desk.hide();
        desk.move_to(GRIP + at(60.0, 0.0), cx);
        assert_eq!(desk.places(), 0);
    }

    #[test]
    fn it_stays_under_the_mouse_on_a_display_with_another_scale() {
        let desk = Pretended::new(&[display(0.0, 2.0), display(1_920.0, 1.0)]);
        let sign = size(px(560.0), px(54.0));
        desk.0.lock().unwrap().window.size = sign.map(|side| side * 2.0);
        let mut held = Held::new(&desk, at(500.0, 20.0));
        held.take_along(&desk, at(1_100.0, 300.0));
        let there = Bounds::new(at(100.0, 260.0), sign.map(|side| side * 2.0));
        assert_eq!(desk.window(), there);
        held.take_along(&desk, at(3_000.0, 300.0));
        assert_eq!(desk.window(), Bounds::new(at(2_500.0, 280.0), sign));
        // And back again, as large as it was.
        held.take_along(&desk, at(1_100.0, 300.0));
        assert_eq!(desk.window(), there);
    }

    /// A question comes into the bar, for example.
    #[test]
    fn what_gets_higher_in_the_hand_stays_as_high() {
        let desk = Pretended::new(&[display(0.0, 1.5)]);
        let mut held = Held::new(&desk, GRIP);
        held.take_along(&desk, at(300.0, 300.0));
        desk.0.lock().unwrap().window.size.height = px(210.0);
        held.take_along(&desk, at(310.0, 300.0));
        assert_eq!(desk.window().size.height, px(210.0));
    }
}
