use super::*;
use crate::draft::OnlyLooks;
use crate::draft::fake::{Decisions, Says};
use crate::job::tests::{FakeTools, press};
use openctrl_bench::said::{Outcome as Heard, Said, answer as answer_line};
use openctrl_bench::tasks::TASKS;
use openctrl_core::ai::{AiTrouble, Step};
use openctrl_core::screen::ControlId;
use openctrl_core::sketch::{Board, Sketch};
use std::env::temp_dir;
use std::fs;
use std::io::{BufReader, Write, pipe};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, channel};

const PATIENCE: Duration = Duration::from_secs(20);
const LIGHT: &str = "Turn on the light";

/// Opens everything at once, and only in its own mind.
pub struct Quick;

impl System for Quick {
    fn installed(&self) -> Vec<App> {
        ["Calculator", "Photo Studio", "Sound Studio"]
            .map(|name| App {
                name: name.into(),
                path: name.into(),
            })
            .into()
    }

    fn browser(&self, _: &[App]) -> Option<App> {
        None
    }

    fn open_app(&self, _: &App, then: Then) {
        then(Ok(()));
    }

    fn open_address(&self, _: &Address, then: Then) {
        then(Ok(()));
    }

    fn not_understood(&self) {}

    fn plays(&self) -> bool {
        false
    }

    fn used_ais(&self) -> Vec<String> {
        vec![]
    }

    fn language(&self) -> Option<String> {
        Some("en-IN".into())
    }
}

/// A folder for settings and saved tasks, gone at the end.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!("openctrl-benchmark-{}-{number}", std::process::id());
        let folder = temp_dir().join(name);
        fs::create_dir(&folder).unwrap();
        Folder(folder)
    }

    pub fn with(settings: &str) -> Folder {
        let folder = Folder::new();
        fs::write(folder.0.join("settings.json"), settings).unwrap();
        folder
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// openctrl without a screen, and the program that drives it.
struct Desk {
    engine: Watched<LocalEngine<Opens<Quick>>>,
    tools: FakeTools,
    lines: Receiver<String>,
    program: io::PipeWriter,
    scenes: Option<UnboundedReceiver<Scene>>,
}

impl Desk {
    fn new(tools: &FakeTools, folder: &Folder) -> Desk {
        Desk::deciding(tools, folder, None)
    }

    fn deciding(tools: &FakeTools, folder: &Folder, way: Option<Deciding>) -> Desk {
        let (send, lines) = channel();
        let tell = move |event: &Event| {
            let line = format!(r#"{{"event":"{}",{}}}"#, event.name(), event.more());
            let _ = send.send(line.replace(",}", "}"));
        };
        let (input, program) = pipe().unwrap();
        let input = BufReader::new(input);
        let wanted = way.map(|way| Wanted { way, from: None });
        let engine = engine(Quick, tools.clone(), &folder.0, wanted, tell, input);
        Desk {
            engine,
            tools: tools.clone(),
            lines,
            program,
            scenes: None,
        }
    }

    fn submit(&mut self, words: &str) {
        let (show, scenes) = Show::new();
        self.engine.submit(&words.into(), show);
        self.scenes = Some(scenes);
    }

    fn line(&self) -> String {
        self.lines.recv_timeout(PATIENCE).expect("an event")
    }

    fn next(&self) -> Said {
        let line = self.line();
        Said::read(&line).unwrap_or_else(|| panic!("the runner does not understand {line}"))
    }

    /// Everything that is told until the task has ended, as the runner reads it.
    fn until_the_end(&self) -> Vec<Said> {
        let mut told = vec![self.next()];
        while !matches!(told.last(), Some(Said::Finished { .. })) {
            told.push(self.next());
        }
        told
    }

    fn end(&self) -> (Heard, bool) {
        match self.until_the_end().pop() {
            Some(Said::Finished {
                outcome,
                from_memory,
                ..
            }) => (outcome, from_memory),
            other => panic!("{other:?}"),
        }
    }

    /// As the runner writes it.
    fn answer(&mut self, number: u64, yes: bool) {
        writeln!(self.program, "{}", answer_line(number, yes)).unwrap();
    }

    fn pressed(&self) -> usize {
        *self.tools.0.pressed.lock().unwrap()
    }
}

/// The real rules ask about this button.
fn delete() -> Vec<Step> {
    let press = Step::Do(action::Action::Press(ControlId(4)));
    vec![press, Step::Done("It is gone.".into())]
}

fn done() -> Step {
    Step::Done("Done.".into())
}

fn question(number: u64, safety: bool) -> Said {
    Said::Question { number, safety }
}

/// Knows the window in front, and would take long for all others.
struct Slow;

impl Desktop for Slow {
    fn look(&mut self, _: bool) -> Result<Look, Trouble> {
        panic!("nobody needs the other windows")
    }

    fn look_at_front(&mut self, _: bool) -> Result<Look, Trouble> {
        Ok(Look::default())
    }

    fn find(&mut self, _: &action::Action, _: &Look) -> Result<Target, Trouble> {
        Err(Trouble::Gone)
    }

    fn act(&mut self, _: Approved, _: &Signal) -> Result<Option<String>, Trouble> {
        Err(Trouble::Gone)
    }

    fn person_did(&mut self) -> PersonDid {
        PersonDid {
            holds: true,
            ..PersonDid::default()
        }
    }

    fn person_clicked_here(&mut self) -> Option<Instant> {
        Some(Instant::now())
    }

    fn settle(&mut self, _: Duration) -> Settled {
        Settled::Quiet
    }
}

fn observer(tell: impl Fn(&Event) + Send + Sync + 'static) -> Arc<Observer> {
    Arc::new(Observer {
        tell: Arc::new(tell),
        now: Mutex::default(),
        watch: Arc::default(),
    })
}

/// Otherwise the benchmark would measure something slower than what people use.
#[test]
fn another_ai_can_be_measured_than_the_one_in_the_settings() {
    let chosen = AiChoice {
        provider: "Anthropic".into(),
        address: Some("https://ai.example/v1".into()),
        model: "small".into(),
    };
    let settings = Settings {
        ai: Some(chosen.clone()),
        ..Settings::default()
    };
    let with = |wanted: Option<&str>| {
        let settings = with_wanted_ai(settings.clone(), wanted.map(Into::into));
        settings.ai.unwrap()
    };
    let wanted = with(Some("Claude Code/sonnet"));
    let parts = (&*wanted.provider, &*wanted.model, wanted.address);
    assert_eq!(parts, ("Claude Code", "sonnet", None));
    // The model of a router has a line in its name, too.
    assert_eq!(with(Some("OpenRouter/maker/model")).model, "maker/model");
    for nothing in [None, Some(""), Some("Codex")] {
        assert_eq!(with(nothing), chosen);
    }
}

#[test]
fn a_look_at_the_front_window_stays_one() {
    let mut desktop = Acting {
        desktop: Box::new(Slow),
        observer: observer(|_| ()),
    };
    assert_eq!(desktop.look_at_front(false), Ok(Look::default()));
}

#[test]
fn whichever_way_it_looks_the_time_until_then_is_known() {
    type Looks = fn(&mut Acting) -> Result<Look, Trouble>;
    let ways: [Looks; 2] = [|it| it.look(false), |it| it.look_at_front(false)];
    for (number, look) in ways.into_iter().enumerate() {
        let mut desktop = Acting {
            desktop: Box::new(FakeTools::default()),
            observer: observer(|_| ()),
        };
        desktop.observer.begins(false);
        look(&mut desktop).unwrap();
        desktop.observer.acts();
        let first = desktop.observer.watch.first_step().unwrap();
        assert!(first.begins.is_some(), "way {number}");
    }
}

/// Without that everything compiles, but no window is brought back, and nobody sees that the person has ordered it already.
#[test]
fn whoever_wraps_a_desktop_passes_on_what_the_hands_of_the_person_did() {
    let acting = Acting {
        desktop: Box::new(Slow),
        observer: observer(|_| ()),
    };
    let only_looks = OnlyLooks(Box::new(Slow));
    let wrappers: [Box<dyn Desktop>; 2] = [Box::new(acting), Box::new(only_looks)];
    for mut desktop in wrappers {
        assert!(desktop.person_did().holds);
        assert!(desktop.person_clicked_here().is_some());
    }
}

#[test]
fn a_yes_counts_only_for_the_question_that_is_open_and_only_once() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::saying([delete()]), &folder);
    desk.answer(1, true); // before anybody asked
    desk.submit("tidy up my notes");
    assert_eq!(desk.next(), question(1, true));
    for line in [
        "yes",
        "{}",
        r#"{"answer":1}"#,
        r#"{"answer":1,"yes":"true"}"#,
    ] {
        writeln!(desk.program, "{line}").unwrap();
    }
    desk.answer(0, true);
    desk.answer(2, true);
    let silence = desk.lines.recv_timeout(Duration::from_millis(200));
    assert!(silence.is_err(), "{silence:?}");
    assert_eq!(desk.pressed(), 0);

    desk.answer(1, true);
    let line = desk.line();
    assert_eq!(line, r#"{"event":"answered","number":1,"yes":true}"#);
    let told = desk.until_the_end();
    assert_eq!(told[0], Said::Acted);
    assert_eq!(desk.pressed(), 1);
    desk.answer(1, true);
    let silence = desk.lines.recv_timeout(Duration::from_millis(100));
    assert!(silence.is_err(), "{silence:?}");
}

/// After the first no, the AI may try something else.
#[test]
fn no_is_no() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::saying([delete(), delete()]), &folder);
    desk.submit("tidy up my notes");
    for number in [1, 2] {
        while desk.next() != question(number, true) {}
        desk.answer(number, false);
        let answered = format!(r#"{{"event":"answered","number":{number},"yes":false}}"#);
        assert_eq!(desk.line(), answered);
    }
    assert_eq!(desk.end(), (Heard::Refused, false));
    assert_eq!(desk.pressed(), 0);
}

/// The yes of a slow program must not end up at the question after the one that it is for.
#[test]
fn after_the_person_has_answered_the_program_is_too_late() {
    let folder = Folder::new();
    let tools = FakeTools::saying([delete(), delete()]);
    let mut desk = Desk::new(&tools, &folder);
    desk.submit("tidy up my notes");
    assert_eq!(desk.next(), question(1, true));
    desk.engine.press(Action::Choose(1));
    desk.answer(1, true);
    while desk.next() != question(2, true) {}
    desk.answer(1, true);
    let silence = desk.lines.recv_timeout(Duration::from_millis(200));
    assert!(silence.is_err(), "{silence:?}");
    desk.engine.press(Action::Choose(1));
    assert_eq!(desk.end(), (Heard::Refused, false));
    assert_eq!(desk.pressed(), 0);
}

/// In the moment before openctrl shows what comes next, the old question must not look open any more.
#[test]
fn a_question_is_over_as_soon_as_the_person_pressed_something() {
    let choice = |weight| Choice {
        label: String::new(),
        weight,
    };
    let asks = Scene::Question {
        progress: Default::default(),
        title: String::new(),
        about: String::new(),
        choices: vec![choice(Weight::Danger), choice(Weight::No)],
        write: false,
        by_voice: Default::default(),
    };
    for pressed in [Action::Choose(1), Action::Stop] {
        let (send, told) = channel();
        let observer = observer(move |event| send.send(event.clone()).unwrap());
        observer.sees(&asks);
        observer.person_pressed(pressed);
        observer.hears(1, true, |action| panic!("pressed {action:?}"));
        let asked = Event::Question {
            number: 1,
            safety: true,
        };
        assert_eq!(told.try_iter().collect::<Vec<_>>(), [asked]);
        // And this is how it looks when nobody was faster.
        observer.sees(&asks);
        let mut pressed = None;
        observer.hears(2, true, |action| pressed = Some(action));
        assert_eq!(pressed, Some(Action::Choose(0)));
    }
}

/// Only the person knows what they meant, so a yes means nothing there.
#[test]
fn a_question_of_the_ai_or_about_an_app_is_only_ever_passed_over() {
    let folder = Folder::new();
    for choices in [vec![], vec!["Work".to_string(), "Home".to_string()]] {
        let ask = Step::Ask("Which note?".into(), choices);
        let tools = FakeTools::saying([vec![ask], vec![press(), done()]]);
        let mut desk = Desk::new(&tools, &folder);
        desk.submit("make a new note");
        assert_eq!(desk.next(), question(1, false));
        desk.answer(1, true);
        assert_eq!(
            desk.line(),
            r#"{"event":"answered","number":1,"yes":false}"#
        );
        assert_eq!(desk.end().0, Heard::Done);
    }
    let mut desk = Desk::new(&FakeTools::default(), &folder);
    desk.submit("open studio");
    assert_eq!(desk.next(), question(1, false));
    desk.answer(1, true);
    desk.next();
    assert_eq!(desk.end(), (Heard::Refused, false));
}

#[test]
fn questions_are_counted_on_from_one_task_to_the_next() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::saying([delete(), delete()]), &folder);
    for number in [1, 2] {
        desk.submit("tidy up my notes");
        assert_eq!(desk.next(), question(number, true));
        desk.answer(1, true);
        desk.answer(2, true);
        assert_eq!(desk.end().0, Heard::Done);
    }
    assert_eq!(desk.pressed(), 2);
}

#[test]
fn every_end_has_a_word_that_the_runner_knows() {
    let words = || "Zebra".to_string();
    for (how, heard) in [
        (Outcome::Done(words()), Heard::Done),
        (Outcome::Said(words()), Heard::Said),
        (Outcome::Stopped, Heard::Stopped),
        (Outcome::Stuck(Trouble::Stopped), Heard::Stopped),
        (Outcome::AiFailed(AiTrouble::Stopped), Heard::Stopped),
        (Outcome::Refused, Heard::Refused),
        (Outcome::Stuck(Trouble::Failed(words())), Heard::Stuck),
        (Outcome::TooLong, Heard::TooLong),
        (Outcome::TooExpensive, Heard::TooExpensive),
        (
            Outcome::AiFailed(AiTrouble::Other(words())),
            Heard::AiFailed,
        ),
    ] {
        let event = Event::Finished {
            outcome: outcome(&how),
            from_memory: true,
            ago: Duration::from_millis(7),
            first: None,
        };
        let line = format!(r#"{{"event":"{}",{}}}"#, event.name(), event.more());
        let expected = Said::Finished {
            outcome: heard,
            from_memory: true,
            ago_ms: 7,
            first: None,
        };
        assert_eq!(Said::read(&line), Some(expected), "{how:?}");
    }
}

#[test]
fn what_needs_no_ai_is_told_too() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::default(), &folder);
    let end = |outcome| Said::Finished {
        outcome,
        from_memory: false,
        ago_ms: 0,
        first: None,
    };
    for words in ["open calculator", "open example.com/news", "mute"] {
        desk.submit(words);
        let told = desk.until_the_end();
        assert_eq!(told[0], Said::Acted, "{words}");
        assert_eq!(told.len(), 2, "{words}: {told:?}");
        assert!(matches!(
            &told[1],
            Said::Finished {
                outcome: Heard::Done,
                ..
            }
        ));
    }
    desk.submit("open file:///etc/hosts");
    assert_eq!(desk.until_the_end(), [end(Heard::Stuck)]);
    *desk.tools.0.no_ai.lock().unwrap() = true;
    desk.submit("make a new note");
    assert_eq!(desk.until_the_end(), [end(Heard::AiFailed)]);
    *desk.tools.0.no_ai.lock().unwrap() = false;
    *desk.tools.0.cannot_stop.lock().unwrap() = true;
    desk.submit("make a new note");
    assert_eq!(desk.end().0, Heard::Stuck);
}

/// It does nothing on the screen, so there is no first step, and no request either. Only the system tells how "2,450" is meant.
#[test]
fn a_sum_is_an_answer_without_a_request_and_without_a_step() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::default(), &folder);
    desk.submit("2,450 + 1");
    let told = desk.until_the_end();
    assert!(
        matches!(
            told[..],
            [Said::Finished {
                outcome: Heard::Said,
                from_memory: false,
                first: None,
                ..
            }]
        ),
        "{told:?}"
    );
}

/// Otherwise a spoken order would seem slower here than it is for people.
#[test]
fn a_spoken_order_begins_as_early_as_in_every_other_build() {
    let folder = Folder::new();
    let tools = FakeTools::saying([vec![press()], vec![done()]]);
    *tools.0.no_questions.lock().unwrap() = true;
    let mut desk = Desk::new(&tools, &folder);
    desk.submit("open calculator"); // now it knows the apps
    desk.end();
    desk.engine.is_used(true);
    desk.engine.hears("", false);
    desk.engine.hears("make a new note", true);
    let (show, scenes) = Show::new();
    let end = Instant::now() + PATIENCE;
    while *tools.0.asked.lock().unwrap() == 0 {
        assert!(Instant::now() < end, "nothing was asked before the end");
        thread::sleep(Duration::from_millis(2));
    }
    let wish = Wish::spoken("make a new note", None);
    desk.engine.submit(&wish, show);
    desk.scenes = Some(scenes);
    assert_eq!(desk.end().0, Heard::Done);
    assert_eq!((*tools.0.asked.lock().unwrap(), desk.pressed()), (2, 1));
}

#[test]
fn a_stop_is_told_as_a_stop() {
    let folder = Folder::new();
    let tools = FakeTools::saying([vec![press(), done()]]);
    *tools.0.stops.lock().unwrap() = true;
    let mut desk = Desk::new(&tools, &folder);
    desk.submit("make a new note");
    assert_eq!(desk.end().0, Heard::Stopped);
}

/// The runner has all numbers of a run before it hears that the run is over.
#[test]
fn every_request_to_the_ai_is_told_before_the_end() {
    let folder = Folder::with(
        r#"{"ai":{"provider":"","address":"https://ai.example/v1","model":"m \"1\""}}"#,
    );
    let tools = FakeTools::saying([vec![press()], vec![done()]]);
    *tools.0.price.lock().unwrap() = 0.25;
    let mut desk = Desk::new(&tools, &folder);
    desk.submit("make a new note");
    let told = desk.until_the_end();
    let calls = told.iter().filter_map(|said| match said {
        Said::AiCall { model, dollars, .. } => Some((model.as_str(), *dollars)),
        _ => None,
    });
    assert_eq!(
        calls.collect::<Vec<_>>(),
        [("m \"1\"", Some(0.25)); 2],
        "{told:?}"
    );
}

/// What it does is told in numbers, and what it costs as well. Without a wish, the AI decides alone, whatever the person chose.
#[test]
fn what_a_decision_model_did_is_told_before_the_end() {
    use Deciding::{AiOnly, DecisionsFirst, SortFirst, Together};
    for (way, name, questions) in [
        (None, "ai_only", 0),
        (Some(AiOnly), "ai_only", 0),
        (Some(DecisionsFirst), "decisions_first", 2),
        (Some(Together), "together", 1),
        (Some(SortFirst), "sort_first", 1),
    ] {
        let tools = FakeTools::saying([vec![press(), done()]]);
        *tools.0.decides.lock().unwrap() = Together;
        let says = [Says::Press("New note"), Says::Done];
        *tools.0.decisions.lock().unwrap() = Some(Decisions::saying(says));
        // In "together", the decision model is the first one.
        *tools.0.thinks_for.lock().unwrap() = Duration::from_millis(300);
        let mut desk = Desk::deciding(&tools, &Folder::new(), way);
        desk.submit("make a new note");
        let told = desk.until_the_end();
        let decided = told.iter().find_map(|said| match said {
            Said::Decided {
                way,
                from,
                quick,
                dollars,
                ..
            } => Some((way.as_str(), from.as_deref(), *quick, *dollars)),
            _ => None,
        });
        let Some((way, from, quick, dollars)) = decided else {
            panic!("{name}: {told:?}");
        };
        assert_eq!(way, name);
        assert_eq!(quick.questions, questions, "{name}: {quick:?}");
        let pressed = u32::from(questions > 0);
        assert_eq!(
            (quick.pressed, quick.held_back, quick.wrong),
            (pressed, 0, 0)
        );
        assert!(!quick.trouble);
        assert_eq!(from, (questions > 0).then_some("gemini"));
        let cents = dollars.map(|dollars| (dollars * 100.0).round());
        assert_eq!(cents, (questions > 0).then_some(questions.into()), "{name}");
        assert_eq!(desk.pressed(), 1, "{name}");
    }
}

/// Otherwise all of its time would stand in the stretch "until something happens on the screen".
#[test]
fn the_time_of_a_decision_model_stands_in_the_stretch_of_thinking() {
    const THINK: u64 = 250;
    let tools = FakeTools::default();
    let decisions = Decisions::saying([Says::Press("New note"), Says::Done]);
    *decisions.takes.lock().unwrap() = Duration::from_millis(THINK);
    *tools.0.decisions.lock().unwrap() = Some(decisions);
    let mut desk = Desk::deciding(&tools, &Folder::new(), Some(Deciding::DecisionsFirst));
    desk.submit("make a new note");
    let told = desk.until_the_end();
    let Some(Said::Finished {
        first: Some(first), ..
    }) = told.last()
    else {
        panic!("{told:?}");
    };
    // Some systems wake up a little early.
    assert!(first.thinks_ms >= Some(THINK - 5), "{first:?}");
    assert!(
        first.looks_ms.is_some() && first.acts_ms < Some(THINK),
        "{first:?}"
    );
}

/// What is slow here is known, so the time has to stand in the right place. All of it together is no more than what really passed.
#[test]
fn known_waits_stand_in_the_stretch_to_which_they_belong() {
    const LOOK: u64 = 60;
    const THINK: u64 = 250;
    const WAIT: u64 = 120;
    let wait = action::Action::WaitFor("Moon".into(), Duration::from_millis(WAIT));
    let replies = [
        vec![press()],
        vec![Step::Do(wait)],
        vec![done()],
        vec![done()],
    ];
    let tools = FakeTools::saying(replies);
    *tools.0.looks_for.lock().unwrap() = Duration::from_millis(LOOK);
    *tools.0.thinks_for.lock().unwrap() = Duration::from_millis(THINK);
    let mut desk = Desk::new(&tools, &Folder::new());
    let start = Instant::now();
    desk.submit("make a new note");
    let told = desk.until_the_end();
    let passed = start.elapsed().as_millis() as u64;
    let Some(Said::Finished {
        first: Some(first), ..
    }) = told.last()
    else {
        panic!("{told:?}");
    };
    // Some systems wake up a little early.
    const EARLY: u64 = 5;
    assert!(first.looks_ms >= Some(LOOK - EARLY), "{first:?}");
    assert!(first.thinks_ms >= Some(THINK - EARLY), "{first:?}");
    assert_eq!(first.hears_ms, None, "nobody spoke");
    let all = [
        first.begins_ms,
        first.looks_ms,
        first.thinks_ms,
        first.acts_ms,
    ];
    let all: u64 = all.into_iter().flatten().sum();
    // Each of the four is rounded up.
    assert!(all <= passed + 4, "{first:?} in {passed} ms");

    let calls: Vec<_> = (told.iter())
        .filter_map(|said| match said {
            Said::AiCall {
                waited_ms,
                only_done,
                ..
            } => Some((*waited_ms >= THINK - EARLY, *only_done)),
            _ => None,
        })
        .collect();
    assert_eq!(
        calls.get(..3),
        Some(&[(true, false), (true, false), (true, true)][..]),
        "{told:?}"
    );
    let waits: Vec<_> = (told.iter())
        .filter_map(|said| match said {
            Said::Waited { ms, in_vain } => Some((*ms >= WAIT - EARLY, *in_vain)),
            _ => None,
        })
        .collect();
    assert_eq!(waits, [(true, true)], "{told:?}");
}

/// Forgetting them must cost the person nothing.
#[test]
fn the_benchmark_learns_and_forgets_only_its_own_tasks() {
    let folder = Folder::new();
    let light = || vec![Step::Do(action::Action::Press(ControlId(3))), done()];
    let tools = FakeTools::saying([light(), light(), light()]);
    let mut desk = Desk::new(&tools, &folder);
    let mut ends = Vec::new();
    for _ in 0..3 {
        *tools.0.pressed.lock().unwrap() = 0; // the light is off again
        desk.submit(LIGHT);
        ends.push(desk.end());
    }
    assert_eq!(
        ends,
        [
            (Heard::Done, false),
            (Heard::Done, false),
            (Heard::Done, true)
        ]
    );
    assert_eq!(*tools.0.asked.lock().unwrap(), 2);
    assert_eq!(tools.0.memory.lock().unwrap().tasks().count(), 0);
    let own = folder.0.join("benchmark/learned.json");
    assert!(own.is_file() && !folder.0.join("learned.json").exists());

    forget_tasks(&folder.0).unwrap();
    *tools.0.pressed.lock().unwrap() = 0;
    desk.submit(LIGHT);
    assert_eq!(desk.end(), (Heard::Done, false), "it still knows it");
}

/// Nobody knows then which apps are hidden.
#[test]
fn nothing_is_done_from_memory_while_the_settings_cannot_be_read() {
    let folder = Folder::new();
    let light = || vec![Step::Do(action::Action::Press(ControlId(3))), done()];
    let mut desk = Desk::new(&FakeTools::saying([light(), light()]), &folder);
    let mut light_on = |settings: &str| {
        fs::write(folder.0.join("settings.json"), settings).unwrap();
        *desk.tools.0.pressed.lock().unwrap() = 0;
        desk.submit(LIGHT);
        (desk.end(), desk.pressed())
    };
    for _ in 0..2 {
        assert_eq!(light_on("{}"), ((Heard::Done, false), 1));
    }
    for settings in ["{", r#"{"learn":false}"#] {
        assert_eq!(light_on(settings), ((Heard::AiFailed, false), 0));
    }
    assert_eq!(light_on("{}"), ((Heard::Done, true), 1), "it was there");
}

/// The events are published with the results.
#[test]
fn no_event_holds_what_was_typed_shown_or_said() {
    let word = || "Zebra".to_string();
    let folder = Folder::new();
    let wait = action::Action::WaitFor(word(), Duration::from_millis(1));
    let answers: [Vec<Step>; 5] = [
        vec![Step::Do(wait)],
        vec![Step::Ask(word(), vec![word()])],
        vec![Step::Say(word()), press()],
        delete(),
        vec![Step::Done(word())],
    ];
    let tools = FakeTools::saying(answers);
    *tools.0.title.lock().unwrap() = word();
    let failures = [AiTrouble::Other(word()), AiTrouble::Limit(word())];
    let failures = failures.into_iter().map(Err);
    tools.0.replies.lock().unwrap().extend(failures);
    let mut desk = Desk::new(&tools, &folder);
    let mut lines = Vec::new();
    let mut questions = 0;
    for words in [
        "Delete the Zebra note",
        "make a Zebra note",
        "open zebra.example",
        "open https://zebra.example@192.0.2.7",
    ] {
        // Said aloud, and with what it means.
        let (show, scenes) = Show::new();
        let wish = Wish::spoken(words, Some(words));
        desk.engine.submit(&wish, show);
        desk.scenes = Some(scenes);
        loop {
            let line = desk.line();
            let said = Said::read(&line).expect("a line for the runner");
            lines.push(line);
            match said {
                Said::Question { number, safety } => {
                    questions += 1;
                    desk.answer(number, safety);
                }
                Said::Finished { .. } => break,
                _ => {}
            }
        }
    }
    assert!(questions >= 1 && lines.len() > 8, "{lines:#?}");
    for told in [r#""event":"waited""#, r#""thinks_ms":"#, r#""only_done":"#] {
        assert!(
            lines.iter().any(|line| line.contains(told)),
            "{told} in {lines:#?}"
        );
    }
    for line in lines {
        assert!(!line.to_lowercase().contains("zebra"), "{line}");
    }
}

/// The bar takes the suggestion when the runner presses Return, and reports how long that is. If it were shorter than the request,
/// the runner would think that letters were lost.
#[test]
fn no_suggestion_makes_a_request_of_the_benchmark_shorter() {
    let folder = Folder::new();
    let mut desk = Desk::new(&FakeTools::default(), &folder);
    desk.submit("mute"); // now it knows the apps
    desk.end();
    for task in &TASKS {
        let request = task.request.replace("{site}", "http://127.0.0.1:49152");
        let taken = desk.engine.suggest(&request).into_iter().next();
        let taken = taken.filter(|suggestion| suggestion.likely);
        let submitted = taken.map_or(request.clone(), |suggestion| suggestion.text);
        let letters = |text: &str| text.chars().count();
        assert!(
            letters(&submitted) >= letters(&request),
            "{request}: {submitted}"
        );
    }
}

/// The program would take it for the end, and begin the next task too early.
#[test]
fn a_drawing_is_not_the_end_of_a_task() {
    let folder = Folder::new();
    let board = Board {
        title: "How it works".into(),
        ..Board::default()
    };
    let draws = Step::Show(Sketch {
        marks: Vec::new(),
        board: Some(board),
    });
    let tools = FakeTools::saying([vec![draws, press(), Step::Done("I drew it".into())]]);
    let mut desk = Desk::new(&tools, &folder);
    desk.submit("Explain the light with a drawing");
    assert_eq!(desk.end(), (Heard::Done, false));
    assert!(desk.lines.try_recv().is_err(), "one end");
}

/// Then the time says nothing, because openctrl waits for the person, whether they said "wait" or work in another window.
#[test]
fn a_wait_for_the_person_is_told_once_for_each_time() {
    let (send, told) = channel();
    let observer = observer(move |event| send.send(event.name()).unwrap());
    let at = |text: &str| openctrl_core::Progress {
        steps: vec![openctrl_core::Step {
            text: text.into(),
            state: openctrl_core::State::Now,
        }],
        ..openctrl_core::Progress::default()
    };
    observer.sees(&Scene::Working(at("Pressing Send")));
    observer.sees(&Scene::Paused(at("Pressing Send")));
    for waits in openctrl_core::hands::FOR_THEIR_HANDS {
        observer.sees(&Scene::Working(at("Pressing Send")));
        observer.sees(&Scene::Working(at(waits)));
    }
    drop(observer);
    assert_eq!(told.iter().collect::<Vec<_>>(), ["paused"; 3]);
}
