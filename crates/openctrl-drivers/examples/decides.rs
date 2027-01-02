//! Tries the services for decisions with a real key, two small questions each. The window and the order are made up, and nothing on the
//! screen moves.
//!
//! `GEMINI_API_KEY=... cargo run -p openctrl-drivers --example decides -- [SOURCE ...]`
//!
//! The keys come from `GEMINI_API_KEY`, `OPENAI_API_KEY` and `OPENROUTER_API_KEY`. A source is named as in `settings.json`: `gemini`,
//! `openai`, `gemini_over_openrouter`, `openai_over_openrouter` or `jev_over_openrouter`. Without one it tries each one that has a key.
//! It prints what was picked, how sure that is, whether that is enough, the time and the cost. Never the key. A source costs far less
//! than a cent.

use openctrl_core::ai::{
    AiTrouble, DecisionModel, DecisionRequest, Entry, Goal, Pick, Sure, Usage,
};
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use openctrl_core::privacy::Masked;
use openctrl_core::screen::{ControlId, Signal};
use openctrl_drivers::{DecisionService, Provider};
use std::time::{Duration, Instant};

/// So that the time is that of the question. In openctrl the line is open, too, before anybody has finished speaking.
const TO_OPEN_THE_LINE: Duration = Duration::from_secs(2);
const RIGHT: ControlId = ControlId(3);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let named: Vec<String> = std::env::args().skip(1).collect();
    let sources: Vec<DecisionsFrom> = match &named[..] {
        [] => DecisionsFrom::ALL.into(),
        named => {
            let source = |name: &String| serde_json::from_value(name.as_str().into());
            named.iter().map(source).collect::<Result<_, _>>()?
        }
    };
    let mut tried = 0;
    for from in sources {
        let variable = variable(from.key());
        match std::env::var(variable)
            .ok()
            .filter(|key| !key.trim().is_empty())
        {
            Some(key) => try_it(&DecisionService::new(from, &key)),
            None if named.is_empty() => continue,
            None => println!("{}: there is no key in {variable}", from.name()),
        }
        tried += 1;
    }
    match tried {
        0 => Err("GEMINI_API_KEY, OPENAI_API_KEY or OPENROUTER_API_KEY has to hold a key".into()),
        _ => Ok(()),
    }
}

fn variable(key: KeyOf) -> &'static str {
    match key {
        KeyOf::Google => "GEMINI_API_KEY",
        KeyOf::OpenAi => "OPENAI_API_KEY",
        KeyOf::OpenRouter => "OPENROUTER_API_KEY",
    }
}

fn window() -> DecisionRequest {
    let controls = [
        "Button \"New letter\"",
        "Button \"Reply\"",
        "Button \"Unread\"",
        "Button \"Attachments\"",
        "Field \"Search the letters\"",
    ];
    let controls = (1..).zip(controls).map(|(number, text)| Entry {
        control: ControlId(number),
        text: Masked::fixed(text),
    });
    DecisionRequest {
        order: Masked::fixed("show only the letters that I have not read yet"),
        done: vec![],
        controls: controls.collect(),
    }
}

fn try_it(service: &DecisionService) {
    let from = service.from();
    println!("{} ({} is enough)", from.name(), from.sure_from());
    Provider::of_key(from.key()).warm_up();
    std::thread::sleep(TO_OPEN_THE_LINE);
    let (window, signal) = (window(), Signal::default());
    tell(from, "Next press", || {
        let picked = service.pick(&window, Goal::Next, &signal)?;
        Ok((picked.pick, String::new(), picked.usage))
    });
    tell(from, "Sort first", || {
        let sorted = service.sort(&window, &signal)?;
        let who = match sorted.who.if_sure(from) {
            Some(who) => format!(", for: {who:?}"),
            None => ", for: nobody for sure".into(),
        };
        Ok((sorted.pick, who, sorted.usage))
    });
}

fn tell(
    from: DecisionsFrom,
    what: &str,
    ask: impl FnOnce() -> Result<(Sure<Pick>, String, Usage), AiTrouble>,
) {
    let begin = Instant::now();
    let answer = ask();
    let time = begin.elapsed().as_millis();
    match answer {
        Ok((pick, who, usage)) => {
            let is_right = match pick.if_sure(from) {
                Some(Pick::Press(RIGHT)) => "right",
                Some(_) => "WRONG",
                None => "not sure enough, so the AI would get it",
            };
            let cost = usage.dollars.unwrap_or_default();
            let sent = usage.sent_tokens;
            println!("  {what}: {is_right}{who}, {pick:?}, {time} ms, {sent} tokens, ${cost:.6}");
        }
        Err(trouble) => println!("  {what}: {trouble:?}, {time} ms"),
    }
}
