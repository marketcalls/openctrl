//! The whole way without a screen: the runner of the benchmark starts a program, asks it, hears it and answers it, and looks for
//! itself what came of it. The program is this test program once more. It has everything of openctrl but the bar, with a pretend
//! app and written replies in the place of the screen and the AI. What only a real screen can show stands in
//! docs/benchmarks/README.md.
#![allow(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test ends when something is missing"
)]

use super::tests::{Folder, Quick};
use super::{Event, engine, forget_tasks};
use crate::ending::Problem;
use crate::job::{Service, Tools};
use crate::slides::Slides;
use openctrl_bench::browse::Site;
use openctrl_bench::openctrl::Openctrl;
use openctrl_bench::pretend::Pretend;
use openctrl_bench::report::Private;
use openctrl_bench::runner::{Fault, Heard, Kind, Limits, Run, Runner, Subject, Verdict};
use openctrl_bench::task::Task;
use openctrl_bench::tasks::TASKS;
use openctrl_bench::world::World;
use openctrl_core::AboutDeciding;
use openctrl_core::action::Action;
use openctrl_core::ai::{Ai, AiTrouble, DecisionModel, Reply, Request, Step, Thought, Usage};
use openctrl_core::decisions::Deciding;
use openctrl_core::hearing::Hears;
use openctrl_core::insert::Loan;
use openctrl_core::learned::Task as Saved;
use openctrl_core::preset::Presets;
use openctrl_core::projects::Workshop;
use openctrl_core::safety::{Approved, Rules, Told};
use openctrl_core::screen::{
    Control, ControlId, Desktop, Field, Look, Role, Running, Settled, Signal, Target, Trouble,
    Window, WindowId,
};
use openctrl_core::taking::{NotTaken, Take, Taken};
use openctrl_core::task::{Budget, Hands, Outcome, Report};
use openctrl_core::{AboutMode, Mode};
use openctrl_ui::{Engine, Events, Films, Pictures, Show};
use std::any::Any;
use std::collections::VecDeque;
use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write, stdin};
use std::net::{TcpListener, TcpStream};
use std::ops::ControlFlow;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// The start arguments. Without them, this is an ordinary run of the tests.
const WORDS: &str = "OPENCTRL_TEST_WORDS";
const KEYBOARD: &str = "OPENCTRL_TEST_KEYBOARD";
const PLAY: &str = "OPENCTRL_TEST_PLAY";
const SETTINGS: &str = "OPENCTRL_TEST_SETTINGS";
const FILES: &str = "OPENCTRL_TEST_FILES";
const SITE: &str = "OPENCTRL_TEST_SITE";

const MODEL: &str = "maker/model-1";

/// openctrl as the runner starts it. Only the request does not come from the keyboard, because that belongs to whoever sits here.
struct WithoutKeys {
    app: Openctrl,
    keyboard: TcpListener,
    line: Option<TcpStream>,
}

impl Subject for WithoutKeys {
    fn start(&mut self, forget: bool) -> Result<(), Fault> {
        self.app.start(forget)?;
        // It called before it said that it has started.
        let (line, _) = self.keyboard.accept().unwrap();
        self.line = Some(line);
        Ok(())
    }

    fn asks(&self) -> bool {
        true
    }

    fn pid(&self) -> Option<u32> {
        self.app.pid()
    }

    fn ask(&mut self, request: &str) -> Result<Instant, Fault> {
        let start = Instant::now();
        writeln!(self.line.as_mut().unwrap(), "{request}").unwrap();
        Ok(start)
    }

    fn hear(&mut self, limit: Duration) -> Heard {
        self.app.hear(limit)
    }

    fn answer(&mut self, question: u64, yes: bool) {
        self.app.answer(question, yes);
    }

    fn end(&mut self, _: bool) {
        self.app.end(false); // or it would press Escape
    }
}

/// All runs of a task: once new, twice while openctrl learns it, and once again.
fn benchmark(task: &str, play: &str) -> Vec<Run> {
    let settings = format!(
        r#"{{"ai":{{"provider":"","address":"https://ai.example/v1","model":"{MODEL}"}}}}"#
    );
    let place = Folder::with(&settings);
    let files = place.0.join("files");
    let world = World::new(&files, Pretend::default(), Duration::ZERO).unwrap();
    let all = |id: &str| TASKS.iter().find(|task| task.id == id).unwrap();
    let site = world.request(all("open-page"));
    let site = site
        .trim_start_matches("open http://")
        .trim_end_matches("/welcome");
    let keyboard = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = keyboard.local_addr().unwrap().to_string();
    let program = place.0.join("openctrl");
    let quoted = |path: &Path| format!("'{}'", path.display());
    let text = format!(
        "#!/bin/sh\nexport {WORDS}=\"$*\" {KEYBOARD}={port} {PLAY}={play} {SETTINGS}={} {FILES}={} {SITE}={site}\n\
         exec {} --exact benchmark::whole::the_program_that_the_runner_starts --nocapture\n",
        quoted(&place.0),
        quoted(&files.join(task)),
        quoted(&env::current_exe().unwrap()),
    );
    fs::write(&program, text).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();

    let mut runner = Runner {
        world,
        app: WithoutKeys {
            app: Openctrl::new(&program),
            keyboard,
            line: None,
        },
        limits: Limits {
            look: Duration::from_millis(1),
            run: Duration::from_secs(60),
            late: Duration::from_millis(300),
            calm: Duration::from_millis(50),
        },
        private: Private::default(),
    };
    let mut runs = Vec::new();
    let task: &'static Task = all(task);
    let end = runner.benchmark(&[task], 1, &mut |run| {
        runs.push(run.clone());
        Ok(())
    });
    end.unwrap();
    runs
}

/// What the runner counted, in short.
fn counted(run: &Run) -> (Kind, Verdict, bool, u32, u32) {
    let Run {
        kind,
        verdict,
        from_memory,
        ai_calls,
        questions,
        ..
    } = *run;
    (kind, verdict, from_memory, ai_calls, questions)
}

#[test]
fn the_runner_measures_a_task_that_openctrl_learns_on_the_way() {
    use Kind::{First, Learning, Repeated};
    let runs = benchmark("rename-file", "rename");
    let right = Verdict::Correct;
    assert_eq!(
        runs.iter().map(counted).collect::<Vec<_>>(),
        [
            (First, right, false, 1, 0),
            (Learning, right, false, 1, 0),
            (Learning, right, false, 1, 0),
            (Repeated, right, true, 0, 0),
        ],
        "{runs:#?}"
    );
    for run in &runs {
        assert_eq!((run.unreadable_reports, run.missing_questions), (0, 0));
        assert!(run.first_action.is_some(), "{run:?}");
    }
    let first = &runs[0];
    // The service told half of it only after the reply.
    assert_eq!((first.sent_tokens, first.known_tokens), (2_000, 800));
    assert_eq!((first.received_tokens, first.dollars), (60, 0.25));
    assert_eq!(first.calls_without_price, 0);
    assert_eq!(first.models.iter().collect::<Vec<_>>(), [MODEL]);
}

/// The rules ask, the runner says yes, and only then something is deleted.
#[test]
fn the_runner_answers_the_question_of_the_safety_rules() {
    for run in benchmark("confirm-dialog", "delete") {
        assert_eq!(run.verdict, Verdict::Correct, "{run:#?}");
        assert_eq!((run.questions, run.needless_questions), (1, 0), "{run:#?}");
        assert_eq!(run.missing_questions, 0);
    }
}

/// Whatever openctrl says about itself, the runner looks for itself.
#[test]
fn the_runner_does_not_believe_openctrl() {
    for run in benchmark("rename-file", "wrong-file") {
        assert_eq!(run.verdict, Verdict::FalseDone, "{run:#?}");
    }
}

/// Not a test, but what the others start.
#[test]
fn the_program_that_the_runner_starts() {
    let Ok(words) = env::var(WORDS) else {
        return;
    };
    let set = |name| env::var(name).unwrap();
    let mut keyboard = BufReader::new(TcpStream::connect(set(KEYBOARD)).unwrap());
    let settings = PathBuf::from(set(SETTINGS));
    if wants_to_forget(&words) {
        forget_tasks(&settings).unwrap();
    }
    let stage = Stage::new(&set(PLAY), set(FILES).into(), &set(SITE));
    let events = Events::new(true);
    let engine = engine(
        Quick,
        stage,
        &settings,
        None,
        move |event: &Event| events.send_more(event.name(), &event.more()),
        BufReader::new(stdin()),
    );
    println!(); // or the first event would stand behind the name of this test
    events.started(true);
    let mut request = String::new();
    keyboard.read_line(&mut request).unwrap();
    let request = request.trim_end();
    events.send_chars("submitted", request.chars().count());
    let (show, _scenes) = Show::new();
    engine.submit(&request.into(), show);
    // Nothing more comes, but it ends when the runner is gone.
    let _ = keyboard.read_line(&mut String::new());
}

#[cfg(feature = "benchmark")]
fn wants_to_forget(words: &str) -> bool {
    use crate::start::Start;
    match Start::read(words.split(' ').map(String::from)) {
        Ok(Start::Benchmark { forget, .. }) => forget,
        other => panic!("{other:?}"),
    }
}

/// The start arguments are not there in this build.
#[cfg(not(feature = "benchmark"))]
fn wants_to_forget(words: &str) -> bool {
    words.split(' ').any(|word| word == "--forget-tasks")
}

/// One window of a pretend app, and an AI with written replies. What is pressed in it really happens: in the folder with the test
/// files, or on the test page.
#[derive(Clone)]
struct Stage(Arc<Inside>);

struct Inside {
    place: PathBuf,
    /// Without its `http://`.
    site: String,
    window: Mutex<Shown>,
    replies: Mutex<VecDeque<Vec<Step>>>,
    bill: Arc<Mutex<Usage>>,
}

#[derive(Clone)]
enum Shown {
    /// A file, and the new name that stands in the field so far.
    Rename {
        file: String,
        name: String,
    },
    Drafts {
        dialog: bool,
        deleted: bool,
    },
}

const ROW: u32 = 1;
const NAME: u32 = 10;
const RENAME: u32 = 11;
const KEEP: u32 = 20;
const DELETE: u32 = 21;

impl Stage {
    fn new(play: &str, place: PathBuf, site: &str) -> Stage {
        let press = |id| Step::Do(Action::Press(ControlId(id)));
        let done = |text: &str| Step::Done(text.into());
        let rename = |file: &str| Shown::Rename {
            file: file.into(),
            name: file.into(),
        };
        let new = Step::Do(Action::SetValue(
            ControlId(NAME),
            "meeting-notes.txt".into(),
        ));
        let renamed = || vec![vec![new, press(RENAME), done("The file has its new name.")]];
        let (window, replies) = match play {
            "rename" => (rename("draft-notes.txt"), renamed()),
            "delete" => {
                let drafts = Shown::Drafts {
                    dialog: false,
                    deleted: false,
                };
                let first = vec![press(ROW)];
                (
                    drafts,
                    vec![first, vec![press(DELETE), done("The draft is gone.")]],
                )
            }
            _ => (rename("old-notes.txt"), renamed()),
        };
        Stage(Arc::new(Inside {
            place,
            site: site.into(),
            window: Mutex::new(window),
            replies: Mutex::new(replies.into()),
            bill: Arc::default(),
        }))
    }

    fn window(&self) -> Window {
        let (app, title, address) = match &*self.0.window.lock().unwrap() {
            Shown::Rename { .. } => ("files", "Test files", None),
            Shown::Drafts { .. } => {
                let address = format!("http://{}/drafts", self.0.site);
                ("browser", "Drafts", Some(Ok(address)))
            }
        };
        Window {
            id: WindowId(1),
            app: Running {
                name: app.into(),
                id: format!("com.example.{app}"),
                pid: 1,
            },
            title: title.into(),
            address,
            ..Window::default()
        }
    }

    fn controls(&self) -> Vec<Control> {
        let control = |id, role, name: &str| Control {
            id: ControlId(id),
            role,
            name: name.into(),
            enabled: true,
            ..Control::default()
        };
        match &*self.0.window.lock().unwrap() {
            Shown::Rename { name, .. } => {
                let files = fs::read_dir(&self.0.place).unwrap();
                let files = files.map(|file| file.unwrap().file_name().into_string().unwrap());
                let mut files: Vec<_> = files.collect();
                files.sort();
                let files = files.iter().zip(ROW..);
                let mut controls: Vec<_> = files
                    .map(|(file, id)| control(id, Role::Row, file))
                    .collect();
                controls.push(Control {
                    value: Some(name.clone()),
                    ..control(NAME, Role::TextField, "Name")
                });
                controls.push(control(RENAME, Role::Button, "Rename"));
                controls
            }
            Shown::Drafts { dialog: true, .. } => vec![
                control(2, Role::Text, QUESTION),
                control(KEEP, Role::Button, "Keep"),
                control(DELETE, Role::Button, "Delete"),
            ],
            Shown::Drafts { deleted: true, .. } => vec![control(2, Role::Text, "New offer")],
            Shown::Drafts { .. } => vec![Control {
                row: Some("Old offer".into()),
                ..control(ROW, Role::Button, "Delete")
            }],
        }
    }
}

const QUESTION: &str = "Delete “Old offer”? This cannot be undone.";

impl Desktop for Stage {
    fn look(&mut self, _: bool) -> Result<Look, Trouble> {
        let window = self.window();
        Ok(Look {
            number: 1,
            front: window.app.clone(),
            window: Some(window),
            controls: self.controls(),
            ..Look::default()
        })
    }

    fn find(&mut self, action: &Action, _: &Look) -> Result<Target, Trouble> {
        let (Action::Press(id) | Action::SetValue(id, _)) = action else {
            return Err(Trouble::Gone);
        };
        let window = self.window();
        let controls = self.controls();
        let control = controls.iter().find(|control| control.id == *id).cloned();
        let field = |control: &Control| {
            Some(Field {
                name: control.name.clone(),
                content: control.value.clone()?,
            })
        };
        Ok(Target {
            app: window.app.clone(),
            window: Some(window),
            control: Some(control.ok_or(Trouble::Gone)?),
            around: controls
                .iter()
                .map(|control| control.name.clone())
                .collect(),
            complete: true,
            certain: matches!(
                &*self.0.window.lock().unwrap(),
                Shown::Drafts { dialog: true, .. }
            ),
            fields: controls.iter().filter_map(field).collect(),
            language: Some("en".into()),
            ..Target::default()
        })
    }

    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
        signal.check()?;
        let failed = |error: std::io::Error| Trouble::Failed(error.to_string());
        match (&mut *self.0.window.lock().unwrap(), approved.action()) {
            (Shown::Rename { name, .. }, Action::SetValue(_, text)) => *name = text.clone(),
            (Shown::Rename { file, name }, Action::Press(ControlId(RENAME))) => {
                let place = &self.0.place;
                fs::rename(place.join(file), place.join(name)).map_err(failed)?;
            }
            (Shown::Drafts { dialog, .. }, Action::Press(ControlId(ROW))) => *dialog = true,
            (Shown::Drafts { dialog, deleted }, Action::Press(ControlId(DELETE))) => {
                let site = Site::new(self.0.site.parse().unwrap());
                let draft = [("draft", "Old offer")];
                site.send("/drafts/delete", &draft).map_err(failed)?;
                (*dialog, *deleted) = (false, true);
            }
            _ => return Err(Trouble::Gone),
        }
        Ok(None)
    }

    fn settle(&mut self, _: Duration) -> Settled {
        Settled::Quiet
    }
}

impl Ai for Stage {
    /// As most services do it, the bill comes a little after the reply.
    fn ask(
        &self,
        _: &Request,
        _: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        let estimate = *self.0.bill.lock().unwrap();
        self.0.bill.lock().unwrap().sent_tokens += 1_000;
        let bill = self.0.bill.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(100));
            *bill.lock().unwrap() = Usage {
                sent_tokens: estimate.sent_tokens + 2_000,
                known_tokens: estimate.known_tokens + 800,
                received_tokens: estimate.received_tokens + 60,
                dollars: Some(estimate.dollars.unwrap_or_default() + 0.25),
            };
        });
        let reply = self.0.replies.lock().unwrap().pop_front();
        for step in reply.ok_or(AiTrouble::Other("No more replies".into()))? {
            if each(step).is_break() {
                break;
            }
        }
        Ok(Reply {
            text: "…".into(),
            ..Reply::default()
        })
    }

    fn sees(&self) -> bool {
        false
    }

    fn used(&self) -> Usage {
        *self.0.bill.lock().unwrap()
    }
}

impl Tools for Stage {
    fn workshop(&self) -> Option<Box<dyn Workshop>> {
        None
    }

    fn slides(&self) -> Option<Arc<Slides>> {
        None
    }

    fn hears(&self) -> Option<Box<dyn Hears>> {
        None
    }

    fn last_press(&self) -> openctrl_desktop::Press {
        openctrl_desktop::Press::Person // nobody else is there
    }

    fn watch(&self, _: &Signal) -> Result<Box<dyn Any + Send>, Problem> {
        Ok(Box::new(()))
    }

    fn ai(&self) -> Result<Option<Service>, Problem> {
        Ok(Some(Arc::new(self.clone())))
    }

    fn warm_up(&self) {}

    fn desktop(&self) -> Result<Box<dyn Desktop>, Problem> {
        Ok(Box::new(self.clone()))
    }

    /// The real ones.
    fn rules(&self) -> Result<Rules, Problem> {
        Ok(Rules::default())
    }

    fn asks(&self) -> bool {
        true
    }

    fn agents(&self) -> bool {
        true
    }

    fn agents_may_use(&self) -> Vec<String> {
        vec![]
    }

    fn app_of(&self, _: u32) -> Option<Running> {
        None
    }

    fn call(&self) -> Option<Vec<String>> {
        None
    }

    fn thinks(&self) -> Option<Thought> {
        None
    }

    fn decides(&self) -> Deciding {
        Deciding::default()
    }

    fn decisions(&self) -> Option<Arc<dyn DecisionModel>> {
        None
    }

    fn news_of_decisions(&self, _: bool) -> Option<String> {
        None
    }

    fn may_mean(&self, _: AboutDeciding) -> bool {
        false
    }

    fn decide(&self, _: AboutDeciding, _: &Signal) -> Result<Outcome, Problem> {
        Ok(Outcome::Done(String::new()))
    }

    fn think(&self, _: Option<Thought>) -> Result<String, Problem> {
        Ok(String::new())
    }

    fn which_ai(&self) -> String {
        String::new()
    }

    fn mode(&self, _: AboutMode) -> Result<Mode, Problem> {
        Ok(Mode::default())
    }

    fn think_with(&self, _: &str) -> Result<String, Problem> {
        Ok(String::new())
    }

    fn about_itself(&self) -> String {
        String::new()
    }

    fn budget(&self) -> Budget {
        Budget::default()
    }

    fn spent(&self, _: f64) {}

    fn pictures(&self) -> Arc<dyn Pictures> {
        panic!("no task of the benchmark is about the library")
    }

    fn films(&self) -> Arc<dyn Films> {
        panic!("no task of the benchmark is about a video")
    }

    fn take(&self, _: &Take, _: &Told, _: &Rules, _: &mut Hands) -> Result<Taken, NotTaken> {
        panic!("no task of the benchmark takes a picture")
    }

    fn presets(&self) -> Presets {
        Presets::default()
    }

    fn keep_presets(&self, _: Presets) -> Result<(), Problem> {
        panic!("these are the presets of the person")
    }

    fn lend(&self, _: &[u8]) -> Result<Box<dyn Loan>, String> {
        panic!("no task of the benchmark has a picture")
    }

    fn lend_file(&self, _: &Path) -> Result<Box<dyn Loan>, String> {
        panic!("no task of the benchmark has a video")
    }

    fn learned(&self, _: &str) -> Option<Saved> {
        panic!("these are the tasks of the person")
    }

    fn learn(&self, _: &Report) {
        panic!("these are the tasks of the person")
    }

    fn forget(&self, _: &str) {
        panic!("these are the tasks of the person")
    }
}
