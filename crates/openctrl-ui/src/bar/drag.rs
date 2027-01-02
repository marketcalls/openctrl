//! The bar in the hand of a person. Who moves the window depends on the system, see `panel::drag`. Here is what the bar does
//! meanwhile: it does not leave, its text keeps the keyboard, and the mouse means nothing else in it.

use super::Bar;
use crate::panel;
use gpui::{
    App, Context, Entity, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Styled, Window, canvas,
};
use std::rc::Rc;

/// The place is where the person has pressed, in points from the top left corner of the window.
type TakeAlong = Rc<dyn Fn(&Window, Point<Pixels>, &App)>;

pub(super) struct Drag {
    take_along: TakeAlong,
    /// Whether the button of the mouse is down now, as the system knows it.
    is_pressed: Rc<dyn Fn() -> bool>,
    is_held: bool,
}

impl Default for Drag {
    fn default() -> Drag {
        Drag {
            take_along: Rc::new(panel::drag),
            is_pressed: Rc::new(panel::is_pressed),
            is_held: false,
        }
    }
}

impl Drag {
    pub(super) fn let_go(&mut self) {
        self.is_held = false;
    }
}

impl Bar {
    /// Whether the person has the bar in their hand. They can let go where nobody hears of it, so the system is asked as well.
    pub fn is_held(&self) -> bool {
        self.drag.is_held && (self.drag.is_pressed)()
    }

    /// Not at a button or in the text, where pressing means something else.
    pub(super) fn drag(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.default_prevented() {
            return;
        }
        window.prevent_default(); // or GPUI would take the keyboard away from the text
        (self.drag.take_along)(window, event.position, cx);
        self.drag.is_held = true;
    }

    /// Whether the person holds the bar, also if it does not move yet.
    fn mouse_moved(&mut self, event: &MouseMoveEvent) -> bool {
        // It was let go where nobody could hear of it.
        if !event.dragging() {
            self.drag.let_go();
        }
        self.drag.is_held
    }
}

/// Hears the mouse everywhere, because it can be faster than the window. What is in the bar does not hear of it meanwhile, or a hand
/// that shakes would select words: the text keeps the keyboard.
pub(super) fn follow_the_mouse(bar: Entity<Bar>) -> impl IntoElement {
    let listen = move |_, (), window: &mut Window, _: &mut App| {
        let moved = bar.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && moved.update(cx, |bar, _| bar.mouse_moved(event)) {
                cx.stop_propagation();
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase.capture() && event.button == MouseButton::Left {
                bar.update(cx, |bar, _| bar.drag.let_go());
            }
        });
    };
    canvas(|_, _, _| (), listen).absolute().size_0()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::bar::tests::FakeEngine;
    use crate::events::Events;
    use crate::home::tests::preferences;
    use crate::panel::carry::tests::{Pretended, goes_on};
    use crate::panel::carry::{Mouse, carry};
    use crate::place::Display;
    use gpui::{
        Bounds, Modifiers, TestAppContext, VisualTestContext, WindowHandle, point, px, size,
    };

    impl Bar {
        /// As on Windows, whatever computer runs the test.
        pub fn is_taken_along_by(&mut self, hand: &Pretended) {
            let (window, mouse) = (hand.clone(), hand.clone());
            self.drag.take_along =
                Rc::new(move |_, grip, cx| carry(window.clone(), window.clone(), grip, cx));
            self.drag.is_pressed = Rc::new(move || mouse.is_pressed());
        }
    }

    struct Desk {
        window: WindowHandle<Bar>,
        hand: Pretended,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            let hand = Pretended::new(&[display()]);
            let home = cx.update(|cx| preferences(Rc::default(), cx));
            let window = cx.add_window(|window, cx| {
                let engine = Rc::new(FakeEngine::default());
                let mut bar = Bar::new(engine, home, Ok(()), Events::new(false), window, cx);
                bar.is_taken_along_by(&hand);
                bar.type_now(window, cx);
                bar
            });
            cx.run_until_parked();
            Desk { window, hand }
        }

        fn view(&self, cx: &mut TestAppContext) -> VisualTestContext {
            VisualTestContext::from_window(self.window.into(), cx)
        }

        fn text(&self, cx: &mut TestAppContext) -> String {
            let read = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| {
                bar.input.read(cx).text().to_string()
            };
            self.window.update(cx, read).unwrap()
        }

        fn is_held(&self, cx: &mut TestAppContext) -> bool {
            self.window.read_with(cx, |bar, _| bar.is_held()).unwrap()
        }

        /// The pretended window is at the top left corner at first, so a place in it is the same one on the display.
        fn press(&self, at: Point<Pixels>, view: &mut VisualTestContext) {
            self.hand.press_at(self.hand.window().origin + at);
            view.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            goes_on(view);
        }

        fn pull(&self, to: Point<Pixels>, view: &mut VisualTestContext) {
            let in_window = to - self.hand.window().origin;
            view.simulate_mouse_move(in_window, MouseButton::Left, Modifiers::none());
            self.hand.move_to(to, view);
        }

        fn let_go(&self, view: &mut VisualTestContext) {
            let at = self.hand.pointer() - self.hand.window().origin;
            self.hand.let_go();
            view.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            goes_on(view);
        }
    }

    fn display() -> Display {
        let all = Bounds::new(at(0.0, 0.0), size(px(1_920.0), px(1_080.0)));
        Display {
            area: all,
            all,
            scale: 1.0,
        }
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// Nothing that can be pressed is there: between the edge of the bar and its first sign.
    pub const EDGE: Point<Pixels> = point(px(17.0), px(24.0));

    #[gpui::test]
    fn the_bar_goes_with_the_mouse_until_it_is_let_go(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let view = &mut desk.view(cx);
        view.simulate_mouse_move(EDGE, None, Modifiers::none());
        desk.hand.move_to(EDGE, view);
        assert_eq!(desk.hand.places(), 0, "nobody has taken hold of it");

        desk.press(EDGE, view);
        desk.pull(EDGE + at(2.0, 1.0), view);
        assert_eq!(desk.hand.places(), 0, "a hand that clicks is not still");
        assert!(desk.is_held(view));
        for to in [at(9.0, 0.0), at(10.0, 0.0), at(900.0, 700.0)] {
            desk.pull(EDGE + to, view);
            assert_eq!(desk.hand.window().origin, to);
        }
        assert_eq!(desk.hand.places(), 3);

        desk.let_go(view);
        assert!(!desk.is_held(view));
        desk.hand.move_to(at(50.0, 60.0), view);
        assert_eq!(desk.hand.places(), 0);
    }

    /// Such as over a window that took the mouse. Then the bar must not stick to the pointer.
    #[gpui::test]
    fn the_bar_is_let_go_also_if_nobody_heard_of_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let view = &mut desk.view(cx);
        desk.press(EDGE, view);
        desk.pull(EDGE + at(20.0, 0.0), view);
        assert_eq!(desk.hand.places(), 1);
        desk.hand.let_go();
        assert!(!desk.is_held(view));
        goes_on(view);
        view.simulate_mouse_move(EDGE + at(40.0, 0.0), None, Modifiers::none());
        desk.hand.press_at(EDGE + at(60.0, 0.0)); // somewhere else
        desk.pull(EDGE + at(80.0, 0.0), view);
        assert_eq!(desk.hand.places(), 0);
        assert!(!desk.is_held(view));
        desk.let_go(view);

        desk.press(EDGE, view);
        assert!(desk.is_held(view));
        let hide = |bar: &mut Bar, _: &mut Window, cx: &mut Context<Bar>| bar.hidden(cx);
        desk.window.update(view, hide).unwrap();
        desk.hand.hide();
        desk.pull(at(300.0, 300.0), view);
        assert_eq!(desk.hand.places(), 0, "it has gone away meanwhile");
        assert!(!desk.is_held(view));
    }

    #[gpui::test]
    fn buttons_and_the_text_do_not_move_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.window.into(), "cal");
        cx.run_until_parked();
        let view = &mut desk.view(cx);
        let button = |name| view.debug_bounds(name).expect(name).center();
        let [first, second, go] = ["suggestion 0", "suggestion 1", "Do it"].map(button);
        for place in [at(90.0, 31.0), first, second, go] {
            desk.press(place, view);
            desk.pull(place + at(3.0, 0.0), view);
            desk.pull(place + at(0.0, 9.0), view);
            // Let go outside, or the button would do what it is there for.
            desk.pull(at(900.0, 700.0), view);
            assert!(!desk.is_held(view), "{place:?}");
            desk.let_go(view);
            assert_eq!(desk.hand.places(), 0, "{place:?}");
        }
    }

    /// The bar stops at the edge of a display and the pointer goes on, so it can come over the text.
    #[gpui::test]
    fn after_pulling_the_bar_the_person_writes_on(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.window.into(), "call the office");
        cx.run_until_parked();
        let view = &mut desk.view(cx);
        desk.press(EDGE, view);
        desk.pull(at(-70.0, 31.0), view);
        desk.pull(at(70.0, 31.0), view);
        assert!(desk.hand.places() > 0);
        desk.let_go(view);
        cx.simulate_input(desk.window.into(), "!");
        assert_eq!(desk.text(cx), "call the office!");
    }

    /// Otherwise the words from there to the end would be selected, and the next letter would replace them.
    #[gpui::test]
    fn a_click_beside_the_text_with_a_hand_that_shakes_selects_nothing(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.window.into(), "call the office");
        cx.run_until_parked();
        let view = &mut desk.view(cx);
        // The letters begin 5 points below its upper edge and end 5 above the lower one.
        let text = view.debug_bounds("the text").unwrap();
        let (above, below) = (text.top() + px(3.0), text.bottom() - px(3.0));
        for (beside, way) in [(above, px(3.0)), (below, px(-3.0))] {
            let [beside, on_it] = [beside, beside + way].map(|y| point(px(90.0), y));
            desk.press(beside, view);
            desk.pull(on_it, view);
            desk.let_go(view);
            assert_eq!(desk.hand.places(), 0);
            view.simulate_input("!");
        }
        assert_eq!(desk.text(cx), "call the office!!");

        // On the letters themselves, the mouse still selects.
        let view = &mut desk.view(cx);
        let line = |x| point(px(x), text.center().y);
        desk.press(line(300.0), view);
        desk.pull(line(60.0), view);
        desk.let_go(view);
        view.simulate_input("?");
        assert_eq!(desk.text(cx), "?");
    }
}
