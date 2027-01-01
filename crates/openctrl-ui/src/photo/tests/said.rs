//! What is said to the window, and what it does with the answers.

use super::*;
use crate::photo::Author;
use futures::channel::oneshot;
use gpui::{Context, Window};
use openctrl_core::Wish;
use openctrl_core::editor::Setting;
use openctrl_core::editor::{Amount, Area, At, Form, Spot, Use, Which};
use openctrl_picture::{Kind, MarkId};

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
    assert_eq!(done.len(), 2);
    assert_eq!(done[1], Done::Changed("Arrow is repeated".into()));
    assert_eq!(desk.orders(), orders);
    assert_eq!(desk.sheet(cx).marks.len(), 2);
    assert!(desk.hear(Vec::new(), cx).is_empty());
}

#[gpui::test]
fn one_sentence_is_one_step_to_take_back(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = vec![arrow_to("Book"), arrow_to("Your mail")];
    desk.hear(orders, cx);
    assert_eq!(desk.sheet(cx).marks.len(), 2);
    desk.keys(
        if crate::editors::MAC {
            "cmd-z"
        } else {
            "ctrl-z"
        },
        cx,
    );
    assert!(desk.sheet(cx).marks.is_empty());
    assert!(!desk.read(cx, |editor| editor.work.can_undo()));
}

#[gpui::test]
fn numbers_stand_on_the_places_and_the_rest_waits(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let places = Done::WhichPlace(vec![place(100.0), place(300.0)]);
    desk.will_answer(places.clone());
    let orders = vec![arrow_to("Save"), Order::Repeat(Which::Chosen)];
    assert_eq!(desk.hear(orders, cx), [places]);
    assert_eq!(desk.orders(), [arrow_to("Save")]);
    assert!(desk.shows("Number 1", cx) && desk.shows("Number 2", cx));
    assert!(!desk.shows("Number 3", cx));
    desk.click("Number 2", cx);
    assert!(!desk.shows("Number 1", cx));
    assert_eq!(desk.orders(), [Order::Repeat(Which::Chosen)], "it went on");
    let went_on = desk.host.went_on.take();
    assert_eq!(went_on.len(), 1, "the app hears what came of it");
    assert_eq!(went_on[0].len(), 2);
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
    let wrong = [Done::Not("Choose a number from 1 to 2.".into())];
    assert_eq!(answer(&desk, 0, cx), wrong);
    assert_eq!(answer(&desk, 3, cx), wrong);
    assert!(desk.read(cx, PhotoWindow::asks), "the numbers stay");
    assert_eq!(answer(&desk, 1, cx), [Done::Changed("Number 1".into())]);
    assert!(matches!(&answer(&desk, 1, cx)[..], [Done::Not(why)] if !why.is_empty()));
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
    assert_eq!(desk.hear(orders, cx), [why]);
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
        [Done::Changed("200%".into())]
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
    assert_eq!(done, [Done::ForTheApp(Use::Print)]);
    assert_eq!(desk.host.used.borrow().len(), 3);
}

#[gpui::test]
fn words_come_only_from_the_chosen_part(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let copy = vec![Order::Use(Use::CopyWords)];
    desk.hear(copy.clone(), cx);
    desk.click_at((650.0, 410.0), cx);
    desk.hear(copy.clone(), cx);
    assert_eq!(
        *desk.host.words.borrow(),
        ["Heron cabin\nBook\nYour mail", "Book"]
    );
    assert!(
        desk.host.used.borrow().is_empty(),
        "nobody needs the picture"
    );
    // Where nothing can be read, the person hears that.
    let empty = Area {
        x: 10.0,
        y: 10.0,
        width: 30.0,
        height: 30.0,
    };
    let orders = vec![Order::Area(Form::Box, At::Area(empty)), copy[0].clone()];
    let done = desk.hear(orders, cx);
    assert!(matches!(&done[..], [_, Done::Not(why)] if why.contains("no words")));
    assert_eq!(desk.host.words.borrow().len(), 2);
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
    desk.hear(vec![Order::Use(Use::Close)], cx);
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
    let next = Rc::new(FakeHost::default());
    desk.window
        .update(cx, |editor, window, cx| {
            editor.show(sheet(300, 200).into(), next.clone(), window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(desk.host.closed.borrow()[0].marks.len(), 1);
    desk.click("Copy", cx);
    assert!(desk.host.used.borrow().is_empty(), "that picture is gone");
    assert_eq!(*next.used.borrow(), [(Use::Copy, 300, 200)]);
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

/// The editor forgets its question with the first pull, so no number may stand there that nobody hears any more.
#[gpui::test]
fn whoever_pulls_a_slider_does_not_have_to_answer(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    desk.take(Tool::Arrow, cx);
    desk.will_answer(Done::WhichPlace(vec![place(100.0), place(300.0)]));
    desk.hear(vec![arrow_to("Save"), arrow_to("Book")], cx);
    assert!(desk.shows("Number 1", cx));
    let width = Order::Set {
        which: Which::Chosen,
        settings: vec![Setting::Width(Amount::To(9.0))],
    };
    desk.window
        .update(cx, |editor, window, cx| {
            editor.steer("Width", width, window, cx)
        })
        .unwrap();
    cx.run_until_parked();
    assert!(!desk.shows("Number 1", cx));
    assert!(!desk.read(cx, PhotoWindow::asks));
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

/// Every order that changes the picture, whatever stands between them, and nothing of what only the window shows.
#[gpui::test]
fn one_undo_takes_back_a_whole_sentence(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let marks = |desk: &Desk, cx: &mut TestAppContext| desk.sheet(cx).marks.len();
    desk.hear(vec![arrow_to("Book")], cx);
    let orders = vec![
        arrow_to("Book"),
        Order::Grid(true),
        arrow_to("Heron cabin"),
        arrow_to("Your mail"),
    ];
    assert_eq!(desk.hear(orders, cx).len(), 4);
    assert_eq!(marks(&desk, cx), 4);
    desk.hear(vec![Order::Undo(1)], cx);
    assert_eq!(marks(&desk, cx), 1, "the sentence before it stays");
    assert!(desk.ways(cx).grid);
}

#[gpui::test]
fn whoever_says_the_place_gets_what_they_have_ordered(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let orders = vec![arrow_to("Sven"), Order::Grid(true)];
    let says_where = |desk: &Desk, cx: &mut TestAppContext| {
        desk.window
            .update(cx, |editor, window, cx| {
                editor.goes_to(&At::Named("Book".into()), window, cx)
            })
            .unwrap()
    };
    assert_eq!(says_where(&desk, cx), None, "nobody wants to know");
    let done = desk.hear(orders.clone(), cx);
    assert!(matches!(&done[..], [Done::Not(why)] if why.contains("Sven")));
    assert!(!desk.ways(cx).grid);
    let done = says_where(&desk, cx).unwrap();
    assert!(
        matches!(done[..], [Done::Changed(_), Done::Changed(_)]),
        "{done:?}"
    );
    assert_eq!(desk.sheet(cx).marks.len(), 1);
    assert!(desk.ways(cx).grid, "and the rest");
    assert_eq!(says_where(&desk, cx), None, "only once");
    // Whoever does something else has forgotten about it.
    desk.hear(orders, cx);
    desk.hear(vec![Order::Grid(false)], cx);
    assert_eq!(says_where(&desk, cx), None);
}

#[gpui::test]
fn numbers_stand_on_everything_with_a_name(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let show = |desk: &Desk, cx: &mut TestAppContext| {
        let show = |editor: &mut PhotoWindow, _: &mut Window, cx: &mut Context<PhotoWindow>| {
            editor.show_numbers(cx)
        };
        let done = desk.window.update(cx, show).unwrap();
        cx.run_until_parked();
        done
    };
    assert!(matches!(show(&desk, cx), Done::WhichPlace(places) if places.len() == 3));
    assert!(desk.shows("Number 3", cx));
    // From the top left: the text, then the field, then the button.
    desk.click("Number 3", cx);
    assert!(!desk.shows("Number 1", cx));
    let book = desk.read(cx, |editor| editor.chosen_area().unwrap());
    assert_eq!((book.x, book.y, book.width), (600.0, 400.0, 120.0));
    // With something that has no place yet, the number is the place.
    desk.hear(vec![arrow_to("Sven")], cx);
    show(&desk, cx);
    desk.click("Number 1", cx);
    let sheet = desk.sheet(cx);
    let Kind::Arrow { to, .. } = &sheet.marks[0].kind else {
        panic!("{:?}", sheet.marks);
    };
    assert!(to.y > 300.0 && to.y < 350.0 && to.x < 180.0, "{to:?}");
}

#[gpui::test]
fn a_picture_without_names_has_no_numbers(cx: &mut TestAppContext) {
    let mut plain = sheet(300, 200);
    plain.things = Vec::new().into();
    let desk = Desk::with(plain, FakeHost::default(), cx);
    let show = |editor: &mut PhotoWindow, _: &mut Window, cx: &mut Context<PhotoWindow>| {
        editor.show_numbers(cx)
    };
    let done = desk.window.update(cx, show).unwrap();
    assert!(matches!(done, Done::Not(why) if why.contains("top left corner")));
    assert!(!desk.read(cx, PhotoWindow::asks));
}

/// Loading them takes a second, and nobody has to wait for that to see the picture.
#[gpui::test]
fn the_picture_is_there_before_the_fonts(cx: &mut TestAppContext) {
    let (loaded, loads) = oneshot::channel();
    let fonts = cx.update(|cx| cx.spawn(async move |_| loads.await.ok()).shared());
    let (sheet, host) = (sheet(780, 520), FakeHost::default());
    let desk = Desk::open(sheet, Letters::none(), fonts, host, cx);
    let shown = |cx: &mut TestAppContext| {
        desk.window
            .read_with(cx, |editor, cx| {
                let shown = editor.screen.read(cx).shown();
                shown.map(|shown| shown.picture.id)
            })
            .unwrap()
    };
    let before = shown(cx);
    assert!(before.is_some());
    let words = Setting::Words("Our cabin".into());
    let text = Order::Put {
        tool: Tool::Text,
        settings: vec![words],
        at: At::Spot(Spot::Middle),
    };
    desk.hear(vec![text, Order::Use(Use::Copy)], cx);
    assert!(
        desk.host.used.borrow().is_empty(),
        "the words would not be on it"
    );
    loaded.send(letters()).ok().unwrap();
    cx.run_until_parked();
    assert_ne!(shown(cx), before, "it is drawn with them");
    assert_eq!(desk.host.used.borrow().len(), 1);
}

/// Or somebody would get a picture on which something is still to be hidden.
#[gpui::test]
fn it_is_sent_only_after_everything_before_has_worked(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let send = |desk: &Desk, cx: &mut TestAppContext| {
        let to_mara = Some(Wish::from("send it to Mara"));
        let orders = vec![arrow_to("Book")];
        desk.window
            .update(cx, |editor, window, cx| {
                editor.hear_and_send(orders, to_mara, Author::Person, window, cx)
            })
            .unwrap();
        cx.run_until_parked();
        desk.host.sent.take()
    };
    let to_mara = [("send it to Mara".to_string(), 780)];
    assert_eq!(send(&desk, cx), to_mara);
    desk.will_answer(Done::Not("It does not work.".into()));
    assert_eq!(send(&desk, cx), []);
    // A number goes on with it, but nobody who does something else is surprised by it later.
    let asks = Done::WhichPlace(vec![place(100.0), place(300.0)]);
    desk.will_answer(asks.clone());
    assert_eq!(send(&desk, cx), []);
    desk.click("Number 2", cx);
    assert_eq!(desk.host.sent.take(), to_mara);
    desk.will_answer(asks.clone());
    assert_eq!(send(&desk, cx), []);
    desk.click_at((500.0, 50.0), cx);
    desk.will_answer(asks);
    desk.hear(vec![arrow_to("Save")], cx);
    desk.click("Number 1", cx);
    assert_eq!(desk.host.sent.take(), []);
}

/// Whatever stands between its orders: what only the window shows, a question, a place that is not there, or a step back.
#[gpui::test]
fn undo_and_redo_go_over_a_whole_sentence(cx: &mut TestAppContext) {
    let desk = Desk::new(cx);
    let marks = |desk: &Desk, cx: &mut TestAppContext| desk.sheet(cx).marks.len();
    let goes = |desk: &Desk, order: Order, cx: &mut TestAppContext| {
        desk.hear(vec![order], cx);
        marks(desk, cx)
    };
    let back_and_forth = |desk: &Desk, before: usize, cx: &mut TestAppContext| {
        let all = marks(desk, cx);
        assert_eq!(goes(desk, Order::Undo(1), cx), before);
        assert_eq!(goes(desk, Order::Redo(1), cx), all);
    };
    desk.hear(vec![arrow_to("Book")], cx);
    // A number, and more after that.
    desk.hear(
        vec![arrow_to("Book"), Order::Grid(true), arrow_to("Your mail")],
        cx,
    );
    back_and_forth(&desk, 1, cx);
    desk.will_answer(Done::Changed("Something else".into()));
    desk.will_answer(Done::WhichPlace(vec![place(100.0), place(300.0)]));
    desk.hear(
        vec![
            Order::Grid(false),
            arrow_to("Save"),
            arrow_to("Book"),
            Order::Grid(true),
            arrow_to("Book"),
        ],
        cx,
    );
    desk.click("Number 1", cx);
    assert_eq!(marks(&desk, cx), 5);
    back_and_forth(&desk, 3, cx);
    // The first of them is done before somebody has to say where the second one goes.
    desk.hear(
        vec![arrow_to("Book"), arrow_to("Sven"), arrow_to("Book")],
        cx,
    );
    assert_eq!(marks(&desk, cx), 6);
    desk.window
        .update(cx, |editor, window, cx| {
            editor.goes_to(&At::Named("Your mail".into()), window, cx)
        })
        .unwrap();
    assert_eq!(marks(&desk, cx), 8);
    back_and_forth(&desk, 5, cx);
    // What was before it is taken back, and the rest is one step.
    desk.hear(
        vec![
            Order::Undo(1),
            arrow_to("Book"),
            Order::Grid(false),
            arrow_to("Book"),
        ],
        cx,
    );
    assert_eq!(marks(&desk, cx), 7);
    back_and_forth(&desk, 5, cx);
    assert_eq!(goes(&desk, Order::Undo(4), cx), 0);
}
