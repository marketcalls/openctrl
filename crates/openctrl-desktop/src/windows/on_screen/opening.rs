//! Waiting for what opens, and closing what is open.

use super::*;
use std::path::Path;

/// The steps of one reply all come from the same look, and one of them can open something.
#[test]
#[ignore = "needs a screen"]
fn a_wait_looks_at_what_is_in_front_by_now_and_nothing_else_does() {
    let mut bench = Bench::new();
    let look = bench.look();
    let ask = Action::Press(id(&look, Role::Button, "Ask"));
    assert_eq!(bench.run(&look, ask), Ok(None));
    bench.expect("pressed Ask");
    bench.windows.settle(LONG);
    let wait = Action::WaitFor("cannot be undone".into(), LONG);
    assert_eq!(bench.run(&look, wait), Ok(None));
    let name = id(&look, Role::TextField, "Name");
    let down = Action::Scroll {
        control: None,
        direction: Direction::Down,
        pages: 1.0,
    };
    for action in [Action::Key(name, keys("return", false)), down] {
        let found = bench.windows.find(&action, &look);
        assert!(matches!(found, Err(Trouble::LostFocus(_))), "{found:?}");
    }
    assert_eq!(bench.rest(), Vec::<String>::new());
}

#[test]
#[ignore = "needs a screen"]
fn a_window_that_never_looks_the_same_can_be_waited_for() {
    let mut bench = Bench::with("counting");
    let look = bench.look();
    for _ in 0..10 {
        let wait = Action::WaitFor("letters left".into(), LONG);
        assert_eq!(bench.run(&look, wait), Ok(None));
    }
}

#[test]
#[ignore = "needs a screen"]
fn an_app_that_asks_before_it_closes_is_noticed_wherever_it_asks() {
    let mut wrong = Vec::new();
    for special in ["asks_first", "asks_inside"] {
        let mut bench = Bench::with(special);
        let look = bench.look();
        let close = Action::CloseApp(look.front.name.clone());
        let start = Instant::now();
        let result = bench.run(&look, close);
        println!("{special} after {:?}", start.elapsed());
        let now = bench.look();
        let is_question = now.window.as_ref().is_some_and(|it| it.dialog)
            || now.controls.iter().any(|it| it.role == Role::Dialog);
        if result != Ok(Some("asks".into())) || !is_question {
            wrong.push(format!("{special}: {result:?} {:#?}", now.controls));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    // One that does nothing asks nothing.
    let mut bench = Bench::with("stays");
    let look = bench.look();
    let close = Action::CloseApp(look.front.name.clone());
    assert_eq!(bench.run(&look, close), Err(Trouble::Unclear));
}

#[test]
#[ignore = "needs a screen"]
fn an_app_with_a_process_for_each_window_is_closed_as_a_whole() {
    let (mut one, mut other) = (Bench::new(), Bench::new());
    // Not limited to one process. By this name it finds only windows of the test itself.
    let mut windows = Windows::new(Path::new(""));
    let look = windows.look(false).unwrap();
    assert_eq!(look.front.pid, other.app.id());
    let close = Action::CloseApp(look.front.name.clone());
    let target = windows.find(&close, &look).unwrap();
    assert_eq!(target.app.pid, other.app.id());
    let closed = windows.act(approve(&close, &target), &Signal::default());
    assert_eq!(closed, Ok(None));
    assert!(one.app.wait().unwrap().success());
    assert!(other.app.wait().unwrap().success());
}
