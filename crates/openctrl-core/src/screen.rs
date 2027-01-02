//! What openctrl knows about the screen, and how it reaches the system. The same on all systems.

use crate::action::{Action, Direction};
use crate::hands::PersonDid;
use crate::safety::Approved;
use std::any::Any;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::{Duration, Instant};

/// An app that is running.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Running {
    pub name: String,
    /// What the system calls it, such as `com.example.mail`. Unlike the name, no other app can simply choose the same one.
    pub id: String,
    pub pid: u32,
}

/// It also shows what lies on the desktop, so without it there is none.
pub const FILE_MANAGERS: [&str; 2] = ["com.apple.finder", "explorer.exe"];

/// A text as a person sees it, on one line. Some apps have signs in their name that nobody sees, and an AI reads what is
/// hidden like that.
pub fn visible(text: &str) -> String {
    let seen = text.chars().filter(|c| !is_invisible(*c));
    let text: String = seen.map(|c| if c.is_control() { ' ' } else { c }).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One line of a text as it is, with every space, but without the signs that nobody sees.
pub(crate) fn shown_as_it_is(line: &str) -> String {
    let seen = line.chars().filter(|c| !is_invisible(*c));
    seen.map(|c| if c.is_control() && c != '\t' { ' ' } else { c })
        .collect()
}

/// The last line of a text that was read, if the rest can be read after scrolling.
pub const GOES_ON: &str = "\u{2026}";
/// The same if only the beginning can be read, however far somebody scrolls.
pub const ONLY_THE_BEGINNING: &str = "\u{2026}\u{2026}";

/// A text that was read, and one of these two signs if something is missing.
pub fn without_sign(read: &str) -> (&str, Option<&'static str>) {
    let (text, last) = read.trim_end().rsplit_once('\n').unwrap_or(("", read));
    let sign = [GOES_ON, ONLY_THE_BEGINNING]
        .into_iter()
        .find(|sign| last.trim() == *sign);
    (if sign.is_some() { text } else { read }, sign)
}

/// Not longer than this. What was left out can be the rest of a number, and then the part before it goes, too: private data is
/// hidden after this, and nobody recognizes half a card number.
pub fn shortened(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        None => text.into(),
        Some(_) => format!("{}\u{2026}", before(text, most.saturating_sub(1))),
    }
}

/// The first letters of a text: so many, or fewer if there would be half a number at the end.
pub fn before(text: &str, most: usize) -> &str {
    /// No number has more, also not with its dashes. An address of a page can.
    const LONGEST_NUMBER: usize = 40;
    let Some((end, _)) = text.char_indices().nth(most) else {
        return text;
    };
    let last = |text: &str| {
        text.split_whitespace()
            .next_back()
            .unwrap_or_default()
            .to_owned()
    };
    let without = |text: &str, word: &str| text.trim_end().len() - word.len();
    let has_digit = |word: &str| word.chars().any(char::is_numeric);
    // The word at the cut, or the next one. "4111 - 1111" goes on behind the dash.
    let next = text[end..].find(char::is_alphanumeric);
    let next = next.map_or(text.len(), |it| end + it);
    let next_end = text[next..].find(char::is_whitespace);
    let next_end = next_end.map_or(text.len(), |it| next + it);
    let mut start = &text[..next_end];
    let mut word = last(start);
    if !has_digit(&word) || word.len() > LONGEST_NUMBER {
        return text[..end].trim_end();
    }
    let mut lines = 0;
    while !word.is_empty() && (has_digit(&word) || !word.chars().any(char::is_alphabetic)) {
        start = &start[..without(start, &word)];
        // A number can go on in the next line, but not in a third one and not in the next cell of a table.
        let gap = &start[start.trim_end().len()..];
        lines += gap.matches('\n').count();
        word = last(start);
        if word == "|" || gap.contains('\t') || lines > 1 {
            break;
        }
    }
    start.trim_end()
}

/// Not the two joiners, because some languages are written with them.
fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{fff9}'..='\u{fffb}'
        | '\u{e0000}'..='\u{e0fff}')
}

/// In points, from the top left of the first display.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Place {
    pub fn has(&self, x: f32, y: f32) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub id: WindowId,
    pub app: Running,
    pub title: String,
    /// A dialog, a sheet or an alert, also one that belongs to another process.
    pub dialog: bool,
    /// Put away by the person or by openctrl. Its place is the one that it comes back to, or nothing.
    pub minimized: bool,
    pub place: Place,
    /// Where its display is, seen from the one with the window in front. Nothing if it is the same one.
    pub away: Option<Direction>,
    /// Of the page, in a browser. Nothing if this is no browser. An error if it is one and the address cannot be read: then the
    /// window is treated as hidden.
    pub address: Option<Result<String, Unreadable>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

/// Short, and valid only for the look it came with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ControlId(pub u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Role {
    Button,
    Link,
    MenuItem,
    CheckBox,
    RadioButton,
    Switch,
    Tab,
    PopUpButton,
    Slider,
    TextField,
    TextArea,
    PasswordField,
    List,
    Table,
    Row,
    Cell,
    Heading,
    Text,
    Image,
    Dialog,
    Group,
    #[default]
    Other,
}

impl Role {
    /// Whether a click selects it in its list. Anything else does something instead.
    pub fn can_be_selected(self) -> bool {
        use Role::*;
        matches!(self, Row | Cell | Image | Group | Text | TextField | Other)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Control {
    pub id: ControlId,
    pub role: Role,
    pub name: String,
    /// What is in it or how it is set. Never for a password field.
    pub value: Option<String>,
    /// Only for what can be filled in or chosen from: what else the app says about it, such as "MM/DD/YYYY".
    pub hint: Option<String>,
    pub enabled: bool,
    pub focused: bool,
    /// Only for a cell of a sheet. Everything else that is selected says so in its value.
    pub selected: bool,
    pub place: Place,
    /// The text of the row it belongs to, in a list, a table or a repeated group.
    pub row: Option<String>,
    /// Only if something else has the same name in the same row: the heading above it. Nothing if that does not tell them apart.
    pub under: Option<String>,
    /// Only for a row: what stands in it below a heading that names something private, such as "Password".
    pub below: Vec<Below>,
    /// A web page calls this link an advertisement.
    pub is_ad: bool,
    /// Only for a text with several lines, and only if that is certain: some systems add a line break that is none.
    pub ends_with_empty_line: bool,
    /// Stands directly in a list, so a click chooses it. Some apps call such an entry only a text or a picture.
    pub in_list: bool,
    /// Stands in an open menu or list that can hang out over the edge of its window.
    pub in_menu: bool,
    /// Only for a large area in which nothing can be read or pressed: the part of it that nothing covers. One can draw there.
    pub free: Option<Place>,
    /// Only for a web page, and for a list in an app that is none: where it goes on out of view.
    pub beyond: Beyond,
    /// The window itself, a web page, a dialog or a bar, and not something in it. A click would land on whatever lies in its middle.
    pub frame: bool,
}

/// A cell of a table and the heading of its column.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Below {
    pub heading: String,
    /// The other headings, with " | " between them. "PIN" beside "City" is a postal code.
    pub beside: String,
    pub text: String,
}

/// Where there is more of something than the window shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Beyond {
    pub above: bool,
    pub below: bool,
}

impl Beyond {
    pub fn is_any(self) -> bool {
        self.above || self.below
    }
}

/// Something in a menu that is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuItem {
    /// The names from the menu bar down, with its own at the end.
    pub path: Vec<String>,
    /// Another menu opens beside it.
    pub is_menu: bool,
    pub control: Control,
}

/// The front window at one moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    /// Higher for every later look.
    pub number: u64,
    pub front: Running,
    pub window: Option<Window>,
    pub others: Vec<Window>,
    /// The processes of the browsers that did not say in time which windows they have, or which pages are in them.
    pub silent_browsers: Vec<u32>,
    /// The most useful ones first: menus and dialogs, then what can be used, then text.
    pub controls: Vec<Control>,
    /// There were more controls than fit.
    pub cut: bool,
    /// What the open menu of the menu bar shows, on a Mac. Only for the person: an AI has the menu step, and some menus list pages
    /// and files that are nobody else's business.
    pub menu: Vec<MenuItem>,
    pub selection: Option<String>,
    /// The letter before the caret, or before what is selected, in the field with the focus. Empty at the beginning of the text,
    /// and nothing if nobody can tell. An AI hears only that it is the beginning.
    pub before_caret: Option<String>,
    pub picture: Option<Picture>,
}

/// Not masked yet, so it stays on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub png: Arc<[u8]>,
    /// The part of the screen that it shows.
    pub place: Place,
}

impl Picture {
    /// How many pixels the longer side of a picture of this part may have. An AI service makes a larger one smaller by itself, and
    /// then says where things are in a picture that nobody here has seen. So every click would miss.
    pub fn longest_side(width: f32, height: f32) -> usize {
        /// The smallest limits of the services that publish theirs. A picture costs as many tokens as it has squares.
        const LONGEST: f32 = 1568.0;
        const SQUARE: f32 = 28.0;
        const SQUARES: f32 = 1568.0;
        let (long, short) = (width.max(height), width.min(height));
        let fits = |side: f32| {
            let other = (side * short / long).ceil();
            (side / SQUARE).ceil() * (other / SQUARE).ceil() <= SQUARES
        };
        let mut side = LONGEST;
        while side > SQUARE && !fits(side) {
            side -= 1.0;
        }
        side as usize
    }
}

/// A word that was recognized in a picture. Some of its letters can be wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    /// On the screen, in points. The same way of counting as in the picture's own place.
    pub place: Place,
}

/// What an action would really reach, looked up in the system directly before it. Only this counts for the safety rules, never
/// what the AI said about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Target {
    pub app: Running,
    pub window: Option<Window>,
    /// Nothing at a point without a control, or if the action needs none.
    pub control: Option<Control>,
    /// Where a drag ends.
    pub drop: Option<Control>,
    /// What the app itself calls the thing at a point, if nothing there can be used. For a drag, at both ends.
    pub names_there: Vec<String>,
    /// All texts and button names of the dialog, form or message window around the control.
    pub around: Vec<String>,
    /// The names of the boxes and switches among them that are off.
    pub unticked: Vec<String>,
    /// The names of those that are on.
    pub ticked: Vec<String>,
    /// The names of the choices among them that are on, where only one of several can be.
    pub chosen: Vec<String>,
    /// The texts around were read to the end. Without that, nothing is sent without a question.
    pub complete: bool,
    /// The app itself says that the texts around belong to a dialog or a form. Otherwise it only looks like one.
    pub certain: bool,
    /// The fields among the texts around: what a message says, and who gets it.
    pub fields: Vec<Field>,
    /// Of the pages inside the page of the window, if the control is in one, such as the payment page in a shop.
    pub inner_pages: Vec<Result<String, Unreadable>>,
    /// For menu commands and keys: the names of the files, messages or rows that they apply to.
    pub selected: Vec<String>,
    /// For keys, typed text and commands of a menu: what is selected in the field that they go to, because they take its place. At
    /// most its beginning, never of a field for something secret, and nothing if nothing is selected or the app does not say so.
    pub selected_text: Option<String>,
    /// For keys: the menu item of the app with this shortcut, with the names of its menus before it.
    pub menu_item: Vec<String>,
    /// For Return and Space: the button that they press here.
    pub pressed_by_key: Option<Control>,
    /// Of the window or the page, such as `en`. Nothing if that is not certain.
    pub language: Option<String>,
    /// Whether opening the control would run something, if it is a file and the system says so. Nothing if nobody knows.
    pub runs: Option<bool>,
}

/// Never of a password field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub content: String,
}

/// Why an action or a look did not happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The control is not there any more, or no longer the same.
    Gone,
    /// More than one control fits.
    Several,
    /// No item in the menus of the app has this name. Which ones there are instead, for an AI that cannot see them.
    NotInMenu(String),
    /// Something else came to the front, so nothing was done. With its name.
    LostFocus(String),
    /// The person holds down a key or a button of the mouse, and an input would get mixed up with that. Nothing was done.
    Held,
    /// The person pressed Stop.
    Stopped,
    /// The person is speaking or said "wait", or nobody would notice Escape at this moment. It goes on later.
    Paused,
    /// Nobody is there who may say or see anything. Nothing was done.
    Locked,
    /// The app did not answer in time.
    NoAnswer,
    /// The app answers so slowly that nobody can tell whether the right thing is still there. Nothing was done.
    Slow,
    /// The system does not let openctrl do this. Which permission is missing.
    NotPermitted(String),
    /// The system keeps openctrl out of this one window. Other windows work. Why, for the person.
    OutOfReach(String),
    /// Something was sent, and it is not certain what came of it. Never try this again without asking.
    Unclear,
    Failed(String),
}

/// Begins the reason for a drag that was given up because the system itself moves the thing.
pub const NEEDS_POINTER: &str =
    "This can only be moved with the real pointer, and openctrl leaves that to the person.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settled {
    Quiet,
    /// The time was up before that.
    StillMoving,
}

/// Enough to notice that something else has come to the front. The numbers are those of the system, so they mean the same for every
/// desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InFront {
    pub pid: u32,
    pub window: u64,
}

/// What a desktop leaves to the next one. Only one of the same kind can do something with it.
pub type Left = Box<dyn Any + Send>;

/// The system, as the task loop sees it. All calls may block, so they never run on the UI thread.
pub trait Desktop {
    /// Reads the front window. `picture` asks for a picture that was taken at the same moment.
    fn look(&mut self, picture: bool) -> Result<Look, Trouble>;

    /// The same for whoever needs nothing but the front window. The others may be missing, because it takes time to ask every app.
    fn look_at_front(&mut self, picture: bool) -> Result<Look, Trouble> {
        self.look(picture)
    }

    /// The words in a picture, line by line, recognized on this computer. An error if nobody can say what is in it. That is
    /// something else than a picture without words.
    fn words(&mut self, _picture: &Picture) -> Result<Vec<Vec<Word>>, Trouble> {
        Err(Trouble::Failed("Nobody can read pictures here.".into()))
    }

    /// What this action would reach right now. Finds the control of the look again by role, name, place and row.
    fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble>;

    /// Does it. Checks again that the target is still the same and has the focus, and checks `signal` before every single input.
    /// Gives back the text for actions that read something, and the folder of a picture that was saved. After closing an app, any
    /// text says that the app asks something first and is still open. After replacing words, any text says that the caret is back
    /// where it was before.
    fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble>;

    /// Another number as soon as anything was copied, by any app. It says nothing about what was copied. Nothing if nobody can tell.
    fn copies(&mut self) -> Option<u64> {
        None
    }

    /// What has the keyboard now, without reading it. Nothing if nobody can tell.
    fn in_front(&mut self) -> Option<InFront> {
        None
    }

    /// What the hands of the person did last, as far as somebody watches them.
    fn person_did(&mut self) -> PersonDid {
        PersonDid::default()
    }

    /// When the person last clicked into what is in front now. Nothing if they did not, or if nobody can tell.
    fn person_clicked_here(&mut self) -> Option<Instant> {
        None
    }

    /// Which of these controls of the look nobody can see, because something else lies over them or because they lie on no display.
    /// Whatever gets no answer in a moment counts as seen.
    fn out_of_sight(&mut self, _look: &Look, _controls: &[ControlId]) -> Vec<ControlId> {
        Vec::new()
    }

    /// Everything that can be read now in a window of an earlier look, also if another one is in front. Touches nothing.
    fn texts_in(&mut self, _window: WindowId) -> Result<Vec<String>, Trouble> {
        Err(Trouble::Failed("This window cannot be read.".into()))
    }

    /// Waits until nothing moves any more, and never longer than `limit`.
    fn settle(&mut self, limit: Duration) -> Settled;

    /// Nobody may be at the computer any more, so its display may go dark and it may lock itself, until the next look or step.
    fn person_left(&mut self) {}

    /// What it takes to find the controls and the windows of its looks again. A coding agent names them by their numbers in its next
    /// call, and that one has another desktop. After this, only the next one knows them. Nothing if there is nothing to leave.
    fn leaves(&mut self) -> Option<Left> {
        None
    }

    /// From now on, the looks of the desktop before this one count here as well. Comes before the first look.
    fn goes_on_with(&mut self, _left: Left) {}
}

/// How the person stops or pauses everything from any thread. Clones belong together.
#[derive(Clone, Debug, Default)]
pub struct Signal {
    own: Arc<AtomicU8>,
    /// What is said there counts here, too.
    above: Option<Arc<Signal>>,
}

/// Each one is a bit, because there can be two reasons to pause at the same time.
const PAUSED: u8 = 1;
const KEYS_HIDDEN: u8 = 2;
const STOPPED: u8 = 4;

impl Signal {
    /// For one part of the work that can be ended alone. Whatever the person says counts for it as well, and what is said to it
    /// reaches nothing else.
    pub fn for_a_part(&self) -> Signal {
        Signal {
            own: Arc::default(),
            above: Some(Arc::new(self.clone())),
        }
    }

    fn state(&self) -> u8 {
        let above = self.above.as_ref().map_or(0, |above| above.state());
        self.own.load(Ordering::SeqCst) | above
    }

    /// Cannot be taken back. A new task gets a new signal.
    pub fn stop(&self) {
        self.own.fetch_or(STOPPED, Ordering::SeqCst);
    }

    pub fn pause(&self) {
        self.own.fetch_or(PAUSED, Ordering::SeqCst);
    }

    /// The person wants it, whatever the reason for the pause was.
    pub fn resume(&self) {
        self.own
            .fetch_and(!(PAUSED | KEYS_HIDDEN), Ordering::SeqCst);
    }

    /// The system tells nobody what is pressed any more, such as while a password is typed. Nobody could stop anything with Escape then,
    /// so openctrl pauses by itself.
    pub fn keys_are_hidden(&self) {
        self.own.fetch_or(KEYS_HIDDEN, Ordering::SeqCst);
    }

    /// This pause ends by itself. One that the person wanted stays.
    pub fn keys_are_back(&self) {
        self.own.fetch_and(!KEYS_HIDDEN, Ordering::SeqCst);
    }

    /// Whether it pauses, and hidden keys are the only reason.
    pub fn waits_for_keys(&self) -> bool {
        self.state() == KEYS_HIDDEN
    }

    /// Ask this before every single input.
    pub fn check(&self) -> Result<(), Trouble> {
        match self.state() {
            0 => Ok(()),
            state if state & STOPPED == 0 => Err(Trouble::Paused),
            _ => Err(Trouble::Stopped),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Private data is hidden after this, and nobody recognizes half a card number.
    #[test]
    fn a_text_is_never_cut_within_a_number() {
        for (text, most, expected) in [
            ("Save", 10, "Save"),
            ("Save this file now", 10, "Save this\u{2026}"),
            (
                "Pay with card 4111 1111 1111 1111",
                26,
                "Pay with card\u{2026}",
            ),
            (
                "Pay with card 4111-1111-1111-1111",
                26,
                "Pay with card\u{2026}",
            ),
            (
                "Pay with card 4111 1111 1111 1111 now",
                34,
                "Pay with card 4111 1111 1111 1111\u{2026}",
            ),
            (
                "Pay with card 4111 1111 1111 1111 now",
                33,
                "Pay with card\u{2026}",
            ),
            (
                "Pay with card 4111 1111 1111 1111 and close it",
                38,
                "Pay with card 4111 1111 1111 1111 and\u{2026}",
            ),
            ("Account DL-14 2011 0012345 of Sam", 20, "Account\u{2026}"),
            ("4111 1111 1111 1111", 12, "\u{2026}"),
            ("Card 4111 - 1111 - 1111 - 1111", 17, "Card\u{2026}"),
            // Nobody has to guess what a year was.
            ("Report 2026 for everybody", 16, "Report 2026 for\u{2026}"),
        ] {
            assert_eq!(shortened(text, most), expected, "{text} {most}");
            assert!(shortened(text, most).chars().count() <= most);
        }
        // An address is no number.
        let address = format!("example.com/{}", "a1".repeat(40));
        assert_eq!(
            shortened(&address, 20),
            format!("{}\u{2026}", &address[..19])
        );
        // A word that has no end is cut anywhere.
        assert_eq!(shortened("abcdefghij", 5), "abcd\u{2026}");
    }

    /// Nothing but numbers up to the cut: only the last one goes, and not the whole table.
    #[test]
    fn a_table_of_numbers_keeps_all_but_the_last_one() {
        for row in [
            "2026-12-30 | 100.5 | 101.2 | 99.8",
            "2026-12-30\t100.5\t101.2\t99.8",
            "2026-12-30 100.5 101.2 99.8",
        ] {
            let table = format!("Date and prices\n{}", [row; 900].join("\n"));
            // The same without a line break
            let row_only = table.replace('\n', "\t").replace(" | ", "\t");
            if row.contains('\t') {
                assert!(before(&row_only, 20_000).len() > 19_900);
            }
            for most in 20_000..20_040 {
                let cut = before(&table, most);
                assert!(cut.len() > 19_900, "{row}: {}", cut.len());
                let whole = table[cut.len()..].starts_with(char::is_whitespace);
                assert!(whole, "{}", &cut[cut.len() - 40..]);
            }
        }
        // A number can go on in the next line, and then all of it goes.
        for text in [
            "Paid\nwith card\n4111 1111\n1111 1111 and more",
            "1 | 2 | 4111 1111\n1111 1111 and more",
        ] {
            let start = text.find("4111").unwrap();
            for most in start + 1..start + 19 {
                let cut = before(text, most);
                assert!(!cut.contains("4111"), "{most}: {cut}");
                assert!(cut.len() + 3 >= start, "{most}: {cut}");
            }
        }
    }

    /// The numbers are those that the service itself gives for these shapes.
    #[test]
    fn a_picture_is_never_so_large_that_a_service_makes_it_smaller() {
        for (width, height, longest) in [(1920.0, 1080.0, 1456), (1075.0, 1520.0, 1307)] {
            let side = Picture::longest_side(width, height);
            assert!(
                (longest - 2..=longest).contains(&side),
                "{width} {height}: {side}"
            );
        }
        // Long and narrow. Here the side alone decides.
        assert_eq!(Picture::longest_side(4000.0, 400.0), 1568);
        assert!(Picture::longest_side(0.0, 0.0) > 0);
    }

    #[test]
    fn stop_is_final() {
        let signal = Signal::default();
        let button = signal.clone();
        assert_eq!(signal.check(), Ok(()));
        button.pause();
        assert_eq!(signal.check(), Err(Trouble::Paused));
        button.resume();
        assert_eq!(signal.check(), Ok(()));
        button.stop();
        button.resume();
        button.pause();
        button.keys_are_hidden();
        button.keys_are_back();
        assert_eq!(signal.check(), Err(Trouble::Stopped));
    }

    /// Two are asked at the same moment, and only one of them is still needed.
    #[test]
    fn a_part_ends_alone_and_hears_the_person_all_the_same() {
        let signal = Signal::default();
        let (one, other) = (signal.for_a_part(), signal.for_a_part());
        one.stop();
        assert_eq!(one.check(), Err(Trouble::Stopped));
        assert_eq!((other.check(), signal.check()), (Ok(()), Ok(())));
        signal.pause();
        assert_eq!(other.check(), Err(Trouble::Paused));
        assert_eq!(one.check(), Err(Trouble::Stopped));
        signal.resume();
        assert_eq!(other.check(), Ok(()));
        signal.keys_are_hidden();
        assert!(other.waits_for_keys());
        signal.stop();
        assert_eq!(other.clone().check(), Err(Trouble::Stopped));
    }

    #[test]
    fn only_the_person_ends_the_pause_that_they_wanted() {
        let signal = Signal::default();
        signal.keys_are_hidden();
        assert!(signal.waits_for_keys() && signal.check() == Err(Trouble::Paused));
        signal.pause();
        assert!(!signal.waits_for_keys());
        signal.keys_are_back();
        assert_eq!(signal.check(), Err(Trouble::Paused));
        signal.resume();
        assert_eq!(signal.check(), Ok(()));
        // Whoever knows about the password can let it go on all the same.
        signal.keys_are_hidden();
        signal.resume();
        assert_eq!(signal.check(), Ok(()));
    }
}
