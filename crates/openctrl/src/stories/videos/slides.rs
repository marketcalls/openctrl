//! Presentations together with pictures and videos, as somebody works who needs all of them at once. By voice and from a coding agent, with
//! the real library, the real recorder, the real engine and every window. Only the app that shows a presentation is made up, and its
//! file is a real one.

mod stops;
mod ways;

use super::*;
use crate::slides::fake::Computer;
use openctrl_bench::slides::{pictures, read};
use openctrl_core::agent::{Call, Reply, SPEAKS, Wants};
use openctrl_core::album::Search;
use openctrl_desktop::link::{self, Line, Listener};
use serde_json::{Value, json};
use std::ops::{Deref, DerefMut};
use std::thread::{self, JoinHandle};

const WATER: &str = "make a presentation about water";
const SAVED: &str = "Saved as “Browser 2027-01-01 at 10.42.07” in Screenshots";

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

/// What is there of everything that can be taken back.
#[derive(Clone, Copy, Debug, PartialEq)]
struct There {
    /// On the picture in the editor.
    marks: usize,
    /// The video in the window for cutting begins later.
    is_cut: bool,
    /// Pictures and videos in the library.
    kept: usize,
    presentations: usize,
}

const NOTHING: There = There {
    marks: 0,
    is_cut: false,
    kept: 0,
    presentations: 0,
};

impl There {
    fn now(stage: &mut Stage, store: &dyn Pictures, computer: &Computer) -> There {
        let marks = stage.has_editor().then(|| stage.marks().len());
        There {
            marks: marks.unwrap_or_default(),
            is_cut: stage.has_cutter() && stage.changes().start > Millis(0),
            kept: store.search(&Search::default()).unwrap().len(),
            presentations: computer.files("documents").len(),
        }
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
        let agents = link::Place::for_test(&format!("both-{name}")).unwrap();
        let listener = Listener::open(&agents).unwrap();
        let story = Recording::made(room, desk, tools, |engine| {
            let serves = Arc::new(engine.agents(Default::default(), || {}));
            thread::spawn(move || serves.serve(&listener));
        });
        let library = story.tools.0.store.lock().unwrap().clone();
        *computer.0.pictures.lock().unwrap() = library;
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

    /// Says it, and waits until this is what there is.
    #[track_caller]
    fn leads_to(&mut self, words: &str, there: There) {
        self.stage.hears(words);
        let store = self.tools.0.store.lock().unwrap().clone().unwrap();
        let computer = self.computer.clone();
        let what = format!("{there:?} after “{words}”");
        let is_so =
            |stage: &mut Stage| !stage.works() && There::now(stage, &*store, &computer) == there;
        self.stage.until(&what, is_so);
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

    /// The person goes to another app.
    fn leaves_the_presentation(&self) {
        *self.tools.0.front_id.lock().unwrap() = None;
        *self.tools.0.shown.lock().unwrap() = None;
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

/// The most important one. The editor keeps a picture only in a pause, and a slide gets it from the library.
#[test]
fn what_was_hidden_a_moment_ago_is_on_no_slide() {
    let mut story = Both::new("hidden");
    story.stage.hears("take a picture of this");
    story.stage.until("the editor opens", Stage::has_editor);
    let with_it = json!({ "title": "The cabin", "picture": "newest" });
    let slides = json!({ "do": "make_slides", "name": "Water", "slides": [with_it] });
    story.replies(&[slides, done("It is open.")]);
    story.computer.shows_what_opens(&story.tools);
    story.stage.hears("hide the mail address");
    assert_eq!(story.stage.marks(), [COVER]);
    story
        .stage
        .hears("make a presentation with my last picture");
    story.is_line("It is open");
    let pictures = pictures(&story.file("Water")).unwrap();
    assert_eq!(pictures.len(), 1);
    assert!(!shows_ground(&file::read(&pictures[0]).unwrap()));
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

/// Each "undo that" goes back the last thing that is still there, and each "do it again" brings back what went last. Whether it was a
/// picture or a presentation makes no difference.
#[test]
fn slides_and_a_saved_picture_go_and_come_in_any_order() {
    let (picture, slides) = ("take a picture of this and save it", WATER);
    for order in [[picture, slides], [slides, picture]] {
        let mut story = Both::new(&format!("order-{}", order[0].len()));
        story.will_make(&["Water", "Rivers"]);
        let first = match order[0] == picture {
            true => There { kept: 1, ..NOTHING },
            false => There {
                presentations: 1,
                ..NOTHING
            },
        };
        let both = There {
            kept: 1,
            presentations: 1,
            ..NOTHING
        };
        for (words, there) in order.into_iter().zip([first, both]) {
            story.leads_to(words, there);
            story.is_line(if words == picture {
                SAVED
            } else {
                "It is open"
            });
            story.leaves_the_presentation();
        }
        for _ in 0..2 {
            story.leads_to("undo that", first);
            story.leads_to("undo that", NOTHING);
            story.leads_to("do it again", first);
            story.leads_to("do it again", both);
        }
        assert_eq!(story.asked(), 1);
    }
}

/// The editor stays in front while slides are made, because nothing on this computer shows them. "Undo that" is about them all the same,
/// and only then about what was done in the editor before.
#[test]
fn undo_reaches_past_the_editor_and_back_into_it() {
    let mut story = Both::new("past-editor");
    story.stage.hears("take a picture of this");
    story.stage.until("the editor opens", Stage::has_editor);
    let marked = There {
        marks: 1,
        kept: 1,
        ..NOTHING
    };
    story.leads_to("draw an arrow to save", marked);
    *story.computer.0.app.lock().unwrap() = None;
    story.replies(&[portion("Water", &["Water", "Rivers"])]);
    story.replies(&[done("It is in your documents.")]);
    let both = There {
        presentations: 1,
        ..marked
    };
    story.leads_to(WATER, both);
    story.stage.until("the AI has answered", |stage| {
        stage.line().starts_with("It is in your documents")
    });
    assert!(story.stage.editor_is_in_front());
    let bare = There { marks: 0, ..marked };
    for _ in 0..2 {
        story.leads_to("undo that", marked);
        story.leads_to("undo that", bare);
        story.leads_to("do it again", marked);
        story.leads_to("do it again", both);
    }
    // Whoever goes on in the editor has that in mind.
    story.leads_to("draw an arrow to save", There { marks: 2, ..both });
    story.leads_to("undo that", both);
    assert_eq!(story.asked(), 2);
}

/// The same for a picture that is taken and saved while somebody cuts a video. After "undo that", the window for cutting knows what "do
/// it again" means, too.
#[test]
fn undo_reaches_past_the_window_for_cutting() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("past-cutter");
    story.records("record this window", Millis(1_500));
    story.stage.hears("stop");
    story.is_kept();
    story.opens();
    let cut = There {
        is_cut: true,
        kept: 1,
        ..NOTHING
    };
    story.leads_to("cut off the first second", cut);
    let both = There { kept: 2, ..cut };
    story.leads_to("take a picture of the screen and save it", both);
    story.is_line(SAVED);
    for _ in 0..2 {
        story.leads_to("undo that", cut);
        story.leads_to(
            "undo that",
            There {
                is_cut: false,
                ..cut
            },
        );
        story.leads_to("do it again", cut);
        story.leads_to("do it again", both);
    }
    assert_eq!(story.asked(), 0);
}

/// "It" is what they have just ordered then, and not what is open. And whoever tells a story at length speaks of pictures in it, too.
#[test]
fn what_is_ordered_elsewhere_has_nothing_to_do_with_what_is_open() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("elsewhere");
    let orders = [
        "make a presentation about boats and send it to Mara",
        "write a very long story about a boat and let it end when the picture on the wall is gone",
        "what is the weather tomorrow",
        "एक नाव के बारे में लंबी कहानी लिखो",
        "मेरी डायरी में एक कविता लिखो",
        "एक चिट्ठी लिखो",
        "ஒரு படகு பத்தி நீளமான கதை எழுது",
        "ஒரு லெட்டர் எழுது",
        "மீராவுக்கு ஒரு மெயில் எழுது",
    ];
    let goes_past_it = |story: &mut Both| {
        for words in orders {
            story.replies(&[done("That is done.")]);
            let asked = story.asked();
            story.stage.hears(words);
            story.is_asked(asked + 1);
            story.stage.until("it is over", |stage| !stage.works());
            let told = story.tools.0.said.lock().unwrap().clone();
            assert!(
                told.contains(&format!("What I want now: {words}")),
                "{told}"
            );
            assert!(!told.contains("on the clipboard"), "{words}: {told}");
        }
    };

    story.stage.hears("take a picture of this");
    story.stage.until("the editor opens", Stage::has_editor);
    goes_past_it(&mut story);

    story.records("record the screen", Millis(300));
    story.stage.hears("stop the recording");
    story.is_kept();
    goes_past_it(&mut story);

    story.stage.hears("open my last video");
    story.stage.until("it opens", Stage::has_cutter);
    goes_past_it(&mut story);
}

/// Nobody makes a pause between the two. What they say is in the video, and the bar is closed.
#[test]
fn a_recording_ends_and_the_slides_begin_in_one_sentence() {
    if !has_videos() {
        return;
    }
    for records in ["record the screen", "record the screen with my voice"] {
        let mut story = Both::new(&format!("in-one-{}", records.len()));
        story.will_make(&["Water", "Rivers"]);
        story.stage.hears(records);
        story.stage.until("the sign is there", Stage::has_sign);
        story.is(Phase::Records);
        let words = "stop recording and make a presentation about water";
        match story.film().record().with.my_voice {
            true => story.says(words),
            false => story.stage.hears(words),
        }
        story.is_line("It is open");
        // On a busy computer, the files of the recording can take longer than the slides.
        let has_ended = |stage: &mut Stage| !stage.has_sign();
        story.stage.until("the sign leaves", has_ended);
        assert_eq!(story.slides("Water"), ["Water", "Rivers"]);
        let told = story.tools.0.said.lock().unwrap().clone();
        assert!(!told.contains("stop recording"), "{told}");
    }
}

/// An AI that makes slides cannot take one, and hears nothing of it.
#[test]
fn a_picture_is_taken_while_slides_are_made() {
    let mut story = Both::new("while");
    story.will_make(&["Water", "Rivers"]);
    let tools = story.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    story.stage.hears(WATER);
    story.is_asked(1);
    story.stage.hears("take a picture of this");
    story.stage.until("the editor opens", Stage::has_editor);
    story.stage.hears("hide the mail address");
    assert_eq!(story.stage.marks(), [COVER]);
    assert!(story.stage.works(), "the AI still thinks");
    drop(thinks);
    story.is_line("It is open");
    let told = tools.0.said.lock().unwrap().clone();
    assert!(!told.contains("picture"), "{told}");
    story.will_add(2, json!({ "title": "The cabin", "picture": "newest" }));
    story.stage.hears("put it into the presentation");
    story.is_line("That is done");
    assert_eq!(story.slides("Water"), ["Water", "Rivers", "The cabin"]);
    let pictures = pictures(&story.file("Water")).unwrap();
    assert_eq!(pictures.len(), 1);
    assert!(!shows_ground(&file::read(&pictures[0]).unwrap()));
}

/// No other app knows these words, so they are for the window that openctrl had in front a moment ago.
#[test]
fn what_only_a_video_or_a_picture_can_mean_finds_its_window() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("behind");
    story.records("record the screen", Millis(2_500));
    story.stage.hears("stop the recording");
    story.is_kept();
    story.opens();
    story.will_make(&["Water", "Rivers"]);
    story.stage.hears(WATER);
    story.is_line("It is open");
    story.stage.another_app_comes_to_the_front();
    let asked = story.asked();
    story.stage.hears("cut the first second");
    assert_eq!(story.stage.changes().start, Millis(1_000));

    story.stage.hears("take a picture of this window");
    story.stage.until("the editor opens", Stage::has_editor);
    story.stage.another_app_comes_to_the_front();
    story.stage.hears("blur the mail address");
    assert_eq!(story.stage.marks().len(), 1);
    assert_eq!(story.asked(), asked);

    // An app can have lines that are cut, and a name that is hidden.
    for words in ["cut the first line", "hide my name"] {
        story.stage.another_app_comes_to_the_front();
        story.replies(&[done("That is done.")]);
        let asked = story.asked();
        story.stage.hears(words);
        story.is_asked(asked + 1);
        story.stage.until("it is over", |stage| !stage.works());
    }
    assert_eq!(story.stage.marks().len(), 1);
}

/// It is told once, right after the words in which it happened, because this computer has understood them. They are done all the same,
/// also by a window of openctrl, and nobody has to read it faster because of that.
#[test]
fn a_refused_key_is_told_in_the_middle_of_everything() {
    if !has_videos() {
        return;
    }
    let mut story = Both::new("refused");
    story.records("record the screen", Millis(2_500));
    story.will_make(&["Water", "Rivers"]);
    story.stage.hears_without_the_service(WATER);
    assert!(story.stage.tells_of_the_service(), "slides are made");
    story.is_line("It is open");
    story.is(Phase::Records);
    story.stage.hears_without_the_service("stop the recording");
    assert!(story.stage.tells_of_the_service(), "a video was made");
    story.is_kept();
    story.opens();
    story
        .stage
        .hears_without_the_service("cut the first second");
    assert!(story.stage.tells_of_the_service(), "a video is cut");
    assert_eq!(story.stage.changes().start, Millis(1_000));
    let picture = "take a picture of this window";
    story.stage.hears_without_the_service(picture);
    story.stage.until("the editor opens", Stage::has_editor);
    assert!(story.stage.tells_of_the_service(), "a picture is open");
}
