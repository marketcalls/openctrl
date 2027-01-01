//! Taking the bar elsewhere with the mouse. On a Mac, GPUI hands the window to the system for that. On Windows it does nothing when it
//! is asked, so there openctrl moves the bar itself, step by step.
//!
//! Windows could also move it by its own means. Nobody has tried that here. It is meant for windows that come to the front, and the
//! bar must not: the keyboard would leave the app in which the person types.

use super::{Bar, BarEvent};
use crate::panel;
use gpui::{
    App, Context, Entity, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Styled, Window, canvas, px,
};

/// The system does it on a Mac and on Linux.
const BY_THE_SYSTEM: bool = !cfg!(target_os = "windows");

/// A hand that clicks is never quite still, so less than that, in points, moves nothing.
const STILL: Pixels = px(4.0);

pub(super) struct Drag {
    by_the_system: bool,
    /// Whether the button of the mouse is down now, as the system knows it.
    is_pressed: fn() -> bool,
    held: Option<Held>,
}

#[derive(Clone, Copy)]
struct Held {
    /// Where the person took hold of the window, in points from its top left corner.
    grip: Point<Pixels>,
    moves: bool,
}

impl Default for Drag {
    fn default() -> Drag {
        Drag {
            by_the_system: BY_THE_SYSTEM,
            is_pressed: panel::is_pressed,
            held: None,
        }
    }
}

impl Drag {
    pub(super) fn let_go(&mut self) {
        self.held = None;
    }
}

impl Bar {
    /// Whether the person has the bar in their hand. They can let go where nobody hears of it, so the system is asked as well.
    pub fn is_held(&self) -> bool {
        self.drag.held.is_some() && (self.drag.is_pressed)()
    }

    /// As on Windows, whatever computer runs the test.
    #[cfg(test)]
    pub fn moves_itself(&mut self, is_pressed: fn() -> bool) {
        self.drag.by_the_system = false;
        self.drag.is_pressed = is_pressed;
    }

    /// Not at a button or in the text, where pressing means something else.
    pub(super) fn drag(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        _: &mut Context<Self>,
    ) {
        if window.default_prevented() {
            return;
        }
        window.prevent_default(); // or GPUI would take the keyboard away from the text
        if self.drag.by_the_system {
            window.start_window_move();
        }
        self.drag.held = Some(Held {
            grip: event.position,
            moves: false,
        });
    }

    /// Whether the person holds the bar, also if it does not move yet.
    fn mouse_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) -> bool {
        let Some(held) = &mut self.drag.held else {
            return false;
        };
        // It was let go where nobody could hear of it.
        if !event.dragging() {
            self.drag.let_go();
            return false;
        }
        let way = event.position - held.grip;
        held.moves |= way.x.abs().max(way.y.abs()) >= STILL;
        if held.moves && !self.drag.by_the_system {
            cx.emit(BarEvent::Dragged(held.grip));
        }
        true
    }
}

/// Hears the mouse everywhere, because it can be faster than the window. What is in the bar does not hear of it meanwhile, or a hand
/// that shakes would select words: the text keeps the keyboard.
pub(super) fn follow_the_mouse(bar: Entity<Bar>) -> impl IntoElement {
    let listen = move |_, (), window: &mut Window, _: &mut App| {
        let moved = bar.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
            if phase.capture() && moved.update(cx, |bar, cx| bar.mouse_moved(event, cx)) {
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
mod tests {
    use super::*;
    use crate::bar::tests::FakeEngine;
    use crate::events::Events;
    use crate::home::tests::preferences;
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle, point};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Desk {
        window: WindowHandle<Bar>,
        pulls: Rc<RefCell<Vec<Point<Pixels>>>>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            let home = cx.update(|cx| preferences(Rc::default(), cx));
            let window = cx.add_window(|window, cx| {
                let engine = Rc::new(FakeEngine::default());
                let mut bar = Bar::new(engine, home, Ok(()), Events::new(false), window, cx);
                bar.moves_itself(|| true);
                bar.type_now(window, cx);
                bar
            });
            let pulls = Rc::new(RefCell::new(Vec::new()));
            let (seen, bar) = (pulls.clone(), window.root(cx).unwrap());
            cx.update(|cx| {
                cx.subscribe(&bar, move |_, event: &BarEvent, _| {
                    if let BarEvent::Dragged(grip) = event {
                        seen.borrow_mut().push(*grip);
                    }
                })
                .detach();
            });
            cx.run_until_parked();
            Desk { window, pulls }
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

        /// How often it was pulled since the last question, and always at this place.
        fn pulled(&self, grip: Point<Pixels>) -> usize {
            let pulls = self.pulls.take();
            assert!(pulls.iter().all(|pull| *pull == grip), "{pulls:?}");
            pulls.len()
        }
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    /// Nothing that can be pressed is there: between the edge of the bar and its first sign.
    const EDGE: (f32, f32) = (17.0, 24.0);

    #[gpui::test]
    fn the_bar_goes_with_the_mouse_until_it_is_let_go(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let view = &mut desk.view(cx);
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let grip = at(EDGE.0, EDGE.1);
        view.simulate_mouse_move(grip, None, none);
        assert_eq!(desk.pulled(grip), 0, "nobody has taken hold of it");

        view.simulate_mouse_down(grip, left, none);
        view.simulate_mouse_move(grip + at(2.0, 1.0), left, none);
        assert_eq!(desk.pulled(grip), 0, "a hand that clicks is not still");
        view.simulate_mouse_move(grip + at(9.0, 0.0), left, none);
        view.simulate_mouse_move(grip + at(1.0, 0.0), left, none); // the window has come after it
        view.simulate_mouse_move(at(-300.0, 700.0), left, none); // faster than the window
        assert_eq!(desk.pulled(grip), 3);

        view.simulate_mouse_up(grip, left, none);
        view.simulate_mouse_move(grip + at(50.0, 0.0), None, none);
        assert_eq!(desk.pulled(grip), 0);
    }

    /// Such as over a window that took the mouse. Then the bar must not stick to the pointer.
    #[gpui::test]
    fn the_bar_is_let_go_also_if_nobody_heard_of_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let view = &mut desk.view(cx);
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let grip = at(EDGE.0, EDGE.1);
        view.simulate_mouse_down(grip, left, none);
        view.simulate_mouse_move(grip + at(20.0, 0.0), left, none);
        assert_eq!(desk.pulled(grip), 1);
        view.simulate_mouse_move(grip + at(40.0, 0.0), None, none);
        view.simulate_mouse_move(grip + at(60.0, 0.0), left, none); // pressed somewhere else
        assert_eq!(desk.pulled(grip), 0);

        view.simulate_mouse_down(grip, left, none);
        desk.window
            .update(view, |bar, _, cx| bar.hidden(cx))
            .unwrap();
        view.simulate_mouse_move(grip + at(20.0, 0.0), left, none);
        assert_eq!(desk.pulled(grip), 0, "it has gone away meanwhile");
    }

    #[gpui::test]
    fn buttons_and_the_text_do_not_move_the_bar(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.window.into(), "cal");
        cx.run_until_parked();
        let view = &mut desk.view(cx);
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let button = |name| view.debug_bounds(name).expect(name).center();
        let [first, second, go] = ["suggestion 0", "suggestion 1", "Do it"].map(button);
        for place in [at(90.0, 31.0), first, second, go] {
            view.simulate_mouse_down(place, left, none);
            view.simulate_mouse_move(place + at(3.0, 0.0), left, none);
            view.simulate_mouse_move(place + at(0.0, 9.0), left, none);
            // Let go outside, or the button would do what it is there for.
            view.simulate_mouse_move(at(-300.0, 700.0), left, none);
            view.simulate_mouse_up(at(-300.0, 700.0), left, none);
            assert_eq!(desk.pulled(place), 0, "{place:?}");
        }
    }

    /// The bar stops at the edge of a display and the pointer goes on, so it can come over the text.
    #[gpui::test]
    fn after_pulling_the_bar_the_person_writes_on(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        cx.simulate_input(desk.window.into(), "call the office");
        cx.run_until_parked();
        let view = &mut desk.view(cx);
        let (left, none) = (MouseButton::Left, Modifiers::none());
        let grip = at(EDGE.0, EDGE.1);
        view.simulate_mouse_down(grip, left, none);
        view.simulate_mouse_move(at(70.0, 31.0), left, none);
        view.simulate_mouse_up(at(70.0, 31.0), left, none);
        assert_eq!(desk.pulled(grip), 1);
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
        let (left, none) = (MouseButton::Left, Modifiers::none());
        // The letters begin 5 points below its upper edge and end 5 above the lower one.
        let text = view.debug_bounds("the text").unwrap();
        let (above, below) = (text.top() + px(3.0), text.bottom() - px(3.0));
        for (beside, way) in [(above, px(3.0)), (below, px(-3.0))] {
            let [beside, on_it] = [beside, beside + way].map(|y| point(px(90.0), y));
            view.simulate_mouse_down(beside, left, none);
            view.simulate_mouse_move(on_it, left, none);
            view.simulate_mouse_up(on_it, left, none);
            assert_eq!(desk.pulled(beside), 0);
            view.simulate_input("!");
        }
        assert_eq!(desk.text(cx), "call the office!!");

        // On the letters themselves, the mouse still selects.
        let view = &mut desk.view(cx);
        let line = |x| point(px(x), text.center().y);
        view.simulate_mouse_down(line(300.0), left, none);
        view.simulate_mouse_move(line(60.0), left, none);
        view.simulate_mouse_up(line(60.0), left, none);
        view.simulate_input("?");
        assert_eq!(desk.text(cx), "?");
    }
}
