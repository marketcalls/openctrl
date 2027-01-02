//! Presentations together with pictures and videos, as somebody works who needs all of them at once. By voice and from a coding agent, with
//! the real library, the real recorder, the real engine and every window. Only the app that shows a presentation is made up, and its
//! file is a real one.

use super::*;
use crate::slides::fake::Computer;
use openctrl_bench::slides::{pictures, read};
use openctrl_core::agent::{Call, Reply, SPEAKS, Wants};
use openctrl_desktop::link::{self, Line, Listener};
use serde_json::{Value, json};
use std::ops::{Deref, DerefMut};
use std::thread::{self, JoinHandle};

const WATER: &str = "make a presentation about water";

struct Both {
    story: Recording,
    computer: Computer,
    /// Where a coding agent calls.
    agents: link::Place,
}

impl Deref for Both {
    type Target = Recording;

    fn deref(&self) -> &Recording {
        &self.story
    }
}

impl DerefMut for Both {
    fn deref_mut(&mut self) -> &mut Recording {
        &mut self.story
    }
}

impl Both {
    /// For a person who wants no questions, which is how openctrl comes.
    fn new(name: &str) -> Both {
        let room = Room::new(&format!("both-{name}"));
        *room.desk.on_a_ground.lock().unwrap() = vec![(MAIL, MAIL_AT, GROUND)];
        let desk = TestDesk::of(&room);
        let (tools, computer) = (FakeTools::default(), Computer::default());
        *tools.0.shows.lock().unwrap() = Some(window());
        *tools.0.no_questions.lock().unwrap() = true;
        *tools.0.slides.lock().unwrap() = Some(computer.slides());
        *computer.0.pictures.lock().unwrap() = Some(Arc::new(room.store()));
        let agents = link::Place::for_test(&format!("both-{name}")).unwrap();
        let listener = Listener::open(&agents).unwrap();
        let story = Recording::made(room, desk, tools, |engine| {
            let serves = Arc::new(engine.agents(Default::default(), || {}));
            thread::spawn(move || serves.serve(&listener));
        });
        Both {
            story,
            computer,
            agents,
        }
    }

    /// What the AI answers next, as its words arrive.
    fn replies(&self, reply: &[Value]) {
        let steps = (1..).zip(reply).map(|(number, step)| {
            let mut step = step.clone();
            step["n"] = number.into();
            let read = openctrl_core::steps::read(number, &step.to_string());
            read.unwrap_or_else(|| panic!("{step}"))
        });
        let steps = steps.collect();
        self.tools.0.replies.lock().unwrap().push_back(Ok(steps));
    }

    /// The AI writes "Water", with a slide for each of these.
    fn will_make(&self, titles: &[&str]) {
        self.replies(&[portion("Water", titles), done("It is open.")]);
        self.computer.shows_what_opens(&self.tools);
    }

    fn will_add(&self, after: usize, with: Value) {
        let change = json!({ "slide": after, "what": "add_after", "with": with });
        let change = json!({ "do": "change_slides", "changes": [change] });
        self.replies(&[change, done("That is done.")]);
        self.computer.shows_what_opens(&self.tools);
    }

    fn is_line(&mut self, line: &str) {
        self.stage.until(line, |stage| stage.line() == line);
    }

    fn file(&self, name: &str) -> Vec<u8> {
        fs::read(self.computer.documents().join(format!("{name}.pptx"))).unwrap()
    }

    /// The titles of its slides.
    fn slides(&self, name: &str) -> Vec<String> {
        let slides = read(&self.file(name)).expect("a whole presentation");
        let titles = slides.into_iter().map(|it| it.texts[0].clone());
        titles.collect()
    }

    fn is_asked(&mut self, times: usize) {
        let tools = self.tools.clone();
        self.stage.until("the AI is asked", |_| {
            *tools.0.asked.lock().unwrap() >= times
        });
    }

    fn asked(&self) -> usize {
        *self.tools.0.asked.lock().unwrap()
    }

    /// An agent calls with this, and the test goes on meanwhile.
    fn agent(&self, wants: Wants) -> JoinHandle<Reply> {
        let mut line = Line::call(&self.agents).unwrap();
        let call = Call {
            speaks: SPEAKS,
            agent: "A coding agent".into(),
            wants,
        };
        line.send(&serde_json::to_string(&call).unwrap()).unwrap();
        thread::spawn(move || serde_json::from_str(&line.receive().unwrap().unwrap()).unwrap())
    }

    fn agent_does(&mut self, steps: &[Value]) -> Reply {
        let steps = steps.to_vec();
        let call = self.agent(Wants::DoSteps { steps });
        self.stage
            .until("the agent is done", |_| call.is_finished());
        call.join().unwrap()
    }
}

fn portion(name: &str, titles: &[&str]) -> Value {
    let slides: Vec<_> = titles.iter().map(|it| json!({ "title": it })).collect();
    json!({ "do": "make_slides", "name": name, "slides": slides })
}

fn done(text: &str) -> Value {
    json!({ "do": "done", "text": text })
}

/// Nothing of a half presentation stays, and nothing of the video goes.
#[test]
fn stop_ends_the_slides_and_keeps_the_video() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("stop");
    story.will_make(&["Water", "Rivers"]);
    story.records("record the screen", Millis(300));
    let tools = story.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    story.stage.hears(WATER);
    story.is_asked(1);
    story.stage.hears("stop");
    drop(thinks);
    story.is_kept();
    story.stage.until("nothing runs", |stage| !stage.works());
    assert!(story.computer.files("documents").is_empty());
    assert_eq!(story.asked(), 1);
}

/// The slides go on meanwhile, also if the person clicks into another window and says more about them.
#[test]
fn the_recording_ends_alone_while_slides_are_made() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("ends-alone");
    story.will_make(&["Water", "Rivers"]);
    story.replies(&[portion("Water", &["Water", "Wells"]), done("It is open.")]);
    story.records("record the screen", Millis(300));
    let tools = story.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    story.stage.hears(WATER);
    story.is_asked(1);
    *tools.0.other_window.lock().unwrap() = Some(Some(Instant::now()));
    story.stage.hears("say something about wells");
    story.stage.hears("stop the recording");
    story.stage.until("it has ended", |stage| !stage.has_sign());
    assert!(story.stage.works(), "the AI still thinks");
    drop(thinks);
    story.is_line("It is open");
    assert_eq!(story.slides("Water"), ["Water", "Wells"]);
    let told = tools.0.said.lock().unwrap().clone();
    assert!(told.contains("say something about wells"), "{told}");
    assert!(!told.contains("stop the recording"), "{told}");
}

/// "It" is the picture that is open, and "my last picture" is the same one.
#[test]
fn a_picture_goes_onto_a_slide() {
    for words in [
        "put it into the presentation",
        "add a slide with my last picture",
    ] {
        let mut story = Both::new(&format!("onto-{}", words.len()));
        story.will_make(&["Water", "Rivers"]);
        story.stage.hears(WATER);
        story.is_line("It is open");
        story.stage.hears("take a picture of this");
        story.stage.until("the editor opens", Stage::has_editor);
        story.will_add(2, json!({ "title": "The cabin", "picture": "newest" }));
        story.stage.hears(words);
        story.is_line("That is done");
        assert_eq!(story.slides("Water"), ["Water", "Rivers", "The cabin"]);
        let pictures = pictures(&story.file("Water")).unwrap();
        let [picture] = &pictures[..] else {
            panic!("{} pictures after “{words}”", pictures.len());
        };
        assert!(shows_ground(&file::read(picture).unwrap()), "{words}");
    }
}

/// It comes from somewhere else, so it takes nothing away from the person.
#[test]
fn an_agent_makes_slides_while_the_person_records() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("agent");
    story.records("record the screen", Millis(300));
    story.computer.shows_what_opens(&story.tools);
    let reply = story.agent_does(&[portion("Maps", &["Maps", "Rivers"])]);
    assert!(!reply.failed, "{}", reply.text);
    assert_eq!(story.slides("Maps"), ["Maps", "Rivers"]);
    assert!(story.stage.has_sign(), "it records on");
    story.stage.hears("stop the recording");
    story.is_kept();
    assert_eq!(story.asked(), 0);
}

/// Nothing asks and nothing waits, however long the text is.
#[test]
fn a_long_story_is_written_while_it_records() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("long-story");
    *story.tools.0.text.lock().unwrap() = Some(String::new());
    *story.tools.0.field.lock().unwrap() = Some("Story".into());
    let long = "The boat was late again, and nobody on the lake knew why.\n".repeat(300);
    let write = Step::Do(Action::Type(ControlId(5), long.clone()));
    let replies = vec![write, Step::Done("It is in your document.".into())];
    story.tools.0.replies.lock().unwrap().push_back(Ok(replies));
    story.records("record the screen", Millis(300));
    story
        .stage
        .hears("write a long story about a boat and its crew into my document");
    story.is_line("It is in your document");
    assert_eq!(story.tools.0.text.lock().unwrap().as_deref(), Some(&*long));
    assert!(story.stage.has_sign(), "it records on");
    story.stage.hears("stop");
    story.is_kept();
    assert_eq!(story.asked(), 1);
}
