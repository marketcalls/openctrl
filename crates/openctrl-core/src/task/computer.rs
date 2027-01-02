//! What the AI is told about the computer: which system it is, how a person gets around in it, and what day it is.

use super::rules::rules_for;
use crate::ai::Thought;
use crate::decisions::Deciding;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Computer {
    /// Nothing if nobody knows.
    pub system: Option<System>,
    /// Such as "Tuesday, 29 December 2026". An AI does not know it by itself.
    pub today: String,
    /// What is true about openctrl itself now, such as which AI was chosen and what it cost today, in whole sentences.
    pub itself: String,
    /// How long the AI thinks, if the person wants to decide that.
    pub thinks: Option<Thought>,
    /// Who decides what comes next. In one of these ways, the AI is told less.
    pub decides: Deciding,
}

impl Computer {
    /// The same for all tasks on this computer, so that the provider can reuse it. `asks` is for a person who has not switched
    /// the questions off, and `presents` where openctrl can write presentations.
    pub(super) fn rules(&self, asks: bool, presents: bool) -> &'static str {
        static WITH: LazyLock<[[String; 4]; 8]> = LazyLock::new(|| {
            std::array::from_fn(|which| {
                let deciding = match which & 4 == 0 {
                    true => Deciding::AiOnly,
                    false => Deciding::AiOnlyAsBefore,
                };
                let rules = rules_for(deciding, which & 1 != 0, which & 2 != 0);
                let with = |about| format!("{rules}\n\n{about}");
                [rules.clone(), with(MAC), with(WINDOWS), with(LINUX)]
            })
        });
        let system = match self.system {
            None => 0,
            Some(System::Mac) => 1,
            Some(System::Windows) => 2,
            Some(System::Linux) => 3,
        };
        let as_before = self.decides == Deciding::AiOnlyAsBefore;
        &WITH[usize::from(asks) + 2 * usize::from(presents) + 4 * usize::from(as_before)][system]
    }
}

const MAC: &str = "\
This computer is a Mac
- The menu bar belongs to the app in front and has nearly everything that the app can do. The menu step reaches it at once, such \
as File, Export, also if the list does not show it. The names are in the language of the app. After a wrong one you hear which \
there are.
- A screenshot is a step of its own, for the whole screen or for one app, and so is opening the last one. Never use keys for it, and \
never look for its file.
- The first menu, called Apple, has Lock Screen, Sleep, Restart and Shut Down.
- Settings: `main+,` for those of an app. Those of the Mac are in the app System Settings, with its pages in the list on the left.
- Files are in the app Finder. The step open_folder opens Downloads, Documents and the other folders of the person. One press only \
selects a file or a folder, a double click or `main+down` opens it. `main+shift+g` goes to a folder by its path, `main+up` goes one folder up, `return` renames, `space` shows a preview, `main+shift+n` \
makes a folder, `main+i` tells the size, and `main+backspace` puts into the Trash. Files are never dragged and never cut. To \
move some, select them, copy them with `main+c`, open the other folder and press `main+alt+v` there. `main+v` puts copies there.
- In nearly every app: `main+n` new, `main+o` open, `main+s` save, `main+w` close the tab or window, `main+z` undo, \
`main+shift+z` do again, `main+f` find, `main+a` select all, `main+c` copy, `main+x` cut, `main+v` paste, `main+p` print.
- In browsers: `main+t` new tab, `main+l` address field, `main+r` load again, `main+left` back where no \
text has the caret, `main+shift+t` the closed tab again.
- In a text: `main+left` and `main+right` go to the start and the end of the line, `main+up` and `main+down` to those of the text, \
`alt+left` one word back. With shift they select. A text that was only opened has its caret at the start, so go to its end \
before you add something there. If it ends with an empty line, that is the line you write in.
- In a dialog, `return` presses the highlighted button and `escape` cancels. Where a file is saved, `main+shift+g` chooses the \
folder by its path.
- Closing the last window does not end an app. To open the app again brings a window back.
- These apps come with every Mac: Finder, Safari, Mail, Calendar, Contacts, Reminders, Notes, Photos, Preview for pictures and \
PDF files, TextEdit, Calculator, Clock, Maps, Music, App Store and Activity Monitor.";

const WINDOWS: &str = "\
This computer runs Windows
- Few apps have a menu bar. Look for tabs at the top such as File, Home and Insert, for a button with three lines or dots, or \
for a gear. `shift+f10` opens the menu of what is selected.
- A screenshot is a step of its own, for the whole screen or for one app, and so is opening the last one. Never use keys for it, and \
never look for its file.
- The settings of Windows are in the app Settings, with its pages in the list on the left. Those of an app are often behind a gear \
or in File, Options.
- `main+escape` opens Start, where the button Power has Sleep, Shut down and Restart. `other+l` locks the computer. `other+t` goes \
to the taskbar, `other+b` to the icons beside the clock, and `other+a` opens the quick settings.
- Files are in the app File Explorer. The step open_folder opens Downloads, Documents and the other folders of the person. One \
press only selects a file or a folder, a double click opens it. The search field finds others. Nothing can be typed into the address field. `return` \
opens what is selected, `alt+up` goes one folder up, `alt+left` back, `f2` renames, `main+shift+n` makes a \
folder, `alt+return` tells the size, and `delete` puts into the Recycle Bin.
- In nearly every app: `main+n` new, `main+o` open, `main+s` save, `f12` save under another name, `main+w` close the tab, `alt+f4` \
close the window, `main+z` undo, `main+y` do again, `main+f` find, `main+a` select all, `main+c` copy, `main+x` cut, `main+v` paste, \
`main+p` print. In the classic mail program of the office apps, `main+f` forwards the mail instead, so use its search field there.
- In browsers: `main+t` new tab, `main+l` address field, `f5` load again, `alt+left` back, `main+shift+t` the closed tab again.
- In a text: `home` and `end` go to the start and the end of the line, `main+home` and `main+end` to those of the text, `main+left` \
one word back. With shift they select. A text that was only opened has its caret at the start, so go to its end before you add \
something there.
- In a dialog, `return` presses the highlighted button and `escape` cancels. Where a file is opened or saved, the field for its \
name also takes a whole path.
- In a spreadsheet app, type into the cell itself where the list has cells with names such as B2. Where it has none, use the field \
above the sheet, and if there is none either, say so.
- Closing the last window ends most apps, so save first.
- These apps come with Windows: File Explorer, Settings, Edge, Notepad, Paint, Photos, Calculator, Calendar, Clock, Snipping Tool, \
Media Player and Microsoft Store.";

const LINUX: &str = "\
This computer runs Linux
- Desktops differ, and so do the names of the apps that come with them. Go by what the list shows.
- Few apps have a menu bar. Look for a button with three lines or dots, or for a gear. `shift+f10` opens the menu of what is \
selected.
- In the app for files: `main+l` goes to the address field, which takes a path, `alt+up` goes one folder up, `alt+left` back, `f2` \
renames, `main+shift+n` makes a folder, `main+h` shows hidden files, and `delete` puts into the trash.
- In nearly every app: `main+n` new, `main+o` open, `main+s` save, `main+w` close the tab, `alt+f4` close the window, `main+z` undo, \
`main+shift+z` do again, `main+f` find, `main+a` select all, `main+c` copy, `main+x` cut, `main+v` paste, `main+p` print.
- In browsers: `main+t` new tab, `main+l` address field, `f5` load again, `alt+left` back.
- In a dialog, `return` presses the highlighted button and `escape` cancels.";

#[cfg(test)]
mod tests {
    use super::super::rules::RULES;
    use super::*;
    use crate::action::Action;
    use crate::command::{App, Meaning, understand};
    use crate::safety::{Rules, Told, Verdict};
    use crate::screen::{Control, ControlId, Role, Running, Target, Window};
    use crate::short::short;
    use crate::steps::read_action;
    use serde_json::json;

    const ALL: [(System, &str, &str); 3] = [
        (System::Mac, MAC, "com.apple.finder"),
        (System::Windows, WINDOWS, "explorer.exe"),
        (System::Linux, LINUX, "org.gnome.Nautilus"),
    ];

    /// The file manager cuts no files, and it moves what is dragged only with the real pointer.
    #[test]
    fn it_names_the_one_way_that_moves_a_file_on_a_mac() {
        let line = MAC
            .lines()
            .find(|line| line.contains("app Finder"))
            .unwrap();
        assert!(line.contains("`main+alt+v`"), "{line}");
        assert!(line.contains("never dragged"), "{line}");
    }

    /// An AI that is told of a way that is closed here only loses time with it.
    #[test]
    fn every_shortcut_in_it_can_be_pressed() {
        for (system, text, id) in ALL {
            let keys: Vec<_> = text.split('`').skip(1).step_by(2).collect();
            assert!(keys.len() > 15, "{system:?}");
            for keys in keys {
                let step = json!({"do": "key", "control": 1, "keys": keys});
                let action = read_action(&step).unwrap_or_else(|| panic!("{system:?}: {keys}"));
                assert!(matches!(action, Action::Key(..)));
                let app = Running {
                    name: "Files".into(),
                    id: id.into(),
                    pid: 1,
                };
                let target = Target {
                    window: Some(Window {
                        title: "Documents".into(),
                        app: app.clone(),
                        ..Window::default()
                    }),
                    control: Some(Control {
                        id: ControlId(1),
                        role: Role::List,
                        name: "Files".into(),
                        ..Control::default()
                    }),
                    app,
                    language: Some("en".into()),
                    ..Target::default()
                };
                let told = Told {
                    words: Some("tidy up my files".into()),
                    ..Told::default()
                };
                let verdict = Rules::default().judge(&action, &target, &told);
                assert!(
                    !matches!(verdict, Verdict::Never(_)),
                    "{system:?}: {keys}: {verdict:?}"
                );
            }
        }
    }

    /// The rules let nobody type there, because the same field also runs programs.
    #[test]
    fn it_does_not_lead_to_the_address_field_of_the_windows_file_app() {
        let line = WINDOWS
            .lines()
            .find(|line| line.contains("app File Explorer"))
            .unwrap();
        assert!(!line.contains("alt+d"), "{line}");
        assert!(line.contains("The step open_folder"), "{line}");
        assert!(
            line.contains("Nothing can be typed into the address field"),
            "{line}"
        );
    }

    /// Cells have been filled there since 0.3.0. An AI that is told otherwise does not even try.
    #[test]
    fn it_does_not_say_that_cells_of_a_sheet_are_closed_on_windows() {
        let line = WINDOWS
            .lines()
            .find(|line| line.contains("spreadsheet"))
            .unwrap();
        assert!(!line.contains("cannot type into the cells"), "{line}");
        assert!(line.contains("type into the cell itself"), "{line}");
    }

    /// The AI passes it on to people who ask what they can say.
    #[test]
    fn what_the_rules_say_that_can_be_said_is_understood() {
        let (_, about) = RULES
            .split_once("Questions about openctrl\n")
            .expect("the block");
        let (about, _) = about.split_once("\n\n").unwrap_or((about, ""));
        let said: Vec<_> = about.split('"').skip(1).step_by(2).collect();
        let notes = App {
            name: "Notes".into(),
            path: "Notes".into(),
        };
        assert!(said.len() > 12, "{said:?}");
        for words in said {
            // The bar does this one itself, and its own tests say the same words.
            let is_known = words == "open your settings"
                || short(words).is_some()
                || understand(words, std::slice::from_ref(&notes)) != Meaning::Unknown;
            assert!(is_known, "{words}");
        }
    }

    #[test]
    fn every_system_has_its_own_text_after_the_same_rules() {
        let each = ALL
            .into_iter()
            .flat_map(|it| Deciding::ALL.map(|deciding| (it, deciding)));
        for ((system, text, _), decides) in each {
            let computer = Computer {
                system: Some(system),
                decides,
                ..Computer::default()
            };
            for (asks, presents) in [(true, false), (false, false), (true, true), (false, true)] {
                let rules = computer.rules(asks, presents);
                let wanted = rules_for(decides, asks, presents);
                assert!(rules.starts_with(&wanted) && rules.ends_with(text));
                for (other, its, _) in ALL {
                    assert_eq!(rules.contains(its), other == system);
                }
            }
        }
        assert_eq!(Computer::default().rules(true, false), RULES);
        let without_questions = Computer::default().rules(false, false);
        assert_eq!(without_questions, rules_for(Deciding::AiOnly, false, false));
    }
}
