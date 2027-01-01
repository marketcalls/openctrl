//! What is said to the window, and what it does with the answers.

use super::*;
use openctrl_core::editor::{Amount, Area, At, Spot, Use, Which};
use openctrl_picture::MarkId;

fn place(x: f32) -> Area {
    Area {
        x,
        y: 100.0,
        width: 40.0,
        height: 20.0,
    }
}

fn arrow_to(name: &str) -> Order {
    Order::Put {
        tool: Tool::Arrow,
        settings: Vec::new(),
        at: At::Named(name.into()),
    }
}

#[gpui::test]
fn orders_go_to_the_editor_one_after_the_other(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = vec![arrow_to("Book"), Order::Repeat(Which::Chosen)];
    let done = desk.hear(orders.clone(), cx);
    assert_eq!(done, Done::Changed("Arrow is repeated".into()));
    assert_eq!(desk.orders(), orders);
    assert_eq!(desk.sheet(cx).marks.len(), 2);
    assert_eq!(desk.hear(Vec::new(), cx), Done::Not(String::new()));
}

#[gpui::test]
fn one_sentence_is_one_step_to_take_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = vec![arrow_to("Book"), arrow_to("Your mail")];
    desk.hear(orders, cx);
    assert_eq!(desk.sheet(cx).marks.len(), 2);
    desk.keys(if super::super::MAC { "cmd-z" } else { "ctrl-z" }, cx);
    assert!(desk.sheet(cx).marks.is_empty());
    assert!(!desk.read(cx, |editor| editor.work.can_undo()));
}

#[gpui::test]
fn numbers_stand_on_the_places_and_the_rest_waits(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let places = Done::WhichPlace(vec![place(100.0), place(300.0)]);
    desk.will_answer(places.clone());
    let orders = vec![arrow_to("Save"), Order::Repeat(Which::Chosen)];
    assert_eq!(desk.hear(orders, cx), places);
    assert_eq!(desk.orders(), [arrow_to("Save")]);
    assert!(desk.shows("Number 1", cx) && desk.shows("Number 2", cx));
    assert!(!desk.shows("Number 3", cx));
    desk.click("Number 2", cx);
    assert!(!desk.shows("Number 1", cx));
    assert_eq!(desk.orders(), [Order::Repeat(Which::Chosen)], "it went on");
}

#[gpui::test]
fn a_number_can_be_said_or_typed(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let asks = Done::WhichPlace(vec![place(100.0), place(300.0)]);
    desk.will_answer(asks.clone());
    desk.hear(vec![arrow_to("Save")], cx);
    let answer = |desk: &Desk, number, cx: &mut TestAppContext| {
        desk.window
            .update(cx, |editor, window, cx| editor.answer(number, window, cx))
            .unwrap()
    };
    let wrong = Done::Not("Choose a number from 1 to 2.".into());
    assert_eq!(answer(&desk, 0, cx), wrong);
    assert_eq!(answer(&desk, 3, cx), wrong);
    assert!(desk.read(cx, PhotoWindow::asks), "the numbers stay");
    assert_eq!(answer(&desk, 1, cx), Done::Changed("Number 1".into()));
    assert!(matches!(answer(&desk, 1, cx), Done::Not(why) if !why.is_empty()));
    desk.will_answer(asks);
    desk.hear(vec![arrow_to("Save")], cx);
    desk.keys("2", cx);
    assert!(!desk.read(cx, PhotoWindow::asks));
}

#[gpui::test]
fn what_cannot_be_done_stops_the_rest(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let why = Done::Not("There is no “Sven” in this picture.".into());
    desk.will_answer(why.clone());
    let orders = vec![arrow_to("Sven"), Order::Delete(Which::Chosen)];
    assert_eq!(desk.hear(orders, cx), why);
    assert_eq!(desk.orders().len(), 1);
    assert!(desk.host.told.borrow().is_empty(), "the app answers itself");
}

#[gpui::test]
fn the_same_by_mouse_is_told_by_the_app(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.will_answer(Done::Not("Nothing to take back.".into()));
    desk.click("Undo", cx);
    assert_eq!(*desk.host.told.borrow(), ["Nothing to take back."]);
}

#[gpui::test]
fn a_question_about_marks_puts_numbers_on_them(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Shape, cx);
    desk.drag((100.0, 100.0), (200.0, 160.0), cx);
    desk.drag((300.0, 300.0), (400.0, 360.0), cx);
    desk.will_answer(Done::WhichMark(vec![MarkId(1), MarkId(2), MarkId(99)]));
    desk.hear(vec![Order::Delete(Which::Chosen)], cx);
    let one = desk.middle("Number 1", cx);
    assert_eq!(one, desk.at(150.0, 130.0, cx));
    assert!(!desk.shows("Number 3", cx), "that one is not there");
    desk.keys("escape", cx);
    assert!(!desk.shows("Number 1", cx));
}

#[gpui::test]
fn zoom_grid_and_snapping_are_heard_by_the_window(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    assert_eq!(
        desk.hear(vec![Order::Zoom(Some(Amount::To(2.0)))], cx),
        Done::Changed("200%".into())
    );
    assert!(desk.orders().is_empty());
    desk.hear(vec![Order::Zoom(None)], cx);
    desk.hear(vec![Order::Grid(true), Order::Snap(false)], cx);
    let ways = desk.ways(cx);
    assert!(ways.grid && !ways.snap);
    // The editor has to know it, too.
    assert_eq!(desk.orders(), [Order::Grid(true), Order::Snap(false)]);
}

#[gpui::test]
fn the_finished_picture_goes_to_the_app(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.view(cx).simulate_scale_factor_change(2.0);
    desk.hear(vec![Order::Zoom(Some(Amount::To(3.0)))], cx);
    desk.click("Copy", cx);
    desk.click("Send", cx);
    // Always in the size of the file, whatever the screen shows.
    let used = desk.host.used.borrow().clone();
    assert_eq!(used, [(Use::Copy, 780, 520), (Use::Insert, 780, 520)]);
    let done = desk.hear(vec![Order::Use(Use::Print)], cx);
    assert_eq!(done, Done::ForTheApp(Use::Print));
    assert_eq!(desk.host.used.borrow().len(), 3);
}

#[gpui::test]
fn the_editor_can_leave_an_order_to_the_app(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.will_answer(Done::ForTheApp(Use::Copy));
    desk.hear(vec![Order::Repeat(Which::Chosen)], cx);
    assert_eq!(desk.host.used.borrow().len(), 1);
}

#[gpui::test]
fn words_come_only_from_the_chosen_part(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.click_at((650.0, 410.0), cx);
    desk.hear(vec![Order::Use(Use::CopyWords)], cx);
    assert_eq!(*desk.host.used.borrow(), [(Use::CopyWords, 120, 34)]);
}

#[gpui::test]
fn the_title_tells_when_it_was_changed_and_saved(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let detail = |cx: &mut TestAppContext| desk.read(cx, PhotoWindow::detail);
    assert_eq!(detail(cx), "780 x 520, taken today at 10:42");
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (200.0, 200.0), cx);
    assert_eq!(detail(cx), "780 x 520, changed just now");
    desk.click("Save", cx);
    assert_eq!(detail(cx), "780 x 520, saved just now");
    desk.host.now.set([2027, 1, 1, 11, 5, 0]);
    assert_eq!(detail(cx), "780 x 520, saved today at 11:00");
}

#[gpui::test]
fn a_picture_that_could_not_be_saved_is_not_called_saved(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    *desk.host.answers.borrow_mut() =
        Err("The disk is full. Make some room, then save again.".into());
    desk.click("Save", cx);
    assert_eq!(
        *desk.host.told.borrow(),
        ["The disk is full. Make some room, then save again."]
    );
    let detail = desk.read(cx, PhotoWindow::detail);
    assert!(!detail.contains("saved"), "{detail}");
}

#[gpui::test]
fn closing_gives_the_picture_back_with_its_marks(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (200.0, 200.0), cx);
    let done = desk.hear(vec![Order::Use(Use::Close)], cx);
    let _ = done;
    cx.run_until_parked();
    let closed = desk.host.closed.borrow();
    assert_eq!(closed.len(), 1);
    assert_eq!(closed[0].marks.len(), 1);
}

#[gpui::test]
fn another_picture_takes_the_same_window(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.drag((100.0, 100.0), (200.0, 200.0), cx);
    desk.window
        .update(cx, |editor, window, cx| {
            editor.show(sheet(300, 200), window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(desk.host.closed.borrow()[0].marks.len(), 1);
    let detail = desk.read(cx, PhotoWindow::detail);
    assert_eq!(detail, "300 x 200, taken today at 10:42");
    assert!(!desk.shows("1, Arrow", cx));
}

#[gpui::test]
fn an_order_ends_the_words_that_are_being_typed(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    desk.write("Our cabin", cx);
    let order = Order::Move(
        Which::Chosen,
        openctrl_core::editor::Shift::To(At::Spot(Spot::Top)),
    );
    desk.hear(vec![order], cx);
    assert!(!desk.shows("words", cx));
    assert_eq!(desk.sheet(cx).marks[0].style.words, "Our cabin");
}

#[gpui::test]
fn whoever_works_on_does_not_have_to_answer(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.will_answer(Done::WhichPlace(vec![place(100.0), place(300.0)]));
    let orders = vec![arrow_to("Save"), Order::Delete(Which::Chosen)];
    desk.hear(orders, cx);
    desk.orders();
    desk.click_at((500.0, 50.0), cx);
    assert!(!desk.read(cx, PhotoWindow::asks));
    assert_eq!(desk.orders(), [], "what waited is forgotten");
}

#[gpui::test]
fn an_empty_text_is_not_kept_when_the_window_closes(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Text, cx);
    desk.click_at((200.0, 100.0), cx);
    assert!(desk.shows("words", cx));
    // As the button of the window does it.
    desk.window
        .update(cx, |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert!(desk.host.closed.borrow()[0].marks.is_empty());
}

#[gpui::test]
fn what_was_changed_during_the_saving_is_not_called_saved(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Shape, cx);
    desk.host.waits.set(true);
    desk.click("Save", cx);
    desk.drag((100.0, 100.0), (200.0, 160.0), cx);
    desk.host.waits.set(false);
    for answer in desk.host.waiting.take() {
        answer.send(Ok(())).unwrap();
    }
    cx.run_until_parked();
    let detail = desk.read(cx, PhotoWindow::detail);
    assert!(detail.contains("changed just now"), "{detail}");
}
