//! Everything against a small server on this computer. No test asks a real service.

mod failures;
mod gemini;
mod logs;
mod offers;
mod replies;
mod requests;
pub(crate) mod server;
mod sight;
mod speed;
mod stopping;
mod thinking;
mod usage;
mod warming;
mod wire;

use crate::Connection;
use crate::provider::{Provider, Speaks};
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Thought, Turn};
use openctrl_core::privacy::{Masked, PictureKind};
use openctrl_core::screen::Signal;
use server::Server;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};
use url::Url;

/// Never looks like a real key, and is easy to find where it does not belong.
const KEY: &str = "a-key-that-nobody-may-see";

fn connection(speaks: Speaks, server: &Server) -> Connection {
    let provider = Provider {
        name: "Test".into(),
        speaks,
        address: Url::parse(&server.address).unwrap(),
    };
    let model = match speaks {
        Speaks::Anthropic => "claude-haiku-5-5",
        Speaks::OpenAi => "gpt-6-luna",
        _ => "maker/model",
    };
    Connection::new(provider, KEY, model)
}

fn request() -> Request {
    Request {
        rules: Some(Masked::fixed("Work with care.")),
        turns: vec![
            Turn::Person(Masked::fixed("Save this file.")),
            Turn::Screen(Masked::fixed("[7] button Save")),
        ],
        ..Request::default()
    }
}

/// Everything that is handed over, and what comes of it in the end.
fn ask(connection: &Connection) -> (Vec<Step>, Result<Reply, AiTrouble>) {
    let mut steps = vec![];
    let end = connection.ask(&request(), &Signal::default(), &mut |step| {
        steps.push(step);
        ControlFlow::Continue(())
    });
    (steps, end)
}

/// For what comes in the background.
fn wait_until(fine: impl Fn() -> bool) -> bool {
    let begin = Instant::now();
    while !fine() {
        if begin.elapsed() > Duration::from_secs(5) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    true
}
