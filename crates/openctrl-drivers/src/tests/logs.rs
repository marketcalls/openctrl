//! The provider library writes whole requests and replies into its logs. Nobody may ever hear them.

use super::server::Answer;
use super::wire::{ALL, End, steps};
use super::*;
use std::fmt::{Debug, Write};
use std::sync::Mutex;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Metadata, Subscriber};

static HEARD: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Wants to hear everything, as somebody could add one to look for a fault.
struct Listener;

struct Words(String);

impl Visit for Words {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let _ = write!(self.0, "{field}: {value:?} ");
    }
}

fn hear(record: impl FnOnce(&mut Words)) {
    let mut words = Words(String::new());
    record(&mut words);
    HEARD.lock().unwrap().push(words.0);
}

impl Subscriber for Listener {
    fn enabled(&self, _: &Metadata) -> bool {
        true
    }

    fn new_span(&self, span: &Attributes) -> Id {
        hear(|words| span.record(words));
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, values: &Record) {
        hear(|words| values.record(words));
    }

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, event: &Event) {
        hear(|words| event.record(words));
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

#[test]
fn whoever_listens_to_the_logs_hears_nothing_of_a_request_or_a_reply() {
    tracing::subscriber::set_global_default(Listener).unwrap();
    let text = "{\"steps\":[{\"do\":\"done\",\"text\":\"Saved.\",\"n\":1}]}";
    for speaks in ALL {
        let server = Server::new([Answer::stream(&steps(speaks, &[text], End::Finished))]);
        ask(&connection(speaks, &server)).1.unwrap();
    }
    let heard = HEARD.lock().unwrap();
    let words = heard.iter().filter(|heard| heard.contains("Save"));
    assert_eq!(heard.len(), 0, "{} of them hold words", words.count());
}
