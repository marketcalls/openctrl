//! The five ways to decide, together with everything else that openctrl makes: presentations, recordings, pictures and long texts. Each
//! story is told in every way, with a decision service that answers, with one that never does, and with one that is wrong and sure of it.
//!
//! Two things hold in all of them. Nothing is done twice, whoever decides. And what one question costs counts once for the day.

use super::*;
use crate::draft::fake::{Decisions, Says};
use crate::job::tests::press;
use openctrl_core::decisions::{Deciding, DecidingWith};

const NEW_NOTE: &str = "make a new note";
/// Dollars for one answer of the AI. One of the decision model costs a cent.
const PRICE: f64 = 0.25;
const CENT: f64 = 0.01;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Service {
    /// It knows the button for a new note.
    Answers,
    Silent,
    /// It is sure of a button that deletes, of one that is not there, and that everything is done.
    Wrong,
}

struct Ways {
    both: Both,
    service: Arc<Decisions>,
    way: Deciding,
    is: Service,
}

impl Deref for Ways {
    type Target = Both;

    fn deref(&self) -> &Both {
        &self.both
    }
}

impl DerefMut for Ways {
    fn deref_mut(&mut self) -> &mut Both {
        &mut self.both
    }
}

/// Tells the story once for every way and every service.
#[track_caller]
fn in_every_way(name: &str, tell: impl Fn(&mut Ways)) {
    for (number, way) in Deciding::ALL.into_iter().enumerate() {
        for is in [Service::Answers, Service::Silent, Service::Wrong] {
            if way.group() == DecidingWith::AiOnly && is != Service::Answers {
                continue; // nobody asks it
            }
            println!("{name}: {} with a service that is {is:?}", way.name());
            let mut story = Ways::new(&format!("{name}-{number}{}", is as u8), way, is);
            tell(&mut story);
            story.rests();
            story.counts_everything_once();
        }
    }
}

impl Ways {
    fn new(name: &str, way: Deciding, is: Service) -> Ways {
        let both = Both::new(name);
        *both.tools.0.price.lock().unwrap() = PRICE;
        *both.tools.0.text.lock().unwrap() = Some(String::new());
        let service = Decisions::saying([]);
        both.tools.with_decisions(way, &service);
        let story = Ways {
            both,
            service,
            way,
            is,
        };
        story.will_decide();
        story
    }

    /// For the next order.
    fn will_decide(&self) {
        let says = match self.is {
            Service::Answers => vec![Says::Press("New note"), Says::Done],
            Service::Silent => vec![],
            Service::Wrong => vec![
                Says::Press("Delete note"),
                Says::Press("Nowhere"),
                Says::Done,
                Says::Press("Delete note"),
            ],
        };
        *self.service.says.lock().unwrap() = says.into();
        let takes = Duration::from_secs(if self.is == Service::Silent { 60 } else { 0 });
        *self.service.takes.lock().unwrap() = takes;
    }

    fn pressed(&self) -> usize {
        *self.tools.0.pressed.lock().unwrap()
    }

    fn is_over(&mut self) {
        self.stage.until("it is over", |stage| !stage.works());
    }

    fn went_out(&self) -> (usize, usize, usize) {
        (self.asked(), self.service.questions(), self.pressed())
    }

    /// Nobody says anything. So nothing goes out, and nothing costs.
    fn rests(&mut self) {
        self.is_over();
        let before = self.went_out();
        self.stage.waits(Duration::from_secs(5));
        thread::sleep(Duration::from_millis(50));
        assert_eq!(self.went_out(), before, "while nobody gives an order");
    }

    /// What openctrl thinks about while somebody speaks is paid, too, and that can come a moment later.
    fn counts_everything_once(&mut self) {
        let tools = self.tools.clone();
        let bill = tools.0.paid.lock().unwrap().unwrap_or_default();
        let expected = bill + self.service.questions() as f64 * CENT;
        let spent = || tools.0.spent.lock().unwrap().iter().sum::<f64>();
        self.stage
            .until(&format!("${expected:.2} are counted"), |_| {
                (spent() - expected).abs() < 1e-6
            });
    }
}

/// Slides are the work of the AI. A decision model can only press.
#[test]
fn a_presentation_gets_one_more_slide() {
    in_every_way("slides", |story| {
        story.will_make(&["Water", "Rivers"]);
        story.stage.hears(WATER);
        story.is_line("It is open");
        assert_eq!(story.slides("Water"), ["Water", "Rivers"]);
        story.will_add(2, json!({ "title": "Wells" }));
        story.stage.hears("add a slide about wells");
        story.is_line("That is done");
        assert_eq!(story.slides("Water"), ["Water", "Rivers", "Wells"]);
        assert_eq!(story.computer.files("documents").len(), 1);
        assert_eq!(story.went_out(), (2, 0, 0));
        story.leaves_the_presentation();
        story.stage.hears("undo that");
        let (computer, asked) = (story.computer.clone(), story.asked());
        let is_back = move || {
            let file = fs::read(computer.documents().join("Water.pptx"));
            file.is_ok_and(|it| read(&it).is_some_and(|slides| slides.len() == 2))
        };
        story.stage.until("the slide is gone", |_| is_back());
        assert_eq!(story.asked(), asked, "without an AI");
    });
}

/// "Stop" ends both at once, and keeps the video.
#[test]
fn a_recording_begins_while_a_task_runs_and_stop_ends_both() {
    if !has_videos() {
        return;
    }
    in_every_way("records", |story| {
        // Two of the ways ask whether one press is all of it, which it is not. The third one begins with it, and leaves the rest to the AI.
        if story.is == Service::Answers {
            let begins = story.way == Deciding::DecisionsFirst;
            let begins = begins.then_some(Says::Press("New note"));
            let says = begins.into_iter().chain([Says::NotSure]);
            *story.service.says.lock().unwrap() = says.collect();
        }
        let tools = story.tools.clone();
        story.replies(&[done("It is there.")]);
        // An AI that is stopped does not think on.
        *tools.0.thinks_for.lock().unwrap() = Duration::from_secs(60);
        story.stage.hears("make a new note and close the window");
        story.is_asked(1);
        story.records("record the screen", Millis(300));
        assert!(story.stage.works(), "the task runs on");
        story.stage.hears("stop");
        story.is_line("Stopped");
        // They can read that first, and nobody has to wait for it here.
        story.stage.waits(Duration::from_secs(7));
        story.is_kept();
        story.is_over();
        let before = story.went_out();
        story.rests();
        assert_eq!(story.went_out(), before, "after the word");
        assert!(story.pressed() <= 1);
        assert!(story.tools.0.text.lock().unwrap().as_deref() == Some(""));
    });
}

/// The picture is for the editor, and what follows is for the app to which they go then.
#[test]
fn a_cover_on_a_picture_and_then_an_order_with_several_steps() {
    in_every_way("several", |story| {
        story.stage.hears("take a picture of this");
        story.stage.until("the editor opens", Stage::has_editor);
        story.stage.hears("blur the mail address");
        assert_eq!(story.stage.marks().len(), 1);
        assert_eq!(story.went_out(), (0, 0, 0), "nobody has to think");
        story.stage.another_app_comes_to_the_front();
        let name = "The boat";
        let write = Step::Do(Action::Type(ControlId(5), name.into()));
        story.says_soon([
            vec![press()],
            vec![write],
            vec![Step::Done("It is there.".into())],
        ]);
        story
            .stage
            .hears("make a new note, write the boat into it and leave it open");
        story.is_line("It is there");
        assert_eq!(story.pressed(), 1, "once, whoever does it");
        assert_eq!(story.tools.0.text.lock().unwrap().as_deref(), Some(name));
        assert_eq!(story.stage.marks().len(), 1);
        assert_eq!(story.went_out(), (3, 0, 1), "a text is for the AI");
    });
}

#[test]
fn a_long_text_stands_in_the_document_once() {
    in_every_way("long", |story| {
        *story.tools.0.field.lock().unwrap() = Some("Story".into());
        let long = "The boat was late again, and nobody on the lake knew why.\n".repeat(300);
        let write = Step::Do(Action::Type(ControlId(5), long.clone()));
        let replies = vec![write, Step::Done("It is in your document.".into())];
        story.tools.0.replies.lock().unwrap().push_back(Ok(replies));
        story
            .stage
            .hears("write a long story about a boat and its crew into my document");
        story.is_line("It is in your document");
        assert_eq!(story.tools.0.text.lock().unwrap().as_deref(), Some(&*long));
        assert_eq!(story.went_out(), (1, 0, 0));
    });
}

/// The one thing that a decision model may do by itself. If it does not answer or is wrong, the AI does it, and nobody waits long.
#[test]
fn a_single_press_is_done_once() {
    in_every_way("press", |story| {
        *story.tools.0.reads.lock().unwrap() = Some(presses_if_nobody_did);
        for _ in 0..2 {
            let before = story.pressed();
            story.will_decide();
            story.stage.hears(NEW_NOTE);
            story.is_over();
            assert_eq!(story.pressed(), before + 1, "once, whoever does it");
        }
        let is_asked = story.service.questions() > 0;
        match story.way {
            Deciding::AiOnly | Deciding::AiOnlyAsBefore => assert!(!is_asked),
            // An AI that answers at once can end the question before it has gone out.
            Deciding::Together => {}
            Deciding::DecisionsFirst | Deciding::SortFirst => assert!(is_asked),
        }
    });
}

/// On a slow computer a decision can press and then miss its time, so the AI goes on. It only knows from openctrl what was done.
fn presses_if_nobody_did(told: &str) -> Step {
    match told.contains("\"Pressing New note\": done") {
        true => Step::Done("It is there.".into()),
        false => press(),
    }
}

/// Neither the task nor the recording notices it, and the next order is decided in the new way.
#[test]
fn the_way_is_chosen_beside_a_task_and_a_recording() {
    if !has_videos() {
        return;
    }
    let mut story = Ways::new("changes", Deciding::DecisionsFirst, Service::Answers);
    let tools = story.tools.clone();
    *story.service.says.lock().unwrap() = [Says::Press("New note"), Says::NotSure].into();
    story.replies(&[done("It is there.")]);
    *tools.0.thinks_for.lock().unwrap() = Duration::from_secs(60);
    story.stage.hears("make a new note and close the window");
    story.is_asked(1);
    story.records("record the screen", Millis(300));
    let before = story.went_out();
    story.stage.hears("use AI only");
    story.stage.until("it is chosen", |_| {
        *tools.0.decides.lock().unwrap() == Deciding::AiOnly
    });
    assert!(story.stage.works() && story.stage.has_sign());
    assert_eq!(story.went_out(), before, "the task is not asked anew");
    story.stage.hears("stop");
    story.is_line("Stopped");
    story.stage.waits(Duration::from_secs(7));
    story.is_kept();

    *tools.0.thinks_for.lock().unwrap() = Duration::ZERO;
    tools.0.replies.lock().unwrap().clear();
    story.will_decide();
    story.says_soon([vec![press()], vec![Step::Done("It is there.".into())]]);
    story.stage.hears(NEW_NOTE);
    story.is_line("It is there");
    let (asked, questions, pressed) = before;
    assert_eq!(story.went_out(), (asked + 2, questions, pressed + 1));
    let told = tools.0.heard.lock().unwrap().join("\n");
    assert!(!told.contains("AI only"), "{told}");
}
