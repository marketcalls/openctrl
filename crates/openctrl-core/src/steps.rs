//! The steps that an AI can write, and what each of them means. The same for every AI, however it reaches openctrl.

mod keys;
mod sketch;
mod slides;

use crate::Address;
use crate::action::{Action, Click, Dial, Direction, Position};
use crate::ai::{Step, Until};
use crate::drawing::{Drawing, Words};
use crate::folder::Folder;
use crate::leftover::is_leftover;
use crate::projects::{At, Work};
use crate::screen::{ControlId, WindowId};
use serde::de::{Error, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value, json};
use std::fmt;
use std::time::Duration;

/// What the names of keys mean. Belongs into the description of a tool that takes steps.
pub const ABOUT_KEYS: &str = "\
In `keys`, `main` is Command on a Mac and Control elsewhere, `alt` is Option on a Mac, and `other` is Control on a Mac and the \
Windows key on Windows, such as `main+shift+t`, `return` or `page down`.";

const MOST_PAGES: f64 = 100.0;
/// Whoever wants more means the end. The page goes on in the next step.
const IN_ONE_STEP: f64 = 50.0;
const MOST_SECONDS: f64 = 60.0;
/// For something that takes long. Then the AI looks for itself how far it is.
const MOST_MINUTES: f64 = 30.0;
/// For what an app plays. A longer clip needs several steps, so that the person sees something of it in between.
const MOST_HEARD: f64 = 10.0;
const LINES: &str = "The path of an SVG picture, such as M 10 10 H 90 V 60 Z. In points, from the top left corner of the area.";

const LINES_AGAIN: &str = "It needs lines, words or both. \"lines\" has to be the path of an SVG picture and nothing else, such as \
    M 10 10 H 90 V 60 Z, with at most 500 lines. \"fill\" needs a line that is closed with Z, and more than 2,000 lines are too many. \
    Each of \"words\" needs text, x and y. They can have the letters of English and most of western Europe, digits and signs, but no \
    hidden value. For other letters, use the text tool of the app.";
/// How high a capital letter is if the AI does not say it, in points.
const USUAL_SIZE: f32 = 18.0;

/// A step, what it does, and its parts. A part with a `?` can be left out.
type Offer = (&'static str, &'static str, &'static [&'static str]);
static OFFERS: [Offer; 43] = [
    (
        "open_app",
        "Opens an app or brings it to the front.",
        &["app"],
    ),
    ("close_app", "Closes an app.", &["app"]),
    ("open_url", "Opens a web page in the browser.", &["address"]),
    (
        "open_folder",
        "Opens one of the person's own folders in the file manager.",
        &["folder"],
    ),
    ("focus_window", "Brings a window to the front.", &["window"]),
    (
        "press",
        "Presses a control. In a list, this one is selected then and nothing else. With also, it is added to what is selected.",
        &["control", "also?"],
    ),
    ("double_click", "Clicks a control twice.", &["control"]),
    (
        "right_click",
        "Opens the context menu of a control.",
        &["control"],
    ),
    ("hover", "Holds the pointer over a control.", &["control"]),
    (
        "set_value",
        "Replaces everything in a field.",
        &["control", "text"],
    ),
    (
        "replace_text",
        "Changes some words in a longer text. The rest stays as it is. In old, copy exactly what is there now, with enough of the \
         words around it that the field has it only once. An empty text takes it out.",
        &["control", "old", "text"],
    ),
    (
        "select_text",
        "Selects some words in a field, such as to make them bold or to copy them. Take enough words that the field has them \
         only once.",
        &["control", "text"],
    ),
    ("menu", "Chooses from the menu bar.", &["path"]),
    ("drag", "Drags one control onto another.", &["from", "to"]),
    (
        "draw",
        "Draws with the mouse in an area that is listed with its size: lines, and words, which it writes with lines as well.",
        &["control", "lines?", "fill?", "words?"],
    ),
    (
        "scroll",
        "Scrolls a control, or the window.",
        &["control?", "direction", "pages"],
    ),
    (
        "type",
        "Adds text where the caret is in a field.",
        &["control", "text"],
    ),
    (
        "key",
        "Presses keys while a control has the focus.",
        &["control", "keys"],
    ),
    (
        "read_text",
        "Gives you the whole text of a control. A long one comes in parts, and read_on gives you the next.",
        &["control"],
    ),
    (
        "click_at",
        "Clicks a point in the picture, in its pixels. Only for what the list does not have, such as a piece on a board or a \
         clip on a timeline. With how: double for what opens by that, such as the text in a box, and right for its menu.",
        &["x", "y", "how?"],
    ),
    (
        "drag_at",
        "Holds the button down from one point of the picture to another, in its pixels. For what the list does not have: moves \
         or cuts a clip on a timeline, moves a shape, or connects two boxes when the arrow tool is chosen.",
        &["x", "y", "to_x", "to_y"],
    ),
    (
        "arrange",
        "Moves a window to a half of the display, over all of it, out of the way, or to another display. In full screen nothing \
         else is there, and no other place works until it is out of that again.",
        &["window", "position"],
    ),
    (
        "adjust",
        "Turns the sound, the brightness, what is playing, or dark mode, or saves a picture of the whole screen as a file for \
         the person. Only volume and brightness need percent, from 0 to 100.",
        &["what", "percent?"],
    ),
    (
        "screenshot_app",
        "Saves a picture of the front window of one app as a file for the person, without anything else on the screen. You \
         do not see it.",
        &["app"],
    ),
    (
        "wait_for",
        "Waits until a control or a text appears.",
        &["text", "seconds"],
    ),
    (
        "read_on",
        "Goes on in the long text that read_text has begun: gives you its next part, or with about only the places with these \
         words and the lines around them. Nothing on the screen moves.",
        &["about?"],
    ),
    (
        "watch",
        "Waits for something that takes long: a download, an export, a test run, or an AI that writes. Watches the window in \
         front, also while the person works in another one, and costs nothing. Put it last, and you are asked again when it is \
         over: when the words of appears are there, or when the words of gone are not there any more, such as Stop or \
         minutes left. With news, when something new is there, such as an answer in a chat. With none of them, when nothing in \
         the window changes any more.",
        &["appears?", "gone?", "news?", "minutes"],
    ),
    (
        "listen",
        "Listens to the sound of the app in front, and gives you the words that are spoken in it: a clip, an episode, a lecture or \
         a voice message. It has to play already. Put it last, and you are asked again when it is over, when nothing plays, or \
         after these minutes.",
        &["minutes"],
    ),
    (
        "look",
        "Gives you a new picture of the window. For what no list can say: a photo, a drawing, a board, a chart, or whether \
         something looks right. Put it last.",
        &[],
    ),
    (
        "keep",
        "Keeps the newest picture, so that you still see it when another window is in front. For a photo that you are to \
         draw: keep it first, and then go to where you draw. Only one is kept.",
        &[],
    ),
    (
        "show",
        "Draws over the screen for the person, to show where something is or to explain something. It presses nothing and changes \
         no app. With marks on what is there, a board with a drawing or some lines of text, or both. The next show takes its place.",
        &["marks?", "board?"],
    ),
    (
        "write_file",
        "Writes a whole file of a program or a page that you make for the person. Its folders come by themselves.",
        &["project", "file", "text"],
    ),
    (
        "change_file",
        "Changes one passage of a file, and the rest stays as it is. In old, copy exactly what is there now, with enough around \
         it that the file has it only once.",
        &["project", "file", "old", "text"],
    ),
    (
        "read_file",
        "Gives you the text of a file of a project, from this line on or from the beginning.",
        &["project", "file", "line?"],
    ),
    (
        "list_files",
        "Gives you the names of the files of a project. Without a project, it gives you the names of all projects.",
        &["project?"],
    ),
    (
        "open_project",
        "Shows the person the folder of a project in their code editor. With a file, it opens this page of it in the browser.",
        &["project", "file?"],
    ),
    (
        "save_picture",
        "Saves a part of the picture as a PNG file of a project, from one corner to the other, in its pixels. Such as a face for \
         a game.",
        &["project", "file", "x", "y", "to_x", "to_y"],
    ),
    (
        "make_slides",
        "Makes a presentation as a file and opens it in the presentation app, where the person can change everything. You give only \
         the content, and openctrl chooses the layout. At most 10 slides in one step. For more, set more and go on in the next step \
         with the same name, up to 200.",
        &["name", "slides", "look?", "app?", "more?", "stays_closed?"],
    ),
    (
        "change_slides",
        "Changes slides of a presentation that openctrl made: the one with this name, or else the one in front or the last one. In with, give only what \
         becomes different. An empty text or list takes away what is there.",
        &["name?", "changes", "save_as?", "stays_closed?"],
    ),
    (
        "read_slides",
        "Gives you what stands on the slides of a presentation that openctrl made, with their numbers: the one with this name, or \
         else the one in front or the last one.",
        &["name?"],
    ),
    (
        "ask",
        "Asks what only the person knows. Put it last.",
        &["question", "choices?"],
    ),
    (
        "say",
        "Answers a question of the person. Never for what you did or are about to do. With the control that shows it, the \
         answer stands next to that.",
        &["text", "control?"],
    ),
    (
        "done",
        "Everything is done. Say what is different now in at most eight words.",
        &["text"],
    ),
];

/// Steps that work no app. A coding agent has its own ways to explain, to ask and to answer, and it hears nothing as long as a
/// call lasts.
const TALK: [&str; 6] = ["watch", "listen", "show", "ask", "say", "done"];

/// Steps that work with the files of a project. A coding agent has its own ways for that, too, and its person decides there what
/// it may write.
const FILES: [&str; 6] = [
    "write_file",
    "change_file",
    "read_file",
    "list_files",
    "open_project",
    "save_picture",
];

/// Steps that need a picture of the screen. An AI that cannot see and is told of them only loses time with them.
const WITH_PICTURE: [&str; 5] = ["look", "keep", "click_at", "drag_at", "save_picture"];

/// Not every computer can listen to what an app plays.
const WITH_SOUND: [&str; 1] = ["listen"];

fn offers(sees: bool, hears: bool, presents: bool) -> impl Iterator<Item = &'static Offer> {
    let works = move |(step, ..): &&Offer| {
        (sees || !WITH_PICTURE.contains(step))
            && (hears || !WITH_SOUND.contains(step))
            && (presents || !slides::STEPS.contains(step))
    };
    OFFERS.iter().filter(works)
}

/// The list of steps as a schema, for an AI that understands pictures or one that does not, on a computer that can listen to an app
/// or one that cannot, and that can write presentations or not. With numbers, a piece of a reply that arrives twice cannot look like
/// one more step.
pub fn list(sees: bool, hears: bool, presents: bool) -> Value {
    offer(offers(sees, hears, presents), Reader::InPieces)
}

/// The same for a list that arrives as a whole, so it needs no numbers.
pub fn list_at_once(sees: bool, hears: bool, presents: bool) -> Value {
    offer(offers(sees, hears, presents), Reader::AtOnce)
}

/// For a coding agent: only the steps that work the apps and, if openctrl can do that, those for presentations. For a list that arrives
/// as a whole.
pub fn list_of_actions(presents: bool) -> Value {
    offer(
        offers(false, false, presents)
            .filter(|(step, ..)| !TALK.contains(step) && !FILES.contains(step)),
        Reader::Agent,
    )
}

/// Who gets a list, and how the steps come back.
#[derive(Clone, Copy, PartialEq)]
enum Reader {
    /// An AI whose reply is read while it arrives, so each step has a number.
    InPieces,
    AtOnce,
    /// Also as a whole. The pictures of the person are not for it.
    Agent,
}

fn offer(offers: impl Iterator<Item = &'static Offer>, reader: Reader) -> Value {
    let steps: Vec<Value> = offers
        .map(|(step, about, parts)| {
            let mut known = Map::new();
            known.insert("do".into(), json!({"type": "string", "enum": [step]}));
            let mut needed = vec!["do"];
            for part in *parts {
                let name = part.trim_end_matches('?');
                known.insert(name.into(), kind(step, name, reader));
                if name == *part {
                    needed.push(name);
                }
            }
            // Last, because then a piece of the reply that arrives twice can never look like one more step.
            if reader == Reader::InPieces {
                known.insert("n".into(), json!({"type": "integer"}));
                needed.push("n");
            }
            json!({
                "type": "object",
                "description": about,
                "properties": known,
                "required": needed,
                "additionalProperties": false,
            })
        })
        .collect();
    json!({"type": "array", "items": {"anyOf": steps}})
}

fn kind(step: &str, part: &str, reader: Reader) -> Value {
    if let Some(kind) = slides::kind(step, part, reader != Reader::Agent) {
        return kind;
    }
    match part {
        "control" | "window" | "from" | "to" => json!({"type": "integer"}),
        "also" | "news" => json!({"type": "boolean"}),
        "x" | "y" | "to_x" | "to_y" => json!({"type": "number"}),
        "how" => json!({"type": "string", "enum": CLICKS.map(|(word, _)| word)}),
        "pages" => {
            json!({"type": "number", "description": "In visible pages, such as 0.5. At most 50."})
        }
        "seconds" => json!({"type": "number", "description": "At most 60."}),
        "minutes" => {
            let most = if step == "listen" {
                MOST_HEARD
            } else {
                MOST_MINUTES
            };
            json!({"type": "number", "description": format!("At most {most}.")})
        }
        "direction" => json!({"type": "string", "enum": ["up", "down", "left", "right"]}),
        "position" => json!({"type": "string", "enum": POSITIONS.map(|(word, _)| word)}),
        "what" => {
            let words = LEVELS.iter().map(|(word, _)| *word);
            let words: Vec<_> = words.chain(DIALS.map(|(word, _)| word)).collect();
            json!({"type": "string", "enum": words})
        }
        "folder" => json!({"type": "string", "enum": Folder::ALL.map(Folder::word)}),
        "percent" => json!({"type": "number"}),
        "marks" => sketch::marks(),
        "board" => sketch::board(),
        "line" => json!({"type": "integer"}),
        "project" => {
            json!({"type": "string", "description": "The name of its folder, such as snake."})
        }
        "file" => {
            json!({"type": "string", "description": "Inside the project, such as index.html or pictures/face.png."})
        }
        "lines" => json!({"type": "string", "description": LINES}),
        "fill" => json!({
            "type": "number",
            "description": "Fills every closed line with the color of the pen. The number says how thick that pen is, in points, and each area \
                            gets half of that larger on every side.",
        }),
        "words" => labels(),
        "path" | "choices" => json!({"type": "array", "items": {"type": "string"}}),
        _ => json!({"type": "string"}),
    }
}

/// The number shows a piece of the reply that arrives twice. These do no harm then, and the longest steps are among them.
const FINE_TWICE: [&str; 4] = ["write_file", "read_file", "list_files", "open_project"];

/// One step that has fully arrived. Nothing unless every part of it is understood and it is the one with this number.
pub fn read(number: u64, json: &str) -> Option<Step> {
    let mut parts: Parts = serde_json::from_str(json).ok()?;
    if !parts.is_number(number) {
        return None;
    }
    parts.0.remove("n");
    meaning(parts)
}

/// For the AI, about a step that `read` does not understand.
pub fn what_is_wrong(number: u64, json: &str) -> String {
    const MOST: usize = 400;
    let mut shown: String = json.chars().take(MOST).collect();
    if shown.len() < json.len() {
        shown.push('…');
    }
    let why = why(Some(number), json);
    format!(
        "Step {number} of your reply could not be understood, so it did not run, and neither did anything after it. {why} \
         This is the step: {shown}"
    )
}

const NOT_ALLOWED: &str = "One of its values is empty, not allowed, or not of the right kind.";

/// `number` if it has to have one.
fn why(number: Option<u64>, json: &str) -> String {
    let Ok(parts) = serde_json::from_str::<Parts>(json) else {
        return "It is not valid JSON, or it names a part twice.".into();
    };
    let has_another = number.filter(|it| !parts.is_number(*it));
    let Parts(parts) = parts;
    let name = parts.get("do").and_then(Value::as_str).unwrap_or_default();
    let Some((_, _, known)) = OFFERS.iter().find(|(step, ..)| *step == name) else {
        return format!("There is no step \"{}\".", crate::screen::visible(name));
    };
    if let Some(number) = has_another {
        return format!("Its \"n\" has to be {number}.");
    }
    let is_missing = |part: &&&str| !part.ends_with('?') && !parts.contains_key(**part);
    if let Some(part) = known.iter().find(is_missing) {
        return format!("\"{name}\" needs \"{part}\".");
    }
    let is_known = |part: &str| known.iter().any(|it| it.trim_end_matches('?') == part);
    let may_be_there = |part: &&String| *part == "do" || *part == "n" && number.is_some();
    let mut others = parts.keys().filter(|part| !may_be_there(part));
    if let Some(part) = others.find(|part| !is_known(part)) {
        return format!("\"{name}\" has no \"{}\".", crate::screen::visible(part));
    }
    let hint = match name {
        "open_url" => "\"address\" has to be a whole web address, such as https://example.com.",
        "key" => ABOUT_KEYS,
        "draw" => LINES_AGAIN,
        "show" => sketch::AGAIN,
        "make_slides" | "change_slides" | "read_slides" => {
            return slides::why_not(name, Parts(parts.clone()))
                .unwrap_or_else(|| NOT_ALLOWED.into());
        }
        "say" | "ask" | "done" => {
            "Its text has to be only what the person is to read, without marks of a program."
        }
        _ => NOT_ALLOWED,
    };
    hint.into()
}

/// One step from a list that arrived as a whole. Nothing unless it is one of `list_of_actions` and every part is understood.
pub fn read_step(json: &Value) -> Option<Step> {
    let Value::Object(mut parts) = json.clone() else {
        return None;
    };
    parts.retain(|_, value| !value.is_null());
    let step = meaning(Parts(parts))?;
    matches!(step, Step::Do(_) | Step::ReadOn(_) | Step::Slides(_)).then_some(step)
}

/// What is wrong with a step for presentations that `read_step` does not understand. The others have no limits that somebody has to
/// hear of.
pub fn why_not(json: &Value) -> Option<String> {
    let name = json.get("do").and_then(Value::as_str)?;
    let is_about_slides = slides::STEPS.contains(&name);
    is_about_slides.then(|| why(None, &json.to_string()))
}

#[cfg(test)]
pub fn read_action(json: &Value) -> Option<Action> {
    match read_step(json)? {
        Step::Do(action) => Some(action),
        _ => None,
    }
}

fn meaning(mut parts: Parts) -> Option<Step> {
    let name = parts.words("do")?;
    let step = match name.as_str() {
        "read_on" => Step::ReadOn(parts.words_if_any("about")?),
        "watch" => {
            let until = Until {
                appears: parts.words_if_any("appears")?,
                gone: parts.words_if_any("gone")?,
                news: parts.has("news") && parts.yes("news")?,
            };
            let minutes = parts.number_up_to("minutes", MOST_MINUTES)?;
            let time = Duration::from_secs_f64(minutes * 60.0);
            Step::Watch(until, time)
        }
        "listen" => {
            let minutes = parts.number_up_to("minutes", MOST_HEARD)?;
            let time = Duration::from_secs_f64(minutes * 60.0);
            Step::Listen(time)
        }
        "look" => Step::Look,
        "keep" => Step::Keep,
        "show" => Step::Show(sketch::read(&mut parts)?),
        "ask" => {
            let question = parts.for_the_person("question")?;
            let choices = match parts.0.get("choices") {
                Some(choices) if choices != &json!([]) => parts.list("choices")?,
                _ => vec![],
            };
            parts.0.remove("choices");
            Step::Ask(question, choices)
        }
        "say" => {
            let text = parts.for_the_person("text")?;
            match parts.has("control") {
                true => Step::Point(parts.control("control")?, text),
                false => Step::Say(text),
            }
        }
        "done" => Step::Done(parts.for_the_person("text")?),
        "write_file" | "change_file" | "read_file" | "list_files" | "open_project"
        | "save_picture" => Step::Project(work(&name, &mut parts)?),
        "make_slides" | "change_slides" | "read_slides" => {
            Step::Slides(slides::read(&name, &mut parts).ok()?)
        }
        _ => Step::Do(action(&name, &mut parts)?),
    };
    parts.nothing_else(step)
}

/// What is done on the screen.
fn action(name: &str, parts: &mut Parts) -> Option<Action> {
    Some(match name {
        "open_app" => Action::OpenApp(parts.words("app")?),
        "close_app" => Action::CloseApp(parts.words("app")?),
        "open_folder" => {
            let word = parts.words("folder")?;
            Action::OpenFolder(Folder::ALL.into_iter().find(|it| it.word() == word)?)
        }
        "open_url" => Action::OpenUrl(Address::read(&parts.words("address")?)?.ok()?),
        "focus_window" => Action::FocusWindow(WindowId(parts.whole("window")?)),
        "press" => {
            let control = parts.control("control")?;
            match parts.has("also") && parts.yes("also")? {
                true => Action::Also(control),
                false => Action::Press(control),
            }
        }
        "double_click" => Action::DoubleClick(parts.control("control")?),
        "right_click" => Action::RightClick(parts.control("control")?),
        "hover" => Action::Hover(parts.control("control")?),
        // Empty is fine here: it clears the field.
        "set_value" => Action::SetValue(parts.control("control")?, parts.text("text")?),
        "replace_text" => Action::Replace {
            control: parts.control("control")?,
            // Not `words`: a space at the end belongs to it.
            old: parts.text("old").filter(|old| !old.trim().is_empty())?,
            new: parts.text("text")?,
        },
        "select_text" => Action::Select(parts.control("control")?, parts.words("text")?),
        "menu" => Action::Menu(parts.list("path")?),
        "drag" => Action::Drag {
            from: parts.control("from")?,
            to: parts.control("to")?,
        },
        "draw" => {
            let control = parts.control("control")?;
            let lines = match parts.words_if_any("lines")? {
                Some(lines) => Some(Drawing::read(&lines)?),
                None => None,
            };
            let pen = match parts.has("fill") {
                true => Some(parts.point("fill")?),
                false => None,
            };
            Action::Draw(control, Drawing::with(lines, pen, &read_labels(parts)?)?)
        }
        "scroll" => Action::Scroll {
            control: match parts.has("control") {
                true => Some(parts.control("control")?),
                false => None,
            },
            direction: direction(&parts.words("direction")?)?,
            pages: parts.number_up_to("pages", MOST_PAGES)?.min(IN_ONE_STEP) as f32,
        },
        "type" => {
            let control = parts.control("control")?;
            let text = parts.text("text")?;
            // Not `words`: a space or a new line is something to type.
            Action::Type(control, (!text.is_empty()).then_some(text)?)
        }
        "key" => Action::Key(
            parts.control("control")?,
            keys::read(&parts.words("keys")?)?,
        ),
        "read_text" => Action::ReadText(parts.control("control")?),
        "click_at" => Action::ClickAt {
            x: parts.point("x")?,
            y: parts.point("y")?,
            how: match parts.has("how") {
                true => one_of(&CLICKS, &parts.words("how")?)?,
                false => Click::Once,
            },
        },
        "drag_at" => Action::DragAt {
            from: (parts.point("x")?, parts.point("y")?),
            to: (parts.point("to_x")?, parts.point("to_y")?),
        },
        "arrange" => Action::Arrange(
            WindowId(parts.whole("window")?),
            one_of(&POSITIONS, &parts.words("position")?)?,
        ),
        "adjust" => {
            let what = parts.words("what")?;
            Action::Adjust(match one_of(&LEVELS, &what) {
                Some(dial) => dial(parts.percent("percent")?),
                None => one_of(&DIALS, &what)?,
            })
        }
        "screenshot_app" => Action::Photograph(parts.words("app")?, None),
        "wait_for" => Action::WaitFor(
            parts.words("text")?,
            Duration::from_secs_f64(parts.number_up_to("seconds", MOST_SECONDS)?),
        ),
        _ => return None,
    })
}

/// What is done with the files of a project.
fn work(name: &str, parts: &mut Parts) -> Option<Work> {
    Some(match name {
        "write_file" => Work::Write(parts.file()?, parts.text("text")?),
        "change_file" => Work::Change {
            at: parts.file()?,
            old: parts.text("old").filter(|old| !old.trim().is_empty())?,
            new: parts.text("text")?,
        },
        "read_file" => {
            let at = parts.file()?;
            let line = match parts.has("line") {
                true => parts.whole("line")?.try_into().ok().filter(|it| *it > 0)?,
                false => 1,
            };
            Work::Read(at, line)
        }
        "list_files" => {
            let project = match parts.has("project") {
                true => Some(parts.words("project")?),
                false => None,
            };
            Work::List(project)
        }
        "open_project" => {
            let project = parts.words("project")?;
            let page = match parts.has("file") {
                true => Some(parts.words("file")?),
                false => None,
            };
            Work::Open(project, page)
        }
        "save_picture" => Work::Picture {
            at: parts.file()?,
            from: (parts.point("x")?, parts.point("y")?),
            to: (parts.point("to_x")?, parts.point("to_y")?),
        },
        _ => return None,
    })
}

fn labels() -> Value {
    json!({
        "type": "array",
        "description": "Such as the name in a box. x and y are the middle of the text, and size is the height of a capital letter. \
                        Give the width of the box as well: the text stays inside, in several lines or with smaller letters.",
        "items": {
            "type": "object",
            "properties": {
                "text": {"type": "string"},
                "x": {"type": "number"},
                "y": {"type": "number"},
                "size": {"type": "number"},
                "width": {"type": "number"},
            },
            "required": ["text", "x", "y"],
            "additionalProperties": false,
        },
    })
}

fn read_labels(parts: &mut Parts) -> Option<Vec<Words>> {
    let Some(labels) = parts.0.remove("words") else {
        return Some(vec![]);
    };
    let Value::Array(labels) = labels else {
        return None;
    };
    let read = |label: Value| {
        let mut parts: Parts = serde_json::from_value(label).ok()?;
        let words = Words {
            text: parts.words("text").filter(|it| !it.contains("HIDDEN_"))?,
            middle: (parts.point("x")?, parts.point("y")?),
            size: match parts.has("size") {
                true => parts.point("size")?,
                false => USUAL_SIZE,
            },
            width: match parts.has("width") {
                true => Some(parts.point("width")?),
                false => None,
            },
        };
        parts.0.is_empty().then_some(words)
    };
    labels.into_iter().map(read).collect()
}

const POSITIONS: [(&str, Position); 7] = [
    ("left", Position::Left),
    ("right", Position::Right),
    ("full", Position::Full),
    ("minimized", Position::Minimized),
    ("full screen", Position::FullScreen),
    ("no full screen", Position::NoFullScreen),
    ("next display", Position::NextDisplay),
];

const CLICKS: [(&str, Click); 3] = [
    ("once", Click::Once),
    ("double", Click::Twice),
    ("right", Click::Right),
];

/// Those that a percentage belongs to.
const LEVELS: [(&str, Level); 2] = [("volume", Dial::Volume), ("brightness", Dial::Brightness)];
type Level = fn(u8) -> Dial;

const DIALS: [(&str, Dial); 13] = [
    ("louder", Dial::Louder),
    ("quieter", Dial::Quieter),
    ("sound off", Dial::SoundOff),
    ("sound on", Dial::SoundOn),
    ("brighter", Dial::Brighter),
    ("darker", Dial::Darker),
    ("play or pause", Dial::PlayOrPause),
    ("next track", Dial::NextTrack),
    ("previous track", Dial::PreviousTrack),
    ("dark mode", Dial::DarkMode),
    ("light mode", Dial::LightMode),
    ("save a screenshot of the whole screen", Dial::Screenshot),
    ("open the last screenshot", Dial::OpenScreenshot),
];

fn one_of<T: Copy>(all: &[(&str, T)], word: &str) -> Option<T> {
    all.iter()
        .find(|(known, _)| *known == word)
        .map(|(_, it)| *it)
}

fn direction(word: &str) -> Option<Direction> {
    Some(match word {
        "up" => Direction::Up,
        "down" => Direction::Down,
        "left" => Direction::Left,
        "right" => Direction::Right,
        _ => return None,
    })
}

/// The parts of a step that nobody has asked for yet.
struct Parts(Map<String, Value>);

impl Parts {
    fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    fn is_number(&self, number: u64) -> bool {
        let step = self.0.get("do").and_then(Value::as_str);
        match self.0.get("n") {
            Some(it) => it.as_u64() == Some(number),
            None => step.is_some_and(|step| FINE_TWICE.contains(&step)),
        }
    }

    fn text(&mut self, name: &str) -> Option<String> {
        match self.0.remove(name)? {
            Value::String(text) => Some(text),
            _ => None,
        }
    }

    fn words(&mut self, name: &str) -> Option<String> {
        self.text(name).filter(|text| !text.trim().is_empty())
    }

    /// What they read or hear.
    fn for_the_person(&mut self, name: &str) -> Option<String> {
        self.words(name).filter(|text| !is_leftover(text))
    }

    fn whole(&mut self, name: &str) -> Option<u64> {
        self.0.remove(name)?.as_u64()
    }

    fn yes(&mut self, name: &str) -> Option<bool> {
        self.0.remove(name)?.as_bool()
    }

    fn control(&mut self, name: &str) -> Option<ControlId> {
        Some(ControlId(self.whole(name)?.try_into().ok()?))
    }

    /// Some AIs give every part, and leave empty what they do not mean. Nothing if it is no text at all.
    fn words_if_any(&mut self, name: &str) -> Option<Option<String>> {
        match self.0.get(name) {
            None | Some(Value::Null) => {
                self.0.remove(name);
                Some(None)
            }
            Some(_) => {
                let text = self.text(name)?;
                Some(Some(text.trim().to_owned()).filter(|it| !it.is_empty()))
            }
        }
    }

    fn number_up_to(&mut self, name: &str, most: f64) -> Option<f64> {
        let number = self.0.remove(name)?.as_f64()?;
        (number > 0.0 && number <= most).then_some(number)
    }

    fn percent(&mut self, name: &str) -> Option<u8> {
        let number = self.0.remove(name)?.as_f64()?;
        (0.0..=100.0)
            .contains(&number)
            .then(|| number.round() as u8)
    }

    fn point(&mut self, name: &str) -> Option<f32> {
        let point = self.0.remove(name)?.as_f64()? as f32;
        point.is_finite().then_some(point)
    }

    fn file(&mut self) -> Option<At> {
        Some(At {
            project: self.words("project")?,
            file: self.words("file")?,
        })
    }

    /// At least one, and none of them empty.
    fn list(&mut self, name: &str) -> Option<Vec<String>> {
        let Value::Array(items) = self.0.remove(name)? else {
            return None;
        };
        let words = |item| match item {
            Value::String(text) if !text.trim().is_empty() => Some(text),
            _ => None,
        };
        let items: Vec<String> = items.into_iter().map(words).collect::<Option<_>>()?;
        (!items.is_empty()).then_some(items)
    }

    /// A part that openctrl does not know could change the meaning, so it is not simply left out.
    fn nothing_else(self, step: Step) -> Option<Step> {
        self.0.is_empty().then_some(step)
    }
}

impl<'de> Deserialize<'de> for Parts {
    fn deserialize<D: Deserializer<'de>>(json: D) -> Result<Parts, D::Error> {
        json.deserialize_map(EachOnce)
    }
}

/// Reads an object and refuses a name that comes twice, where others would quietly take the last one.
struct EachOnce;

impl<'de> Visitor<'de> for EachOnce {
    type Value = Parts;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut json: A) -> Result<Parts, A::Error> {
        let mut parts = Map::new();
        while let Some((name, value)) = json.next_entry::<String, Value>()? {
            if parts.insert(name, value).is_some() {
                return Err(Error::custom("the same name twice"));
            }
        }
        // Some models write `null` for a part that they leave out.
        parts.retain(|_, value| !value.is_null());
        Ok(Parts(parts))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Address;
    use crate::action::{Action, Direction, Keys};
    use crate::screen::{ControlId, Place, WindowId};
    use crate::sketch::{Aim, Board, Color, Corner, Mark, Shape, Sketch};
    use crate::slides::{Change, Changes, Order, Portion, Slide};
    use std::time::Duration;

    fn address(word: &str) -> Address {
        Address::read(word).unwrap().unwrap()
    }

    fn named(file: &str) -> At {
        At {
            project: "snake".into(),
            file: file.into(),
        }
    }

    fn rivers() -> Slide {
        Slide {
            title: "Rivers".into(),
            ..Slide::default()
        }
    }

    /// Every step that there is, as the AI writes it and as openctrl understands it.
    #[expect(clippy::too_many_lines, reason = "a list of cases")]
    fn all() -> Vec<(&'static str, Step)> {
        let seven = ControlId(7);
        vec![
            (
                r#"{"n":1,"do":"open_app","app":"Mail"}"#,
                Step::Do(Action::OpenApp("Mail".into())),
            ),
            (
                r#"{"n":1,"do":"close_app","app":"Mail"}"#,
                Step::Do(Action::CloseApp("Mail".into())),
            ),
            (
                r#"{"n":1,"do":"open_url","address":"https://example.com/a?b=c"}"#,
                Step::Do(Action::OpenUrl(address("https://example.com/a?b=c"))),
            ),
            (
                r#"{"n":1,"do":"open_folder","folder":"downloads"}"#,
                Step::Do(Action::OpenFolder(Folder::Downloads)),
            ),
            (
                r#"{"n":1,"do":"focus_window","window":4294967296}"#,
                Step::Do(Action::FocusWindow(WindowId(4_294_967_296))),
            ),
            (
                r#"{"n":1,"do":"press","control":7}"#,
                Step::Do(Action::Press(seven)),
            ),
            (
                r#"{"n":1,"do":"double_click","control":7}"#,
                Step::Do(Action::DoubleClick(seven)),
            ),
            (
                r#"{"n":1,"do":"right_click","control":7}"#,
                Step::Do(Action::RightClick(seven)),
            ),
            (
                r#"{"n":1,"do":"hover","control":7}"#,
                Step::Do(Action::Hover(seven)),
            ),
            (
                r#"{"n":1,"do":"set_value","control":7,"text":""}"#,
                Step::Do(Action::SetValue(seven, String::new())),
            ),
            (
                r#"{"n":1,"do":"replace_text","control":7,"old":" at five","text":""}"#,
                Step::Do(Action::Replace {
                    control: seven,
                    old: " at five".into(),
                    new: String::new(),
                }),
            ),
            (
                r#"{"n":1,"do":"select_text","control":7,"text":"Dear Sam"}"#,
                Step::Do(Action::Select(seven, "Dear Sam".into())),
            ),
            (
                r#"{"n":1,"do":"menu","path":["File","Save"]}"#,
                Step::Do(Action::Menu(vec!["File".into(), "Save".into()])),
            ),
            (
                r#"{"n":1,"do":"drag","from":7,"to":8}"#,
                Step::Do(Action::Drag {
                    from: seven,
                    to: ControlId(8),
                }),
            ),
            (
                r#"{"n":1,"do":"draw","control":7,"lines":"M 10 10 H 90","words":[{"text":"a","x":50,"y":40}]}"#,
                Step::Do(Action::Draw(
                    seven,
                    Drawing::with(
                        Drawing::read("M 10 10 H 90"),
                        None,
                        &[Words {
                            text: "a".into(),
                            middle: (50.0, 40.0),
                            size: 18.0,
                            width: None,
                        }],
                    )
                    .unwrap(),
                )),
            ),
            (
                r#"{"n":1,"do":"scroll","control":7,"direction":"down","pages":0.5}"#,
                Step::Do(Action::Scroll {
                    control: Some(seven),
                    direction: Direction::Down,
                    pages: 0.5,
                }),
            ),
            (
                r#"{"n":1,"do":"type","control":7,"text":"Hello, \"Sam\"\n{}"}"#,
                Step::Do(Action::Type(seven, "Hello, \"Sam\"\n{}".into())),
            ),
            (
                r#"{"n":1,"do":"key","control":7,"keys":"main+return"}"#,
                Step::Do(Action::Key(
                    seven,
                    Keys {
                        key: "return".into(),
                        main: true,
                        ..Keys::default()
                    },
                )),
            ),
            (
                r#"{"n":1,"do":"read_text","control":7}"#,
                Step::Do(Action::ReadText(seven)),
            ),
            (
                r#"{"n":1,"do":"click_at","x":10.5,"y":20}"#,
                Step::Do(Action::ClickAt {
                    x: 10.5,
                    y: 20.0,
                    how: Click::Once,
                }),
            ),
            (
                r#"{"n":1,"do":"drag_at","x":10,"y":20,"to_x":30.5,"to_y":40}"#,
                Step::Do(Action::DragAt {
                    from: (10.0, 20.0),
                    to: (30.5, 40.0),
                }),
            ),
            (
                r#"{"n":1,"do":"arrange","window":3,"position":"left"}"#,
                Step::Do(Action::Arrange(WindowId(3), Position::Left)),
            ),
            (
                r#"{"n":1,"do":"adjust","what":"louder"}"#,
                Step::Do(Action::Adjust(Dial::Louder)),
            ),
            (
                r#"{"n":1,"do":"screenshot_app","app":"Mail"}"#,
                Step::Do(Action::Photograph("Mail".into(), None)),
            ),
            (
                r#"{"n":1,"do":"wait_for","text":"Sent","seconds":2.5}"#,
                Step::Do(Action::WaitFor("Sent".into(), Duration::from_millis(2500))),
            ),
            (
                r#"{"n":1,"do":"read_on","about":"margin"}"#,
                Step::ReadOn(Some("margin".into())),
            ),
            (
                r#"{"n":1,"do":"watch","gone":"minutes left","minutes":30}"#,
                watch(None, Some("minutes left"), 1800),
            ),
            (
                r#"{"n":1,"do":"listen","minutes":10}"#,
                Step::Listen(Duration::from_secs(600)),
            ),
            (r#"{"n":1,"do":"look"}"#, Step::Look),
            (r#"{"n":1,"do":"keep"}"#, Step::Keep),
            (
                r#"{"n":1,"do":"show","marks":[{"kind":"box","control":7,"text":"Here"}],"board":{"text":"First press it."}}"#,
                Step::Show(Sketch {
                    marks: vec![Mark {
                        shape: Shape::Frame(Aim::Control(seven)),
                        color: Color::Pink,
                        words: "Here".into(),
                    }],
                    board: Some(Board {
                        text: "First press it.".into(),
                        ..Board::default()
                    }),
                }),
            ),
            (
                r#"{"n":1,"do":"write_file","project":"snake","file":"parts/a.js","text":""}"#,
                Step::Project(Work::Write(named("parts/a.js"), String::new())),
            ),
            (
                r#"{"n":1,"do":"change_file","project":"snake","file":"a.js","old":" = 1\n","text":""}"#,
                Step::Project(Work::Change {
                    at: named("a.js"),
                    old: " = 1\n".into(),
                    new: String::new(),
                }),
            ),
            (
                r#"{"n":1,"do":"read_file","project":"snake","file":"a.js","line":40}"#,
                Step::Project(Work::Read(named("a.js"), 40)),
            ),
            (
                r#"{"n":1,"do":"list_files","project":"snake"}"#,
                Step::Project(Work::List(Some("snake".into()))),
            ),
            (
                r#"{"n":1,"do":"open_project","project":"snake","file":"index.html"}"#,
                Step::Project(Work::Open("snake".into(), Some("index.html".into()))),
            ),
            (
                r#"{"n":1,"do":"save_picture","project":"snake","file":"a.png","x":1,"y":2,"to_x":30.5,"to_y":40}"#,
                Step::Project(Work::Picture {
                    at: named("a.png"),
                    from: (1.0, 2.0),
                    to: (30.5, 40.0),
                }),
            ),
            (
                r#"{"n":1,"do":"make_slides","name":"Water","slides":[{"title":"Rivers"}]}"#,
                Step::Slides(Order::Make(Portion {
                    name: "Water".into(),
                    slides: vec![rivers()],
                    ..Portion::default()
                })),
            ),
            (
                r#"{"n":1,"do":"change_slides","changes":[{"slide":2,"what":"add_after","with":{"title":"Rivers"}}]}"#,
                Step::Slides(Order::Change(Changes {
                    all: vec![Change::AddAfter {
                        slide: 2,
                        new: Box::new(rivers()),
                    }],
                    ..Changes::default()
                })),
            ),
            (
                r#"{"n":1,"do":"read_slides","name":"Water"}"#,
                Step::Slides(Order::Read {
                    name: Some("Water".into()),
                }),
            ),
            (
                r#"{"n":1,"do":"ask","question":"Which Sam?","choices":["Sam A","Sam B"]}"#,
                Step::Ask("Which Sam?".into(), vec!["Sam A".into(), "Sam B".into()]),
            ),
            (
                r#"{"n":1,"do":"say","text":"It is raining."}"#,
                Step::Say("It is raining.".into()),
            ),
            (
                r#"{"n":1,"do":"done","text":"Sent."}"#,
                Step::Done("Sent.".into()),
            ),
        ]
    }

    #[test]
    fn every_step_means_exactly_one_thing() {
        for (json, step) in all() {
            assert_eq!(read(1, json), Some(step), "{json}");
        }
    }

    fn shows(marks: Value, board: Value) -> Option<Sketch<Aim>> {
        let step = json!({"do": "show", "marks": marks, "board": board, "n": 1});
        match read(1, &step.to_string())? {
            Step::Show(sketch) => Some(sketch),
            step => panic!("{step:?}"),
        }
    }

    fn at(x: f32, y: f32, width: f32, height: f32) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn every_mark_that_is_offered_can_be_drawn() {
        let shape = |mark: Value| {
            let sketch = shows(json!([mark]), Value::Null)?;
            Some(sketch.marks.into_iter().next()?.shape)
        };
        let seven = Aim::Control(ControlId(7));
        let picture = |x, y, width, height| Aim::Picture(at(x, y, width, height));
        // From any corner to the other one.
        let area = json!({"kind": "box", "x": 50, "y": 60, "to_x": 10, "to_y": 20});
        assert_eq!(
            shape(area),
            Some(Shape::Frame(picture(10.0, 20.0, 40.0, 40.0)))
        );
        let circle = json!({"kind": "circle", "control": 7});
        assert_eq!(shape(circle), Some(Shape::Circle(seven)));
        let arrow = json!({"kind": "arrow", "control": 7});
        let from = None;
        assert_eq!(shape(arrow), Some(Shape::Arrow { from, to: seven }));
        let arrow = json!({"kind": "arrow", "x": 1, "y": 2, "to_x": 30, "to_y": 40});
        let (from, to) = (Some((1.0, 2.0)), picture(30.0, 40.0, 0.0, 0.0));
        assert_eq!(shape(arrow), Some(Shape::Arrow { from, to }));
        let lines = json!({"kind": "lines", "lines": "M 1 2 L 3 4"});
        let line = vec![vec![(1.0, 2.0), (3.0, 4.0)]];
        assert_eq!(shape(lines), Some(Shape::Lines(line)));
        let words = json!({"kind": "words", "x": 5, "y": 6, "text": "Here"});
        assert_eq!(shape(words), Some(Shape::Words((5.0, 6.0))));
        let offer = sketch::marks()["items"]["properties"].clone();
        let kinds = ["box", "circle", "arrow", "lines", "words"];
        assert_eq!(offer["kind"]["enum"], json!(kinds));
        let colors = offer["color"]["enum"].as_array().unwrap();
        assert_eq!(colors.len(), 5);
        let drawn: Vec<_> = colors
            .iter()
            .map(|color| {
                let mark = json!({"kind": "circle", "control": 7, "color": color});
                shows(json!([mark]), Value::Null).unwrap().marks[0].color
            })
            .collect();
        for (place, color) in drawn.iter().enumerate() {
            assert!(!drawn[..place].contains(color), "{color:?} twice");
        }
    }

    /// Half a mark would point to something else.
    #[test]
    fn a_mark_that_does_not_say_all_or_says_too_much_is_not_drawn() {
        for mark in [
            json!({"kind": "box"}),
            json!({"kind": "box", "x": 1, "y": 2}),
            json!({"kind": "box", "x": 1, "y": 2, "to_x": 1, "to_y": 9}),
            json!({"kind": "box", "control": 7, "x": 1, "y": 2, "to_x": 3, "to_y": 4}),
            json!({"kind": "circle", "control": "Save"}),
            json!({"kind": "arrow", "x": 1, "y": 2}),
            json!({"kind": "arrow", "control": 7, "x": 1}),
            json!({"kind": "lines", "lines": "a house"}),
            json!({"kind": "lines", "lines": "M 1 2 L 3 4", "control": 7}),
            json!({"kind": "words", "x": 1, "y": 2}),
            json!({"kind": "words", "text": "Here"}),
            json!({"kind": "star", "control": 7}),
            json!({"kind": "box", "control": 7, "color": "the bank's"}),
            json!({"kind": "box", "control": 7, "size": 40}),
            json!("box"),
        ] {
            assert_eq!(shows(json!([mark]), Value::Null), None, "{mark}");
        }
        // Nothing at all, or a board without anything on it.
        for (marks, board) in [
            (Value::Null, Value::Null),
            (json!([]), Value::Null),
            (json!([]), json!({})),
            (Value::Null, json!({"text": "  "})),
            (Value::Null, json!({"text": "Hello", "corner": "middle"})),
            (Value::Null, json!({"text": "Hello", "size": 7})),
        ] {
            assert_eq!(shows(marks.clone(), board.clone()), None, "{marks} {board}");
        }
    }

    #[test]
    fn a_board_has_a_title_a_drawing_and_some_lines_of_text() {
        let marks = json!([
            {"kind": "box", "x": 0, "y": 0, "to_x": 440, "to_y": 280, "text": "All", "color": "green"},
            {"kind": "arrow", "x": 10, "y": 10, "to_x": 90, "to_y": 10},
        ]);
        let text = "- Buy low\n- Sell high";
        let board =
            json!({"title": "Rules", "marks": marks, "text": text, "corner": "bottom left"});
        let sketch = shows(Value::Null, board).unwrap();
        assert!(sketch.marks.is_empty());
        let board = sketch.board.unwrap();
        assert_eq!((board.title.as_str(), board.text.as_str()), ("Rules", text));
        assert_eq!(board.corner, Some(Corner::BottomLeft));
        assert_eq!(
            board.marks[0].shape,
            Shape::Frame(at(0.0, 0.0, 440.0, 280.0))
        );
        assert_eq!(board.marks[0].color, Color::Green);
        let (from, to) = (Some((10.0, 10.0)), at(90.0, 10.0, 0.0, 0.0));
        assert_eq!(board.marks[1].shape, Shape::Arrow { from, to });
        let corners = sketch::board()["properties"]["corner"]["enum"].clone();
        for corner in corners.as_array().unwrap() {
            let board = json!({"text": "Hello", "corner": corner});
            assert!(
                shows(Value::Null, board)
                    .unwrap()
                    .board
                    .unwrap()
                    .corner
                    .is_some()
            );
        }
        for mark in [
            // What is on the screen is not on the board.
            json!({"kind": "box", "control": 7}),
            json!({"kind": "box", "x": 0, "y": 0, "to_x": 441, "to_y": 280}),
            json!({"kind": "words", "x": 5, "y": 281, "text": "Below"}),
            json!({"kind": "lines", "lines": "M 0 0 L -1 5"}),
            // Nobody knows from where.
            json!({"kind": "arrow", "to_x": 90, "to_y": 10}),
        ] {
            assert_eq!(shows(Value::Null, json!({"marks": [mark]})), None, "{mark}");
        }
    }

    #[test]
    fn a_sketch_has_its_limits_and_says_them() {
        let box_of =
            |text: &str| json!({"kind": "box", "x": 1, "y": 1, "to_x": 9, "to_y": 9, "text": text});
        let marks = |count: usize| json!(vec![box_of(""); count]);
        let is_drawn = |marks: Value, board: Value| shows(marks, board).is_some();
        assert!(is_drawn(marks(20), Value::Null));
        assert!(!is_drawn(marks(21), Value::Null));
        assert!(is_drawn(Value::Null, json!({"marks": marks(60)})));
        assert!(!is_drawn(Value::Null, json!({"marks": marks(61)})));
        // In letters of any language, and not in bytes.
        let long = |count: usize| "ம".repeat(count);
        let rows = |count: usize| vec!["a"; count].join("\n");
        assert!(is_drawn(json!([box_of(&long(120))]), Value::Null));
        assert!(!is_drawn(json!([box_of(&long(121))]), Value::Null));
        assert!(is_drawn(Value::Null, json!({"title": long(80)})));
        assert!(!is_drawn(Value::Null, json!({"title": long(81)})));
        assert!(is_drawn(Value::Null, json!({"text": long(900)})));
        assert!(!is_drawn(Value::Null, json!({"text": long(901)})));
        assert!(is_drawn(Value::Null, json!({"text": rows(18)})));
        assert!(!is_drawn(Value::Null, json!({"text": rows(19)})));
        // Beside a drawing there is less room.
        let below = |text: String| json!({"marks": marks(1), "text": text});
        assert!(is_drawn(Value::Null, below(long(600))));
        assert!(!is_drawn(Value::Null, below(long(601))));
        assert!(is_drawn(Value::Null, below(rows(12))));
        assert!(!is_drawn(Value::Null, below(rows(13))));
        // One path has room for 500 of them, and so has the whole sketch.
        let path = |count: usize| "M 1 1 L 9 9 ".repeat(count);
        let lines = |counts: &[usize]| {
            let marks = counts
                .iter()
                .map(|count| json!({"kind": "lines", "lines": path(*count)}));
            json!(marks.collect::<Vec<_>>())
        };
        assert!(is_drawn(lines(&[250, 250]), Value::Null));
        assert!(!is_drawn(lines(&[250, 251]), Value::Null));
        let wrong = json!({"do": "show", "marks": marks(21), "n": 1}).to_string();
        let why = what_is_wrong(1, &wrong);
        for limit in [
            "20 marks",
            "60 on a board",
            "120 letters",
            "900 letters",
            "18 lines",
            "600 letters",
            "12 lines",
            "440 by 280",
        ] {
            assert!(why.contains(limit), "{limit}: {why}");
        }
        // Whoever only learns them from a refusal has lost a round.
        let offer = list(true, true, false).to_string();
        for limit in [
            "At most 20",
            "At most 60",
            "80 letters",
            "120 letters",
            "900 letters in 18 lines",
            "600 letters in 12 lines",
        ] {
            assert!(offer.contains(limit), "{limit}");
        }
    }

    /// The names in a drawing have both, and an AI that has just drawn one writes them here, too.
    #[test]
    fn words_in_a_sketch_may_come_with_a_size_that_is_not_needed() {
        let sized =
            json!({"kind": "words", "x": 5, "y": 6, "text": "Here", "size": 12, "width": 90});
        let plain = json!({"kind": "words", "x": 5, "y": 6, "text": "Here"});
        let on_board = |mark: &Value| shows(Value::Null, json!({"marks": [mark]}));
        assert!(on_board(&sized).is_some());
        assert_eq!(on_board(&sized), on_board(&plain));
        let on_screen = |mark: &Value| shows(json!([mark]), Value::Null);
        assert_eq!(on_screen(&sized), on_screen(&plain));
        // A box has its own places, and nobody knows what is meant.
        let frame = json!({"kind": "box", "x": 1, "y": 1, "to_x": 9, "to_y": 9, "width": 90});
        assert_eq!(on_board(&frame), None);
    }

    #[test]
    fn a_coding_agent_gets_only_the_steps_that_work_the_apps() {
        let list = list_of_actions(true);
        let mut offered = list["items"]["anyOf"].as_array().unwrap().iter();
        for (json, step) in all() {
            let mut json: Value = serde_json::from_str(json).unwrap();
            json.as_object_mut().unwrap().shift_remove("n");
            if !matches!(step, Step::Do(_) | Step::ReadOn(_) | Step::Slides(_)) {
                assert_eq!(read_step(&json), None, "{json}");
                continue;
            }
            assert_eq!(read_step(&json), Some(step));
            if json["do"] == "click_at" || json["do"] == "drag_at" {
                continue;
            }
            let offer = offered.next().unwrap();
            assert_eq!(offer["properties"]["do"]["enum"][0], json["do"]);
            assert!(offer["properties"].get("n").is_none(), "{offer}");
            assert!(!offer["required"].as_array().unwrap().contains(&json!("n")));
        }
        assert_eq!(offered.next(), None);
        // The pictures of the person are for them alone, and openctrl would refuse it.
        assert!(!list.to_string().contains("\"newest\""));
        for wrong in [
            json!({"do": "press"}),
            json!({"do": "draw", "control": 7, "lines": "a house"}),
            json!({"do": "press", "control": 7, "force": true}),
            json!("press"),
        ] {
            assert_eq!(read_action(&wrong), None, "{wrong}");
        }
    }

    fn watch(appears: Option<&str>, gone: Option<&str>, seconds: u64) -> Step {
        let words = |it: Option<&str>| it.map(str::to_owned);
        let until = Until {
            appears: words(appears),
            gone: words(gone),
            news: false,
        };
        Step::Watch(until, Duration::from_secs(seconds))
    }

    fn for_news() -> Step {
        let until = Until {
            news: true,
            ..Until::default()
        };
        Step::Watch(until, Duration::from_secs(60))
    }

    #[test]
    fn a_long_wait_can_end_in_four_ways() {
        for (json, expected) in [
            (
                r#"{"n":1,"do":"watch","minutes":0.5}"#,
                watch(None, None, 30),
            ),
            (
                r#"{"n":1,"do":"watch","appears":" Done ","gone":"","minutes":2}"#,
                watch(Some("Done"), None, 120),
            ),
            (
                r#"{"n":1,"do":"watch","appears":"Failed","gone":"Exporting","minutes":2}"#,
                watch(Some("Failed"), Some("Exporting"), 120),
            ),
            (
                r#"{"n":1,"do":"watch","appears":null,"gone":"Stop","minutes":1}"#,
                watch(None, Some("Stop"), 60),
            ),
            (
                r#"{"n":1,"do":"watch","news":true,"minutes":1}"#,
                for_news(),
            ),
            (
                r#"{"n":1,"do":"watch","news":false,"appears":"Done","minutes":1}"#,
                watch(Some("Done"), None, 60),
            ),
        ] {
            assert_eq!(read(1, json), Some(expected), "{json}");
        }
    }

    /// The examples of what an AI is offered now.
    fn offered(sees: bool, hears: bool, presents: bool) -> Vec<(&'static str, Step)> {
        let needs_picture = |step: &Step| {
            matches!(
                step,
                Step::Look
                    | Step::Keep
                    | Step::Project(Work::Picture { .. })
                    | Step::Do(Action::ClickAt { .. } | Action::DragAt { .. })
            )
        };
        let mut all: Vec<_> = all().into_iter().collect();
        all.retain(|(_, step)| sees || !needs_picture(step));
        all.retain(|(_, step)| hears || !matches!(step, Step::Listen(_)));
        all.retain(|(_, step)| presents || !matches!(step, Step::Slides(_)));
        all
    }

    /// Of every letter of it. Not the one of Rust, which may become another with a new version.
    fn fingerprint(list: &Value) -> u64 {
        let mix = |hash: u64, byte: u8| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
        list.to_string().bytes().fold(0xcbf2_9ce4_8422_2325, mix)
    }

    /// Whoever cannot write presentations gets the very same letters as before there were any, by voice and over MCP. Whoever
    /// changes another step on purpose takes the numbers that this prints.
    #[test]
    fn without_a_presenter_the_lists_are_the_same_as_before() {
        for (sees, hears, numbered, at_once) in [
            (false, false, 0xf608_855e_dd1e_11b1, 0x063b_f0f8_236f_7d4b),
            (false, true, 0x8b25_d1c4_a0f1_d52c, 0xadf7_af8f_4755_d470),
            (true, false, 0xf13b_70f6_8ea5_89b3, 0xb90f_3209_25cb_ff59),
            (true, true, 0x1504_c9fe_bc83_a870, 0xe60c_5dff_b8ed_0358),
        ] {
            let now = [
                fingerprint(&list(sees, hears, false)),
                fingerprint(&list_at_once(sees, hears, false)),
            ];
            assert!(now == [numbered, at_once], "{sees} {hears}: {now:#x?}");
        }
        let now = fingerprint(&list_of_actions(false));
        assert!(now == 0x7b1d_35b5_9bd9_d5e1, "{now:#x}");
    }

    /// And the three steps are all that comes with one.
    #[test]
    fn with_a_presenter_there_are_three_steps_more() {
        for (with, without) in [
            (list(true, true, true), list(true, true, false)),
            (
                list_at_once(false, true, true),
                list_at_once(false, true, false),
            ),
            (list_of_actions(true), list_of_actions(false)),
        ] {
            let steps = |list: &Value| list["items"]["anyOf"].as_array().unwrap().clone();
            let is_new = |it: &Value| {
                slides::STEPS
                    .iter()
                    .any(|name| it["properties"]["do"]["enum"][0] == *name)
            };
            let (new, old): (Vec<_>, Vec<_>) = steps(&with).into_iter().partition(is_new);
            assert_eq!((new.len(), old), (3, steps(&without)));
            assert!(!without.to_string().contains("slide"));
        }
    }

    #[test]
    fn what_the_ai_is_offered_is_what_openctrl_understands() {
        for (sees, hears, presents) in [
            (false, false, false),
            (false, true, false),
            (true, false, false),
            (false, false, true),
        ] {
            assert_eq!(
                list(sees, hears, presents)["items"]["anyOf"]
                    .as_array()
                    .unwrap()
                    .len(),
                offered(sees, hears, presents).len()
            );
        }
        let list = list(true, true, true);
        let all = list["items"]["anyOf"].as_array().unwrap();
        assert_eq!(all.len(), offered(true, true, true).len());
        for (offer, (json, _)) in all.iter().zip(offered(true, true, true)) {
            let step: Value = serde_json::from_str(json).unwrap();
            assert_eq!(offer["properties"]["do"]["enum"][0], step["do"]);
            assert_eq!(offer["additionalProperties"], false);
            let mut used: Vec<&String> = step.as_object().unwrap().keys().collect();
            used.rotate_left(1);
            // An example may leave out what is not needed.
            let needed = offer["required"].as_array().unwrap();
            let is_there = |part: &&String| used.contains(part) || needed.contains(&json!(part));
            let known = offer["properties"].as_object().unwrap().keys();
            let known: Vec<&String> = known.filter(is_there).collect();
            assert_eq!(known, used, "the number comes last: {json}");
        }
    }

    #[test]
    fn every_place_and_every_dial_that_is_offered_can_be_chosen() {
        for (word, position) in POSITIONS {
            let step = json!({"do": "arrange", "window": 3, "position": word});
            let expected = Action::Arrange(WindowId(3), position);
            assert_eq!(read_action(&step), Some(expected));
        }
        for (word, how) in CLICKS {
            let step = json!({"do": "click_at", "x": 1, "y": 2, "how": word});
            let expected = Action::ClickAt {
                x: 1.0,
                y: 2.0,
                how,
            };
            assert_eq!(read_action(&step), Some(expected));
        }
        for (word, dial) in DIALS {
            let step = json!({"do": "adjust", "what": word});
            assert_eq!(read_action(&step), Some(Action::Adjust(dial)));
        }
        for folder in Folder::ALL {
            let step = json!({"do": "open_folder", "folder": folder.word()});
            assert_eq!(read_action(&step), Some(Action::OpenFolder(folder)));
        }
        let elsewhere = json!({"do": "open_folder", "folder": "/etc"});
        assert_eq!(read_action(&elsewhere), None);
        let level = |what: &str, percent: Value| {
            read_action(&json!({"do": "adjust", "what": what, "percent": percent}))
        };
        let volume = |percent| Some(Action::Adjust(Dial::Volume(percent)));
        assert_eq!(level("volume", json!(0)), volume(0));
        assert_eq!(level("volume", json!(100)), volume(100));
        assert_eq!(level("volume", json!(12.6)), volume(13));
        let bright = Some(Action::Adjust(Dial::Brightness(40)));
        assert_eq!(level("brightness", json!(40)), bright);
        for wrong in [json!(101), json!(-1), json!("40"), Value::Null] {
            assert_eq!(level("volume", wrong.clone()), None, "{wrong}");
        }
        // Whoever says this means something else than one step.
        assert_eq!(level("louder", json!(40)), None);
        let unknown = json!({"do": "adjust", "what": "the bank account"});
        assert_eq!(read_action(&unknown), None);
    }

    #[test]
    fn one_more_row_is_a_press_that_says_so() {
        let press = |also: Value| read_action(&json!({"do": "press", "control": 7, "also": also}));
        assert_eq!(press(json!(true)), Some(Action::Also(ControlId(7))));
        for no in [json!(false), Value::Null] {
            let expected = Some(Action::Press(ControlId(7)));
            assert_eq!(
                read(
                    1,
                    &json!({"n": 1, "do": "press", "control": 7, "also": no}).to_string()
                ),
                expected.map(Step::Do)
            );
        }
        // Whoever does not get this wrong would lose what is selected.
        assert_eq!(press(json!("yes")), None);
        assert_eq!(
            read_action(&json!({"do": "double_click", "control": 7, "also": true})),
            None
        );
    }

    #[test]
    fn a_step_with_a_missing_part_is_not_a_step() {
        let list = list(true, true, false);
        let all = list["items"]["anyOf"].as_array().unwrap();
        for (offer, (json, _)) in all.iter().zip(offered(true, true, false)) {
            let step: Value = serde_json::from_str(json).unwrap();
            let name = step["do"].as_str().unwrap();
            for part in step.as_object().unwrap().keys() {
                if part == "n" && FINE_TWICE.contains(&name) {
                    continue;
                }
                let mut less = step.clone();
                less.as_object_mut().unwrap().remove(part);
                let needed = offer["required"]
                    .as_array()
                    .unwrap()
                    .contains(&Value::from(part.as_str()));
                assert_eq!(
                    read(1, &less.to_string()).is_none(),
                    needed,
                    "without {part}: {less}"
                );
            }
        }
    }

    #[test]
    fn what_works_with_files_can_leave_out_a_part() {
        for (json, work) in [
            (r#"{"n":1,"do":"list_files"}"#, Work::List(None)),
            (
                r#"{"n":1,"do":"read_file","project":"snake","file":"a.js"}"#,
                Work::Read(named("a.js"), 1),
            ),
            (
                r#"{"n":1,"do":"open_project","project":"snake","file":null}"#,
                Work::Open("snake".into(), None),
            ),
        ] {
            assert_eq!(read(1, json), Some(Step::Project(work)), "{json}");
        }
    }

    #[test]
    fn an_answer_can_name_what_it_is_about() {
        let reply = r#"{"n":1,"do":"say","text":"Here.","control":7}"#;
        let step = Step::Point(ControlId(7), "Here.".into());
        assert_eq!(read(1, reply), Some(step));
    }

    #[test]
    fn what_can_be_left_out_can_also_be_empty() {
        let whole_window = r#"{"n":1,"do":"scroll","control":null,"direction":"up","pages":1}"#;
        let expected = Step::Do(Action::Scroll {
            control: None,
            direction: Direction::Up,
            pages: 1.0,
        });
        assert_eq!(read(1, whole_window), Some(expected));
        assert_eq!(
            read(1, r#"{"n":1,"do":"ask","question":"What next?"}"#),
            Some(Step::Ask("What next?".into(), vec![]))
        );
        assert_eq!(
            read(
                1,
                r#"{"n":1,"do":"ask","question":"What next?","choices":[]}"#
            ),
            Some(Step::Ask("What next?".into(), vec![]))
        );
    }

    /// More than 50 pages at once is refused, and "to the end" is what an AI means with 100.
    #[test]
    fn whoever_scrolls_to_the_end_gets_as_far_as_one_step_goes() {
        for (pages, expected) in [(3.0, 3.0), (50.0, 50.0), (51.0, 50.0), (100.0, 50.0)] {
            let reply = format!(r#"{{"n":1,"do":"scroll","direction":"down","pages":{pages}}}"#);
            let Some(Step::Do(Action::Scroll { pages, .. })) = read(1, &reply) else {
                panic!("{reply}")
            };
            assert_eq!(pages, expected);
        }
        assert!(list(false, true, false).to_string().contains("At most 50"));
    }

    #[test]
    fn nothing_is_ever_half_understood() {
        for wrong in [
            // Not known.
            r#"{"n":1,"do":"press_twice","control":7}"#,
            r#"{"n":1,"do":"Press","control":7}"#,
            r#"{"n":1,"do":"","control":7}"#,
            r#"{"n":1}"#,
            // Something openctrl would have to ignore.
            r#"{"n":1,"do":"press","control":7,"unless":"it says Delete"}"#,
            r#"{"n":1,"do":"look","control":7}"#,
            // Said twice.
            r#"{"n":1,"do":"press","control":7,"control":8}"#,
            r#"{"n":1,"do":"press","do":"hover","control":7}"#,
            // Not the kind of thing that belongs there.
            r#"{"n":1,"do":"press","control":"7"}"#,
            r#"{"n":1,"do":"press","control":7.5}"#,
            r#"{"n":1,"do":"press","control":-7}"#,
            r#"{"n":1,"do":"press","control":4294967296}"#,
            r#"{"n":1,"do":"press","control":null}"#,
            r#"{"n":1,"do":"type","control":7,"text":["a"]}"#,
            r#"{"n":1,"do":"scroll","direction":"sideways","pages":1}"#,
            r#"{"n":1,"do":"scroll","direction":"down","pages":0}"#,
            r#"{"n":1,"do":"scroll","direction":"down","pages":-1}"#,
            r#"{"n":1,"do":"scroll","direction":"down","pages":1e9}"#,
            r#"{"n":1,"do":"click_at","x":1e300,"y":1}"#,
            r#"{"n":1,"do":"wait_for","text":"Sent","seconds":0}"#,
            r#"{"n":1,"do":"wait_for","text":"Sent","seconds":3600}"#,
            r#"{"n":1,"do":"read_on","about":7}"#,
            r#"{"n":1,"do":"read_on","control":7}"#,
            r#"{"n":1,"do":"listen","minutes":10.1}"#,
            r#"{"n":1,"do":"listen","minutes":0}"#,
            r#"{"n":1,"do":"listen"}"#,
            r#"{"n":1,"do":"listen","control":7,"minutes":1}"#,
            r#"{"n":1,"do":"watch","minutes":0}"#,
            r#"{"n":1,"do":"watch","minutes":31}"#,
            r#"{"n":1,"do":"watch"}"#,
            r#"{"n":1,"do":"watch","gone":7,"minutes":1}"#,
            r#"{"n":1,"do":"watch","control":7,"minutes":1}"#,
            r#"{"n":1,"do":"key","control":7,"keys":"command+q"}"#,
            r#"{"n":1,"do":"menu","path":["File",3]}"#,
            r#"{"n":1,"do":"read_file","project":"a","file":"b","line":0}"#,
            r#"{"n":1,"do":"read_file","project":"a","file":"b","line":"1"}"#,
            r#"{"n":1,"do":"write_file","project":"a","file":"b","text":"","run":true}"#,
            // Empty.
            r#"{"n":1,"do":"write_file","project":" ","file":"b","text":"c"}"#,
            r#"{"n":1,"do":"write_file","project":"a","file":"","text":"c"}"#,
            r#"{"n":1,"do":"change_file","project":"a","file":"b","old":" ","text":"c"}"#,
            r#"{"n":1,"do":"open_project","project":"a","file":""}"#,
            r#"{"n":1,"do":"replace_text","control":7,"old":" ","text":"a"}"#,
            r#"{"n":1,"do":"select_text","control":7,"text":""}"#,
            r#"{"n":1,"do":"open_app","app":" "}"#,
            r#"{"n":1,"do":"menu","path":[]}"#,
            r#"{"n":1,"do":"menu","path":["File",""]}"#,
            r#"{"n":1,"do":"wait_for","text":"","seconds":1}"#,
            r#"{"n":1,"do":"type","control":7,"text":""}"#,
            r#"{"n":1,"do":"ask","question":""}"#,
            r#"{"n":1,"do":"say","text":""}"#,
            // Not one whole object.
            "",
            "null",
            "[]",
            r#"{"n":1,"do":"look"} "#.trim_end_matches("} "),
            r#"{"n":1,"do":"look"}{"n":1,"do":"look"}"#,
        ] {
            assert_eq!(read(1, wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_drawing_can_have_words_on_it_and_be_filled() {
        let square = "M 10 10 H 90 V 60 H 10 Z";
        let draw = |parts: Value| {
            let mut step = json!({"do": "draw", "control": 7});
            step.as_object_mut()
                .unwrap()
                .extend(parts.as_object().unwrap().clone());
            match read_action(&step) {
                Some(Action::Draw(ControlId(7), drawing)) => Some(drawing),
                None => None,
                other => panic!("{other:?}"),
            }
        };
        let lines = Drawing::read(square);
        let label = |size, width| Words {
            text: "Web shop".into(),
            middle: (50.0, 35.0),
            size,
            width,
        };
        let drawn = |pen, words: &[Words]| Drawing::with(lines.clone(), pen, words);
        assert_eq!(draw(json!({"lines": square})), lines);
        assert_eq!(
            draw(json!({"lines": square, "fill": 8})),
            drawn(Some(8.0), &[])
        );
        assert_ne!(draw(json!({"lines": square, "fill": 8})), lines);
        let words = json!([{"text": "Web shop", "x": 50, "y": 35, "size": 14, "width": 70}]);
        assert_eq!(
            draw(json!({"lines": square, "words": words})),
            drawn(None, &[label(14.0, Some(70.0))])
        );
        // Without a size it is one that can be read, and words alone are a drawing as well.
        let alone = draw(json!({"words": [{"text": "Web shop", "x": 50, "y": 35}]}));
        assert_eq!(alone, Drawing::with(None, None, &[label(18.0, None)]));
        assert!(alone.is_some());
        for wrong in [
            json!({}),
            json!({"words": []}),
            json!({"fill": 8}),
            json!({"lines": "M 10 10 H 90", "fill": 8}),
            json!({"lines": square, "fill": "8"}),
            json!({"lines": square, "words": "Web shop"}),
            json!({"lines": square, "words": ["Web shop"]}),
            json!({"lines": square, "words": [{"text": "Web shop", "x": 50}]}),
            json!({"lines": square, "words": [{"text": "Web shop", "x": 50, "y": 35, "color": "red"}]}),
            json!({"lines": square, "words": [{"text": "தரவு", "x": 50, "y": 35}]}),
            // It would stand there like this.
            json!({"lines": square, "words": [{"text": "HIDDEN_CARD_1_KQXTBM", "x": 50, "y": 35}]}),
        ] {
            assert_eq!(draw(wrong.clone()), None, "{wrong}");
        }
        let told = what_is_wrong(
            1,
            r#"{"n":1,"do":"draw","control":7,"words":[{"text":"数","x":1,"y":1}]}"#,
        );
        assert!(told.contains("text tool of the app"), "{told}");
    }

    /// A whole program is lost with its step, and to write the same file twice does no harm.
    #[test]
    fn what_can_come_twice_needs_no_number() {
        for fine in [
            r#"{"do":"write_file","project":"a","file":"b.js","text":"c"}"#,
            r#"{"do":"read_file","project":"a","file":"b.js"}"#,
            r#"{"do":"list_files"}"#,
            r#"{"do":"open_project","project":"a"}"#,
        ] {
            let numbered = fine.replacen('{', r#"{"n":2,"#, 1);
            let step = read(2, &numbered);
            assert!(step.is_some(), "{numbered}");
            assert_eq!(read(2, fine), step, "{fine}");
            let wrong = fine.replacen('{', r#"{"n":3,"#, 1);
            assert_eq!(read(2, &wrong), None, "{wrong}");
            assert!(what_is_wrong(2, &wrong).contains(r#""n" has to be 2"#));
        }
        for once in [
            r#"{"do":"press","control":7}"#,
            r#"{"do":"type","control":7,"text":"a"}"#,
            r#"{"do":"change_file","project":"a","file":"b.js","old":"c","text":"cc"}"#,
        ] {
            let numbered = once.replacen('{', r#"{"n":2,"#, 1);
            assert!(read(2, &numbered).is_some(), "{numbered}");
            assert_eq!(read(2, once), None, "{once}");
        }
        // What is really wrong with it, and not the number that it does not need.
        let told = what_is_wrong(2, r#"{"do":"write_file","project":"a","text":"c"}"#);
        assert!(told.contains(r#""write_file" needs "file""#), "{told}");
    }

    #[test]
    fn the_ai_hears_what_is_wrong_with_a_step() {
        for (step, why) in [
            (r#"{"n":2,"do":"fly","to":"Rome"}"#, r#"no step "fly""#),
            (r#"{"n":2,"control":7}"#, r#"no step """#),
            (r#"{"n":3,"do":"look"}"#, r#""n" has to be 2"#),
            (r#"{"do":"look"}"#, r#""n" has to be 2"#),
            (r#"{"n":2,"do":"press"}"#, r#""press" needs "control""#),
            (
                r#"{"n":2,"do":"press","control":null}"#,
                r#""press" needs "control""#,
            ),
            (
                r#"{"n":2,"do":"press","control":7,"unless":"it says Delete"}"#,
                r#""press" has no "unless""#,
            ),
            (r#"{"n":2,"do":"press","control":"7"}"#, "right kind"),
            (
                r#"{"n":2,"do":"open_url","address":"the news"}"#,
                "whole web address",
            ),
            (
                r#"{"n":2,"do":"key","control":7,"keys":"command+q"}"#,
                "`main` is Command",
            ),
            (
                r#"{"n":2,"do":"draw","control":7,"lines":"a house"}"#,
                "SVG",
            ),
            (r#"{"n":2,"do":"press","control":7,"control":8}"#, "twice"),
            (r#"{"n":2,"do":"say","text":"He said "no""}"#, "valid JSON"),
        ] {
            assert_eq!(read(2, step), None, "{step}");
            let told = what_is_wrong(2, step);
            assert!(told.contains("Step 2"), "{told}");
            assert!(told.contains(why), "{why} is missing: {told}");
            assert!(told.ends_with(step), "{told}");
        }
        let long = format!(r#"{{"n":1,"do":"fly","to":"{}"}}"#, "é".repeat(5000));
        assert!(what_is_wrong(1, &long).chars().count() < 700);
    }

    /// Otherwise it is told to leave out what it may not leave out.
    #[test]
    fn a_part_that_can_be_left_out_is_not_called_missing() {
        let step = r#"{"n":1,"do":"scroll","direction":"sideways","pages":1}"#;
        assert!(what_is_wrong(1, step).contains("right kind"));
    }

    #[test]
    fn an_address_that_openctrl_refuses_is_not_a_step() {
        let hides_its_host = ["https://bank.example", "evil.example"].join("@");
        for wrong in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            &hides_its_host,
            "not an address",
            "",
        ] {
            let json = serde_json::json!({"n": 1, "do": "open_url", "address": wrong});
            assert_eq!(read(1, &json.to_string()), None, "{wrong}");
        }
    }

    #[test]
    fn a_step_counts_only_in_its_own_place() {
        let third = r#"{"n":3,"do":"look"}"#;
        assert_eq!(read(3, third), Some(Step::Look));
        assert_eq!(read(2, third), None);
        assert_eq!(read(4, third), None);
    }

    /// An AI sometimes writes the marks of its call into the text, or a name for what it wanted to fill in later.
    #[test]
    fn nobody_reads_or_hears_what_was_meant_for_a_program() {
        for step in [
            r#"{"n":1,"do":"done","text":"_placeholder"}"#,
            r#"{"n":1,"do":"say","text":"It is ten.</parameter>\n</invoke>"}"#,
            r#"{"n":1,"do":"ask","question":"<parameter name=\"n\">1</parameter>"}"#,
        ] {
            assert_eq!(read(1, step), None, "{step}");
            let why = what_is_wrong(1, step);
            assert!(why.contains("only what the person is to read"), "{why}");
        }
        // What is typed can be about such marks.
        let typed = r#"{"n":1,"do":"type","control":7,"text":"</invoke>"}"#;
        assert!(read(1, typed).is_some());
    }
}
