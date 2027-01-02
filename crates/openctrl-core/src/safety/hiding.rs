//! What may be in no picture of the screen that openctrl takes for the person.

use super::decision::Decision;
use super::judge::{Judge, is_secret};
use super::{Rules, Told};
use crate::action::Action;
use crate::screen::{Control, Role, Running, Target, Unreadable, Window};

impl Rules {
    /// Why this window may be in no picture, in words for the person. Nothing if it may.
    ///
    /// These are the rules for a picture of one app, so that a picture of everything is no way around them: openctrl's own
    /// windows, password managers, and what the person hid.
    pub fn hides(&self, app: &Running, window: Option<&Window>) -> Option<String> {
        let action = Action::Photograph(app.name.clone(), None);
        let target = Target {
            app: app.clone(),
            window: window.cloned(),
            ..Target::default()
        };
        let judge = Judge {
            rules: self,
            action: &action,
            target: &target,
            told: &Told::default(),
        };
        match judge.app().and(|| judge.page()) {
            Decision::Never(why) => Some(why),
            _ => None,
        }
    }

    /// The same for a window that is only somewhere in the picture, such as behind the others. Many browsers do not tell the
    /// address of a page in the background. That hides it only from somebody who has hidden something, or half of the screen
    /// would be missing for everybody else.
    pub fn hides_in_background(&self, window: &Window) -> Option<String> {
        if self.hidden.is_empty() && window.address == Some(Err(Unreadable)) {
            return self.hides(&window.app, None);
        }
        self.hides(&window.app, Some(window))
    }
}

/// Whether nobody else may read what stands in it.
pub(crate) fn holds_a_secret(role: Role, name: &str) -> bool {
    let control = Control {
        role,
        name: name.into(),
        ..Control::default()
    };
    role == Role::PasswordField || is_secret(&control)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, id: &str) -> Running {
        Running {
            name: name.into(),
            id: id.into(),
            pid: 7,
        }
    }

    fn browser(address: Result<&str, Unreadable>) -> Window {
        Window {
            app: app("Browser", "com.example.browser"),
            title: "Page".into(),
            address: Some(address.map(Into::into)),
            ..Window::default()
        }
    }

    fn rules(hidden: &[&str]) -> Rules {
        Rules {
            hidden: hidden.iter().map(ToString::to_string).collect(),
            agent: None,
        }
    }

    /// From the lists of openctrl itself, so that no name of a company is needed here.
    fn of_kind(title: &str, list: &'static str) -> &'static str {
        let after = list.split(title).nth(1).expect("the list has this part");
        let mut lines = after.lines().skip(1);
        let line = lines.find(|line| !line.trim().is_empty() && !line.starts_with('#'));
        let entry = line.and_then(|line| line.split([',', ' ']).find(|it| !it.is_empty()));
        entry.expect("the part is not empty")
    }

    #[test]
    fn password_managers_and_openctrl_itself_are_in_no_picture() {
        let list = include_str!("places.txt");
        for kind in ["[apps: passwords]", "[apps: wallets]", "[apps: codes]"] {
            let id = of_kind(kind, list);
            assert!(rules(&[]).hides(&app("Some", id), None).is_some(), "{kind}");
        }
        for kind in ["[sites: passwords]", "[sites: codes]"] {
            let page = format!("https://{}/", of_kind(kind, list));
            let window = browser(Ok(&page));
            assert!(
                rules(&[]).hides(&window.app, Some(&window)).is_some(),
                "{kind}"
            );
            assert!(rules(&[]).hides_in_background(&window).is_some(), "{kind}");
        }
        let own = app("openctrl", "io.github.marketcalls.openctrl");
        assert!(rules(&[]).hides(&own, None).is_some());
    }

    /// The guide promises it.
    #[test]
    fn banks_and_brokers_are_in_no_picture() {
        let list = include_str!("places.txt");
        let bank = app("Some", of_kind("[apps: money]", list));
        assert!(rules(&[]).hides(&bank, None).is_some());
        let page = format!("https://{}/", of_kind("[sites: money]", list));
        let window = browser(Ok(&page));
        assert!(rules(&[]).hides(&window.app, Some(&window)).is_some());
        assert!(rules(&[]).hides_in_background(&window).is_some());
    }

    #[test]
    fn what_the_person_hid_is_in_no_picture() {
        let hidden = rules(&["com.example.diary", "private.example.com"]);
        let diary = app("Diary", "com.example.diary");
        assert_eq!(
            hidden.hides(&diary, None).as_deref(),
            Some("You hid this app from openctrl.")
        );
        let page = browser(Ok("https://private.example.com/today"));
        assert_eq!(
            hidden.hides(&page.app, Some(&page)).as_deref(),
            Some("You hid this website from openctrl.")
        );
        let other = browser(Ok("https://example.org/"));
        assert_eq!(hidden.hides(&other.app, Some(&other)), None);
        assert_eq!(rules(&[]).hides(&diary, None), None);
    }

    #[test]
    fn everything_else_may_be_in_a_picture() {
        for (name, id) in [
            ("Notes", "com.example.notes"),
            ("Terminal", "com.apple.Terminal"),
            // The system knows no id of it. In front openctrl would ask.
            ("Something", ""),
        ] {
            assert_eq!(rules(&[]).hides(&app(name, id), None), None, "{name}");
        }
    }

    #[test]
    fn a_page_without_an_address_counts_only_for_who_hid_something() {
        let window = browser(Err(Unreadable));
        assert_eq!(rules(&[]).hides_in_background(&window), None);
        assert!(
            rules(&["private.example.com"])
                .hides_in_background(&window)
                .is_some()
        );
        // In front, openctrl can wait until it knows the page.
        assert!(rules(&[]).hides(&window.app, Some(&window)).is_some());
    }

    #[test]
    fn a_field_for_something_secret_is_known_by_its_kind_or_name() {
        assert!(holds_a_secret(Role::PasswordField, ""));
        assert!(holds_a_secret(Role::TextField, "Security code"));
        assert!(!holds_a_secret(Role::TextField, "City"));
        assert!(!holds_a_secret(Role::Button, "Show password"));
    }
}
