//! Where an action would land: which app, which website, which page of the settings, and whether commands are run there.

use super::decision::{Decision, ask, never};
use super::judge::{Judge, says};
use super::names::{self, shown};
use super::place_of;
use super::places::{self, Page, Place};
use crate::action::Action;
use crate::screen::{Control, Role};

const OWN: &str = "io.github.marketcalls.openctrl";
const SETTINGS: &str = "com.apple.systempreferences";

impl Judge<'_> {
    /// Everything about the apps it would reach.
    pub fn app(&self) -> Decision {
        let window = self.target.window.as_ref().map(|window| &window.app);
        let mut decision = Decision::Go;
        for app in [Some(&self.target.app), window].into_iter().flatten() {
            decision = decision.and(|| self.app_with(&app.id));
        }
        decision.and(|| self.known_app())
    }

    fn app_with(&self, id: &str) -> Decision {
        // Also openctrl.dev and whatever else begins with it.
        if id.trim().to_lowercase().starts_with(OWN) {
            return never("openctrl does not touch its own windows.");
        }
        let agent = self.rules.agent_runs_in.as_deref();
        if agent.is_some_and(|agent| places::is_app(id, agent)) {
            return never(
                "The app that your coding agent runs in is off limits, so that it cannot approve itself.",
            );
        }
        if self
            .rules
            .hidden
            .iter()
            .any(|entry| places::is_app(id, entry))
        {
            return never("You hid this app from openctrl.");
        }
        let allowed = |id| {
            self.rules
                .allowed_messengers
                .iter()
                .any(|entry| places::is_app(id, entry))
        };
        match places::app(id) {
            Some(Place::Commands) if self.only_looks() => Decision::Go,
            Some(Place::Commands) => match self.action {
                Action::CloseApp(name) => ask(
                    format!("Quit {}?", shown(name, 40)),
                    "Whatever still runs in it will end.".into(),
                    "Quit",
                    true,
                ),
                _ => never("openctrl does not type or press anything where commands are run."),
            },
            Some(Place::Messengers) if allowed(id) => Decision::Go,
            place => refused(place),
        }
    }

    /// An app that the system knows no id of may be anything.
    fn known_app(&self) -> Decision {
        let app = &self.target.app;
        let reaches_none = matches!(
            self.action,
            Action::OpenUrl(_) | Action::WaitFor(..) | Action::Adjust(_)
        );
        let same = match self.action {
            Action::OpenApp(name) | Action::CloseApp(name) => related(name, &app.name),
            _ => true,
        };
        if reaches_none || (same && !app.id.trim().is_empty()) {
            return Decision::Go;
        }
        let name = match self.action {
            Action::OpenApp(name) | Action::CloseApp(name) => name,
            _ => &app.name,
        };
        ask(
            format!("Use \u{201c}{}\u{201d}?", shown(name, 40)),
            "openctrl cannot tell for certain which app this is.".into(),
            "Use it",
            false,
        )
    }

    /// Everything about the website, or the page of the system settings.
    pub fn page(&self) -> Decision {
        if let Action::OpenUrl(address) = self.action {
            return self.site(address.host()).and(|| self.window());
        }
        self.window()
    }

    fn window(&self) -> Decision {
        let Some(window) = &self.target.window else {
            return Decision::Go;
        };
        let address = match &window.address {
            Some(Err(_)) => return unreadable(),
            Some(Ok(address)) => address,
            None if self.in_settings() => return self.settings_page(&window.title),
            None => return Decision::Go,
        };
        let inner = self.target.inner_pages.iter();
        inner.fold(self.page_at(address), |found, page| {
            found.and(|| {
                page.as_deref()
                    .map_or_else(|_| unreadable(), |page| self.page_at(page))
            })
        })
    }

    fn page_at(&self, address: &str) -> Decision {
        match places::page(address) {
            Page::Web(host) => self.site(&host),
            Page::Plain => Decision::Go,
            Page::Unreadable => unreadable(),
            Page::Closed => never(
                "openctrl stays away from browser extensions, and from browser pages about passwords, privacy and accounts.",
            ),
            Page::Browser if self.only_looks() => Decision::Go,
            Page::Browser => ask(
                "Change something in the browser itself?".into(),
                shown(address, 200),
                "Go on",
                false,
            ),
        }
    }

    pub fn site(&self, host: &str) -> Decision {
        if self
            .rules
            .hidden
            .iter()
            .any(|entry| places::is_site(host, entry))
        {
            return never("You hid this website from openctrl.");
        }
        let mut allowed = self.rules.allowed_messengers.iter();
        match places::site(host) {
            Some(Place::Messengers) if allowed.any(|entry| places::is_site(host, entry)) => {
                Decision::Go
            }
            place => refused(place),
        }
    }

    pub fn in_messenger(&self) -> bool {
        let app = places::app(&self.target.app.id) == Some(Place::Messengers);
        app || self
            .host()
            .is_some_and(|host| places::site(&host) == Some(Place::Messengers))
    }

    pub fn in_editor(&self) -> bool {
        places::app(&self.target.app.id) == Some(Place::Editors)
    }

    pub fn in_launcher(&self) -> bool {
        places::app(&self.target.app.id) == Some(Place::Launchers)
    }

    pub fn in_browser(&self) -> bool {
        self.target
            .window
            .as_ref()
            .is_some_and(|window| window.address.is_some())
    }

    /// Of the page and of every page inside it that the control is in.
    pub fn hosts(&self) -> Vec<String> {
        let pages = self.target.inner_pages.iter().flatten();
        let inner = pages.filter_map(|page| match places::page(page) {
            Page::Web(host) => Some(host),
            _ => None,
        });
        self.host().into_iter().chain(inner).collect()
    }

    /// Every place that an input would reach, as `Told` names them. Empty if nobody knows.
    pub fn places(&self) -> Vec<String> {
        let hosts = self.hosts();
        if hosts.is_empty() {
            place_of(&self.target.app, self.target.window.as_ref())
                .into_iter()
                .collect()
        } else {
            hosts
        }
    }

    pub fn reaches_only(&self, known: impl Fn(&str) -> bool) -> bool {
        let places = self.places();
        !places.is_empty() && places.iter().all(|place| known(place))
    }

    pub fn host(&self) -> Option<String> {
        let address = self.target.window.as_ref()?.address.as_ref()?;
        match places::page(address.as_ref().ok()?) {
            Page::Web(host) => Some(host),
            _ => None,
        }
    }

    /// Changes nothing, not even by accident.
    fn only_looks(&self) -> bool {
        matches!(
            self.action,
            Action::OpenApp(_)
                | Action::FocusWindow(_)
                | Action::Arrange(..)
                | Action::Adjust(_)
                | Action::Hover(_)
                | Action::Scroll { .. }
                | Action::ReadText(_)
                | Action::WaitFor(..)
        )
    }

    // The system settings

    pub fn in_settings(&self) -> bool {
        places::is_app(&self.target.app.id, SETTINGS)
    }

    /// Only pages that are known to be harmless. Pages about privacy are too many to list, and some of them have the same name
    /// as other pages.
    fn settings_page(&self, title: &str) -> Decision {
        let goes_to = self.named_in_action();
        if goes_to
            .iter()
            .any(|name| is_settings_page(&CLOSED_PAGES, name))
        {
            return never(
                "openctrl stays away from the settings for security, privacy, passwords and accounts.",
            );
        }
        // Whoever stands on a closed page must be able to leave it.
        let navigates = match self.action {
            Action::Press(_) => {
                let role = self.target.control.as_ref().map(|control| control.role);
                matches!(role, Some(Role::Row | Role::Cell))
            }
            Action::Menu(_) => true,
            _ => false,
        };
        let leaves = navigates
            && goes_to
                .last()
                .is_some_and(|name| is_settings_page(&OPEN_PAGES, name));
        let app = matches!(self.action, Action::OpenApp(_) | Action::CloseApp(_));
        if leaves || is_settings_page(&OPEN_PAGES, title) || app {
            Decision::Go
        } else {
            never(
                "openctrl only works on settings pages that it knows, and stays away from security, privacy, passwords and \
                 accounts.",
            )
        }
    }

    fn named_in_action(&self) -> Vec<&str> {
        let control = self
            .target
            .control
            .iter()
            .map(|control| control.name.as_str());
        match self.action {
            Action::Menu(path) => path.iter().map(String::as_str).chain(control).collect(),
            Action::Key(..) => self
                .target
                .menu_item
                .iter()
                .map(String::as_str)
                .chain(control)
                .collect(),
            _ => control.collect(),
        }
    }

    // Commands

    /// Terminals inside editors, and the consoles for developers in browsers.
    pub fn commands(&self) -> Decision {
        if self.only_looks() || matches!(self.action, Action::OpenUrl(_) | Action::CloseApp(_)) {
            return Decision::Go;
        }
        let title = self
            .target
            .window
            .as_ref()
            .map(|window| names::read(&window.title).words.join(" "));
        let title = title.unwrap_or_default();
        // Only at the start, because an article can be about them.
        let consoles = [
            "devtools",
            "web inspector",
            "developer tools",
            "browser console",
        ];
        let console = consoles.iter().any(|name| title.starts_with(name));
        let field = [&self.target.control, &self.target.drop];
        let field = field
            .into_iter()
            .flatten()
            .any(|control| self.runs_commands(control));
        let menu = self.named_in_action();
        let menu: Vec<_> = menu.iter().map(|name| names::read(name).words).collect();
        let opens = menu.iter().any(|name| says(name, &COMMAND_MENUS))
            || (self.in_editor()
                && menu
                    .iter()
                    .any(|name| says(name, &["terminal", "command palette"])));
        if console || field || opens {
            never("openctrl does not type or press anything where commands are run.")
        } else {
            Decision::Go
        }
    }

    fn runs_commands(&self, control: &Control) -> bool {
        let words = names::read(&control.name).words;
        let input = !matches!(
            control.role,
            Role::Button
                | Role::Link
                | Role::MenuItem
                | Role::Tab
                | Role::Row
                | Role::Cell
                | Role::CheckBox
                | Role::Switch
        );
        // Not every editor says what its terminal is. A field without a name may be it.
        let unknown = words.is_empty()
            && matches!(
                control.role,
                Role::TextField | Role::TextArea | Role::Other | Role::Group
            );
        input
            && (says(&words, &COMMAND_FIELDS)
                || words
                    .first()
                    .is_some_and(|word| word == "terminal" || word == "console" || word == "shell")
                || (self.in_editor()
                    && (unknown || says(&words, &["terminal", "console", "repl"]))))
    }
}

/// Why nothing happens there.
fn refused(place: Option<Place>) -> Decision {
    let why = match place {
        Some(Place::Passwords) => "openctrl never works in password managers.",
        Some(Place::Codes) => "openctrl never works in apps for sign-in codes.",
        Some(Place::Wallets) => "openctrl never works in wallets.",
        Some(Place::Money) => "openctrl never works in banks, brokers and payment services.",
        Some(Place::Security) => {
            "Only you can answer the system\u{2019}s questions about permissions and passwords."
        }
        Some(Place::Commands) => "openctrl does not type or press anything where commands are run.",
        Some(Place::Messengers) => "Private messages are off until you allow this app in Settings.",
        Some(Place::Editors | Place::Launchers) | None => return Decision::Go,
    };
    never(why)
}

fn unreadable() -> Decision {
    never("openctrl cannot read the address of this page, so it stays away from it.")
}

/// "Browser" and "Web Browser" are the same app, as far as anyone can tell from the name.
fn related(one: &str, other: &str) -> bool {
    let (one, other) = (names::read(one).words, names::read(other).words);
    let part =
        |a: &[String], b: &[String]| !a.is_empty() && b.windows(a.len()).any(|part| part == a);
    part(&one, &other) || part(&other, &one)
}

fn is_settings_page(pages: &[&str], title: &str) -> bool {
    let title = names::read(title).words.join(" ");
    pages.contains(&title.as_str())
}

/// As the system settings of macOS 26 name them. "Accessibility", "Bluetooth" and "Focus" are missing on purpose: pages about
/// privacy have the same names.
const OPEN_PAGES: [&str; 32] = [
    "general",
    "appearance",
    "menu bar",
    "control center",
    "desktop dock",
    "displays",
    "wallpaper",
    "screen saver",
    "battery",
    "energy",
    "sound",
    "notifications",
    "keyboard",
    "mouse",
    "trackpad",
    "game controllers",
    "printers scanners",
    "spotlight",
    "siri",
    "apple intelligence siri",
    "wi fi",
    "about",
    "software update",
    "storage",
    "language region",
    "date time",
    "time machine",
    "airdrop continuity",
    "airdrop handoff",
    "cds dvds",
    "headphones",
    "night shift",
];

const CLOSED_PAGES: [&str; 20] = [
    "privacy security",
    "privacy",
    "security",
    "passwords",
    "touch id password",
    "touch id passcode",
    "login password",
    "lock screen",
    "users groups",
    "internet accounts",
    "apple account",
    "apple id",
    "family",
    "wallet apple pay",
    "screen time",
    "device management",
    "profiles",
    "sharing",
    "login items extensions",
    "full disk access",
];

const COMMAND_MENUS: [&str; 12] = [
    "new terminal",
    "open in terminal",
    "in terminal",
    "javascript console",
    "developer tools",
    "dev tools",
    "devtools",
    "web inspector",
    "inspect element",
    "browser console",
    "web console",
    "error console",
];

const COMMAND_FIELDS: [&str; 7] = [
    "terminal input",
    "console prompt",
    "command line",
    "command prompt",
    "command to run",
    "shell prompt",
    "run command",
];
