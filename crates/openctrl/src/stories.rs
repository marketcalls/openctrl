//! Whole ways of a picture, as a person goes them: with the real library, the real editor and the real engine. Only the system is
//! made up, which is the screen, the clipboard, the trash, the printer and the AI.

mod answers;
pub mod computer;
mod modes;
mod orders;
mod videos;

use crate::draft::fake::{Decisions, Says};
use crate::engine::LocalEngine;
use crate::engine::tests::FakeSystem;
use crate::job::tests::{A_PICTURE, FakeTools, press};
use crate::pictures::Store;
use crate::pictures::tests::desk::{Room, is_near, names};
use openctrl_core::Wish;
use openctrl_core::action::{Action, Keys};
use openctrl_core::ai::Step;
use openctrl_core::decisions::Deciding;
use openctrl_core::screen::{ControlId, Place, Role};
use openctrl_core::taking::{Seen, Taken};
use openctrl_picture::{Pixmap, file};
use openctrl_ui::{Pictures, Stage};
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// It is in two parts, so that nobody takes it for a real one.
const MAIL: &str = concat!("mara", "@", "example.org");
/// Of the ground under the mail address, and nothing else has it.
const GROUND: [u8; 3] = [12, 180, 77];
const PAPER: [u8; 3] = [240, 240, 235];
/// Where the mail address stands, in points.
const MAIL_AT: Place = Place {
    x: 40.0,
    y: 60.0,
    width: 100.0,
    height: 10.0,
};
/// No program sees that this is a secret.
const SECRET: &str = "Bluebird";
const SECRET_AT: Place = Place {
    y: 30.0,
    width: 50.0,
    ..MAIL_AT
};
const WIDTH: u32 = 400;
const HEIGHT: u32 = 240;
/// Pixels for one point.
const SCALE: f32 = 2.0;

/// What stands in the list of marks.
const ARROW: &str = "Arrow Save";
const COVER: &str = "Hide Black out";

struct Story {
    room: Room,
    tools: FakeTools,
    store: Arc<Store>,
    stage: Stage,
}

/// The pixels of a window with an invoice, from the top left. The ground is another one in these places.
fn pixels(places: &[Place]) -> Vec<u8> {
    let is_ground = |x: u32, y: u32| {
        places.iter().any(|place| {
            let (x, y) = (x as f32 / SCALE - place.x, y as f32 / SCALE - place.y);
            (0.0..place.width).contains(&x) && (0.0..place.height).contains(&y)
        })
    };
    let all = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let colors = all.map(|(x, y)| if is_ground(x, y) { GROUND } else { PAPER });
    colors.flat_map(|[r, g, b]| [r, g, b, 255]).collect()
}

/// The same as a picture.
fn drawn() -> Pixmap {
    let mut drawn = Pixmap::new(WIDTH, HEIGHT).unwrap();
    drawn.data_mut().copy_from_slice(&pixels(&[MAIL_AT]));
    drawn
}

fn seen(name: &str, role: Role, place: Place, begins_line: Option<bool>) -> Seen {
    Seen {
        name: name.into(),
        role,
        place,
        begins_line,
    }
}

fn window() -> Taken {
    let place = |x, y, width, height| Place {
        x,
        y,
        width,
        height,
    };
    let (button, title) = (place(10.0, 90.0, 40.0, 16.0), place(10.0, 10.0, 50.0, 10.0));
    let label = place(10.0, 60.0, 24.0, 10.0);
    Taken {
        width: WIDTH,
        height: HEIGHT,
        rgba: pixels(&[MAIL_AT]),
        scale: SCALE,
        place: Place {
            x: 0.0,
            y: 0.0,
            width: WIDTH as f32 / SCALE,
            height: HEIGHT as f32 / SCALE,
        },
        seen: vec![
            seen("Save", Role::Button, button, None),
            seen("Invoice", Role::Text, title, Some(true)),
            seen("Mail", Role::Text, label, Some(true)),
            seen(MAIL, Role::Text, MAIL_AT, Some(false)),
        ],
        app: "Browser".into(),
        title: "Our cabin".into(),
        time: [2027, 1, 1, 10, 42, 7],
        incomplete: None,
        unread: None,
        secrets: Vec::new(),
    }
}

/// Whether one can see the ground of the mail address somewhere.
fn shows_ground(picture: &Pixmap) -> bool {
    let mut pixels = picture.pixels().iter();
    pixels.any(|it| is_near([it.red(), it.green(), it.blue()], GROUND))
}

impl Story {
    fn new(name: &str, replies: impl IntoIterator<Item = Vec<Step>>) -> Story {
        let room = Room::new(&format!("story-{name}"));
        *room.desk.on_a_ground.lock().unwrap() = vec![(MAIL, MAIL_AT, GROUND)];
        let tools = FakeTools::saying(replies);
        *tools.0.shows.lock().unwrap() = Some(window());
        // A chat with a message that somebody begins.
        *tools.0.text.lock().unwrap() = Some(String::new());
        Story::starts(room, tools)
    }

    fn starts(room: Room, tools: FakeTools) -> Story {
        let store = Arc::new(room.store());
        *tools.0.store.lock().unwrap() = Some(store.clone());
        let engine = LocalEngine::new(FakeSystem::default(), tools.clone());
        Story {
            stage: Stage::new(store.clone(), tools.0.films.clone(), engine),
            room,
            tools,
            store,
        }
    }

    /// The person quits openctrl and opens it again.
    fn starts_again(self) -> Story {
        self.stage.quits();
        Story::starts(self.room, self.tools)
    }

    /// openctrl breaks, so nothing more can be kept. Then it starts once more.
    fn breaks(self) -> Story {
        drop(self.stage);
        Story::starts(self.room, self.tools)
    }

    /// A picture of the window, with an arrow on the button and a cover on the mail address.
    fn with_a_cover(name: &str, replies: impl IntoIterator<Item = Vec<Step>>) -> Story {
        let mut story = Story::new(name, replies);
        story.takes_a_picture();
        story.covers();
        story
    }

    fn covers(&mut self) {
        self.stage.hears("draw an arrow to save");
        self.stage.hears("hide the mail address");
        assert_eq!(self.stage.marks(), [ARROW, COVER]);
    }

    fn takes_a_picture(&mut self) {
        self.stage.types("take a picture");
        self.stage.until("the editor opens", Stage::has_editor);
    }

    fn closes(&mut self) {
        self.stage.hears("close it");
        assert!(!self.stage.has_editor());
    }

    /// From the library, where it is the only picture.
    fn opens_from_the_library(&mut self) {
        self.shows_library();
        self.stage.hears("open number 1");
        self.stage.until("the editor opens", Stage::has_editor);
    }

    fn shows_library(&mut self) {
        self.stage.hears("show my pictures");
        self.stage
            .until("the library opens", Stage::library_is_in_front);
    }

    /// Whether the library has a picture with this word. Says it aloud, as somebody does who looks for it.
    fn finds(&mut self, word: &str) -> bool {
        self.stage.hears("show everything");
        let all = self.stage.library().len();
        assert_eq!(all, 1, "the only one is there");
        self.stage
            .hears(format!("find the picture with the word {word}"));
        !self.stage.library().is_empty()
    }

    /// The picture that was copied or printed last.
    fn copied(&self) -> Pixmap {
        file::read(&self.room.desk.last.lock().unwrap()).unwrap()
    }

    /// The last one that was lent to another app.
    fn lent(&self) -> Pixmap {
        file::read(&self.tools.0.board.png.lock().unwrap()).unwrap()
    }

    /// So often a picture was lent, pasted and given back.
    fn is_pasted(&mut self, times: usize) {
        let board = self.tools.0.board.clone();
        self.stage
            .until("it is pasted", |_| board.counts() == [times; 3]);
    }

    /// The only file where the system puts its screenshots.
    fn saved(&self) -> Pixmap {
        let [name] = &self.room.desk.screenshots()[..] else {
            panic!("{:?}", self.room.desk.screenshots());
        };
        let file = self.room.desk.place("Screenshots").join(name);
        file::read(&fs::read(file).unwrap()).unwrap()
    }
}

fn pastes() -> Step {
    let keys = Keys {
        key: "v".into(),
        main: true,
        ..Keys::default()
    };
    Step::Do(Action::Key(ControlId(5), keys))
}

fn sends_to_mara() -> [Vec<Step>; 2] {
    [
        vec![pastes()],
        vec![Step::Done("Mara has the picture.".into())],
    ]
}

#[test]
fn a_picture_from_the_screen_to_mara() {
    let mut story = Story::with_a_cover("screen", sends_to_mara());
    story.stage.hears("copy it");
    assert_eq!(story.stage.line(), "Copied");
    assert!(!shows_ground(&story.copied()));
    story.closes();
    assert_eq!(story.stage.line(), "Closed. It is in your pictures");

    // What is written in it finds it, and what is hidden does not.
    story.shows_library();
    assert!(!story.finds("example"));
    assert!(story.finds("invoice"));
    story.stage.hears("open number 1");
    assert_eq!(story.stage.marks(), [ARROW, COVER]);

    story.stage.hears("undo the hiding");
    assert_eq!(story.stage.marks(), [ARROW]);
    story.stage.hears("save it as png");
    let line = story.stage.line();
    assert!(line.starts_with("Saved as"), "{line}");
    assert!(shows_ground(&story.saved()), "it is hidden no more");

    story.stage.hears("insert it");
    story.is_pasted(1);
    assert!(shows_ground(&story.lent()));
    let heard = story.tools.0.heard.clone();
    assert!(heard.lock().unwrap().is_empty(), "nobody needs an AI yet");

    story.stage.hears("send it to Mara");
    story.is_pasted(2);
    let is_sent = |stage: &mut Stage| stage.line() == "Mara has the picture";
    story.stage.until("it is sent", is_sent);
    let heard = heard.lock().unwrap();
    assert!(heard.iter().any(|it| it.contains("send it to Mara")));
    assert!(!heard.iter().any(|it| it == A_PICTURE), "only words");

    story.closes();
    story.shows_library();
    assert!(story.finds("example"), "one can read it again");
}

/// Nobody has saved it yet, and the library does not have files of the person.
#[test]
fn work_on_a_file_survives_a_fault() {
    let mut story = Story::new("file-breaks", []);
    let receipt = story
        .room
        .file("Our receipt.png", &file::png(&drawn(), SCALE).unwrap());
    let edits = |story: &mut Story| {
        story.shows_library();
        story.stage.hears("open a file");
        story.stage.chooses_file(receipt.clone());
        story.stage.hears("hide the mail address");
        story.stage.waits(Duration::from_secs(12)); // nobody does anything, and nobody closes it
        assert!(story.room.desk.screenshots().is_empty());
    };
    edits(&mut story);
    let mut story = story.breaks();
    story.stage.until("it is saved", |stage| {
        stage.line().starts_with("Saved as “Our receipt”")
    });
    assert!(!shows_ground(&story.saved()), "with the cover");
    assert_eq!(story.room.desk.screenshots(), ["Our receipt.png"]);

    // Once is enough.
    let mut story = story.breaks();
    story.shows_library();
    assert_eq!(story.room.desk.screenshots(), ["Our receipt.png"]);

    // Nothing of it is left either after it was closed in the usual way.
    fs::remove_file(story.room.desk.place("Screenshots").join("Our receipt.png")).unwrap();
    edits(&mut story);
    story.closes();
    assert_eq!(story.room.desk.screenshots(), ["Our receipt.png"]);
    let mut story = story.breaks();
    story.shows_library();
    assert_eq!(story.room.desk.screenshots(), ["Our receipt.png"]);
}

/// The same with a file of the person, which is not in the library and stays as it is.
#[test]
fn a_file_of_the_person_to_mara() {
    let mut story = Story::new("file", sends_to_mara());
    let bytes = file::png(&drawn(), SCALE).unwrap();
    let receipt = story.room.file("Our receipt.png", &bytes);
    let opens = |story: &mut Story, file: PathBuf| {
        story.shows_library();
        story.stage.hears("open a file");
        story.stage.chooses_file(file);
        assert!(story.stage.editor_is_in_front());
    };
    opens(&mut story, receipt.clone());
    story.stage.hears("draw an arrow in the middle");
    story.stage.hears("hide the mail address");
    assert_eq!(story.stage.marks().last().unwrap(), COVER);
    story.stage.hears("copy it");
    assert!(!shows_ground(&story.copied()));
    story.closes();
    let line = story.stage.line();
    assert!(line.starts_with("Saved as “Our receipt”"), "{line}");
    assert!(!shows_ground(&story.saved()));
    assert_eq!(fs::read(&receipt).unwrap(), bytes, "nobody touches it");
    story.shows_library();
    assert!(story.stage.library().is_empty(), "nobody has taken it");

    // What was saved has nothing under the cover any more.
    let saved = story.room.desk.place("Screenshots").join("Our receipt.png");
    opens(&mut story, saved);
    assert!(story.stage.marks().is_empty());
    assert!(!shows_ground(&story.stage.sheet().ground));
    story.stage.hears("insert it");
    story.is_pasted(1);
    story.stage.hears("send it to Mara");
    story.is_pasted(2);
    assert!(!shows_ground(&story.lent()));
}

#[test]
fn a_picture_into_the_trash_and_back() {
    let mut story = Story::with_a_cover("trash", []);
    story.stage.hears("save it as png");
    story.closes();
    let trash = story.room.desk.place("Trash");
    let before = story.room.kept();
    story.shows_library();
    story.stage.hears("delete number 1");
    assert!(story.stage.library().is_empty());
    assert!(story.room.desk.screenshots().is_empty());
    assert_eq!(names(&trash).len(), 1);

    story.stage.hears("bring it back");
    assert_eq!(story.stage.library().len(), 1);
    assert!(names(&trash).is_empty());
    assert!(!shows_ground(&story.saved()));
    assert!(
        story.room.kept() == before,
        "all that belongs to it is back"
    );

    story.stage.hears("open number 1");
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
    story.stage.hears("uncover it");
    assert_eq!(story.stage.marks(), [ARROW]);
}

/// The same way with the mouse alone, from the button in the library to the message.
#[test]
fn the_buttons_lead_the_same_way() {
    let mut story = Story::new("buttons", []);
    story.shows_library();
    story.stage.clicks("Take a picture");
    story.stage.until("the editor opens", Stage::has_editor);
    story.covers();
    story.stage.clicks("Copy");
    assert_eq!(story.stage.line(), "Copied");
    assert!(!shows_ground(&story.copied()));
    story.stage.clicks("Library");
    assert!(story.stage.library_is_in_front());
    assert_eq!(story.stage.library().len(), 1);
    story.stage.closes_editor();
    story.shows_library();
    story.stage.double_clicks("card 0");
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
    story.stage.clicks("Save");
    assert!(!shows_ground(&story.saved()));
    story.stage.clicks("Send");
    story.is_pasted(1);
    assert!(!shows_ground(&story.lent()));
}

/// openctrl was closed in between, so it only knows what lies on the disk.
#[test]
fn a_crop_can_be_taken_back_another_day() {
    let mut story = Story::with_a_cover("another-day", []);
    story.stage.hears("crop it to the bottom half");
    let height = |story: &mut Story| story.stage.sheet().ground.height();
    assert_eq!(height(&mut story), HEIGHT / 2);
    // Without closing the picture before.
    let mut story = story.starts_again();
    story.shows_library();
    story.stage.hears("open number 1");
    assert_eq!(height(&mut story), HEIGHT / 2);
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
    story.stage.hears("back to the original");
    assert_eq!(height(&mut story), HEIGHT);
    assert!(story.stage.marks().is_empty());
    story.stage.hears("undo");
    assert_eq!(height(&mut story), HEIGHT / 2);
    assert_eq!(story.stage.marks(), [ARROW, COVER], "one step");
}

#[test]
fn what_is_saved_at_once_can_be_taken_back() {
    let mut story = Story::new("at-once", []);
    let ends = "The end of the page is missing.";
    *story.tools.0.incomplete.lock().unwrap() = Some(ends.into());
    story
        .stage
        .types("take a picture of this window and save it");
    let is_saved = |stage: &mut Stage| stage.line().starts_with("Saved as");
    story.stage.until("it is saved", is_saved);
    assert!(story.stage.line().contains(ends));
    assert!(!story.stage.has_editor());
    assert!(shows_ground(&story.saved()));
    story.shows_library();
    assert_eq!(story.stage.library().len(), 1);
    story.stage.hears("close it");

    story.stage.types("undo that");
    let is_gone = |story: &Room| story.desk.screenshots().is_empty();
    let room = &story.room;
    story.stage.until("the file is gone", |_| is_gone(room));
    story
        .stage
        .until("it says so", |stage| !stage.line().is_empty());
    story.shows_library();
    assert!(story.stage.library().is_empty());
    let left = story.room.kept();
    let left = left.iter().map(|(name, _)| name.as_str());
    let of_it: Vec<_> = left.filter(|name| name.contains("20270101")).collect();
    assert!(of_it.is_empty(), "{of_it:?}");
}

/// Two can delete: the library, and the engine when somebody takes back what it has saved.
#[test]
fn undo_in_the_library_brings_back_what_was_deleted_there() {
    let mut story = Story::with_a_cover("which-one", []);
    story.closes();
    story.shows_library();
    story.stage.hears("delete number 1");
    assert!(story.stage.library().is_empty());

    story
        .stage
        .types("take a picture of this window and save it");
    let is_saved = |stage: &mut Stage| stage.line().starts_with("Saved as");
    story.stage.until("it is saved", is_saved);
    story.stage.types("undo that");
    let is_deleted = |stage: &mut Stage| stage.line() == "The picture is deleted";
    story.stage.until("it is gone again", is_deleted);

    story.shows_library();
    assert!(story.stage.library().is_empty());
    story.stage.hears("bring it back");
    assert_eq!(story.stage.line(), "The picture is back");
    assert_eq!(story.stage.library().len(), 1);
    story.stage.hears("open number 1");
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
}

/// One of them has to wait, and until then nobody may lose the way to it.
#[test]
fn what_did_not_come_back_with_the_others_can_be_tried_again() {
    let mut story = Story::with_a_cover("not-all", []);
    story.closes();
    let later = Taken {
        time: [2027, 1, 1, 10, 43, 0],
        ..window()
    };
    *story.tools.0.shows.lock().unwrap() = Some(later);
    story.takes_a_picture();
    story.closes();
    story.shows_library();
    story.stage.hears("delete all of them");
    assert!(story.stage.library().is_empty());

    // Something lies in the way for a moment.
    let place = story.room.folder.join("pictures/originals/20270101-104207");
    fs::create_dir_all(place.join("something")).unwrap();
    story.stage.hears("bring it back");
    assert_eq!(story.stage.library().len(), 1);
    let line = story.stage.line();
    assert!(line.contains("Not all came back"), "{line}");
    fs::remove_dir_all(&place).unwrap();
    story.stage.hears("bring it back");
    assert_eq!(story.stage.library().len(), 2);
    story.stage.hears("open number 2");
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
}

/// As [`crate::tools::RealTools::with_screenshots`] does it with every one.
#[test]
fn a_screenshot_is_in_the_library_and_can_be_changed() {
    let mut story = Story::new("screenshot", []);
    let screenshots = story.room.desk.place("Screenshots");
    let screenshot = screenshots.join("Screenshot.png");
    fs::write(&screenshot, file::png(&drawn(), SCALE).unwrap()).unwrap();
    story
        .store
        .keep_saved(&screenshot, [2027, 1, 1, 10, 42, 7])
        .unwrap();
    story.shows_library();
    assert_eq!(story.stage.library(), ["Screenshot"]);
    story.stage.hears("open number 1");
    story.stage.hears("hide the mail address");
    assert_eq!(story.stage.marks(), [COVER]);
    story.closes();
    story.opens_from_the_library();
    assert_eq!(story.stage.marks(), [COVER]);
    story.stage.hears("uncover it");
    assert!(story.stage.marks().is_empty());
}

#[test]
fn several_pictures_become_one() {
    let mut story = Story::new("one", []);
    let ends = "The end of the page is missing.";
    *story.tools.0.incomplete.lock().unwrap() = Some(ends.into());
    story.takes_a_picture();
    assert_eq!(story.stage.line(), ends);
    story.stage.hears("hide the mail address");
    story.closes();
    *story.tools.0.incomplete.lock().unwrap() = None;
    let taken = Taken {
        title: "Our boat".into(),
        time: [2027, 1, 1, 10, 43, 0],
        rgba: [PAPER[0], PAPER[1], PAPER[2], 255].repeat((WIDTH * HEIGHT) as usize),
        seen: Vec::new(),
        ..window()
    };
    *story.tools.0.shows.lock().unwrap() = Some(taken);
    story.takes_a_picture();
    assert!(story.stage.marks().is_empty());

    // The one before this, as it was left.
    story.stage.hears("add picture 2");
    assert_eq!(story.stage.marks().len(), 1);
    story.stage.hears("copy it");
    let has_black = |picture: &Pixmap| picture.pixels().iter().any(|it| it.red() == 0);
    assert!(has_black(&story.copied()), "the cover came with it");
    assert!(!shows_ground(&story.copied()));

    let receipt = file::png(&drawn(), SCALE).unwrap();
    let receipt = story.room.file("Our receipt.png", &receipt);
    story.stage.clicks("The whole picture");
    story.stage.clicks("Several pictures in one");
    story.stage.clicks("One from a file");
    story.stage.chooses_file(receipt);
    assert_eq!(story.stage.marks().len(), 2);
    story.stage.hears("copy it");
    assert!(shows_ground(&story.copied()), "nothing is hidden on it");
}

/// Whether one can see or read something of what was hidden. Goes through every pixel and every letter.
fn has_a_secret(bytes: &[u8]) -> bool {
    let letters: Vec<u8> = bytes.iter().filter(|it| **it != 0).copied().collect();
    let text = String::from_utf8_lossy(&letters).to_lowercase();
    let words = [SECRET, "mara", "example.org"].map(str::to_lowercase);
    let [red, green, blue] = GROUND;
    let colors = [vec![red, green, blue], vec![red, green, blue, 255]];
    let mut pixels = colors.iter().map(|color| color.repeat(4));
    words.iter().any(|word| text.contains(word))
        || pixels.any(|four| bytes.windows(four.len()).any(|it| it == four))
        || file::read(bytes).is_some_and(|picture| shows_ground(&picture))
}

/// The most important one. What is hidden leaves openctrl in no form. Only the original has it, until nobody wants it any more.
#[test]
fn what_is_hidden_is_nowhere() {
    let arrow = vec![Step::Say("arrow at \"Save\"".into())];
    let done = vec![Step::Done("It is sent.".into())];
    let mut story = Story::new("nowhere", [arrow, vec![pastes()], done]);
    let mut taken = Taken {
        title: format!("{SECRET} on the lake"),
        rgba: pixels(&[MAIL_AT, SECRET_AT]),
        ..window()
    };
    let secret = seen(SECRET, Role::Text, SECRET_AT, Some(true));
    taken.seen.push(secret);
    *story.tools.0.shows.lock().unwrap() = Some(taken);
    (story.room.desk.on_a_ground.lock().unwrap()).push((SECRET, SECRET_AT, GROUND));

    story.takes_a_picture();
    story.stage.hears("copy it");
    let copied = story.room.desk.last.lock().unwrap().clone();
    assert!(has_a_secret(&copied), "it can be found");
    story.stage.hears("hide the mail address and bluebird");
    assert_eq!(story.stage.marks(), [COVER, COVER]);
    story.stage.hears("make it clear where to click");
    story
        .stage
        .until("the AI answers", |stage| stage.marks().len() == 3);
    let mut handed_on = Vec::new();
    for words in ["copy it", "copy the words", "print it"] {
        story.stage.hears(words);
        handed_on.push((words, story.room.desk.last.lock().unwrap().clone()));
    }
    for words in ["save it as png", "save it as jpeg"] {
        story.stage.hears(words);
        let line = story.stage.line();
        assert!(line.starts_with("Saved as"), "{line}");
    }
    story.stage.hears("insert it");
    story.is_pasted(1);
    handed_on.push(("insert it", story.tools.0.board.png.lock().unwrap().clone()));
    story.stage.hears("send it to Tom");
    story.is_pasted(2);
    story
        .stage
        .until("it is sent", |stage| stage.line() == "It is sent");
    handed_on.push(("send it", story.tools.0.board.png.lock().unwrap().clone()));
    story.closes();
    story.shows_library();
    handed_on.push(("library", story.stage.library().concat().into()));
    let did = story.room.desk.did().join("\n");
    assert!(
        did.contains("copy words") && did.contains("print "),
        "{did}"
    );
    handed_on.push(("its words and the printer", did.into()));
    let heard = story.tools.0.heard.lock().unwrap().concat();
    assert!(heard.contains("make it clear") && heard.contains("Save"));
    assert!(!heard.contains(A_PICTURE));
    handed_on.push(("the AI", heard.into()));
    for (to, bytes) in &handed_on {
        assert!(!bytes.is_empty(), "{to}");
        assert!(!has_a_secret(bytes), "{to}");
    }

    let with_a_secret = |story: &Story| -> Vec<String> {
        let all = story.room.everything().into_iter();
        let all = all.filter(|(_, bytes)| has_a_secret(bytes));
        all.map(|(name, _)| name).collect()
    };
    assert_eq!(story.room.desk.screenshots().len(), 2);
    let small = names(&story.room.folder.join("pictures/small"));
    assert_eq!(small.len(), 1, "it was looked at, too");
    let original = "openctrl/pictures/originals/20270101-104207";
    let parts = ["first.part", "marks", "picture"].map(|part| format!("{original}/{part}"));
    assert_eq!(with_a_secret(&story), parts);

    story.stage.hears("forget the original of number 1");
    let line = story.stage.line();
    assert!(line.starts_with("The original is gone for good"), "{line}");
    assert!(with_a_secret(&story).is_empty());
    story.stage.hears("open number 1");
    assert!(story.stage.marks().is_empty());
    assert!(!shows_ground(&story.stage.sheet().ground));
}

#[test]
fn an_ai_uncovers_nothing_and_a_sentence_is_one_step() {
    let moves = Step::Say("move number 2 to the top left corner".into());
    let mut story = Story::new("uncovers", [vec![moves]]);
    story.takes_a_picture();
    let both = "draw an arrow to save and hide the mail address";
    story.stage.hears(both);
    assert_eq!(story.stage.marks(), [ARROW, COVER]);
    let before = story.stage.sheet().marks;
    story.stage.hears("make it clear where to click");
    let why = "The AI wanted to change what hides something, so I changed nothing.";
    story
        .stage
        .until("it is told", |stage| stage.line().contains(why));
    assert!(story.stage.sheet().marks == before);

    story.stage.hears("undo");
    assert!(story.stage.marks().is_empty());
    story.stage.hears("redo");
    assert!(story.stage.sheet().marks == before);
}

/// A picture takes thought, so the editor asks the AI in every way, and its picture is sent once.
#[test]
fn how_openctrl_decides_changes_nothing_for_the_editor() {
    for way in Deciding::ALL {
        let arrow = Step::Say("draw an arrow to save".into());
        let replies = [vec![arrow]].into_iter().chain(sends_to_mara());
        let mut story = Story::new(&format!("decides-{way:?}"), replies);
        let service = Decisions::saying([Says::Press("New note"), Says::NotSure]);
        story.tools.with_decisions(way, &service);
        story.takes_a_picture();
        story.stage.hears("make it clear where to click");
        let has_arrow = |stage: &mut Stage| stage.marks() == [ARROW];
        story.stage.until("the AI has drawn it", has_arrow);
        assert_eq!(service.questions(), 0, "{way:?}");

        story.stage.hears("send it to Mara");
        story.is_pasted(1);
        let is_sent = |stage: &mut Stage| stage.line() == "Mara has the picture";
        story.stage.until("it is sent", is_sent);
        assert_eq!(service.questions(), 0, "{way:?}");
        assert_eq!(*story.tools.0.pressed.lock().unwrap(), 0, "{way:?}");
    }
}

/// Safe mode asks nothing about the picture itself. What the AI then does with it in an app is asked about once, and the answer is for that
/// question, also with the editor in front. Nothing of it changes the picture.
#[test]
fn safe_mode_asks_about_the_step_and_not_about_the_picture() {
    let deletes = Step::Do(Action::Press(ControlId(4)));
    for (answer, pressed) in [("yes", 1), ("no", 0), ("stop", 0), ("no, leave it", 0)] {
        let replies = [
            vec![pastes(), deletes.clone()],
            vec![Step::Done("Mara has the picture.".into())],
        ];
        let name = format!("safe-{}", answer.replace([' ', ','], "-"));
        let mut story = Story::new(&name, replies);
        assert!(!*story.tools.0.no_questions.lock().unwrap(), "safe mode");
        story.takes_a_picture();
        story.covers();
        story.stage.hears("save it as png");
        story.stage.hears("insert it");
        story.is_pasted(1);
        assert_eq!(story.stage.waited_for(), [""; 0], "{answer}");

        story.stage.hears("send it to Mara");
        let asks = |stage: &mut Stage| stage.question().is_some();
        story.stage.until("it asks", asks);
        assert!(story.stage.has_editor());
        // Neither is an answer. The first one is about the mode, and nobody is asked twice because of it.
        story.stage.hears("safe mode");
        story.stage.hears("okay");
        assert!(story.stage.question().is_some(), "{answer}");
        assert_eq!(*story.tools.0.pressed.lock().unwrap(), 0, "{answer}");

        story.stage.hears(Wish::spoken(answer, None));
        story.stage.until("it ends", |stage| !stage.works());
        let pressed_now = *story.tools.0.pressed.lock().unwrap();
        assert_eq!(pressed_now, pressed, "{answer}");
        // With "Safe mode is on" above it, it is still the same one.
        let mut asked = story.stage.waited_for();
        asked.dedup();
        assert_eq!(asked.len(), 1, "{answer}: {asked:?}");
        assert_eq!(story.stage.marks(), [ARROW, COVER], "{answer}");
    }
}
