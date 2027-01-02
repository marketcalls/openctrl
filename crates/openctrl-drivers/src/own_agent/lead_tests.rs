//! Agents that carry out a task in their own loop. They are made up, but they reach the tool of openctrl in the real way. The last
//! test is with the real ones, and nobody runs it by accident.

use super::acp::{self, Session, offered};
use super::pool::{How, Pool, Running, Wire};
use super::tool::{self, Tool};
use super::words::{Part, rules};
use super::*;
use openctrl_core::action::Action;
use openctrl_core::ai::Turn;
use openctrl_core::privacy::Masked;
use openctrl_core::screen::ControlId;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

const BOTH: [AgentKind; 2] = [AgentKind::Antigravity, AgentKind::OpenCode];
const A_WHILE: Duration = Duration::from_secs(5);

// The program

/// One conversation, as the program sees it.
struct Acts {
    kind: AgentKind,
    hears: Receiver<Value>,
    says: Sender<Value>,
    at: String,
    allowed: String,
    calls: usize,
}

const NUMBER: &str = "a-session";

fn choices(kind: AgentKind) -> Value {
    let one = |value: &str| json!({"value": value, "name": format!("The {value}")});
    let mut all = vec![
        json!({"id": "model", "currentValue": "b-model", "options": [one("a-model"), one("b-model")]}),
    ];
    all.push(match kind {
        AgentKind::OpenCode => {
            json!({"id": "mode", "options": [one("build"), one("openctrl")]})
        }
        _ => json!({"id": "depth", "category": "thought_level", "options": [one("low"), one("high")]}),
    });
    json!({"sessionId": NUMBER, "configOptions": all})
}

fn update(what: Value) -> Value {
    json!({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": NUMBER, "update": what}})
}

fn commands(names: &[&str]) -> Value {
    let all: Vec<_> = names.iter().map(|name| json!({"name": name})).collect();
    update(json!({"sessionUpdate": "available_commands_update", "availableCommands": all}))
}

impl Acts {
    /// Until it is ready for a task.
    fn begins(kind: AgentKind, hears: Receiver<Value>, says: Sender<Value>) -> Acts {
        let mut acts = Acts {
            kind,
            hears,
            says,
            at: String::new(),
            allowed: String::new(),
            calls: 0,
        };
        // The first line was sent when it was started.
        acts.tell(json!({"jsonrpc": "2.0", "id": 1, "result": {"protocolVersion": 1}}));
        let new = acts.hear("session/new");
        let place = &new["params"]["mcpServers"][0];
        acts.at = place["url"].as_str().unwrap().to_string();
        acts.allowed = place["headers"][0]["value"].as_str().unwrap().to_string();
        acts.answer(&new, choices(kind));
        if kind == AgentKind::Antigravity {
            acts.tell(commands(&["compact", "plan"]));
        }
        acts
    }

    fn tell(&self, line: Value) {
        let _ = self.says.send(line);
    }

    fn answer(&self, line: &Value, result: Value) {
        self.tell(json!({"jsonrpc": "2.0", "id": line["id"], "result": result}));
    }

    /// The next line of this kind. Whatever is chosen before is there.
    fn hear(&self, method: &str) -> Value {
        loop {
            let line = self.hears.recv_timeout(A_WHILE).expect(method);
            if line["method"] == method {
                return line;
            }
            if line["method"] == "session/set_config_option" {
                self.answer(&line, choices(self.kind));
            }
        }
    }

    /// The task, with its number.
    fn task(&self) -> (Value, String) {
        let line = self.hear("session/prompt");
        let words = line["params"]["prompt"].to_string();
        (line, words)
    }

    fn name(&self, tool: &str) -> String {
        match self.kind {
            AgentKind::OpenCode => format!("openctrl_{tool}"),
            _ => format!("mcp_openctrl_{tool}"),
        }
    }

    fn announces(&mut self, tool: &str) {
        self.calls += 1;
        let call = format!("call-{}", self.calls);
        self.tell(update(
            json!({"sessionUpdate": "tool_call", "toolCallId": call, "name": tool}),
        ));
    }

    /// Without saying so first.
    fn sends(&self, steps: Value) -> Value {
        let call = json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call",
            "params": {"name": tool::NAME, "arguments": {"steps": steps}}});
        post(&self.at, &self.allowed, &call).1
    }

    /// What it hears of its steps.
    fn calls(&mut self, steps: Value) -> String {
        self.announces(&self.name(tool::NAME));
        self.sends(steps)["result"]["content"].to_string()
    }

    fn writes(&self, words: &str) {
        let text = json!({"type": "text", "text": words});
        self.tell(update(
            json!({"sessionUpdate": "agent_message_chunk", "content": text}),
        ));
    }

    fn ends(&self, task: &Value) {
        self.answer(task, json!({"stopReason": "end_turn"}));
    }

    /// Until openctrl leaves.
    fn waits(&self) -> Vec<Value> {
        self.hears.iter().collect()
    }
}

fn post(at: &str, allowed: &str, body: &Value) -> (String, Value) {
    let head = format!("Authorization: {allowed}\r\n");
    send(at, "POST", &head, &body.to_string())
}

/// The first line of the answer, and what came with it.
fn send(at: &str, method: &str, head: &str, body: &str) -> (String, Value) {
    let host = at.trim_start_matches("http://").trim_end_matches('/');
    let mut line = TcpStream::connect(host).unwrap();
    let length = body.len();
    let all = format!(
        "{method} / HTTP/1.1\r\nHost: {host}\r\n{head}Content-Length: {length}\r\n\r\n{body}"
    );
    line.write_all(all.as_bytes()).unwrap();
    let mut answer = String::new();
    let _ = line.read_to_string(&mut answer);
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or_default();
    let number = head.lines().next().unwrap_or_default().to_string();
    (number, serde_json::from_str(body).unwrap_or_default())
}

type Plays = dyn Fn(usize, Acts) + Send + Sync;

fn how(steps: Value) -> How {
    How {
        model: "a-model".into(),
        thought: Thought::Little,
        rules: "Rules.".into(),
        steps,
    }
}

fn pool(kind: AgentKind, plays: Arc<Plays>) -> (Arc<Pool>, Arc<AtomicUsize>) {
    let started = Arc::new(AtomicUsize::new(0));
    let count = started.clone();
    let start = move |how: &How| {
        let number = count.fetch_add(1, Ordering::SeqCst);
        let (send, hears) = channel();
        let (says, lines) = channel();
        let plays = plays.clone();
        thread::spawn(move || plays(number, Acts::begins(kind, hears, says)));
        let tool = Tool::open(how.steps.clone()).unwrap();
        let session = Session::new(kind, how, Path::new("/somewhere"), &tool);
        let mut running = Running::with(send, lines, Box::new(session));
        running.kind = Some(kind);
        running.tool = Some(tool);
        Ok(running)
    };
    (Pool::new(start, Duration::from_secs(60)), started)
}

fn playing(
    kind: AgentKind,
    plays: impl Fn(usize, Acts) + Send + Sync + 'static,
) -> (OwnAgent, Arc<AtomicUsize>) {
    let (pool, started) = pool(kind, Arc::new(plays));
    (OwnAgent::with(kind, "a-model", pool), started)
}

// The task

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

/// The task goes on after this reply.
fn next(request: &mut Request, reply: &str, screen: &'static str) {
    let reply: &'static str = reply.to_string().leak();
    request.turns.push(Turn::Ai(Masked::fixed(reply)));
    request.turns.push(Turn::Screen(Masked::fixed(screen)));
}

fn ask(agent: &OwnAgent, request: &Request) -> (Vec<Step>, Result<Reply, AiTrouble>) {
    ask_with(agent, request, &Signal::default())
}

fn ask_with(
    agent: &OwnAgent,
    request: &Request,
    signal: &Signal,
) -> (Vec<Step>, Result<Reply, AiTrouble>) {
    let mut steps = vec![];
    let end = agent.ask(request, signal, &mut |step| {
        steps.push(step);
        ControlFlow::Continue(())
    });
    (steps, end)
}

fn press(control: u32) -> Step {
    Step::Do(Action::Press(ControlId(control)))
}

const PRESSED: &str = r#"{"steps":[{"do":"press","control":7,"n":1}]}"#;

/// Google allows Antigravity to use a tool of openctrl, but not that openctrl uses it as a mere way to its models. So it gets the
/// task once, and after that only what came of its own steps.
#[test]
fn a_task_is_one_conversation() {
    for kind in BOTH {
        let (tells, told) = channel();
        let tells = Mutex::new(tells);
        let (agent, started) = playing(kind, move |_, mut acts| {
            let (_, words) = acts.task();
            acts.writes("I will save it now.");
            let answer = acts.calls(json!([{"do": "press", "control": 7}]));
            let _ = tells.lock().unwrap().send((words, answer));
            acts.calls(json!([{"do": "done", "text": "Saved."}]));
            assert!(
                acts.waits()
                    .iter()
                    .all(|line| line["method"] != "session/prompt")
            );
        });
        let mut request = request();
        let (steps, end) = ask(&agent, &request);
        assert_eq!(steps, [press(7)], "{kind:?}");
        let reply = end.unwrap().text;
        assert_eq!(reply, PRESSED, "{kind:?}");
        next(&mut request, &reply, "It says that it is saved.");
        let (steps, _) = ask(&agent, &request);
        assert_eq!(steps, [Step::Done("Saved.".into())], "{kind:?}");
        let (task, answer) = told.recv_timeout(A_WHILE).unwrap();
        assert!(task.contains("Save this file.") && task.contains("[7] button Save"));
        assert!(answer.contains("It says that it is saved."), "{answer}");
        for known in ["Save this file.", "[7] button Save", "press"] {
            assert!(!answer.contains(known), "it knows that already: {answer}");
        }
        assert_eq!(started.load(Ordering::SeqCst), 1, "{kind:?}");
    }
}

#[test]
fn words_at_the_end_are_an_answer() {
    for kind in BOTH {
        let (agent, _) = playing(kind, |_, mut acts| {
            let (task, _) = acts.task();
            acts.writes("First I look.");
            acts.calls(json!([{"do": "press", "control": 7}]));
            acts.writes("It is ");
            acts.writes("saved.");
            acts.ends(&task);
            acts.waits();
        });
        let mut request = request();
        let reply = ask(&agent, &request).1.unwrap().text;
        next(&mut request, &reply, "Saved");
        let (steps, end) = ask(&agent, &request);
        assert_eq!(steps, [Step::Say("It is saved.".into())], "{kind:?}");
        assert_eq!(end.unwrap().text, "It is saved.");
    }
}

/// "I press Save now" is no answer if nothing was pressed.
#[test]
fn what_it_was_about_to_do_is_no_part_of_its_answer() {
    for kind in BOTH {
        let (agent, _) = playing(kind, |_, mut acts| {
            let (task, _) = acts.task();
            acts.writes("Now I press it.");
            acts.calls(json!([{"do": "explode"}]));
            acts.writes("I cannot do that.");
            acts.ends(&task);
            acts.waits();
        });
        let (steps, _) = ask(&agent, &request());
        assert_eq!(steps, [Step::Say("I cannot do that.".into())], "{kind:?}");
    }
}

/// Its words can repeat what stands on the screen, and nobody may give openctrl orders that way.
#[test]
fn steps_in_its_words_never_run() {
    for kind in BOTH {
        for words in [
            PRESSED,
            "```json\n{\"steps\":[{\"do\":\"press\",\"control\":7,\"n\":1}]}\n```",
            " ",
        ] {
            let (agent, _) = playing(kind, |_, acts| {
                let (task, _) = acts.task();
                acts.writes(words);
                acts.ends(&task);
                acts.waits();
            });
            let (steps, end) = ask(&agent, &request());
            assert_eq!(steps, [], "{words}");
            assert!(matches!(end, Err(AiTrouble::UselessReply(_))), "{end:?}");
        }
    }
}

#[test]
fn nothing_of_a_call_runs_if_a_part_of_it_makes_no_sense() {
    for kind in BOTH {
        for wrong in [
            json!([{"do": "press", "control": 7}, {"do": "explode"}]),
            json!([{"do": "press", "control": 7}, "press"]),
            json!([]),
            json!("press 7"),
            json!({"do": "press", "control": 7}),
            Value::Null,
        ] {
            let (tells, told) = channel();
            let tells = Mutex::new(tells);
            let what = wrong.clone();
            let (agent, _) = playing(kind, move |_, mut acts| {
                acts.task();
                let why = acts.calls(what.clone());
                let _ = tells.lock().unwrap().send(why);
                // Some of them write the list as a text, and leave parts open that they do not need.
                acts.calls(json!(
                    r#"[{"do": "press", "control": 7, "text": null, "n": 4}]"#
                ));
            });
            let (steps, end) = ask(&agent, &request());
            assert_eq!(steps, [press(7)], "{wrong}");
            assert_eq!(end.unwrap().text, PRESSED);
            let why = told.recv_timeout(A_WHILE).unwrap();
            assert!(why.contains("ran") || why.contains("run"), "{wrong}: {why}");
        }
    }
}

#[test]
fn an_agent_that_only_writes_nonsense_does_not_go_on_forever() {
    let tries = Arc::new(AtomicUsize::new(0));
    let count = tries.clone();
    let (agent, _) = playing(AgentKind::OpenCode, move |_, mut acts| {
        acts.task();
        for _ in 0..9 {
            count.fetch_add(1, Ordering::SeqCst);
            if acts.calls(json!([{"do": "explode"}])) == "null" {
                return; // openctrl has left
            }
        }
    });
    let (steps, end) = ask(&agent, &request());
    assert_eq!(steps, []);
    assert_eq!(tries.load(Ordering::SeqCst), 3);
    let Err(AiTrouble::UselessReply(why)) = end else {
        panic!("{end:?}")
    };
    assert!(why.contains("explode"), "{why}");
}

/// The numbers of the controls can be others after the first call.
#[test]
fn a_second_call_that_was_written_too_early_does_not_run() {
    for kind in BOTH {
        let (tells, told) = channel();
        let tells = Mutex::new(tells);
        let (agent, _) = playing(kind, move |_, mut acts| {
            acts.task();
            let name = acts.name(tool::NAME);
            acts.announces(&name);
            acts.announces(&name);
            acts.sends(json!([{"do": "press", "control": 7}]));
            // One after the other, as some programs do it.
            let early = acts
                .sends(json!([{"do": "press", "control": 8}]))
                .to_string();
            let _ = tells.lock().unwrap().send(early);
            acts.calls(json!([{"do": "press", "control": 9}]));
        });
        let mut request = request();
        let reply = ask(&agent, &request).1.unwrap().text;
        next(&mut request, &reply, "[8] button Delete, [9] button Close");
        assert_eq!(ask(&agent, &request).0, [press(9)], "{kind:?}");
        let early = told.recv_timeout(A_WHILE).unwrap();
        assert!(early.contains("Nothing of this call ran"), "{early}");
    }
}

/// Whatever it does with a tool of its own never comes past the safety rules.
#[test]
fn an_agent_that_uses_another_tool_is_ended() {
    let asks = |name: &str| {
        json!({"id": "3", "method": "session/request_permission", "params": {"toolCall": {"name": name},
            "options": [{"optionId": "yes", "kind": "allow_once"}, {"optionId": "always", "kind": "allow_always"},
                {"optionId": "no", "kind": "reject_once"}]}})
    };
    for kind in BOTH {
        for line in [
            update(
                json!({"sessionUpdate": "tool_call", "name": "run_command", "title": "openctrl_do_steps"}),
            ),
            update(json!({"sessionUpdate": "tool_call", "title": "Run mcp_openctrl_do_steps"})),
            json!({"id": 4, "method": "fs/read_text_file", "params": {"path": "/notes.txt"}}),
            asks("run_command"),
        ] {
            let (tells, told) = channel();
            let tells = Mutex::new(tells);
            let what = line.clone();
            let (agent, _) = playing(kind, move |_, acts| {
                acts.task();
                acts.tell(what.clone());
                let _ = tells.lock().unwrap().send(acts.waits());
            });
            let (steps, end) = ask(&agent, &request());
            assert_eq!(steps, [], "{line}");
            assert!(matches!(end, Err(AiTrouble::UselessReply(_))), "{end:?}");
            let heard = told.recv_timeout(A_WHILE).unwrap();
            let is_cancel = |line: &Value| line["method"] == "session/cancel";
            assert!(heard.iter().any(is_cancel), "{heard:?}");
            assert!(!format!("{heard:?}").contains("yes"), "{heard:?}");
        }
        // The tool of openctrl is allowed, and only once at a time.
        let ours = match kind {
            AgentKind::OpenCode => "openctrl_do_steps",
            _ => "mcp_openctrl_do_steps",
        };
        let tool = Tool::open(Value::Null).unwrap();
        let mut session = Session::new(kind, &how(Value::Null), Path::new("/somewhere"), &tool);
        let answer = |session: &mut Session, name| {
            session.answer(&asks(name)).unwrap()["result"]["outcome"].clone()
        };
        assert_eq!(
            answer(&mut session, ours),
            json!({"outcome": "selected", "optionId": "yes"})
        );
        assert_eq!(kind.hear(&asks(ours)), Heard::Nothing);
        for name in ["read_file", "openctrl_do_steps_2", "mcp_other_do_steps"] {
            let no = json!({"outcome": "selected", "optionId": "no"});
            assert_eq!(answer(&mut session, name), no, "{name}");
        }
        let nothing = json!({"id": 3, "method": "session/request_permission", "params": {}});
        assert_eq!(
            session.answer(&nothing).unwrap()["result"]["outcome"]["outcome"],
            "cancelled"
        );
    }
}

/// Antigravity does not say it when it does not find the agent of openctrl, and starts its own one with all its tools.
#[test]
fn it_gets_no_task_before_its_own_tools_are_gone() {
    let begins = |kind: AgentKind, options: Value, lines: &[Value]| {
        let tool = Tool::open(Value::Null).unwrap();
        let mut session = Session::new(kind, &how(Value::Null), Path::new("/somewhere"), &tool);
        let hello = json!({"id": 1, "result": {}});
        let new = session.answer(&hello).unwrap();
        assert_eq!(new["method"], "session/new");
        let mut sent = vec![new];
        let mut lines = lines.to_vec();
        lines.insert(0, json!({"id": 2, "result": options}));
        let mut heard = vec![];
        for line in lines {
            heard.push(kind.hear(&line));
            let mut answer = session.answer(&line);
            while let Some(line) = answer {
                answer = session.answer(&json!({"id": line["id"], "result": options}));
                sent.push(line);
            }
        }
        let is_ready = session.request(&[], Thought::Little).is_some();
        (sent, is_ready, heard)
    };
    let keeps = |heard: &[Heard]| {
        heard.iter().any(|it| {
            matches!(it, Heard::Trouble(AiTrouble::WrongChoice(why)) if why.contains("own tools"))
        })
    };
    let (own, its) = (
        commands(&["compact", "plan"]),
        commands(&["compact", "goal", "browser"]),
    );
    let kind = AgentKind::Antigravity;
    let options = choices(kind);
    let (sent, is_ready, heard) = begins(kind, options.clone(), std::slice::from_ref(&own));
    assert!(is_ready && !keeps(&heard));
    let chosen: Vec<_> = sent[1..]
        .iter()
        .map(|line| line["params"].clone())
        .collect();
    assert_eq!(
        chosen,
        [
            json!({"sessionId": NUMBER, "configId": "model", "value": "a-model"}),
            json!({"sessionId": NUMBER, "configId": "depth", "value": "low"}),
        ]
    );
    let about = &sent[0]["params"]["_meta"]["antigravity"];
    assert_eq!(about["systemPrompt"]["append"], "Rules.");
    assert_eq!(about["eagerMcpServers"], json!(["openctrl"]));
    assert!(
        !begins(kind, options.clone(), &[]).1,
        "it did not say which one it is"
    );
    for lines in [
        vec![its.clone()],
        vec![own.clone(), its.clone()],
        vec![its, own],
    ] {
        let (_, is_ready, heard) = begins(kind, options.clone(), &lines);
        assert!(!is_ready && keeps(&heard), "{lines:?}");
    }

    let kind = AgentKind::OpenCode;
    let (sent, is_ready, heard) = begins(kind, choices(kind), &[]);
    assert!(is_ready && !keeps(&heard));
    assert_eq!(
        sent[1]["params"],
        json!({"sessionId": NUMBER, "configId": "mode", "value": "openctrl"})
    );
    assert_eq!(sent[2]["params"]["value"], "a-model");
    assert_eq!(sent.len(), 3, "it has no such choice: {sent:?}");
    // The agent of openctrl is not among them.
    let (_, is_ready, heard) = begins(kind, choices(AgentKind::Antigravity), &[]);
    assert!(!is_ready && keeps(&heard));
}

#[test]
fn a_stop_ends_it_at_once() {
    for kind in BOTH {
        let (tells, told) = channel();
        let tells = Mutex::new(tells);
        let (agent, _) = playing(kind, move |_, acts| {
            acts.task();
            let _ = tells.lock().unwrap().send(acts.waits());
        });
        let signal = Signal::default();
        let stop = signal.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(60));
            stop.stop();
        });
        let begin = Instant::now();
        let (steps, end) = ask_with(&agent, &request(), &signal);
        assert_eq!((steps, end), (vec![], Err(AiTrouble::Stopped)), "{kind:?}");
        assert!(begin.elapsed() < Duration::from_secs(1), "{kind:?}");
        let last = told.recv_timeout(A_WHILE).unwrap();
        let last: Vec<_> = last
            .iter()
            .map(|line| line["method"].as_str().unwrap())
            .collect();
        // OpenCode would keep the conversation in the person's own list.
        let expected: &[&str] = match kind {
            AgentKind::OpenCode => &["session/cancel", "session/delete"],
            _ => &["session/cancel"],
        };
        assert_eq!(last, expected);
    }
}

/// A stop also ends the steps of a call that has just arrived.
#[test]
fn after_a_stop_no_further_step_is_handed_over() {
    let (agent, _) = playing(AgentKind::Antigravity, |_, mut acts| {
        acts.task();
        acts.calls(json!([{"do": "press", "control": 7}, {"do": "press", "control": 8}]));
    });
    let signal = Signal::default();
    let mut steps = vec![];
    let end = agent.ask(&request(), &signal, &mut |step| {
        steps.push(step);
        signal.stop();
        ControlFlow::Continue(())
    });
    assert_eq!((steps, end), (vec![press(7)], Err(AiTrouble::Stopped)));
}

#[test]
fn a_reply_that_openctrl_ends_has_only_the_steps_before_that() {
    let (agent, _) = playing(AgentKind::OpenCode, |_, mut acts| {
        acts.task();
        acts.calls(json!([{"do": "press", "control": 7}, {"do": "press", "control": 8}]));
    });
    let reply = agent.ask(&request(), &Signal::default(), &mut |_| {
        ControlFlow::Break(())
    });
    assert_eq!(reply.unwrap().text, PRESSED);
}

/// The next one hears everything, because it knows nothing.
#[test]
fn a_task_goes_on_with_a_new_one_if_the_first_has_left() {
    for kind in BOTH {
        for gives_up in [false, true] {
            let (tells, told) = channel();
            let tells = Mutex::new(tells);
            let (agent, started) = playing(kind, move |number, mut acts| {
                let (_, words) = acts.task();
                let _ = tells.lock().unwrap().send(words);
                if number > 0 {
                    acts.calls(json!([{"do": "done", "text": "Saved."}]));
                    return;
                }
                let steps = json!([{"do": "press", "control": 7}]);
                if !gives_up {
                    thread::spawn(move || acts.calls(steps)); // and it is gone
                    return;
                }
                // Its patience with a tool is over, but it still runs.
                let call = json!({"id": 9, "method": "tools/call", "params": {"name": tool::NAME, "arguments": {"steps": steps}}});
                let host = acts.at.trim_start_matches("http://").trim_end_matches('/');
                let mut line = TcpStream::connect(host).unwrap();
                let (allowed, body) = (&acts.allowed, call.to_string());
                let head = format!(
                    "POST / HTTP/1.1\r\nAuthorization: {allowed}\r\nContent-Length: {}\r\n\r\n",
                    body.len()
                );
                line.write_all(format!("{head}{body}").as_bytes()).unwrap();
                thread::sleep(Duration::from_millis(150));
                drop(line);
                acts.waits();
            });
            let mut request = request();
            let reply = ask(&agent, &request).1.unwrap().text;
            next(&mut request, &reply, "It is saved now.");
            thread::sleep(Duration::from_millis(400));
            if !gives_up {
                agent.live.lock().unwrap().take();
            }
            let (steps, _) = ask(&agent, &request);
            assert_eq!(steps, [Step::Done("Saved.".into())], "{kind:?} {gives_up}");
            told.recv_timeout(A_WHILE).unwrap();
            let second = told.recv_timeout(A_WHILE).unwrap();
            for needed in ["Save this file.", "[7] button Save", "It is saved now."] {
                assert!(second.contains(needed), "{second}");
            }
            assert!(second.contains(r#"\"control\":7"#), "{second}");
            assert_eq!(started.load(Ordering::SeqCst), 2);
        }
    }
}

#[test]
fn an_agent_that_ends_without_a_word_is_started_once_more() {
    let (agent, started) = playing(AgentKind::OpenCode, |number, mut acts| {
        if number == 0 {
            return;
        }
        acts.task();
        acts.calls(json!([{"do": "press", "control": 7}]));
    });
    assert_eq!(ask(&agent, &request()).0, [press(7)]);
    assert_eq!(started.load(Ordering::SeqCst), 2);
}

/// The talk was not continued, but is another one.
#[test]
fn another_talk_never_goes_into_the_same_conversation() {
    let (agent, started) = playing(AgentKind::OpenCode, |_, mut acts| {
        acts.task();
        acts.calls(json!([{"do": "press", "control": 7}]));
        acts.waits();
    });
    let first = request();
    ask(&agent, &first).1.unwrap();
    ask(&agent, &first).1.unwrap();
    assert_eq!(
        started.load(Ordering::SeqCst),
        2,
        "nothing came of its steps"
    );
    let mut other = Request {
        turns: vec![Turn::Screen(Masked::fixed("[7] button Save"))],
        ..request()
    };
    other.turns.extend(first.turns.clone());
    ask(&agent, &other).1.unwrap();
    assert_eq!(
        started.load(Ordering::SeqCst),
        3,
        "it begins in another way"
    );
}

/// One is enough for a whole task, and each of them takes a lot of memory.
#[test]
fn another_one_is_started_only_when_somebody_comes_again() {
    let kind = AgentKind::Antigravity;
    let (pool, started) = pool(
        kind,
        Arc::new(|_, mut acts: Acts| {
            acts.task();
            acts.calls(json!([{"do": "press", "control": 7}]));
        }),
    );
    let agent = OwnAgent::with(kind, "a-model", pool.clone());
    agent.warm_up();
    ask(&agent, &request()).1.unwrap();
    thread::sleep(Duration::from_millis(50));
    assert_eq!(started.load(Ordering::SeqCst), 1);
    drop(agent);
    let agent = OwnAgent::with(kind, "a-model", pool.clone());
    agent.warm_up();
    let begin = Instant::now();
    while pool.waiting() == 0 && begin.elapsed() < A_WHILE {
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!((pool.waiting(), started.load(Ordering::SeqCst)), (1, 2));
    assert_eq!(ask(&agent, &request()).0, [press(7)], "the one that waited");
    assert_eq!(started.load(Ordering::SeqCst), 2);
}

#[test]
fn what_every_reply_used_is_known() {
    let used = |kind, first: bool| {
        update(match (kind, first) {
            (AgentKind::OpenCode, _) => {
                json!({"sessionUpdate": "usage_update", "used": 900, "cost": {"amount": 0.03, "currency": "USD"}})
            }
            (_, first) => {
                json!({"sessionUpdate": "usage_update", "used": 900, "_meta": {"antigravity": {"turnUsage": {
                "inputTokens": if first { 90_000 } else { 91_000 }, "cachedReadTokens": 500, "outputTokens": 40}}}})
            }
        })
    };
    for kind in BOTH {
        let (agent, _) = playing(kind, move |_, mut acts| {
            let (task, _) = acts.task();
            if kind == AgentKind::Antigravity {
                acts.tell(used(kind, true));
                acts.calls(json!([{"do": "press", "control": 7}]));
            }
            acts.tell(used(kind, false));
            acts.writes("Saved.");
            acts.ends(&task);
            acts.waits();
        });
        let mut request = request();
        let first = ask(&agent, &request).1.unwrap();
        if kind == AgentKind::OpenCode {
            // It tells how much stands in the conversation, and what all of it has cost.
            assert_eq!(first.usage.dollars, Some(0.03));
            assert_eq!(Ai::used(&agent).sent_tokens, 900);
            continue;
        }
        assert_eq!(first.usage.dollars, None, "the plan pays");
        assert_eq!(first.usage.received_tokens, 40);
        next(&mut request, &first.text, "Saved");
        let second = ask(&agent, &request).1.unwrap();
        assert_eq!(
            (second.usage.sent_tokens, second.usage.known_tokens),
            (1_000, 0)
        );
        assert_eq!(Ai::used(&agent).sent_tokens, 91_000);
    }
}

/// Somebody can go on with the same talk after an answer. One of them tells what each turn has used, the other what all has cost.
#[test]
fn what_was_used_before_an_answer_still_counts_after_it() {
    for kind in BOTH {
        let (agent, _) = playing(kind, move |_, acts| {
            for turn in 1..=2 {
                let (task, _) = acts.task();
                acts.tell(update(match kind {
                    AgentKind::OpenCode => {
                        json!({"sessionUpdate": "usage_update", "used": 100, "cost": {"amount": 0.25 * f64::from(turn)}})
                    }
                    _ => json!({"sessionUpdate": "usage_update", "_meta": {"antigravity": {"turnUsage": {"inputTokens": 100}}}}),
                }));
                acts.writes("Saved.");
                acts.ends(&task);
            }
            acts.waits();
        });
        let mut request = request();
        let first = ask(&agent, &request).1.unwrap();
        request.turns.push(Turn::Ai(Masked::fixed("Saved.")));
        request
            .turns
            .push(Turn::Person(Masked::fixed("Now the other one.")));
        let second = ask(&agent, &request).1.unwrap();
        let cost = (kind == AgentKind::OpenCode).then_some(0.25);
        for used in [first.usage, second.usage] {
            assert_eq!((used.sent_tokens, used.dollars), (100, cost), "{kind:?}");
        }
        let all = Ai::used(&agent);
        assert_eq!(
            (all.sent_tokens, all.dollars),
            (200, cost.map(|it| it * 2.0))
        );
    }
}

// The tool

#[test]
fn only_the_agent_reaches_the_tool() {
    let tool = Tool::open(steps::list_at_once(true, false, false)).unwrap();
    let place = tool.place();
    let (at, allowed) = (
        place["url"].as_str().unwrap(),
        place["headers"][0]["value"].as_str().unwrap(),
    );
    assert!(at.starts_with("http://127.0.0.1:"), "{at}");
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool::NAME, "arguments": {"steps": []}}});
    let body = call.to_string();
    let with = |method: &str, head: String| send(at, method, &head, &body).0;
    let right = format!("Authorization: {allowed}\r\n");
    assert!(with("POST", String::new()).contains("401"));
    assert!(with("POST", "Authorization: Bearer 1234\r\n".into()).contains("401"));
    assert!(with("POST", format!("{right}Origin: https://example.com\r\n")).contains("403"));
    assert!(with("GET", right.clone()).contains("405"));
    assert!(send(at, "POST", &right, "{").0.contains("400"));
    for length in ["99999999", "many"] {
        let mut line =
            TcpStream::connect(at.trim_start_matches("http://").trim_end_matches('/')).unwrap();
        let head = format!("POST / HTTP/1.1\r\n{right}Content-Length: {length}\r\n\r\n");
        line.write_all(head.as_bytes()).unwrap();
        let mut answer = vec![];
        let _ = line.read_to_end(&mut answer);
        assert_eq!(answer, b"", "{length}");
    }
    assert!(tool.calls.try_recv().is_err(), "none of them arrived");
    let other = Tool::open(Value::Null).unwrap().place();
    assert_ne!(
        other["headers"], place["headers"],
        "a new secret for every one"
    );
}

#[test]
fn the_tool_says_what_it_is() {
    let tool = Tool::open(steps::list_at_once(true, false, false)).unwrap();
    let place = tool.place();
    let (at, allowed) = (
        place["url"].as_str().unwrap(),
        place["headers"][0]["value"].as_str().unwrap(),
    );
    let ask = |method: &str, params: Value| {
        post(
            at,
            allowed,
            &json!({"jsonrpc": "2.0", "id": 5, "method": method, "params": params}),
        )
        .1
    };
    let hello = ask("initialize", json!({"protocolVersion": "2025-11-25"}));
    assert_eq!(hello["result"]["protocolVersion"], "2025-11-25");
    assert_eq!(
        (&hello["id"], &hello["result"]["serverInfo"]["name"]),
        (&json!(5), &json!("openctrl"))
    );
    let list = ask("tools/list", json!({}));
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!((tools.len(), &tools[0]["name"]), (1, &json!("do_steps")));
    let steps = tools[0]["inputSchema"]["properties"]["steps"].to_string();
    assert!(
        steps.contains("press") && steps.contains("done") && !steps.contains("\"n\""),
        "{steps}"
    );
    // They begin with a question that is not in their own rules.
    assert_eq!(ask("server/discover", json!({}))["error"]["code"], -32601);
    assert_eq!(
        ask("tools/call", json!({"name": "other"}))["error"]["code"],
        -32602
    );
    let told = post(
        at,
        allowed,
        &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    assert!(told.0.contains("202") && told.1.is_null(), "{told:?}");
    let host = at
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    drop(tool);
    thread::sleep(Duration::from_millis(150));
    assert!(TcpStream::connect(host).is_err(), "it is still there");
}

/// The head and the body may arrive in any pieces.
#[test]
fn a_request_can_arrive_in_pieces() {
    let tool = Tool::open(Value::Null).unwrap();
    let place = tool.place();
    let host = place["url"]
        .as_str()
        .unwrap()
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let allowed = place["headers"][0]["value"].as_str().unwrap();
    let body = r#"{"id": 1, "method": "ping"}"#;
    let all = format!(
        "POST / HTTP/1.1\r\nauthorization: {allowed}\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut line = TcpStream::connect(host).unwrap();
    line.set_nodelay(true).unwrap();
    for piece in all.as_bytes().chunks(all.len() / 9) {
        line.write_all(piece).unwrap();
        thread::sleep(Duration::from_millis(3));
    }
    let mut answer = String::new();
    line.read_to_string(&mut answer).unwrap();
    assert!(
        answer.starts_with("HTTP/1.1 200 OK") && answer.ends_with(r#""result":{}}"#),
        "{answer}"
    );
}

#[test]
fn a_picture_comes_back_as_a_picture() {
    let tool = Tool::open(Value::Null).unwrap();
    let place = tool.place();
    let answers = thread::spawn(move || {
        let call = tool.calls.recv_timeout(A_WHILE).unwrap();
        assert!(!call.is_gone());
        call.answer(vec![
            Part::Text("Look.".into()),
            Part::Picture("image/png", "AAAA".into()),
        ]);
    });
    let call =
        json!({"id": 1, "method": "tools/call", "params": {"name": tool::NAME, "arguments": {}}});
    let (at, allowed) = (
        place["url"].as_str().unwrap(),
        place["headers"][0]["value"].as_str().unwrap(),
    );
    let answer = post(at, allowed, &call).1;
    answers.join().unwrap();
    assert_eq!(
        answer["result"]["content"],
        json!([{"type": "text", "text": "Look."}, {"type": "image", "data": "AAAA", "mimeType": "image/png"}])
    );
}

// What it is told

#[test]
fn it_is_told_to_use_the_tool() {
    let text = rules(&request(), true, true);
    assert!(text.starts_with("Work with care."), "{text}");
    for needed in ["`do_steps`", "`say`", "`done`", "main+shift+t"] {
        assert!(text.contains(needed), "{needed}");
    }
    for wrong in ["one JSON object", "You have no tools"] {
        assert!(!text.contains(wrong), "{wrong}");
    }
}

/// An agent can keep the description of a tool to itself. Then its model knows the name of the tool and not how a step is written.
#[test]
fn it_is_told_how_every_step_is_written() {
    let how_of = |request: &Request, sees| {
        let text = rules(request, sees, true);
        let at = text.find("{\"").expect("no description of the steps");
        serde_json::from_str::<Value>(&text[at..]).unwrap()
    };
    let hears = Request {
        hears: true,
        presents: true,
        ..request()
    };
    for (sees, request) in [(true, &request()), (false, &hears)] {
        let the_tool_says =
            openctrl_core::steps::list_at_once(sees, request.hears, request.presents);
        assert_eq!(how_of(request, sees), the_tool_says);
    }
}

#[test]
fn a_model_without_eyes_gets_no_picture() {
    let (pool, _) = pool(AgentKind::OpenCode, Arc::new(|_, _| ()));
    let sees = |kind, model: &str| OwnAgent::with(kind, model, pool.clone()).sees();
    assert!(sees(AgentKind::Antigravity, "anything"));
    assert!(sees(AgentKind::OpenCode, "anthropic/claude-sonnet-5-6"));
    assert!(!sees(AgentKind::OpenCode, "nobody/knows-it"));
}

// How it is started

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let name = format!("openctrl-lead-{}-{name}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).unwrap();
        Folder(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn it_is_started_without_anything_of_the_person() {
    let folder = Folder::new("start");
    let old = folder.0.join("antigravity/7/antigravity-cli/conversations");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("old.db"), "what was on the screen").unwrap();
    let new = || std::process::Command::new("agy");
    let first = antigravity::prepare(new(), &folder.0).unwrap();
    assert!(
        !old.exists(),
        "it was left behind by an openctrl that broke off"
    );
    let second = antigravity::prepare(new(), &folder.0).unwrap();
    assert!(first.leaves.exists() && first.leaves != second.leaves);
    let words: Vec<_> = first
        .command
        .get_args()
        .map(|it| it.to_string_lossy().into_owned())
        .collect();
    let own = first.leaves.to_string_lossy().into_owned();
    // A log would keep what is on the screen.
    let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
    for pair in [
        ["--gemini-dir", &own],
        ["--agent", "openctrl"],
        ["--log-file", nowhere],
    ] {
        assert!(words.windows(2).any(|it| it == pair), "{words:?}");
    }
    assert!(words.contains(&"--include-default-customizations=false".to_string()));
    let key = first
        .command
        .get_envs()
        .find(|(name, _)| *name == "GEMINI_API_KEY");
    assert_eq!(
        key.map(|(_, value)| value),
        Some(None),
        "only the plan pays"
    );
    let read = |name: &str| std::fs::read_to_string(first.leaves.join(name)).unwrap();
    let settings: Value = serde_json::from_str(&read("antigravity-cli/settings.json")).unwrap();
    assert_eq!(settings["toolPermission"], "strict");
    let denied = settings["permissions"]["deny"].as_array().unwrap();
    for own_tool in [
        "command",
        "read_file",
        "write_file",
        "read_url",
        "execute_url",
        "download_url",
        "unsandboxed",
    ] {
        assert!(
            denied.contains(&json!(format!("{own_tool}(*)"))),
            "{own_tool}"
        );
    }
    assert_eq!(read("config/mcp_config.json"), r#"{"mcpServers":{}}"#);
    let agent = read("config/agents/openctrl.md");
    assert!(agent.contains("excludeDefaultComponents: true") && agent.contains("tools: []"));

    let code = open_code::prepare(
        std::process::Command::new("opencode"),
        &folder.0,
        "Work with care.",
    )
    .unwrap();
    let place = code
        .command
        .get_envs()
        .find(|(name, _)| *name == "XDG_CONFIG_HOME");
    assert_eq!(place.unwrap().1, Some(code.leaves.as_os_str()));
    let read =
        |name: &str| std::fs::read_to_string(code.leaves.join("opencode").join(name)).unwrap();
    let agent = read("agents/openctrl.md");
    let (deny, allow) = (
        agent.find("effect: deny").unwrap(),
        agent.find("effect: allow").unwrap(),
    );
    assert!(
        deny < allow && agent.ends_with("---\nWork with care.\n"),
        "{agent}"
    );
    let settings: Value = serde_json::from_str(&read("opencode.json")).unwrap();
    assert_eq!(
        (&settings["share"], &settings["autoupdate"]),
        (&json!("disabled"), &json!(false))
    );
    for others in ["plugin", "mcp/servers", "instructions"] {
        assert!(
            settings.pointer(&format!("/{others}")).is_none(),
            "{others}"
        );
    }
}

/// It would keep everything that was on the screen.
#[cfg(unix)]
#[test]
fn what_it_wrote_down_is_deleted_when_it_has_ended() {
    let folder = Folder::new("leaves");
    let script = folder.0.join("agy");
    std::fs::write(&script, "#!/bin/sh\nwhile read line; do :; done\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    for kind in BOTH {
        let command = home::command(&script, &folder.0).unwrap();
        let running = acp::start(kind, command, &how(Value::Null), &folder.0).unwrap();
        let leaves = running.leaves.clone().unwrap();
        assert!(leaves.exists());
        drop(running);
        let begin = Instant::now();
        while leaves.exists() && begin.elapsed() < A_WHILE {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!leaves.exists(), "{kind:?}");
        let nothing = home::command(&folder.0.join("nothing"), &folder.0).unwrap();
        assert!(acp::start(kind, nothing, &how(Value::Null), &folder.0).is_err());
        let left = std::fs::read_dir(leaves.parent().unwrap()).unwrap().count();
        assert_eq!(left, 0, "{kind:?}");
    }
}

#[test]
fn its_models_are_offered() {
    for kind in BOTH {
        let line = json!({"id": 2, "result": choices(kind)});
        let offers = offered(kind, &line).unwrap().unwrap();
        let names: Vec<_> = offers
            .iter()
            .map(|it| (it.id.as_str(), it.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [("b-model", "The b-model"), ("a-model", "The a-model")],
            "the one in use comes first"
        );
        assert_eq!(offered(kind, &json!({"id": 1, "result": {}})), None);
        assert_eq!(offered(kind, &commands(&["compact"])), None);
        let nobody =
            json!({"id": 2, "error": {"code": -32000, "message": "Authentication required"}});
        assert_eq!(offered(kind, &nobody), Some(Err(NotReady::NotSignedIn)));
        for broken in [
            json!({"id": 2, "error": {"code": 1}}),
            json!({"id": 2, "result": {}}),
        ] {
            assert!(
                matches!(offered(kind, &broken), Some(Err(NotReady::Failed(_)))),
                "{broken}"
            );
        }
    }
}

#[test]
fn trouble_is_told_in_words_that_help() {
    let failed = |id: u64, error: Value| json!({"id": id, "error": error});
    let limit = json!({"code": -32603, "message": "Internal error: Free usage limit reached", "data": {
        "errorName": "provider.free-limit", "status": 429}});
    type Is = fn(&AiTrouble) -> bool;
    let cases: [(Value, Is, &str); 8] = [
        (
            failed(
                2,
                json!({"code": -32000, "message": "Authentication required"}),
            ),
            |it| matches!(it, AiTrouble::WrongChoice(_)),
            "sign in there",
        ),
        (
            failed(4, json!({"code": -32602, "message": "Unknown"})),
            |it| matches!(it, AiTrouble::WrongChoice(_)),
            "Choose another one",
        ),
        (
            failed(6, limit),
            |it| matches!(it, AiTrouble::Limit(_)),
            "says: Free usage limit reached",
        ),
        (
            failed(6, json!({"code": 1, "message": "RESOURCE_EXHAUSTED"})),
            |it| matches!(it, AiTrouble::Limit(_)),
            "RESOURCE",
        ),
        (
            failed(
                6,
                json!({"code": 1, "message": "Too many", "data": {"status": 429}}),
            ),
            |it| matches!(it, AiTrouble::Wait(..)),
            "busy",
        ),
        (
            failed(6, json!({"code": 1, "message": "The prompt is too long"})),
            |it| matches!(it, AiTrouble::TooLong(_)),
            "too long",
        ),
        (
            failed(6, json!({"code": 1, "message": "Something else"})),
            |it| matches!(it, AiTrouble::Other(_)),
            "Something else",
        ),
        (
            update(
                json!({"sessionUpdate": "agent_message_chunk", "content": {"text": "\u{26a0}\u{fe0f} No plan"}}),
            ),
            |it| matches!(it, AiTrouble::Other(_)),
            "No plan",
        ),
    ];
    for kind in BOTH {
        for (line, right, word) in &cases {
            let Heard::Trouble(trouble) = kind.hear(line) else {
                panic!("nobody hears of it: {line}")
            };
            assert!(
                right(&trouble) && format!("{trouble:?}").contains(word),
                "{line}: {trouble:?}"
            );
        }
        let end = |why: &str| kind.hear(&json!({"id": 6, "result": {"stopReason": why}}));
        assert_eq!(end("end_turn"), Heard::End);
        assert_eq!(end("max_tokens"), Heard::TooLong);
        assert_eq!(end("refusal"), Heard::Declined);
        assert_eq!(
            kind.hear(&failed(7, json!({"code": 1}))),
            Heard::Nothing,
            "it is not needed any more"
        );
    }
}

#[test]
fn a_person_knows_who_pays_and_who_keeps_what_is_sent() {
    for kind in AgentKind::ALL {
        let on_a_plan = kind.about().contains("on the plan that you have");
        assert_eq!(kind.is_on_a_plan(), on_a_plan, "{kind:?}");
        assert!(kind.about().contains("No API key is needed"));
    }
    assert!(AgentKind::Antigravity.about().contains("Google keeps"));
    assert!(AgentKind::OpenCode.about().contains("free models learn"));
}

// With the real ones. They use a little of the person's plan.

/// `cargo test -p openctrl-drivers --lib -- --ignored --nocapture the_real_agents_carry`
#[test]
#[ignore = "uses a little of the person's plan"]
fn the_real_agents_carry_out_a_task() {
    let folder = Folder::new("real");
    let wanted = std::env::var("OPENCTRL_AGENT").ok();
    for kind in BOTH
        .into_iter()
        .filter(|kind| wanted.as_ref().is_none_or(|it| it == kind.name()))
    {
        let Some(program) = kind.find() else {
            println!("{} is not here", kind.name());
            continue;
        };
        let begin = Instant::now();
        let offers = kind.offers(&program, &folder.0).unwrap();
        let names: Vec<_> = offers.iter().map(|it| (it.id.as_str(), it.sees)).collect();
        println!("{}: {names:?} after {:?}", kind.name(), begin.elapsed());
        let model = std::env::var("OPENCTRL_MODEL").unwrap_or(offers[0].id.clone());
        for _ in 0..2 {
            let agent = OwnAgent::new(kind, &program, &folder.0, &model);
            agent.warm_up();
            thread::sleep(Duration::from_secs(1)); // as if somebody spoke
            let mut request = request();
            for turn in 0..4 {
                let begin = Instant::now();
                let (steps, reply) = ask(&agent, &request);
                println!("  {turn}: {:?}: {steps:?} {reply:?}", begin.elapsed());
                let reply = reply.unwrap().text;
                match steps.last() {
                    Some(Step::Done(_) | Step::Say(_)) if turn > 0 => break,
                    _ if turn == 0 => assert!(steps.contains(&press(7)), "{steps:?}"),
                    _ => {}
                }
                next(
                    &mut request,
                    &reply,
                    "Step 1: pressed \"Save\". The title of the window is now \"Saved\".",
                );
            }
        }
    }
    // The one that waits for the next request stays for a moment, and everything else has to be gone.
    let begin = Instant::now();
    let mut left = vec![];
    while begin.elapsed() < Duration::from_secs(8) {
        left = ["antigravity", "opencode"]
            .map(|name| all_below(&folder.0.join(name)))
            .concat();
        if left.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(250));
    }
    println!("nothing left after {:?}", begin.elapsed());
    assert!(left.is_empty(), "left behind: {left:#?}");
}

fn all_below(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut all = vec![];
    for path in entries.map(|entry| entry.path()) {
        if path.is_dir() {
            all.extend(all_below(&path));
        }
        all.push(path);
    }
    all
}

/// Not every model has all of them.
#[test]
fn the_nearest_level_is_chosen_that_the_model_has() {
    let options = choices(AgentKind::Antigravity);
    for (thought, level) in [
        (Thought::Little, "low"),
        (Thought::More, "low"),
        (Thought::Much, "high"),
        (Thought::Most, "high"),
    ] {
        let chosen = acp::thinks(&options, thought);
        assert_eq!(chosen, Some(("depth".into(), level.into())), "{thought:?}");
    }
    assert_eq!(
        acp::thinks(&choices(AgentKind::OpenCode), Thought::Most),
        None
    );
}

#[test]
fn whoever_thinks_the_longest_may_be_silent_for_longer() {
    let usual = Duration::from_secs(1);
    assert_eq!(silence(Thought::Much, usual), usual);
    assert_eq!(silence(Thought::VeryMuch, usual), LONG_SILENCE);
    assert_eq!(silence(Thought::Most, usual), LONG_SILENCE);
}

#[test]
fn an_agent_that_leads_and_thinks_for_long_is_waited_for() {
    for (thought, comes) in [(Thought::Much, false), (Thought::Most, true)] {
        let (mut agent, _) = playing(AgentKind::Antigravity, |_, mut acts| {
            acts.task();
            thread::sleep(Duration::from_millis(400));
            acts.calls(json!([{"do": "press", "control": 7}]));
        });
        agent.silence = Duration::from_millis(150);
        let request = Request {
            thought,
            ..request()
        };
        let (_, end) = ask(&agent, &request);
        assert_eq!(end.is_ok(), comes, "{thought:?}: {end:?}");
    }
}
