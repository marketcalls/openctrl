//! How long a request takes to leave. Against the server in this folder, so it says nothing about the internet.
//!
//! One at a time, because the first request of a program is the slow one:
//! cargo test --release -p openctrl-drivers how_long_cold -- --ignored --nocapture
//! cargo test --release -p openctrl-drivers how_long_warm -- --ignored --nocapture

use super::server::Answer;
use super::wire::{ALL, End, words};
use super::*;
use std::time::{Duration, Instant};

fn measure(warm: bool) {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&words(speaks, &["Yes."], End::Finished))]);
        let connection = connection(speaks, &server);
        if warm {
            connection.provider().warm_up();
            server.wait_for(1);
            // As if the person needed this long to say something.
            std::thread::sleep(Duration::from_millis(200));
        }
        let mut times: Vec<_> = (0..200)
            .map(|_| {
                let begin = Instant::now();
                ask(&connection).1.unwrap();
                let arrived = server.seen().last().unwrap().at;
                arrived - begin
            })
            .collect();
        let first = times.remove(0);
        times.sort();
        let (middle, worst) = (times[times.len() / 2], times[times.len() - 1]);
        println!("{speaks:?}: first {first:?}, then usually {middle:?}, at most {worst:?}");
    }
}

#[test]
#[ignore = "measures, and proves nothing"]
fn how_long_cold() {
    measure(false);
}

#[test]
#[ignore = "measures, and proves nothing"]
fn how_long_warm() {
    measure(true);
}
