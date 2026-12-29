//! Waiting for what opens, and closing what is open.

use super::super::test_window;
use super::*;
use crate::closing;
use openctrl_core::screen::Place;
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

/// Scrolling sends and changes nothing, so it does not matter what else goes on in the window. Browsers even write into the
/// names of their tabs how much memory these use.
#[test]
#[ignore = "needs a screen"]
fn a_window_that_never_looks_the_same_can_be_scrolled() {
    let mut bench = Bench::with("counting");
    let look = bench.look();
    let line = id(&look, Role::Row, "Line 3");
    for control in [Some(line), None] {
        let scroll = Action::Scroll {
            control,
            direction: Direction::Down,
            pages: 0.8,
        };
        assert_eq!(bench.run(&look, scroll), Ok(None), "{control:?}");
    }
    // Whatever does something still needs what was judged.
    let send = Action::Press(id(&look, Role::Button, "Send"));
    let target = bench.windows.find(&send, &look).unwrap();
    thread::sleep(A_WHILE);
    let done = bench
        .windows
        .act(approve(&send, &target), &Signal::default());
    assert_eq!(done, Err(Trouble::Gone));
    assert!(!bench.rest().iter().any(|it| it.starts_with("pressed")));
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
    // "Click Save" goes to the window in front, whatever that is.
    for special in ["asks_first", "asks_inside"] {
        let mut bench = Bench::with(special);
        let look = bench.look();
        let before = bench.windows.in_front();
        assert!(before.is_some_and(|it| it.pid == bench.app.id()));
        let mut other = Bench::new();
        assert_ne!(other.windows.in_front(), before);
        assert_eq!(bench.windows.in_front(), None, "it is not in front");
        let close = Action::CloseApp(look.front.name.clone());
        assert_eq!(bench.run(&look, close), Ok(Some("asks".into())));
        let front = bench.windows.in_front();
        assert!(front.is_some(), "{special}: the question is behind");
        // A question of its own is another window, one inside is not.
        assert_eq!(front != before, special == "asks_first", "{special}");
    }
    // One that does nothing asks nothing, and the person learns how to end it.
    let mut bench = Bench::with("stays");
    let look = bench.look();
    let close = Action::CloseApp(look.front.name.clone());
    let still_open = Trouble::Failed(closing::still_open(&look.front, None));
    assert_eq!(bench.run(&look, close), Err(still_open));
}

/// To end it, everything else in the browser would have to go as well.
#[test]
#[ignore = "needs a screen"]
fn an_app_made_of_a_website_is_ended_by_force_only_if_nothing_goes_with_it() {
    let mut bench = Bench::with("website stays");
    let look = bench.look();
    let app = look.front.clone();
    assert_eq!(app.name, test_window::WEBSITE);
    let browser = system::Programs::default().running(app.pid).name;
    assert_ne!(browser, app.name);
    let end = Action::EndApp(app.name.clone());
    assert_eq!(bench.run(&look, end.clone()), Ok(None));
    assert!(!bench.app.wait().unwrap().success());
    // By the name of the browser as well, which has no window of its own. But that closes nothing.
    let mut bench = Bench::with("website stays");
    let look = bench.look();
    let close = Action::CloseApp(browser.clone());
    let not_running = Trouble::Failed("This app is not running.".into());
    assert_eq!(bench.run(&look, close), Err(not_running));
    let all = Action::EndApp(browser.clone());
    assert_eq!(bench.run(&look, all), Ok(None));
    assert!(!bench.app.wait().unwrap().success());

    let mut bench = Bench::with("website stays");
    assert_eq!(bench.press(Role::Button, "Steal the focus"), Ok(None));
    bench.expect("stolen Other");
    bench.windows.settle(LONG);
    let look = bench.look();
    let inside = Trouble::Failed(closing::runs_inside(&browser));
    assert_eq!(bench.run(&look, end), Err(inside));
    assert_eq!(bench.app.try_wait().unwrap(), None, "it still runs");
    let still_open = Trouble::Failed(closing::still_open(&app, Some(&browser)));
    let close = Action::CloseApp(app.name);
    assert_eq!(bench.run(&look, close), Err(still_open));
}

/// Whoever only speaks has no other way to a window that openctrl has made small.
#[test]
#[ignore = "needs a screen"]
fn a_minimized_window_is_told_as_such_and_comes_back() {
    let mut bench = Bench::new();
    assert_eq!(bench.press(Role::Button, "Steal the focus"), Ok(None));
    bench.expect("stolen Other");
    bench.windows.settle(LONG);
    let look = bench.look();
    let other = look.window.as_ref().unwrap();
    assert_eq!(
        (other.title.as_str(), other.minimized),
        ("Another window", false)
    );
    assert_eq!(look.others.len(), 1, "{:?}", look.others);
    assert!(!look.others[0].minimized);
    let small = Action::Arrange(other.id, Position::Minimized);
    assert_eq!(bench.run(&look, small), Ok(None));
    assert_eq!(bring(bench.handle, &Signal::default()), Ok(()));
    let now = bench.look();
    assert_eq!(now.window.as_ref().unwrap().title, TITLE);
    let [small] = &now.others[..] else {
        panic!("{:?}", now.others)
    };
    assert_eq!((small.id, small.minimized), (other.id, true));
    assert_eq!(small.place, Place::default());
    assert_eq!(bench.run(&now, Action::FocusWindow(small.id)), Ok(None));
    let back = bench.look();
    let window = back.window.as_ref().unwrap();
    assert_eq!((window.id, window.minimized), (other.id, false));
}

/// It runs in the program of the browser, and only its window says what it is.
#[test]
#[ignore = "needs a screen"]
fn an_app_made_of_a_website_is_closed_by_its_name_and_the_browser_stays() {
    let mut browser = Bench::new();
    let mut website = Bench::with("website");
    let mut windows = Windows::new(Path::new(""));
    let look = windows.look(false).unwrap();
    assert_eq!(look.front.pid, website.app.id());
    assert_eq!(look.front.name, test_window::WEBSITE);
    let close = Action::CloseApp(test_window::WEBSITE.into());
    let target = windows.find(&close, &look).unwrap();
    assert_eq!(target.app.pid, website.app.id());
    let closed = windows.act(approve(&close, &target), &Signal::default());
    assert_eq!(closed, Ok(None));
    assert!(website.app.wait().unwrap().success());
    assert_eq!(browser.app.try_wait().unwrap(), None);
    // The other way round.
    let website = Bench::with("website");
    assert_eq!(bring(browser.handle, &Signal::default()), Ok(()));
    let look = windows.look(false).unwrap();
    let close = Action::CloseApp(look.front.name.clone());
    let target = windows.find(&close, &look).unwrap();
    assert_eq!(target.app.pid, browser.app.id());
    let closed = windows.act(approve(&close, &target), &Signal::default());
    assert_eq!(closed, Ok(None));
    assert!(browser.app.wait().unwrap().success());
    assert!(system::is_visible(website.handle));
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
