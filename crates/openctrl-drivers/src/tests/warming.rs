//! A connection is ready before anybody asks, and says nothing about the person.

use super::server::Answer;
use super::wire::{ALL, End, words};
use super::*;
use std::time::{Duration, Instant};

#[test]
fn warming_up_sends_no_key_and_no_words_and_saves_a_connection() {
    for speaks in ALL {
        let server = Server::new([Answer::stream(&words(speaks, &["Yes."], End::Finished))]);
        let connection = connection(speaks, &server);
        let begin = Instant::now();
        connection.provider().warm_up();
        assert!(begin.elapsed() < Duration::from_millis(50), "{speaks:?}");
        server.wait_for(1);
        {
            let seen = server.seen();
            assert_eq!(
                (seen[0].method.as_str(), seen[0].path.as_str()),
                ("HEAD", "/")
            );
            assert_eq!(seen[0].text, "");
            let mut head: Vec<&str> = seen[0].head.keys().map(|name| name.as_str()).collect();
            head.sort();
            assert_eq!(head, ["accept", "host", "user-agent"], "{speaks:?}");
            assert!(!seen[0].head.values().any(|value| value.contains(KEY)));
        }
        // The answer has to be here before the line is free.
        std::thread::sleep(Duration::from_millis(50));
        ask(&connection).1.unwrap();
        let seen = server.seen();
        assert_eq!(seen[1].method, "POST");
        assert_eq!(seen[1].line, seen[0].line, "{speaks:?} opened another line");
    }
}
