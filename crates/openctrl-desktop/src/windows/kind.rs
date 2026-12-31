//! What the words of UI Automation mean for openctrl.

pub use crate::seen::words::{Part, tidy};
use openctrl_core::screen::Role;

/// The numbers that UI Automation has for kinds of controls.
pub mod is {
    pub const BUTTON: i32 = 50000;
    pub const CALENDAR: i32 = 50001;
    pub const CHECK_BOX: i32 = 50002;
    pub const COMBO_BOX: i32 = 50003;
    pub const EDIT: i32 = 50004;
    pub const LINK: i32 = 50005;
    pub const IMAGE: i32 = 50006;
    pub const LIST_ITEM: i32 = 50007;
    pub const LIST: i32 = 50008;
    pub const MENU: i32 = 50009;
    pub const MENU_BAR: i32 = 50010;
    pub const MENU_ITEM: i32 = 50011;
    pub const RADIO_BUTTON: i32 = 50013;
    pub const SCROLL_BAR: i32 = 50014;
    pub const SLIDER: i32 = 50015;
    pub const SPINNER: i32 = 50016;
    pub const STATUS_BAR: i32 = 50017;
    pub const TAB: i32 = 50018;
    pub const TAB_ITEM: i32 = 50019;
    pub const TEXT: i32 = 50020;
    pub const TOOL_BAR: i32 = 50021;
    pub const TOOL_TIP: i32 = 50022;
    pub const TREE: i32 = 50023;
    pub const TREE_ITEM: i32 = 50024;
    pub const GROUP: i32 = 50026;
    pub const THUMB: i32 = 50027;
    pub const DATA_GRID: i32 = 50028;
    pub const DATA_ITEM: i32 = 50029;
    pub const DOCUMENT: i32 = 50030;
    pub const SPLIT_BUTTON: i32 = 50031;
    pub const WINDOW: i32 = 50032;
    pub const PANE: i32 = 50033;
    pub const HEADER: i32 = 50034;
    pub const HEADER_ITEM: i32 = 50035;
    pub const TABLE: i32 = 50036;
    pub const TITLE_BAR: i32 = 50037;
    pub const SEPARATOR: i32 = 50038;
    pub const APP_BAR: i32 = 50040;
}

/// What an app says about one thing.
#[derive(Clone, Debug, Default)]
pub struct Told {
    /// One of the numbers in `is`.
    pub kind: i32,
    /// On a web page: the role that the page gives it.
    pub aria: String,
    pub class: String,
    /// The name that the app's makers use for it. The same in every language.
    pub id: String,
    pub name: String,
    pub dialog: bool,
    pub form: bool,
    pub heading: bool,
    /// The app says that it is meant for a password.
    pub password: bool,
    /// Whether its value can be changed. Nothing if it has none.
    pub writable: Option<bool>,
    pub invokes: bool,
    pub toggles: bool,
    pub expands: bool,
    pub several_lines: bool,
    /// A document that is a web page and no text to write in.
    pub page: bool,
    /// It has a text that others can read.
    pub offers_text: bool,
    /// Keys can go to it.
    pub takes_keys: bool,
    /// It says that nobody can change its text.
    pub locked: bool,
}

/// `inside` is the kind of what it is directly in.
pub fn kind(told: &Told, inside: i32) -> (Role, Part) {
    if told.dialog || matches!(told.aria.as_str(), "dialog" | "alertdialog") {
        return (Role::Dialog, Part::Dialog);
    }
    if told.form || told.aria == "form" {
        return (Role::Group, Part::Form);
    }
    if is_password(told) {
        return (Role::PasswordField, Part::Plain);
    }
    let in_rows = matches!(inside, is::LIST_ITEM | is::DATA_ITEM | is::TREE_ITEM);
    let role = match told.kind {
        is::MENU => return (Role::Group, Part::Menu),
        is::TOOL_BAR | is::APP_BAR => return (Role::Group, Part::Toolbar),
        is::DOCUMENT if told.page => return (Role::Group, Part::Page),
        is::LIST_ITEM | is::TREE_ITEM | is::DATA_ITEM => return (Role::Row, Part::Row),
        // Tables show their cells as fields that nobody can write in.
        is::EDIT if in_rows && told.writable != Some(true) => Role::Text,
        is::EDIT if finds_things(told) => return (Role::TextField, Part::Search),
        is::EDIT if told.several_lines => Role::TextArea,
        is::EDIT => Role::TextField,
        is::DOCUMENT if is_letter(told) => Role::TextArea,
        is::DOCUMENT => Role::Group,
        is::COMBO_BOX if told.writable == Some(true) && !only_picks(told) => {
            let part = if finds_things(told) {
                Part::Search
            } else {
                Part::Plain
            };
            return (Role::TextField, part);
        }
        is::COMBO_BOX => Role::PopUpButton,
        is::GROUP if is_time(told) => Role::TextField,
        is::BUTTON | is::CHECK_BOX
            if told.aria == "switch" || told.toggles && told.class == "ToggleSwitch" =>
        {
            Role::Switch
        }
        is::BUTTON if told.expands && !told.invokes => Role::PopUpButton,
        is::BUTTON | is::SPLIT_BUTTON => Role::Button,
        is::LINK => Role::Link,
        is::MENU_ITEM => Role::MenuItem,
        is::CHECK_BOX => Role::CheckBox,
        is::RADIO_BUTTON => Role::RadioButton,
        is::SLIDER | is::SPINNER => Role::Slider,
        is::TAB_ITEM => Role::Tab,
        is::LIST | is::TREE => Role::List,
        is::TABLE | is::DATA_GRID | is::CALENDAR => Role::Table,
        is::HEADER_ITEM => Role::Cell,
        // The text of a terminal calls itself a plain one, but keys go to it.
        is::TEXT if told.class == "TermControl" => Role::TextArea,
        is::TEXT if told.heading || told.aria == "heading" => Role::Heading,
        // A plain text has nothing in it, but code that does not say what it is can hold the field of an editor.
        is::TEXT if told.aria == "code" && told.name.trim().is_empty() => Role::Group,
        is::TEXT => Role::Text,
        is::IMAGE => Role::Image,
        is::GROUP | is::PANE | is::WINDOW | is::TAB | is::MENU_BAR => Role::Group,
        is::STATUS_BAR | is::HEADER | is::TITLE_BAR => Role::Group,
        _ => Role::Other,
    };
    let in_list = matches!(inside, is::LIST | is::TREE | is::TABLE | is::DATA_GRID);
    let is_row = matches!(told.aria.as_str(), "article" | "listitem" | "row");
    let part = if in_list || is_row {
        Part::Row
    } else {
        Part::Plain
    };
    (role, part)
}

/// Whether neither it nor what is in it tells anything that is not somewhere else too.
pub fn is_empty_shell(told: &Told) -> bool {
    matches!(
        told.kind,
        is::SCROLL_BAR | is::THUMB | is::SEPARATOR | is::TOOL_TIP
    ) || told.kind == is::MENU_BAR && told.id == "SystemMenuBar"
}

/// Whether a document is a text to write in. Some letter apps offer theirs only as a text and do not say whether it can be
/// written. Then it can, unless they say that it is only to be read.
fn is_letter(told: &Told) -> bool {
    let seems_so = told.offers_text && told.takes_keys && !told.locked;
    told.writable.unwrap_or(seems_so)
}

/// Also fields that show what is typed but are meant for a password.
pub fn is_password(told: &Told) -> bool {
    let field = match told.kind {
        is::EDIT | is::COMBO_BOX => true,
        // The name of a page or of a file to read is no name of a field.
        is::DOCUMENT => !told.page && is_letter(told),
        _ => false,
    };
    let name = told.name.to_lowercase();
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    told.password || field && words.any(|it| matches!(it, "password" | "passcode" | "passphrase"))
}

/// Whether this is a field for a time on a web page. Browsers call it a group, but its value can be written.
fn is_time(told: &Told) -> bool {
    told.aria == "group" && told.writable == Some(true) && !told.offers_text
}

/// Whether this is a list on a web page in which one can choose and not type. Only the fields of a page have a text of their own.
fn only_picks(told: &Told) -> bool {
    !told.aria.is_empty() && !told.offers_text
}

/// Whether the field to type in may be inside it. Older pages say of what is around a field that it is the list. Keys cannot go there,
/// but neither can they go to a list that is switched off.
pub fn may_hold_a_field(told: &Told) -> bool {
    told.kind == is::COMBO_BOX && only_picks(told) && !told.takes_keys
}

fn finds_things(told: &Told) -> bool {
    told.aria == "searchbox" || told.class == SEARCH || is_called_a_search(told)
}

fn is_called_a_search(told: &Told) -> bool {
    let name = told.name.to_lowercase();
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    let first = words.find(|it| !it.is_empty());
    matches!(first, Some("search" | "find" | "filter"))
}

/// The name of a control. `searches` is whether it is in something that holds a search, see below.
pub fn name(told: &Told, searches: bool) -> String {
    let is_field = told.kind == is::EDIT && !is_password(told);
    let is_foreign = is_field && (searches || told.class == SEARCH) && !is_called_a_search(told);
    match told.name.trim() {
        "" if is_foreign => "Search".into(),
        own if is_foreign => format!("Search ({own})"),
        _ => told.name.clone(),
    }
}

/// The field for searching in the old folders, in the control panel and in the windows for choosing a file.
const SEARCH: &str = "SearchEditBox";

/// Folders of Windows call their field for searching in the language of Windows, and what is around it the same everywhere.
pub fn holds_a_search(told: &Told) -> bool {
    told.id == "FileExplorerSearchBox"
}

/// The buttons in the corner of a window are named in the language of Windows, and "Close" alone could be anything.
pub fn window_button(id: &str, inside: i32) -> Option<&'static str> {
    if inside != is::TITLE_BAR {
        return None;
    }
    match id {
        "Close" => Some("Close window"),
        "Minimize" | "Minimize-Restore" => Some("Minimize window"),
        "Maximize" | "Maximize-Restore" | "Restore" => Some("Zoom window"),
        _ => None,
    }
}

pub fn is_window_button(name: &str) -> bool {
    matches!(name, "Close window" | "Minimize window" | "Zoom window")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(kind: i32) -> Told {
        Told {
            kind,
            ..Told::default()
        }
    }

    fn field(name: &str) -> Told {
        Told {
            name: name.into(),
            writable: Some(true),
            ..told(is::EDIT)
        }
    }

    #[test]
    fn a_password_field_is_known_by_its_kind_or_by_its_name() {
        let secret = Told {
            password: true,
            ..field("")
        };
        assert_eq!(kind(&secret, 0).0, Role::PasswordField);
        for name in [
            "Password",
            "New password",
            "Confirm Password:",
            "Your passcode",
            "Passphrase",
        ] {
            assert_eq!(kind(&field(name), 0).0, Role::PasswordField, "{name}");
        }
        assert_eq!(kind(&field("Name"), 0).0, Role::TextField);
        let button = Told {
            name: "Forgot password".into(),
            ..told(is::BUTTON)
        };
        assert!(!is_password(&button));
    }

    /// The folders of Windows put a picture in front of the name, and other languages have other words.
    #[test]
    fn a_field_to_search_is_known_in_every_language() {
        let part = |told: &Told| kind(told, 0);
        let search = (Role::TextField, Part::Search);
        assert_eq!(part(&field("\u{e721} Search Web")), search);
        assert_eq!(part(&field("Research")), (Role::TextField, Part::Plain));
        let classic = Told {
            class: "SearchEditBox".into(),
            ..field("Suchfeld")
        };
        assert_eq!(part(&classic), search);
        assert_eq!(name(&classic, false), "Search (Suchfeld)");
        assert_eq!(
            name(&field("Web durchsuchen"), true),
            "Search (Web durchsuchen)"
        );
        assert_eq!(name(&field(""), true), "Search");
        // These say it themselves, or are no such field.
        assert_eq!(name(&field("Search Web"), true), "Search Web");
        assert_eq!(name(&field("Name"), false), "Name");
        let clear = Told {
            name: "Löschen".into(),
            ..told(is::BUTTON)
        };
        assert_eq!(name(&clear, true), "Löschen");
        let secret = Told {
            password: true,
            ..field("Kennwort")
        };
        assert_eq!(name(&secret, true), "Kennwort");
        let folder = |id: &str| Told {
            id: id.into(),
            ..told(is::GROUP)
        };
        assert!(holds_a_search(&folder("FileExplorerSearchBox")));
        assert!(!holds_a_search(&folder("PART_AutoSuggestBox")));
    }

    #[test]
    fn a_password_field_that_is_named_like_a_search_or_has_several_lines_stays_one() {
        let search = Told {
            password: true,
            several_lines: true,
            ..field("Search")
        };
        assert_eq!(kind(&search, 0).0, Role::PasswordField);
        // Also in a table, where fields are usually only cells.
        for cell in [
            Told {
                password: true,
                writable: None,
                ..field("")
            },
            Told {
                writable: Some(false),
                ..field("Password")
            },
        ] {
            assert_eq!(kind(&cell, is::DATA_ITEM).0, Role::PasswordField);
        }
    }

    #[test]
    fn a_page_about_passwords_is_still_a_page() {
        let page = Told {
            name: "Reset your password".into(),
            page: true,
            ..told(is::DOCUMENT)
        };
        assert_eq!(kind(&page, 0).1, Part::Page);
    }

    #[test]
    fn a_dialog_is_known_in_apps_and_on_web_pages() {
        let named = |aria: &str| Told {
            aria: aria.into(),
            ..told(is::GROUP)
        };
        let window = Told {
            dialog: true,
            ..told(is::WINDOW)
        };
        for it in [named("dialog"), named("alertdialog"), window] {
            assert_eq!(kind(&it, 0), (Role::Dialog, Part::Dialog));
        }
        // A window inside another one, such as a document in an older app.
        assert_eq!(kind(&told(is::WINDOW), 0), (Role::Group, Part::Plain));
    }

    #[test]
    fn whatever_stands_directly_in_a_list_is_a_row() {
        for item in [is::LIST_ITEM, is::TREE_ITEM, is::DATA_ITEM] {
            assert_eq!(kind(&told(item), is::LIST), (Role::Row, Part::Row));
        }
        assert_eq!(kind(&told(is::GROUP), is::LIST), (Role::Group, Part::Row));
        assert_eq!(kind(&told(is::LINK), is::LIST), (Role::Link, Part::Row));
        assert_eq!(kind(&told(is::GROUP), is::GROUP).1, Part::Plain);
    }

    #[test]
    fn a_cell_that_nobody_can_write_in_is_text_and_one_that_can_be_changed_is_a_field() {
        let cell = |writable| Told {
            writable: Some(writable),
            ..told(is::EDIT)
        };
        assert_eq!(kind(&cell(false), is::LIST_ITEM).0, Role::Text);
        assert_eq!(kind(&cell(true), is::LIST_ITEM).0, Role::TextField);
        // A field that is only locked at the moment is still a field.
        assert_eq!(kind(&cell(false), is::GROUP).0, Role::TextField);
    }

    #[test]
    fn a_list_to_choose_from_is_no_field_unless_one_can_write_in_it() {
        let combo = |writable| Told {
            writable: Some(writable),
            expands: true,
            ..told(is::COMBO_BOX)
        };
        assert_eq!(kind(&combo(false), 0).0, Role::PopUpButton);
        assert_eq!(kind(&combo(true), 0).0, Role::TextField);
    }

    /// Browsers say of every such list on a page that its value can be written, and nobody can type into it.
    #[test]
    fn a_list_to_choose_from_on_a_page_is_no_field_unless_it_has_a_text() {
        let combo = |offers_text| Told {
            writable: Some(true),
            expands: true,
            aria: "combobox".into(),
            offers_text,
            ..told(is::COMBO_BOX)
        };
        assert_eq!(kind(&combo(false), 0).0, Role::PopUpButton);
        assert_eq!(kind(&combo(true), 0).0, Role::TextField);
    }

    /// Browsers say that a field for a day is one to type in, and that one for a time is a group.
    #[test]
    fn a_field_for_a_time_on_a_page_is_a_field() {
        let time = |writable, offers_text| Told {
            writable,
            offers_text,
            aria: "group".into(),
            ..told(is::GROUP)
        };
        assert_eq!(kind(&time(Some(true), false), 0).0, Role::TextField);
        // Browsers say of the choices in a form, too, that their value can be written.
        let choices = Told {
            aria: "radiogroup".into(),
            ..time(Some(true), false)
        };
        for other in [
            time(None, false),
            time(Some(false), false),
            time(Some(true), true),
            choices,
        ] {
            assert_eq!(kind(&other, 0).0, Role::Group);
        }
    }

    /// Browsers call it a plain text. Code editors made of web pages have the field with the whole file in it.
    #[test]
    fn a_part_of_a_page_that_holds_code_can_have_a_field_in_it() {
        let part = |aria: &str, name: &str| Told {
            aria: aria.into(),
            name: name.into(),
            ..told(is::TEXT)
        };
        assert_eq!(
            kind(&part("code", ""), is::GROUP),
            (Role::Group, Part::Plain)
        );
        // One with a name tells enough and stays one text.
        for (aria, name) in [("code", "let moon = 1;"), ("", ""), ("text", "")] {
            assert_eq!(kind(&part(aria, name), is::GROUP).0, Role::Text, "{aria}");
        }
    }

    #[test]
    fn a_document_is_a_page_or_a_text_to_write_in() {
        let page = Told {
            page: true,
            ..told(is::DOCUMENT)
        };
        assert_eq!(kind(&page, 0), (Role::Group, Part::Page));
        let letter = Told {
            writable: Some(true),
            ..told(is::DOCUMENT)
        };
        assert_eq!(kind(&letter, 0), (Role::TextArea, Part::Plain));
        assert_eq!(kind(&told(is::DOCUMENT), 0).0, Role::Group);
    }

    /// Some letter apps say much about their text, but not whether a value can be written, because it is more than a value.
    #[test]
    fn a_letter_that_does_not_say_whether_it_can_be_written_is_a_text_to_write_in() {
        let letter = Told {
            offers_text: true,
            takes_keys: true,
            ..told(is::DOCUMENT)
        };
        assert_eq!(kind(&letter, 0), (Role::TextArea, Part::Plain));
        type Change = fn(&mut Told);
        // A file to read, a picture, and something that never has the focus.
        let others: [Change; 4] = [
            |it| it.locked = true,
            |it| it.writable = Some(false),
            |it| it.offers_text = false,
            |it| it.takes_keys = false,
        ];
        for change in others {
            let mut other = letter.clone();
            change(&mut other);
            assert_eq!(kind(&other, 0).0, Role::Group, "{other:?}");
        }
        let page = Told {
            page: true,
            ..letter.clone()
        };
        assert_eq!(kind(&page, 0), (Role::Group, Part::Page));
        // What is in it would be read otherwise.
        let secret = Told {
            name: "Password".into(),
            ..letter
        };
        assert_eq!(kind(&secret, 0).0, Role::PasswordField);
    }

    #[test]
    fn special_buttons_are_told_apart() {
        let button = told(is::BUTTON);
        let switch = Told {
            toggles: true,
            class: "ToggleSwitch".into(),
            ..button.clone()
        };
        assert_eq!(kind(&switch, 0).0, Role::Switch);
        let menu = Told {
            expands: true,
            ..button.clone()
        };
        assert_eq!(kind(&menu, 0).0, Role::PopUpButton);
        let both = Told {
            invokes: true,
            ..menu
        };
        assert_eq!(kind(&both, 0).0, Role::Button);
        assert_eq!(kind(&told(50999), 0).0, Role::Other);
    }

    #[test]
    fn the_buttons_of_the_window_are_not_mistaken_for_buttons_of_the_app() {
        assert_eq!(window_button("Close", is::TITLE_BAR), Some("Close window"));
        assert_eq!(window_button("Close", is::GROUP), None);
        assert_eq!(window_button("Help", is::TITLE_BAR), None);
    }
}
