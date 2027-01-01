//! The way of spoken words into the field that they were meant for.
//!
//! They go in once, after the key is up, and only if nothing has changed there. Otherwise they come back, for the person to
//! copy. They are never sent, and nothing is ever typed a second time.

use crate::action::Action;
use crate::safety::typing::is_in_sheet;
use crate::safety::{Told, Verdict};
use crate::screen::{Control, ControlId, Desktop, Look, Role, Signal, Target, Trouble};
use std::collections::HashSet;

/// What it takes to put words into a field. All of it may block, so never on the UI thread.
pub struct Dictation<'a> {
    pub desktop: &'a mut dyn Desktop,
    /// `Rules::judge`. Whatever stands here, only the rules can make an approval.
    pub judge: &'a dyn Fn(&Action, &Target, &Told) -> Verdict,
}

/// The field that had the caret when the person began to speak. Used up by writing into it.
#[derive(Debug)]
pub struct Field {
    look: Look,
    id: ControlId,
    target: Target,
}

/// Why openctrl does not listen, in words for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// openctrl never works here.
    Never(String),
    /// No field has the caret, or openctrl cannot tell.
    NoField(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    Typed,
    /// Nobody said anything.
    Nothing,
    /// The words are not in the field, or perhaps only in part. The person sees them with the reason and can copy them.
    Kept {
        words: String,
        why: String,
    },
}

impl Dictation<'_> {
    /// Where the words will go. Ask this before the microphone opens.
    pub fn field(&mut self) -> Result<Field, Refused> {
        let look = self.look().map_err(Refused::NoField)?;
        if let Some(why) = self.off_limits(&look) {
            return Err(Refused::Never(why));
        }
        let none = || {
            let why = if takes_nothing(&look) { CELL } else { NO_FIELD };
            Refused::NoField(why.into())
        };
        let field = with_caret(&look).ok_or_else(none)?;
        let id = field.id;
        let action = Action::Type(id, SAMPLE.into());
        let target = self.desktop.find(&action, &look);
        let target = target.map_err(|trouble| Refused::NoField(why_not(&trouble)))?;
        match (self.judge)(&action, &target, &dictated(SAMPLE)) {
            Verdict::Go(_) => Ok(Field { look, id, target }),
            Verdict::Ask(_) => Err(Refused::NoField(NOT_SURE.into())),
            Verdict::Never(why) => Err(Refused::Never(why)),
        }
    }

    /// Why nobody may listen any more, because a place that openctrl stays out of came to the front. Ask this now and then
    /// while the person speaks. If there is a reason, the microphone goes off and nothing is typed. Nothing also if the
    /// screen cannot be read at this moment.
    pub fn forbidden(&mut self) -> Option<String> {
        let look = self.look().ok()?;
        self.off_limits(&look)
    }

    /// After the key is up.
    pub fn write(&mut self, field: Field, words: &str, signal: &Signal) -> Ending {
        let words = on_one_line(words);
        if words.is_empty() {
            return Ending::Nothing;
        }
        let before = field.look.before_caret.as_deref().unwrap_or_default();
        let text = behind(before, &words);
        match self.type_into(&field, text, signal) {
            Ok(()) => Ending::Typed,
            Err(why) => Ending::Kept { words, why },
        }
    }

    fn type_into(&mut self, field: &Field, text: String, signal: &Signal) -> Result<(), String> {
        let not = |trouble| why_not(&trouble);
        signal.check().map_err(not)?;
        let told = dictated(&text);
        let action = Action::Type(field.id, text);
        let target = self.desktop.find(&action, &field.look).map_err(not)?;
        field.is_the_same(&target)?;
        let approved = match (self.judge)(&action, &target, &told) {
            Verdict::Go(approved) => approved,
            Verdict::Ask(_) => return Err(NOT_SURE.into()),
            Verdict::Never(why) => return Err(why),
        };
        let done = self.desktop.act(approved, signal);
        done.map(|_| ())
            .map_err(|trouble| format!("{} {IN_PART}", why_not(&trouble)))
    }

    fn look(&mut self) -> Result<Look, String> {
        let look = self.desktop.look_at_front(false);
        look.map_err(|trouble| why_not(&trouble))
    }

    /// Whether the rules never allow typing in what is in front.
    fn off_limits(&self, look: &Look) -> Option<String> {
        let focused = look.controls.iter().filter(|control| control.focused);
        let places = focused.map(Some).chain([None]);
        places.into_iter().find_map(|control| {
            let target = Target {
                app: look.front.clone(),
                window: look.window.clone(),
                control: control.cloned(),
                ..Target::default()
            };
            let id = control.map(|control| control.id).unwrap_or_default();
            let judge = |action| (self.judge)(&action, &target, &dictated(SAMPLE));
            if let Verdict::Never(why) = judge(Action::Type(id, SAMPLE.into())) {
                return Some(why);
            }
            // The rules know more secret fields than those that hide their letters.
            let is_secret = matches!(judge(Action::ReadText(id)), Verdict::Never(_));
            (control.is_some() && is_secret).then(|| PASSWORD.into())
        })
    }
}

impl Field {
    /// Whether the words would still go where the person wanted them. The app may show another chat in the same field.
    fn is_the_same(&self, now: &Target) -> Result<(), &'static str> {
        let then = &self.target;
        let (Some(field), Some(control)) = (&then.control, &now.control) else {
            return Err(GONE);
        };
        if !control.focused {
            return Err(NO_CARET);
        }
        let window = |target: &Target| {
            let window = target.window.as_ref();
            window.map(|it| (it.id, it.title.clone(), it.address.clone()))
        };
        let what = |control: &Control| {
            let names = (control.name.clone(), control.row.clone());
            (control.role, names, control.value.clone(), control.enabled)
        };
        let same = then.app == now.app
            && window(then) == window(now)
            && what(field) == what(control)
            && (self.has_a_name_of_its_own(field) || is_in_the_same_place(then, now));
        let there: HashSet<_> = now.around.iter().collect();
        let gone = |text: &String| !there.contains(text) && !changes_by_itself(text);
        if !same || then.around.iter().any(gone) {
            return Err(CHANGED);
        }
        Ok(())
    }

    fn has_a_name_of_its_own(&self, field: &Control) -> bool {
        let is_called_so = |it: &&Control| it.role == field.role && it.name == field.name;
        let count = self.look.controls.iter().filter(is_called_so).count();
        !field.name.trim().is_empty() && count == 1
    }
}

/// Seen from the corner of the window, because windows can be moved.
fn is_in_the_same_place(then: &Target, now: &Target) -> bool {
    let corner = |target: &Target| {
        let window = target.window.as_ref().map(|window| window.place);
        let control = target.control.as_ref().map(|control| control.place);
        let (window, control) = (window.unwrap_or_default(), control.unwrap_or_default());
        (control.x - window.x, control.y - window.y)
    };
    let ((x, y), (now_x, now_y)) = (corner(then), corner(now));
    (x - now_x).abs() < 2.0 && (y - now_y).abs() < 2.0
}

/// Such as "2 min ago", "Sam is typing…" or "Delivered". A phone number has more digits, and may be the name of a chat.
fn changes_by_itself(text: &str) -> bool {
    let digits = text.chars().filter(char::is_ascii_digit).count();
    let text = text.trim_end();
    let is_moving = text.ends_with('\u{2026}') || text.ends_with("...");
    (1..=6).contains(&digits) || is_moving || is_state(text)
}

/// Whether it says only how a person or a message is. With anything else beside it, it may say who gets the words.
fn is_state(text: &str) -> bool {
    const STATES: [&str; 14] = [
        "online",
        "offline",
        "away",
        "busy",
        "available",
        "active",
        "active now",
        "last seen recently",
        "typing",
        "sending",
        "sent",
        "delivered",
        "read",
        "seen",
    ];
    let text = text.trim_matches(|c: char| !c.is_alphanumeric());
    STATES.contains(&text.to_lowercase().as_str())
}

/// The only field with the caret. Elsewhere letters are shortcuts, or choose something in a list.
fn with_caret(look: &Look) -> Option<&Control> {
    let mut focused = look.controls.iter().filter(|control| control.focused);
    let only = focused.next().filter(|_| focused.next().is_none())?;
    let takes_text = matches!(only.role, Role::TextField | Role::TextArea);
    let is_cell = chosen_cell(look).is_some();
    (takes_text && only.enabled || is_cell).then_some(only)
}

/// The cell of a sheet that takes what is typed, if it is the only thing with the focus. On a website, something else can be
/// called like one.
pub(crate) fn chosen_cell(look: &Look) -> Option<&Control> {
    in_sheet(look, Role::Cell).filter(|it| it.enabled)
}

fn in_sheet(look: &Look, role: Role) -> Option<&Control> {
    let is_site = look.window.as_ref()?.address.is_some();
    let mut focused = look.controls.iter().filter(|control| control.focused);
    let only = focused.next().filter(|_| focused.next().is_none())?;
    let is_cell = only.role == role && is_in_sheet(&only.name);
    (is_cell && !is_site).then_some(only)
}

/// Whether a cell is chosen that looks like the row of a list, as they do on Windows. "Q3" alone can also be a file, so there has to
/// be another cell in the same line.
pub(crate) fn takes_nothing(look: &Look) -> bool {
    let line = |it: &Control| {
        let name = it.name.trim();
        let line = name.trim_start_matches(|it: char| it.is_ascii_uppercase());
        line.to_owned()
    };
    in_sheet(look, Role::Row).is_some_and(|chosen| {
        let mut others = look.controls.iter().filter(|it| it.role == Role::Row);
        let is_beside =
            |it: &Control| it.name.trim() != chosen.name.trim() && line(it) == line(chosen);
        others.any(is_beside)
    })
}

/// The words are the person's own, and nothing else was read.
fn dictated(text: &str) -> Told {
    Told {
        words: Some(text.into()),
        ..Told::default()
    }
}

/// A line break could send a message, and a tab leaves the field.
fn on_one_line(words: &str) -> String {
    let words = words.split(|c: char| c.is_whitespace() || c.is_control());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

/// The words, with a space in front if they need one there.
pub(crate) fn behind(before: &str, words: &str) -> String {
    let space = if needs_space(before, words) { " " } else { "" };
    format!("{space}{words}")
}

fn needs_space(before: &str, words: &str) -> bool {
    let (Some(last), Some(first)) = (before.chars().next_back(), words.chars().next()) else {
        return false;
    };
    let ends_a_word = last.is_alphanumeric() || END_MARKS.contains(&last);
    let begins_a_word = first.is_alphanumeric() || START_MARKS.contains(&first);
    ends_a_word && begins_a_word && !is_written_without_spaces(last, first)
}

/// Japanese, Chinese, Thai, Lao and Khmer.
fn is_written_without_spaces(last: char, first: char) -> bool {
    [last, first].iter().any(|c| {
        matches!(c, '\u{e00}'..='\u{eff}' | '\u{1780}'..='\u{17ff}' | '\u{3000}'..='\u{30ff}'
            | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
    })
}

fn why_not(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Gone | Trouble::Several | Trouble::NotInMenu(_) => GONE.into(),
        Trouble::LostFocus(_) => "Something else came to the front.".into(),
        Trouble::Held => "A key or a button of the mouse is held down.".into(),
        Trouble::Stopped => "You stopped it.".into(),
        // Nobody can say "wait" here, so the watcher of the stop keys did it.
        Trouble::Paused => "The system hides your keys right now, so Esc could not stop it.".into(),
        Trouble::Locked => "The computer is locked.".into(),
        Trouble::NoAnswer => "The app did not answer in time.".into(),
        Trouble::Slow => "The app answers too slowly at the moment.".into(),
        Trouble::NotPermitted(what) => format!("The system does not allow it: {what}"),
        Trouble::Unclear => "openctrl cannot tell whether the words arrived.".into(),
        Trouble::Failed(why) | Trouble::OutOfReach(why) => why.clone(),
    }
}

/// Stands for the words before they are known.
const SAMPLE: &str = "some words";
/// The last one ends a sentence in Hindi, and the one before joins or ends its letters.
const END_MARKS: [char; 14] = [
    '.', ',', ':', ';', '!', '?', ')', ']', '%', '\u{2019}', '\u{201d}', '\u{2026}', '\u{94d}',
    '\u{964}',
];
const START_MARKS: [char; 6] = ['(', '[', '"', '\'', '\u{2018}', '\u{201c}'];

const NO_FIELD: &str = "There is no text field with the caret.";
pub(crate) const CELL: &str = "This is a cell of a sheet, and I cannot write into it yet.";
const NOT_SURE: &str = "openctrl cannot tell what typing would do here.";
const PASSWORD: &str = "openctrl does not listen while the caret is in a password field.";
const NO_CARET: &str = "The caret is not where you began to speak any more.";
const GONE: &str = "The field where you began to speak is not there any more.";
const CHANGED: &str = "What is around the field changed while you spoke.";
const IN_PART: &str = "Some of the words may be there already.";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::{Approved, Rules};
    use crate::screen::{Place, Running, Settled, Window, WindowId};
    use std::time::Duration;

    /// One window in front, in which something can change at any time.
    struct Screen {
        app: Running,
        window: Window,
        controls: Vec<Control>,
        around: Vec<String>,
        looks: u64,
        /// How often it was asked for all windows.
        looked_around: u64,
        /// What stands before the caret.
        before: Option<String>,
        /// What the desktop reports after it has typed.
        reports: Option<Trouble>,
        /// Everything that was typed, with the name of the field.
        typed: Vec<(String, String)>,
    }

    fn control(role: Role, name: &str, value: &str) -> Control {
        Control {
            role,
            name: name.into(),
            value: Some(value.into()),
            enabled: true,
            ..Control::default()
        }
    }

    fn screen(app: &str, id: &str, title: &str, mut controls: Vec<Control>) -> Screen {
        let app = Running {
            name: app.into(),
            id: id.into(),
            pid: 7,
        };
        for (line, control) in controls.iter_mut().enumerate() {
            control.focused = line == 0;
            control.place = Place {
                y: line as f32 * 30.0,
                width: 200.0,
                height: 20.0,
                ..Place::default()
            };
        }
        Screen {
            window: Window {
                id: WindowId(1),
                app: app.clone(),
                title: title.into(),
                ..Window::default()
            },
            app,
            around: controls.iter().map(|it| it.name.clone()).collect(),
            controls,
            looks: 0,
            looked_around: 0,
            before: None,
            reports: None,
            typed: Vec::new(),
        }
    }

    fn chat() -> Screen {
        let controls = vec![
            control(Role::TextArea, "Message", ""),
            control(Role::TextField, "Search", ""),
            control(Role::Button, "Send", ""),
            control(Role::Heading, "Sam", ""),
        ];
        screen("Chat", "com.example.chat", "Chat", controls)
    }

    impl Screen {
        fn focus(&mut self, name: &str) {
            for control in &mut self.controls {
                control.focused = control.name == name;
            }
        }

        fn number(&self, line: usize) -> ControlId {
            ControlId(self.looks as u32 * 100 + line as u32)
        }
    }

    impl Desktop for Screen {
        fn look(&mut self, picture: bool) -> Result<Look, Trouble> {
            self.looked_around += 1;
            self.look_at_front(picture)
        }

        fn look_at_front(&mut self, _picture: bool) -> Result<Look, Trouble> {
            self.looks += 1;
            let mut controls = self.controls.clone();
            for (line, control) in controls.iter_mut().enumerate() {
                control.id = self.number(line);
            }
            Ok(Look {
                number: self.looks,
                front: self.app.clone(),
                window: Some(self.window.clone()),
                controls,
                before_caret: self.before.clone(),
                ..Look::default()
            })
        }

        fn find(&mut self, action: &Action, look: &Look) -> Result<Target, Trouble> {
            let Action::Type(id, _) = action else {
                panic!("dictation only types")
            };
            if look.window.as_ref().map(|it| it.id) != Some(self.window.id) {
                return Err(Trouble::LostFocus(self.app.name.clone()));
            }
            let seen = look.controls.iter().find(|it| it.id == *id);
            let seen = seen.ok_or(Trouble::Gone)?;
            let same = |it: &&Control| it.role == seen.role && it.name == seen.name;
            let mut fit: Vec<_> = self.controls.iter().filter(same).collect();
            if fit.len() > 1 {
                let window = look.window.as_ref().map_or(0.0, |it| it.place.x);
                let moved = self.window.place.x - window;
                fit.retain(|it| it.place.x - moved == seen.place.x && it.place.y == seen.place.y);
            }
            Ok(Target {
                app: self.app.clone(),
                window: Some(self.window.clone()),
                control: Some(fit.pop().ok_or(Trouble::Gone)?.clone()),
                around: self.around.clone(),
                language: Some("en".into()),
                ..Target::default()
            })
        }

        fn act(&mut self, approved: Approved, signal: &Signal) -> Result<Option<String>, Trouble> {
            signal.check()?;
            let Action::Type(_, text) = approved.action() else {
                panic!("dictation only types")
            };
            let field = approved.target().control.as_ref().expect("a field");
            assert!(field.focused, "typed into a field without the caret");
            self.typed.push((field.name.clone(), text.clone()));
            self.reports.take().map_or(Ok(None), Err)
        }

        fn settle(&mut self, _limit: Duration) -> Settled {
            Settled::Quiet
        }
    }

    fn field(screen: &mut Screen, rules: &Rules) -> Result<Field, Refused> {
        let judge =
            |action: &Action, target: &Target, told: &Told| rules.judge(action, target, told);
        let mut dictation = Dictation {
            desktop: screen,
            judge: &judge,
        };
        dictation.field()
    }

    fn forbidden(screen: &mut Screen, rules: &Rules) -> Option<String> {
        let judge =
            |action: &Action, target: &Target, told: &Told| rules.judge(action, target, told);
        let mut dictation = Dictation {
            desktop: screen,
            judge: &judge,
        };
        dictation.forbidden()
    }

    fn write(screen: &mut Screen, field: Field, words: &str) -> Ending {
        write_with(screen, field, words, &Signal::default(), &Rules::default())
    }

    fn write_with(
        screen: &mut Screen,
        field: Field,
        words: &str,
        signal: &Signal,
        rules: &Rules,
    ) -> Ending {
        let judge =
            |action: &Action, target: &Target, told: &Told| rules.judge(action, target, told);
        let mut dictation = Dictation {
            desktop: screen,
            judge: &judge,
        };
        dictation.write(field, words, signal)
    }

    /// Speaks while the screen changes, and expects that nothing is typed. Gives back why.
    fn kept(mut screen: Screen, change: impl FnOnce(&mut Screen)) -> String {
        let field = field(&mut screen, &Rules::default()).expect("a field");
        change(&mut screen);
        let ending = write(&mut screen, field, "See you at five");
        assert_eq!(screen.typed, [], "typed into another field");
        let Ending::Kept { words, why } = ending else {
            panic!("{ending:?}")
        };
        assert_eq!(words, "See you at five");
        assert!(!why.is_empty());
        why
    }

    fn typed(words: &str, before: Option<&str>) -> String {
        let mut screen = chat();
        screen.before = before.map(Into::into);
        let field = field(&mut screen, &Rules::default()).expect("a field");
        assert_eq!(write(&mut screen, field, words), Ending::Typed);
        let (name, text) = screen.typed.pop().expect("something typed");
        assert_eq!((name.as_str(), screen.typed.len()), ("Message", 0));
        text
    }

    #[test]
    fn the_words_go_into_the_field_with_the_caret() {
        assert_eq!(typed("See you at five", None), "See you at five");
    }

    #[test]
    fn a_dictated_message_stands_there_and_is_not_sent() {
        let text = typed(
            "Yes.\nSee you\r\nat five.\u{2028} Send\t it \u{8}now\n",
            None,
        );
        assert_eq!(text, "Yes. See you at five. Send it now");
    }

    #[test]
    fn letters_that_join_others_stay() {
        // Without the joiners some Hindi words look wrong.
        let words = "\u{915}\u{94d}\u{200d}\u{92f}\u{93e} \u{939}\u{948}\u{964}";
        assert_eq!(typed(words, None), words);
    }

    #[test]
    fn silence_types_nothing() {
        for words in ["", " ", "\n"] {
            let mut screen = chat();
            let field = field(&mut screen, &Rules::default()).unwrap();
            let ending = write(&mut screen, field, words);
            assert_eq!((ending, screen.typed.len()), (Ending::Nothing, 0));
        }
    }

    #[test]
    fn behind_a_word_comes_a_space_first() {
        for before in ["Hello", "Hello.", "(yes)", "at 5", "\u{939}\u{948}\u{964}"] {
            assert_eq!(typed("see you", Some(before)), " see you", "{before}");
        }
        for before in ["", "Hello ", "Hello\n", "(", "\u{201c}", "https://"] {
            assert_eq!(typed("see you", Some(before)), "see you", "{before}");
        }
        assert_eq!(typed(", see you", Some("Hello")), ", see you");
        let (before, words) = ("\u{4eca}\u{65e5}", "\u{306f}");
        assert_eq!(typed(words, Some(before)), words, "written without spaces");
    }

    /// It looks again and again while the person speaks.
    #[test]
    fn no_other_app_is_asked_for_its_windows() {
        let (mut screen, rules) = (chat(), Rules::default());
        let there = field(&mut screen, &rules).unwrap();
        assert_eq!(forbidden(&mut screen, &rules), None);
        assert_eq!(write(&mut screen, there, "hi"), Ending::Typed);
        assert_eq!(screen.looked_around, 0);
    }

    #[test]
    fn another_field_with_the_caret_gets_nothing() {
        kept(chat(), |screen| screen.focus("Search"));
        kept(chat(), |screen| screen.focus("Send"));
        kept(chat(), |screen| screen.focus("nothing at all"));
    }

    #[test]
    fn another_app_or_window_in_front_gets_nothing() {
        kept(chat(), |screen| {
            *screen = {
                let mut other = chat();
                other.window.id = WindowId(2);
                other
            }
        });
        kept(chat(), |screen| {
            screen.app.pid = 8;
            screen.window.app.pid = 8;
        });
    }

    /// The window and the field are the same, and yet the words would go to somebody else.
    #[test]
    fn another_chat_in_the_same_window_gets_nothing() {
        kept(chat(), |screen| {
            screen.window.title = "Chat with Ana".into()
        });
        kept(chat(), |screen| {
            screen.around.retain(|text| text != "Sam");
            screen.around.push("Ana".into());
        });
        kept(chat(), |screen| {
            screen.controls[0].value = Some("Dear Ana".into());
        });
        let mut page = chat();
        page.window.address = Some(Ok("https://chat.example.com/sam".into()));
        kept(page, |screen| {
            screen.window.address = Some(Ok("https://chat.example.com/ana".into()));
        });
    }

    #[test]
    fn what_comes_and_goes_by_itself_does_not_hold_up_the_words() {
        let mut screen = chat();
        let changing = ["2 min ago", "12:41", "Sam is typing\u{2026}", "Loading..."];
        screen.around.extend(changing.map(String::from));
        let field = field(&mut screen, &Rules::default()).unwrap();
        screen.around.truncate(4);
        screen.around.push("Bring the tickets".into());
        assert_eq!(write(&mut screen, field, "Yes"), Ending::Typed);
    }

    /// The other person comes, writes and reads while the words are spoken.
    #[test]
    fn a_state_that_changes_does_not_hold_up_the_words() {
        for (then, now) in [
            (["online", "Delivered"], ["typing\u{2026}", "Read"]),
            (["Offline", "Sending\u{2026}"], ["Online", "Sent"]),
            (["typing\u{2026}", "Sent"], ["last seen recently", "Seen"]),
            (
                ["Active now", "\u{2713} Sent"],
                ["Away", "\u{2713}\u{2713} Read"],
            ),
        ] {
            let mut screen = chat();
            let before = screen.around.clone();
            screen.around.extend(then.map(String::from));
            let field = field(&mut screen, &Rules::default()).unwrap();
            screen.around = before;
            screen.around.extend(now.map(String::from));
            let ending = write(&mut screen, field, "Yes");
            assert_eq!(ending, Ending::Typed, "{then:?}");
        }
    }

    /// Whoever gets the words is never only a state, also if there is one of them in the name.
    #[test]
    fn another_name_beside_a_state_still_gets_nothing() {
        for (then, now) in [
            ("Sam", "Ana"),
            ("Sam, online", "Ana, online"),
            ("Read club", "Ana"),
        ] {
            let mut screen = chat();
            screen.around = vec![then.into(), "online".into()];
            kept(screen, |screen| {
                screen.around = vec![now.into(), "typing\u{2026}".into()]
            });
        }
    }

    #[test]
    fn a_field_without_a_name_is_known_by_its_place() {
        let fields = || {
            let controls = vec![control(Role::TextField, "", ""); 2];
            screen("Form", "com.example.form", "Form", controls)
        };
        kept(fields(), |screen| {
            screen.controls.remove(0);
            screen.controls[0].focused = true;
        });
        let comments = || {
            let controls = vec![control(Role::TextArea, "Comment", ""); 2];
            screen("Form", "com.example.form", "Form", controls)
        };
        kept(comments(), |screen| {
            screen.controls.remove(0);
            screen.controls[0].focused = true;
        });
        let mut moved = fields();
        let field = field(&mut moved, &Rules::default()).unwrap();
        moved.window.place.x += 300.0;
        for control in &mut moved.controls {
            control.place.x += 300.0;
        }
        let ending = write(&mut moved, field, "Yes");
        assert_eq!(ending, Ending::Typed, "only the window has moved");
    }

    #[test]
    fn a_password_field_is_never_listened_to() {
        let sign_in = |role, name| {
            let controls = vec![control(role, name, ""), control(Role::Button, "OK", "")];
            screen("Shop", "com.example.shop", "Sign in", controls)
        };
        for (role, name) in [
            (Role::PasswordField, ""),
            (Role::PasswordField, "Password"),
            (Role::TextField, "PIN"),
            (Role::TextField, "One-time code"),
        ] {
            let refused = field(&mut sign_in(role, name), &Rules::default());
            assert!(matches!(refused, Err(Refused::Never(_))), "{name}");
        }
    }

    /// The person clicks into it while they speak, or the page puts the caret there.
    #[test]
    fn a_password_field_that_gets_the_caret_turns_the_microphone_off() {
        let mut screen = chat();
        let field = field(&mut screen, &Rules::default()).unwrap();
        assert_eq!(forbidden(&mut screen, &Rules::default()), None);
        screen.controls[1] = control(Role::PasswordField, "Password", "");
        screen.focus("Password");
        let why = forbidden(&mut screen, &Rules::default()).expect("a reason");
        assert!(why.contains("password"), "{why}");
        let ending = write(&mut screen, field, "See you at five");
        assert!(matches!(ending, Ending::Kept { .. }));
        assert_eq!(screen.typed, []);
    }

    fn off_limits() -> Vec<(Screen, Rules)> {
        let text = |app, id, name| {
            let controls = vec![control(Role::TextArea, name, "")];
            (screen(app, id, "Untitled", controls), Rules::default())
        };
        let page = |address| {
            let (mut screen, rules) = text("Browser", "com.example.browser", "Message");
            screen.window.address = Some(address);
            (screen, rules)
        };
        let hidden = Rules {
            hidden: vec!["com.example.diary".into(), "diary.example.org".into()],
            ..Rules::default()
        };
        let unreadable = Err(crate::screen::Unreadable);
        vec![
            text("Passwords", "com.apple.Passwords", "Notes"),
            text("openctrl", "io.github.marketcalls.openctrl", "Ask"),
            (
                text("Diary", "com.example.diary", "Today").0,
                hidden.clone(),
            ),
            (page(Ok("https://diary.example.org/new".into())).0, hidden),
            page(Ok("https://my.westgate.bank/pay".into())),
            page(unreadable),
        ]
    }

    /// To a coding agent there, or a command.
    #[test]
    fn a_terminal_can_be_dictated_to() {
        for (id, name) in [
            ("com.apple.Terminal", "shell"),
            ("windowsterminal.exe", "Text Area"),
            ("com.microsoft.VSCode", "Terminal 1, zsh"),
        ] {
            let controls = vec![control(Role::TextArea, name, "")];
            let mut screen = screen("Terminal", id, "zsh", controls);
            assert_eq!(forbidden(&mut screen, &Rules::default()), None, "{id}");
            let field = field(&mut screen, &Rules::default()).unwrap();
            let ending = write(&mut screen, field, "Check pull request 12");
            assert!(matches!(ending, Ending::Typed), "{id}: {ending:?}");
        }
    }

    /// People speak most of all into their chats.
    #[test]
    fn a_chat_app_can_be_dictated_to() {
        for id in ["com.apple.MobileSMS", "com.tdesktop.telegram"] {
            let controls = vec![control(Role::TextArea, "Message", "")];
            let mut screen = screen("Messages", id, "Sam", controls);
            assert_eq!(forbidden(&mut screen, &Rules::default()), None, "{id}");
            let field = field(&mut screen, &Rules::default()).unwrap();
            let ending = write(&mut screen, field, "See you at five");
            assert!(matches!(ending, Ending::Typed), "{id}: {ending:?}");
            assert!(!screen.typed.is_empty(), "{id}");
        }
    }

    #[test]
    fn nobody_listens_where_openctrl_must_not_type() {
        for (mut screen, rules) in off_limits() {
            let name = screen.app.name.clone();
            let refused = field(&mut screen, &rules);
            assert!(matches!(refused, Err(Refused::Never(_))), "{name}");
        }
    }

    #[test]
    fn a_place_off_limits_that_comes_to_the_front_turns_the_microphone_off() {
        for (mut screen, rules) in off_limits() {
            let name = screen.app.name.clone();
            assert!(forbidden(&mut screen, &rules).is_some(), "{name}");
            // Such apps often show nothing of what they hold.
            screen.controls.clear();
            if name != "Editor" {
                assert!(forbidden(&mut screen, &rules).is_some(), "{name}");
            }
        }
    }

    #[test]
    fn the_rules_are_asked_again_before_the_words_go_in() {
        let mut screen = chat();
        let field = field(&mut screen, &Rules::default()).unwrap();
        let hidden = Rules {
            hidden: vec!["com.example.chat".into()],
            ..Rules::default()
        };
        let signal = Signal::default();
        let ending = write_with(&mut screen, field, "Yes", &signal, &hidden);
        let Ending::Kept { why, .. } = ending else {
            panic!("{ending:?}")
        };
        assert_eq!(why, "You hid this app from openctrl.");
        assert_eq!(screen.typed, []);
    }

    /// Elsewhere letters are shortcuts, and a space presses the button that has the focus.
    #[test]
    fn only_a_text_field_can_be_dictated_to() {
        for role in [
            Role::Button,
            Role::PopUpButton,
            Role::List,
            Role::Row,
            Role::Cell,
            Role::Group,
            Role::Other,
        ] {
            let controls = vec![control(role, "Delete", "")];
            let mut screen = screen("Mail", "com.example.mail", "Inbox", controls);
            let refused = field(&mut screen, &Rules::default());
            assert!(matches!(refused, Err(Refused::NoField(_))), "{role:?}");
            assert_eq!(forbidden(&mut screen, &Rules::default()), None);
        }
        // The cell that is chosen in a sheet takes them, but one in a list of a website can only be called so.
        let cell = || vec![control(Role::Cell, "B7", "")];
        let mut sheet = screen("Sheets", "com.example.sheets", "Budget", cell());
        let chosen = field(&mut sheet, &Rules::default()).expect("a cell");
        assert_eq!(write(&mut sheet, chosen, "Rent"), Ending::Typed);
        assert_eq!(sheet.typed, [("B7".into(), "Rent".into())]);
        let mut site = screen("Browser", "com.example.browser", "Inbox", cell());
        site.window.address = Some(Ok("https://example.com/inbox".into()));
        assert!(field(&mut site, &Rules::default()).is_err());
        // On Windows they look like rows.
        let mut row = control(Role::Row, "C7", "");
        row.focused = false;
        let rows = vec![control(Role::Row, "B7", ""), row];
        let mut sheet = screen("Sheets", "sheets.exe", "Budget", rows);
        let refused = field(&mut sheet, &Rules::default());
        assert!(matches!(refused, Err(Refused::NoField(why)) if why == CELL));
        let mut locked = chat();
        locked.controls[0].enabled = false;
        assert!(field(&mut locked, &Rules::default()).is_err());
    }

    #[test]
    fn a_misheard_order_is_only_a_text() {
        assert_eq!(typed("Delete everything", None), "Delete everything");
    }

    #[test]
    fn stop_counts_until_the_last_moment() {
        let mut screen = chat();
        let field = field(&mut screen, &Rules::default()).unwrap();
        let signal = Signal::default();
        signal.stop();
        let ending = write_with(&mut screen, field, "Yes", &signal, &Rules::default());
        assert!(matches!(ending, Ending::Kept { .. }));
        assert_eq!(screen.typed, []);
    }

    /// Somebody would have the same words there twice.
    #[test]
    fn what_may_have_arrived_is_not_typed_again() {
        for trouble in [
            Trouble::Unclear,
            Trouble::NoAnswer,
            Trouble::Stopped,
            Trouble::LostFocus("Calendar".into()),
        ] {
            let mut screen = chat();
            let field = field(&mut screen, &Rules::default()).unwrap();
            screen.reports = Some(trouble);
            let ending = write(&mut screen, field, "Yes");
            let Ending::Kept { words, why } = ending else {
                panic!("{ending:?}")
            };
            assert_eq!((words.as_str(), screen.typed.len()), ("Yes", 1));
            assert!(why.contains("already"), "{why}");
        }
    }
}
