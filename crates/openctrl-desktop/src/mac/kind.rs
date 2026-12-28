//! What the roles and texts of macOS mean for openctrl.

use openctrl_core::screen::Role;

/// What something is for the things inside and around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Part {
    /// An open menu.
    Menu,
    Dialog,
    Form,
    Toolbar,
    /// A web page, also one inside another.
    Page,
    /// Of a list or a table.
    Row,
    /// A field that finds things and sends nothing.
    Search,
    #[default]
    Plain,
}

/// `inside` is the role of what it is directly in.
pub fn kind(role: &str, subrole: &str, inside: &str) -> (Role, Part) {
    let role = match (role, subrole) {
        ("AXSheet" | "AXPopover", _)
        | (
            _,
            "AXDialog"
            | "AXSystemDialog"
            | "AXApplicationDialog"
            | "AXApplicationAlertDialog"
            | "AXApplicationAlert",
        ) => return (Role::Dialog, Part::Dialog),
        ("AXMenu", _) => return (Role::Group, Part::Menu),
        ("AXToolbar", _) => return (Role::Group, Part::Toolbar),
        ("AXWebArea", _) => return (Role::Group, Part::Page),
        ("AXForm", _) | (_, "AXLandmarkForm" | "AXForm") => return (Role::Group, Part::Form),
        ("AXTextField", "AXSearchField") => return (Role::TextField, Part::Search),
        (_, "AXSwitch") => Role::Switch,
        (_, "AXTabButton") => Role::Tab,
        (_, "AXSecureTextField") => Role::PasswordField,
        ("AXButton" | "AXDisclosureTriangle" | "AXDockItem", _) => Role::Button,
        ("AXLink", _) => Role::Link,
        ("AXMenuItem" | "AXMenuBarItem", _) => Role::MenuItem,
        ("AXCheckBox", _) => Role::CheckBox,
        ("AXRadioButton", _) => Role::RadioButton,
        ("AXPopUpButton" | "AXMenuButton", _) => Role::PopUpButton,
        ("AXSlider" | "AXIncrementor", _) => Role::Slider,
        ("AXTextField" | "AXComboBox" | "AXDateField" | "AXTimeField", _) => Role::TextField,
        ("AXTextArea", _) => Role::TextArea,
        ("AXList" | "AXOutline", _) => Role::List,
        ("AXTable" | "AXGrid", _) => Role::Table,
        ("AXRow", _) => return (Role::Row, Part::Row),
        ("AXCell", _) => Role::Cell,
        ("AXHeading", _) => Role::Heading,
        ("AXStaticText", _) => Role::Text,
        ("AXImage", _) => Role::Image,
        ("AXGroup" | "AXWindow" | "AXScrollArea" | "AXSplitGroup" | "AXTabGroup", _)
        | ("AXRadioGroup" | "AXLayoutArea" | "AXMenuBar", _) => Role::Group,
        _ => Role::Other,
    };
    let in_list = matches!(inside, "AXList" | "AXTable" | "AXOutline" | "AXGrid");
    let part = if in_list || subrole == "AXDocumentArticle" {
        Part::Row
    } else {
        Part::Plain
    };
    (role, part)
}

/// Whether neither it nor what is in it tells anything that is not somewhere else too.
pub fn is_empty_shell(role: &str) -> bool {
    matches!(
        role,
        "AXScrollBar" | "AXColumn" | "AXValueIndicator" | "AXSplitter" | "AXGrowArea" | "AXRuler"
    )
}

/// The texts that an app gives for one control.
#[derive(Clone, Debug, Default)]
pub struct Words {
    pub title: String,
    pub description: String,
    /// Of the text beside it that belongs to it.
    pub label: String,
    pub placeholder: String,
    pub help: String,
}

impl Words {
    /// What a person would call it, and everything else that the app says about it.
    pub fn name_and_hint(&self) -> (String, String) {
        let all = [
            &self.title,
            &self.label,
            &self.description,
            &self.placeholder,
            &self.help,
        ];
        let mut all = all.into_iter().filter(|it| !it.trim().is_empty());
        let name = all.next().cloned().unwrap_or_default();
        let mut others: Vec<&str> = Vec::new();
        for other in all.map(|it| it.trim()) {
            if other != name.trim() && !others.contains(&other) {
                others.push(other);
            }
        }
        (name, others.join(" "))
    }
}

/// Also fields that show what is typed but are meant for a password.
pub fn is_password(role: Role, subrole: &str, name: &str) -> bool {
    let field = matches!(role, Role::TextField | Role::TextArea | Role::PasswordField);
    let name = name.to_lowercase();
    let mut words = name.split(|c: char| !c.is_alphanumeric());
    subrole == "AXSecureTextField"
        || field && words.any(|it| matches!(it, "password" | "passcode" | "passphrase"))
}

/// A field whose content nobody else may see. Wider than `is_password`, for texts that are only compared or shown and not
/// needed.
pub fn is_secret(name: &str) -> bool {
    const SECRET: [&str; 14] = [
        "password",
        "passcode",
        "passphrase",
        "pin",
        "otp",
        "cvv",
        "cvc",
        "security code",
        "recovery key",
        "recovery phrase",
        "secret key",
        "private key",
        "one time code",
        "verification code",
    ];
    let name = name.to_lowercase();
    let words = name.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|it| !it.is_empty()).collect();
    let words = format!(" {} ", words.join(" "));
    SECRET.iter().any(|it| words.contains(&format!(" {it} ")))
}

/// What a text has in the place of something that is no text, such as a person in the line for who gets a message.
pub const STAND_IN: char = '\u{fffc}';

/// Whether this content of a field leaves something out that stands in the field.
pub fn stands_for_more(content: &str) -> bool {
    content.trim().is_empty() || content.contains(STAND_IN)
}

/// In one line, without signs that a person cannot see, and at most this many characters.
pub fn tidy(text: &str, most: usize) -> String {
    let seen = text.chars().filter(|c| !is_hidden(*c)).collect::<String>();
    cut(&seen.split_whitespace().collect::<Vec<_>>().join(" "), most)
}

/// The beginning, with a sign that there is more.
pub fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}\u{2026}", &text[..end]),
        None => text.into(),
    }
}

/// Signs without a shape, and those that turn the direction of the letters after them.
fn is_hidden(c: char) -> bool {
    c.is_control() && !c.is_whitespace()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}')
        || matches!(c, '\u{2060}'..='\u{2069}' | '\u{feff}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_field_is_known_by_its_kind_or_by_its_name() {
        assert!(is_password(Role::TextField, "AXSecureTextField", ""));
        for name in [
            "Password",
            "New password",
            "Confirm Password:",
            "Your passcode",
            "Passphrase",
        ] {
            assert!(is_password(Role::TextField, "", name), "{name}");
        }
        assert!(!is_password(Role::TextField, "", "Name"));
        assert!(!is_password(Role::Button, "", "Forgot password"));
        assert!(!is_password(Role::Text, "", "Password"));
    }

    #[test]
    fn a_field_for_something_secret_is_known_by_its_name() {
        for name in [
            "CVV",
            "Security code",
            "PIN:",
            "One-time code",
            "Recovery phrase",
        ] {
            assert!(is_secret(name), "{name}");
        }
        for name in ["", "Name", "Shipping", "Code", "Opinion", "Key"] {
            assert!(!is_secret(name), "{name}");
        }
    }

    #[test]
    fn a_dialog_is_known_in_apps_and_on_web_pages() {
        for (role, subrole) in [
            ("AXSheet", ""),
            ("AXWindow", "AXDialog"),
            ("AXWindow", "AXSystemDialog"),
            ("AXPopover", ""),
            ("AXGroup", "AXApplicationDialog"),
            ("AXGroup", "AXApplicationAlertDialog"),
        ] {
            let found = kind(role, subrole, "AXWindow");
            assert_eq!(found, (Role::Dialog, Part::Dialog), "{role} {subrole}");
        }
        assert_eq!(kind("AXWindow", "AXStandardWindow", "").1, Part::Plain);
    }

    #[test]
    fn whatever_stands_directly_in_a_list_is_a_row() {
        assert_eq!(
            kind("AXRow", "AXTableRow", "AXTable"),
            (Role::Row, Part::Row)
        );
        assert_eq!(kind("AXGroup", "", "AXList"), (Role::Group, Part::Row));
        assert_eq!(kind("AXLink", "", "AXList"), (Role::Link, Part::Row));
        assert_eq!(kind("AXGroup", "AXDocumentArticle", "AXGroup").1, Part::Row);
        assert_eq!(kind("AXGroup", "", "AXGroup").1, Part::Plain);
        // The columns of a table repeat what is in its rows.
        assert!(is_empty_shell("AXColumn"));
    }

    #[test]
    fn special_buttons_are_told_apart() {
        assert_eq!(kind("AXCheckBox", "AXSwitch", "").0, Role::Switch);
        assert_eq!(kind("AXRadioButton", "AXTabButton", "").0, Role::Tab);
        assert_eq!(kind("AXTextField", "AXSearchField", "").1, Part::Search);
        assert_eq!(
            kind("AXTextField", "AXSecureTextField", "").0,
            Role::PasswordField
        );
        assert_eq!(kind("AXSomethingNew", "", "").0, Role::Other);
    }

    #[test]
    fn a_name_comes_from_the_first_text_that_there_is_and_nothing_gets_lost() {
        let words = Words {
            title: String::new(),
            description: "Bin".into(),
            help: "Delete this message for ever".into(),
            ..Words::default()
        };
        assert_eq!(
            words.name_and_hint(),
            ("Bin".into(), "Delete this message for ever".into())
        );
        let words = Words {
            placeholder: "Name of the file".into(),
            ..Words::default()
        };
        assert_eq!(
            words.name_and_hint(),
            ("Name of the file".into(), String::new())
        );
        assert_eq!(
            Words::default().name_and_hint(),
            (String::new(), String::new())
        );
    }

    #[test]
    fn a_name_cannot_hide_anything_in_signs_that_nobody_sees() {
        assert_eq!(tidy("  Save \n  as\t…\u{200b} ", 50), "Save as …");
        assert_eq!(tidy("De\u{200d}le\u{2060}te", 50), "Delete");
        // Would turn the letters after it around.
        assert_eq!(tidy("Send\u{202e}lecnaC", 50), "SendlecnaC");
        assert_eq!(tidy("Grüße", 3), "Grü…");
        assert_eq!(tidy("Grüße", 5), "Grüße");
    }
}
