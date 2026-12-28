//! Stop means now, and the service hears about it.

use super::server::{Answer, Play};
use super::wire::{ALL, End, steps, words};
use super::*;
use std::time::{Duration, Instant};

const AT_ONCE: Duration = Duration::from_millis(100);
/// Until the service hears of it. Far less than the silence that would end the request anyway.
const SOON: Duration = Duration::from_secs(1);
const ONE: &str = "{\"steps\":[{\"do\":\"look\",\"n\":1}";

/// How long the quickest of three times took. A busy computer can make a single one late, but slow code makes all of them late.
fn quickest(mut time: impl FnMut() -> Duration) -> Duration {
    let first = time();
    (0..2).fold(first, |best, _| {
        if best < AT_ONCE {
            best
        } else {
            best.min(time())
        }
    })
}

/// Hands over one step and then says nothing more.
fn slow(speaks: Speaks) -> Answer {
    let mut events = steps(speaks, &[ONE], End::Finished);
    let step = events
        .iter()
        .position(|event| event.contains("look"))
        .unwrap();
    events.truncate(step + 1);
    Answer::stream(&events).then(Play::Hold)
}

/// Returns when the stop came, and when `ask` was back.
fn stop_after(connection: &Connection, time: Duration, steps: usize) -> (Instant, Instant) {
    let signal = Signal::default();
    let person = signal.clone();
    let stop = std::thread::spawn(move || {
        std::thread::sleep(time);
        person.stop();
        Instant::now()
    });
    let mut handed = 0;
    let end = connection.ask(&request(), &signal, &mut |_| {
        handed += 1;
        ControlFlow::Continue(())
    });
    let back = Instant::now();
    assert_eq!((handed, end), (steps, Err(AiTrouble::Stopped)));
    (stop.join().unwrap(), back)
}

#[test]
fn stop_ends_the_request_at_once_and_for_real() {
    for speaks in ALL {
        let time = quickest(|| {
            let server = Server::new([slow(speaks)]);
            let connection = connection(speaks, &server);
            let (stop, back) = stop_after(&connection, Duration::from_millis(150), 1);
            let gone = server.left();
            assert!(gone.saturating_duration_since(stop) < SOON, "{speaks:?}");
            back - stop
        });
        assert!(time < AT_ONCE, "{speaks:?}: {time:?}");
    }
}

#[test]
fn stop_also_ends_a_request_that_nobody_answers() {
    let time = quickest(|| {
        let server = Server::new([Answer::stream(&[]).then(Play::Hold)]);
        let connection = connection(Speaks::Anthropic, &server);
        let (stop, back) = stop_after(&connection, Duration::from_millis(150), 0);
        server.left();
        back - stop
    });
    assert!(time < AT_ONCE, "{time:?}");
}

#[test]
fn stop_also_ends_the_wait_before_a_second_try() {
    let time = quickest(|| {
        let busy = Answer::refusal(429, "{\"error\":{\"message\":\"Slow down.\"}}");
        let server = Server::new([busy.with("retry-after", "3")]);
        let connection = connection(Speaks::OpenAi, &server);
        let (stop, back) = stop_after(&connection, Duration::from_millis(300), 0);
        assert_eq!(server.seen().len(), 1);
        back - stop
    });
    assert!(time < AT_ONCE, "{time:?}");
}

#[test]
fn enough_ends_the_request_at_once_and_for_real() {
    for speaks in ALL {
        let time = quickest(|| {
            let server = Server::new([slow(speaks)]);
            let mut enough = Instant::now();
            let reply =
                connection(speaks, &server).ask(&request(), &Signal::default(), &mut |_| {
                    enough = Instant::now();
                    ControlFlow::Break(())
                });
            let time = enough.elapsed();
            assert_eq!(reply.unwrap().text, format!("{ONE}]}}"), "{speaks:?}");
            let gone = server.left();
            assert!(gone.saturating_duration_since(enough) < SOON, "{speaks:?}");
            time
        });
        assert!(time < AT_ONCE, "{speaks:?}: {time:?}");
    }
}

#[test]
fn after_a_stop_no_step_is_handed_over() {
    let all = "{\"steps\":[{\"do\":\"look\",\"n\":1},{\"do\":\"look\",\"n\":2},{\"do\":\"look\",\"n\":3}]}";
    for speaks in ALL {
        let server = Server::new([Answer::stream(&steps(speaks, &[all], End::Finished))]);
        let signal = Signal::default();
        let mut handed = 0;
        let end = connection(speaks, &server).ask(&request(), &signal, &mut |_| {
            handed += 1;
            signal.stop();
            ControlFlow::Continue(())
        });
        assert_eq!((handed, end), (1, Err(AiTrouble::Stopped)), "{speaks:?}");
    }
}

#[test]
fn a_task_that_was_stopped_before_sends_nothing() {
    let server = Server::new([Answer::stream(&words(
        Speaks::OpenAi,
        &["Yes."],
        End::Finished,
    ))]);
    let signal = Signal::default();
    signal.stop();
    let mut each = |_| ControlFlow::Continue(());
    let end = connection(Speaks::OpenAi, &server).ask(&request(), &signal, &mut each);
    assert_eq!(end, Err(AiTrouble::Stopped));
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(server.seen().len(), 0);
}

#[test]
fn a_pause_does_not_lose_the_reply() {
    let server = Server::new([Answer::stream(&steps(
        Speaks::Anthropic,
        &["{\"steps\":[{\"do\":\"look\",\"n\":1}]}"],
        End::Finished,
    ))]);
    let signal = Signal::default();
    signal.pause();
    let mut handed = 0;
    let end = connection(Speaks::Anthropic, &server).ask(&request(), &signal, &mut |_| {
        handed += 1;
        ControlFlow::Continue(())
    });
    assert!(end.is_ok());
    assert_eq!(handed, 1);
}
