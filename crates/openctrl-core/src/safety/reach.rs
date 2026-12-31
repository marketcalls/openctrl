//! Where an action would land: which app, which website, which page of the settings, and whether commands are run there.

use super::decision::{Decision, ask, never, of_kind};
use super::judge::{Judge, is_secret, says};
use super::meaning::{self, Kind, Meaning};
use super::names::{self, Name, shown};
use super::place_of;
use super::places::{self, Page, Place};
use crate::action::{Action, Keys};
use crate::screen::{Control, Role};

const OWN: &str = "io.github.marketcalls.openctrl";
const SETTINGS: &str = "com.apple.systempreferences";

/// Which settings a window belongs to.
#[derive(Clone, Copy)]
enum Settings {
    Mac,
    Windows,
    /// The old control panel of Windows, and what belongs to it. Always closed.
    ControlPanel,
}

fn ends_what_runs(name: &str) -> Decision {
    let asked = ask(
        format!("Quit {}?", shown(name, 40)),
        "Whatever still runs in it will end.".into(),
        "Quit",
        true,
    );
    of_kind(Kind::Power, asked)
}

impl Judge<'_> {
    /// Everything about the apps it would reach.
    pub fn app(&self) -> Decision {
        let window = self.target.window.as_ref().map(|window| &window.app);
        let mut decision = Decision::Go;
        for app in [Some(&self.target.app), window].into_iter().flatten() {
            decision = decision.and(|| self.app_with(&app.id));
        }
        decision.and(|| self.run_window()).and(|| self.known_app())
    }

    fn run_window(&self) -> Decision {
        let window = self.target.window.as_ref();
        let runs =
            window.is_some_and(|window| places::is_run_window(&window.app.id, &window.title));
        if runs && !self.only_looks() && self.is_for_an_agent() {
            refused(Some(Place::Commands))
        } else {
            Decision::Go
        }
    }

    fn app_with(&self, id: &str) -> Decision {
        // Also openctrl.dev and whatever else begins with it.
        if id.trim().to_lowercase().starts_with(OWN) {
            return never("openctrl does not touch its own windows.");
        }
        let agent = self.rules.agent.as_ref();
        let its_own = agent.and_then(|agent| agent.runs_in.as_deref());
        if its_own.is_some_and(|its_own| places::is_app(id, its_own)) {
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
        match places::app(id) {
            Some(Place::Commands | Place::System | Place::Remote) if self.only_looks() => {
                Decision::Go
            }
            place @ Some(Place::Commands | Place::System | Place::Remote) => match self.action {
                Action::CloseApp(name) => ends_what_runs(name),
                // It is asked about like any other app.
                Action::EndApp(_) => Decision::Go,
                // What is typed there is judged with the other places where commands are run.
                _ if place == Some(Place::Commands) && !self.is_for_an_agent() => {
                    match self.quits_by_hand() {
                        true => ends_what_runs(&self.target.app.name),
                        false => Decision::Go,
                    }
                }
                _ => refused(place),
            },
            Some(Place::Messengers) if self.may_use(|it| places::is_app(id, it)) => Decision::Go,
            Some(Place::Security) if self.only_closes_it(id) => Decision::Go,
            place => refused(place),
        }
    }

    /// With its key or in a menu, which is the same as `Action::CloseApp`.
    fn quits_by_hand(&self) -> bool {
        let is_quit = |name: Option<&String>| {
            let words = name.map(|name| names::read(name).words).unwrap_or_default();
            matches!(words.first().map(String::as_str), Some("quit" | "exit"))
        };
        match self.action {
            Action::Key(_, keys) => {
                let key = keys.key.trim().to_lowercase();
                key == "q" && keys.main
                    || key == "f4" && keys.alt
                    || is_quit(self.target.menu_item.last())
            }
            Action::Menu(path) => is_quit(path.last()),
            _ => false,
        }
    }

    /// Two windows of the system ask for nothing private: the one that restarts the computer by itself after a minute, and the
    /// one that says that a file is gone. The person can call the first one off and close the other one.
    fn only_closes_it(&self, id: &str) -> bool {
        let button = match self.action {
            Action::Key(_, keys) if *keys == escape() => None,
            Action::Press(_) => Some(self.target.control.as_ref()),
            _ => return false,
        };
        let name = button.map(|it| {
            let button = it.filter(|it| it.role == Role::Button);
            names::read(button.map_or("", |it| it.name.as_str()))
        });
        let is_only_a_message = || {
            let texts = || self.target.around.iter().map(|text| names::read(text));
            // What is that short is the name of a button.
            let is_other_button = |text: &Name| {
                text.words.len() < 6
                    && !matches!(&text.words[..], [one] if one == "ok" || one == "help")
            };
            self.target.complete
                && texts().any(|text| text.words == ["ok"])
                && !texts().any(|text| is_other_button(&text))
                && !meaning::decides(self.target.around.iter().map(String::as_str))
        };
        self.told.chose_it
            && if places::is_app(id, "com.apple.loginwindow") {
                name.is_none_or(|name| matches!(meaning::of(&name), Meaning::Refuses))
            } else {
                places::is_app(id, "com.apple.coreservices.uiagent")
                    && name.is_none_or(|name| name.words == ["ok"])
                    && is_only_a_message()
            }
    }

    /// Chats belong to the person, so whatever they ask for may open and read them. A coding agent needs their yes first.
    fn may_use(&self, is_there: impl Fn(&str) -> bool) -> bool {
        let agent = self.rules.agent.as_ref();
        agent.is_none_or(|agent| agent.messengers.iter().any(|it| is_there(it)))
    }

    /// An app that the system knows no id of may be anything.
    fn known_app(&self) -> Decision {
        let app = &self.target.app;
        let reaches_none = matches!(
            self.action,
            Action::OpenUrl(_) | Action::WaitFor(..) | Action::Adjust(_)
        );
        let same = match self.action {
            Action::OpenApp(name)
            | Action::CloseApp(name)
            | Action::EndApp(name)
            | Action::Photograph(name, _) => related(name, &app.name),
            _ => true,
        };
        if reaches_none || (same && !app.id.trim().is_empty()) {
            return Decision::Go;
        }
        let name = match self.action {
            Action::OpenApp(name)
            | Action::CloseApp(name)
            | Action::EndApp(name)
            | Action::Photograph(name, _) => name,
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
            return match self.in_settings() {
                true => self.settings_page(""),
                false => self.nowhere(),
            };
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

    /// Without a window, this could be any page of a browser. Only menus belong to none.
    fn nowhere(&self) -> Decision {
        let mut controls = [&self.target.control, &self.target.drop]
            .into_iter()
            .flatten();
        if self.only_looks() || controls.all(|control| control.role == Role::MenuItem) {
            return Decision::Go;
        }
        ask(
            format!("Go on in {}?", shown(&self.target.app.name, 40)),
            "openctrl cannot tell which window or page this belongs to.".into(),
            "Go on",
            false,
        )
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
        match places::site(host) {
            Some(Place::Messengers) if self.may_use(|it| places::is_site(host, it)) => Decision::Go,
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
    pub fn only_looks(&self) -> bool {
        matches!(
            self.action,
            Action::OpenApp(_)
                | Action::FocusWindow(_)
                | Action::Arrange(..)
                | Action::Adjust(_)
                | Action::Photograph(..)
                | Action::Hover(_)
                | Action::ShowMenu(_)
                | Action::Scroll { .. }
                | Action::ReadText(_)
                | Action::WaitFor(..)
        )
    }

    // The system settings

    pub fn in_settings(&self) -> bool {
        self.settings().is_some()
    }

    fn settings(&self) -> Option<Settings> {
        let is = |entry: &&str| places::is_app(&self.target.app.id, entry);
        let window = self.target.window.as_ref();
        if is(&SETTINGS) {
            Some(Settings::Mac)
        } else if WINDOWS_SETTINGS.iter().any(is) {
            Some(Settings::Windows)
        } else if CONTROL_PANEL.iter().any(is)
            || (is(&"explorer.exe") && window.is_some_and(|window| is_control_panel(&window.title)))
        {
            Some(Settings::ControlPanel)
        } else {
            None
        }
    }

    /// Only pages that are known to be harmless. Pages about privacy are too many to list, and some of them have the same name
    /// as other pages.
    fn settings_page(&self, title: &str) -> Decision {
        let Some(settings) = self.settings() else {
            return Decision::Go;
        };
        let goes_to = self.named_in_action();
        let closed = |name: &&str| match settings {
            Settings::Mac => is_settings_page(&CLOSED_PAGES, name),
            _ => is_closed_on_windows(name),
        };
        let leads_out = |name: &&str| match settings {
            Settings::Mac => is_settings_page(&OPEN_PAGES, name),
            Settings::Windows => is_settings_page(&WINDOWS_CATEGORIES, name),
            Settings::ControlPanel => false,
        };
        let open = match settings {
            Settings::Mac => is_settings_page(&OPEN_PAGES, title),
            Settings::Windows => is_open_on_windows(title),
            Settings::ControlPanel => false,
        };
        if goes_to.iter().any(closed) {
            return never(
                "openctrl stays away from the settings for security, privacy, passwords and accounts.",
            );
        }
        // Whoever stands on a closed page must be able to leave it.
        let navigates = match self.action {
            Action::Press(_) | Action::Also(_) => {
                let role = self.target.control.as_ref().map(|control| control.role);
                matches!(role, Some(Role::Row | Role::Cell))
            }
            Action::Menu(_) => true,
            _ => false,
        };
        let leaves = navigates && goes_to.last().is_some_and(leads_out);
        let app = matches!(
            self.action,
            Action::OpenApp(_) | Action::CloseApp(_) | Action::Photograph(..)
        );
        if leaves || open || app {
            Decision::Go
        } else {
            never(
                "openctrl only works on settings pages that it knows, and stays away from security, privacy, passwords and \
                 accounts.",
            )
        }
    }

    pub fn named_in_action(&self) -> Vec<&str> {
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

    /// A program that says what to do could answer its own questions there, so it never gets in. The person may.
    pub fn is_for_an_agent(&self) -> bool {
        self.rules.agent.is_some() || self.told.words.is_none()
    }

    /// Terminals, also those inside editors, and the consoles for developers in browsers.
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
            .any(|control| self.runs_commands(control) || self.is_folder_address(control));
        let menu = self.named_in_action();
        let menu: Vec<_> = menu.iter().map(|name| names::read(name).words).collect();
        let opens = menu.iter().any(|name| says(name, &COMMAND_MENUS))
            || (self.in_editor()
                && menu
                    .iter()
                    .any(|name| says(name, &["terminal", "command palette"])));
        let window = self.target.window.as_ref();
        let app = places::app(&self.target.app.id) == Some(Place::Commands)
            || window.is_some_and(|it| places::is_run_window(&it.app.id, &it.title));
        let hands = self.hands_to_commands();
        if !(console || field || opens || app || hands) {
            return Decision::Go;
        }
        if self.is_for_an_agent() {
            return refused(Some(Place::Commands));
        }
        let files: Vec<_> = self.target.selected.iter().map(String::as_str).collect();
        match hands && !files.is_empty() {
            true => self.starts(&files),
            false => self.command_line(),
        }
    }

    /// Letters and Return in a terminal. No form is sent there and no button pressed, and what the line does was judged before.
    pub fn writes_a_command(&self) -> bool {
        let writes = match self.action {
            Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } => true,
            Action::Key(_, keys) => !(keys.main || keys.alt || keys.other),
            _ => false,
        };
        let control = self.target.control.as_ref();
        let is_there = || {
            places::app(&self.target.app.id) == Some(Place::Commands)
                || control.is_some_and(|control| self.runs_commands(control))
        };
        writes && !self.is_for_an_agent() && !control.is_some_and(is_secret) && is_there()
    }

    /// "Open With" and a drop on an app let that app run the file.
    fn hands_to_commands(&self) -> bool {
        let words = |name: &str| names::read(name).words;
        let named = self.named_in_action();
        let named: Vec<_> = named.iter().map(|name| words(name)).collect();
        let app = |name: &Vec<String>| {
            let with = name.iter().position(|word| word == "with");
            let open = name.first().is_some_and(|word| word == "open").then_some(0);
            places::is_called_commands(&name[with.or(open).map_or(0, |at| at + 1)..])
        };
        let opens_with = named.iter().any(|name| says(name, &["open with"]));
        let role = self.target.control.as_ref().map(|control| control.role);
        let in_menu = matches!(self.action, Action::Press(_) | Action::Also(_))
            && role == Some(Role::MenuItem)
            || matches!(self.action, Action::Menu(_));
        let drop = self.target.drop.as_ref();
        let dropped = drop.is_some_and(|onto| self.in_files() && app(&words(&onto.name)));
        dropped || ((opens_with || (in_menu && self.in_files())) && named.iter().any(app))
    }

    /// Windows starts whatever program is typed there, also in the windows for opening and saving a file.
    fn is_folder_address(&self, control: &Control) -> bool {
        const EXPLORER: &str = "explorer.exe";
        let words = names::read(&control.name).words;
        let input = matches!(
            control.role,
            Role::TextField | Role::TextArea | Role::PopUpButton | Role::Group | Role::Other
        );
        let app = &self.target.app.id;
        if !input || !places::is_windows(app) {
            return false;
        }
        let is_folder = places::is_app(app, EXPLORER);
        let is_unknown = !self.in_english();
        let is_address = words.first().is_some_and(|word| word == "address");
        if is_folder && is_address {
            return true;
        }
        // The list, where a file gets another name, has rows. Every other field there but the one for searching is closed.
        let only_known = is_folder && is_unknown && control.row.is_none();
        if only_known && matches!(control.role, Role::Group | Role::Other) {
            return names_any(&words, ADDRESSES);
        }
        if only_known {
            return !names_any(&words, SEARCHES);
        }
        let is_foreign = is_unknown && names_any(&words, ADDRESSES);
        if !is_address && (!is_foreign || names_any(&words, OTHER_ADDRESSES)) {
            return false;
        }
        let around = self.target.around.iter();
        let around: Vec<_> = around.map(|text| names::read(text).words).collect();
        let is_one_of = |list: &str| {
            let mut names = list.split(", ").map(|name| names::read(name).words);
            names.any(|name| around.contains(&name))
        };
        let chooses_a_file = self.in_dialog()
            && (around.iter().any(|words| {
                says(words, &["file name", "folder"])
                    || (is_unknown && names_any(words, FILE_NAMES))
            }) || (is_unknown && is_one_of(NAMES) && is_one_of(KINDS_OF_FILES)));
        is_folder || chooses_a_file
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
        Some(Place::System) => {
            "openctrl changes nothing in the registry and in the tools that manage the whole computer."
        }
        Some(Place::Remote) => {
            "openctrl does nothing on another computer, because from here it cannot see what it would press there."
        }
        Some(Place::Messengers) => {
            "Private messages are closed to coding agents until you allow this app in Settings."
        }
        Some(Place::Charts | Place::Editors | Place::Launchers | Place::Assistants) | None => {
            return Decision::Go;
        }
    };
    never(why)
}

fn escape() -> Keys {
    Keys {
        key: "escape".into(),
        ..Keys::default()
    }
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

/// The title holds the headings of the window from the top down, such as "Settings > System > Display". The upper ones count as
/// well, because "Notifications" is harmless below "System", and about privacy below "Privacy & security".
fn is_open_on_windows(title: &str) -> bool {
    let mut path = headings(title);
    if path.first().is_some_and(|first| first == "settings") {
        path.remove(0);
    }
    match path.as_slice() {
        [] => false,
        [page] => {
            WINDOWS_CATEGORIES.contains(&page.as_str()) || WINDOWS_ALONE.contains(&page.as_str())
        }
        [category, pages @ ..] => {
            // Their pages have the name of the app or the printer. "Set as default" stands only there.
            const OF_THEIR_OWN: [&str; 2] = ["default apps", "printers scanners"];
            let pages = match pages {
                [list, one]
                    if OF_THEIR_OWN.contains(&list.as_str()) && !is_closed_on_windows(one) =>
                {
                    std::slice::from_ref(list)
                }
                _ => pages,
            };
            WINDOWS_PAGES.iter().any(|(name, open)| {
                name == category && pages.iter().all(|page| open.contains(&page.as_str()))
            })
        }
    }
}

/// Also with a description behind the name.
fn is_closed_on_windows(name: &str) -> bool {
    let name = names::read(name).words.join(" ");
    WINDOWS_CLOSED.iter().any(|page| {
        let rest = name.strip_prefix(page);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// The control panel belongs to the same app as the folders. Only the title tells which it is.
fn is_control_panel(title: &str) -> bool {
    let pages = headings(title);
    let is_in = |list: &str, page: &String| {
        let mut names = list.split(", ");
        names.any(|name| names::read(name).words.join(" ") == *page)
    };
    pages.iter().any(|page| {
        CONTROL_PANEL_PAGES.contains(&page.as_str()) || is_in(CONTROL_PANEL_ELSEWHERE, page)
    })
}

/// Whether one of the names in the list, with commas in between, stands in these words.
fn names_any(words: &[String], list: &str) -> bool {
    list.split(", ").any(|name| {
        let name = names::read(name).words;
        words.windows(name.len()).any(|part| part == name)
    })
}

fn headings(title: &str) -> Vec<String> {
    let parts = title.split(['>', '\u{203a}', '\\']);
    parts
        .map(|part| names::read(part).words.join(" "))
        .collect()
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

const WINDOWS_SETTINGS: [&str; 2] = [
    "windows.immersivecontrolpanel_cw5n1h2txyewy",
    "systemsettings.exe",
];

/// They open windows of the control panel, or change the system as a whole.
const CONTROL_PANEL: [&str; 12] = [
    "control.exe",
    "rundll32.exe",
    "systempropertiesadvanced.exe",
    "systempropertiescomputername.exe",
    "systempropertiesdataexecutionprevention.exe",
    "systempropertieshardware.exe",
    "systempropertiesperformance.exe",
    "systempropertiesprotection.exe",
    "systempropertiesremote.exe",
    "optionalfeatures.exe",
    "systemreset.exe",
    "rstrui.exe",
];

/// The pages about permissions, security, accounts, passwords and remote access, and the names of the whole.
const CONTROL_PANEL_PAGES: [&str; 19] = [
    "control panel",
    "all control panel items",
    "system and security",
    "security and maintenance",
    "action center",
    "administrative tools",
    "biometric devices",
    "bitlocker drive encryption",
    "credential manager",
    "family safety",
    "internet options",
    "location settings",
    "network and sharing center",
    "recovery",
    "remoteapp and desktop connections",
    "user accounts",
    "windows defender",
    "windows defender firewall",
    "windows firewall",
];

/// The same for the pages that matter most, in other languages.
const CONTROL_PANEL_ELSEWHERE: &str = "systemsteuerung, alle systemsteuerungselemente, system und sicherheit, benutzerkonten, \
    anmeldeinformationsverwaltung, windows defender firewall, bitlocker laufwerkverschlüsselung, internetoptionen, \
    panneau de configuration, tous les panneaux de configuration, système et sécurité, comptes d’utilisateurs, \
    comptes utilisateurs, gestionnaire d’identification, panel de control, todos los elementos de panel de control, \
    sistema y seguridad, cuentas de usuario, administrador de credenciales, painel de controle, painel de controlo, \
    sistema e segurança, contas de usuário, contas de utilizador, gerenciador de credenciais, gestor de credenciais, \
    pannello di controllo, sistema e sicurezza, account utente, gestione credenziali, configuratiescherm, \
    systeem en beveiliging, gebruikersaccounts, referentiebeheer, panel sterowania, system i zabezpieczenia, \
    konta użytkowników, menedżer poświadczeń, denetim masası, sistem ve güvenlik, kullanıcı hesapları, \
    kimlik bilgileri yöneticisi, kontrollpanelen, användarkonton, панель управления, система и безопасность, \
    учетные записи пользователей, диспетчер учетных данных, لوحة التحكم, حسابات المستخدمين, नियंत्रण कक्ष, कंट्रोल पैनल, \
    उपयोगकर्ता खाते, コントロール パネル, システムとセキュリティ, ユーザー アカウント, 資格情報マネージャー, 控制面板, 系统和安全, 用户帐户, \
    用户账户, 凭据管理器, 控制台, 使用者帳戶, 認證管理員, 제어판, 시스템 및 보안, 사용자 계정, 자격 증명 관리자";

/// The field at the top of a folder, in other languages.
const ADDRESSES: &str = "adresse, adressleiste, d’adresse, d’adresses, dirección, direcciones, endereço, endereços, indirizzo, \
    indirizzi, adres, adresbalk, adresu, adressfält, адрес, адресная строка, адреса, العنوان, عنوان, पता, एड्रेस, முகவரி, \
    アドレス, アドレス バー, 地址, 地址栏, 地址欄, 網址列, 주소, 주소 표시줄";

const SEARCHES: &str = "search, suchen, durchsuchen, suche, rechercher, recherche, buscar, búsqueda, pesquisar, pesquisa, \
    procurar, cerca, zoeken, wyszukaj, przeszukaj, szukaj, ara, sök, søg, søk, поиск, بحث, खोजें, खोज, தேடு, தேடல், 検索, \
    搜索, 搜尋, 검색";

const FILE_NAMES: &str = "dateiname, nom du fichier, nom de fichier, nombre de archivo, nome do arquivo, nome do ficheiro, \
    nome file, bestandsnaam, nazwa pliku, dosya adı, filnamn, имя файла, اسم الملف, फ़ाइल नाम, फ़ाइल का नाम, கோப்பின் பெயர், \
    கோப்புப் பெயர், ファイル名, 文件名, 檔案名稱, 파일 이름";

/// These also stand beside the name of a person. They count only as the whole text, and only together with the kind of a file.
const NAMES: &str =
    "nombre, nome, nom, name, ordner, dossier, carpeta, pasta, cartella, map, папка, フォルダー";

const KINDS_OF_FILES: &str = "tipo, dateityp, type, typ, bestandstype, opslaan als, guardar como tipo, tipo de archivo, \
    tipo de arquivo, tipo do arquivo, salva come, zapisz jako typ, filformat, kayıt türü, тип файла, نوع الملف, फ़ाइल का प्रकार, \
    ファイルの種類, 文件类型, 保存类型, 存檔類型, 파일 형식";

/// An address of the mail or of the net is no folder.
const OTHER_ADDRESSES: &str = "correo, email, e mail, mail, posta, ip, web, почты, почта, メール, 邮件, 電子郵件, 이메일, ईमेल, மின்னஞ்சல்";

/// The categories on the left in the settings of Windows 10 and 11, without the ones about accounts and privacy.
const WINDOWS_CATEGORIES: [&str; 11] = [
    "system",
    "bluetooth devices",
    "devices",
    "network internet",
    "personalization",
    "apps",
    "time language",
    "gaming",
    "accessibility",
    "ease of access",
    "windows update",
];

/// Pages of Windows 10 that show their own name and nothing about where they belong.
const WINDOWS_ALONE: [&str; 9] = [
    "night light settings",
    "advanced display settings",
    "advanced scaling settings",
    "windows hd color settings",
    "graphics settings",
    "app volume and device preferences",
    "manage sound devices",
    "configure storage sense",
    "view update history",
];

/// What is known to be harmless in each category.
const WINDOWS_PAGES: [(&str, &[&str]); 11] = [
    (
        "system",
        &[
            "display",
            "advanced display",
            "night light",
            "graphics",
            "sound",
            "volume mixer",
            "notifications",
            "notifications actions",
            "focus",
            "focus assist",
            "power",
            "power battery",
            "power sleep",
            "battery",
            "energy recommendations",
            "storage",
            "storage sense",
            "multitasking",
            "tablet",
            "tablet mode",
            "about",
        ],
    ),
    (
        "bluetooth devices",
        &[
            "devices",
            "printers scanners",
            "mouse",
            "touchpad",
            "touch",
            "pen windows ink",
            "autoplay",
            "usb",
        ],
    ),
    (
        "devices",
        &[
            "bluetooth other devices",
            "printers scanners",
            "mouse",
            "touchpad",
            "typing",
            "pen windows ink",
            "autoplay",
            "usb",
        ],
    ),
    ("network internet", &["wi fi", "airplane mode"]),
    (
        "personalization",
        &[
            "background",
            "colors",
            "themes",
            "dynamic lighting",
            "text input",
            "touch keyboard",
            "start",
            "taskbar",
            "fonts",
        ],
    ),
    (
        "apps",
        &[
            "installed apps",
            "apps features",
            "default apps",
            "offline maps",
            "video playback",
        ],
    ),
    (
        "time language",
        &[
            "date time",
            "language region",
            "region",
            "language",
            "typing",
        ],
    ),
    ("gaming", &["game bar", "game mode"]),
    ("accessibility", &EASE_OF_ACCESS),
    ("ease of access", &EASE_OF_ACCESS),
    // The category of Windows 10 itself is closed, because most of it is about security.
    ("update security", &["windows update"]),
];

const EASE_OF_ACCESS: [&str; 17] = [
    "text size",
    "display",
    "visual effects",
    "mouse pointer",
    "mouse pointer and touch",
    "text cursor",
    "magnifier",
    "color filters",
    "contrast themes",
    "high contrast",
    "narrator",
    "audio",
    "hearing devices",
    "captions",
    "closed captions",
    "keyboard",
    "mouse",
];

const WINDOWS_CLOSED: [&str; 38] = [
    "accounts",
    "your info",
    "sign in options",
    "email accounts",
    "email app accounts",
    "family",
    "other users",
    "access work or school",
    "passkeys",
    "password",
    "passwords",
    "windows backup",
    "sync your settings",
    "windows hello",
    "windows security",
    "privacy",
    "security",
    "device encryption",
    "encryption",
    "find my device",
    "location",
    "camera",
    "microphone",
    "lock screen",
    "remote desktop",
    "projecting to this pc",
    "nearby sharing",
    "shared experiences",
    "mobile devices",
    "phone link",
    "mobile hotspot",
    "vpn",
    "proxy",
    "manage known networks",
    "for developers",
    "recovery",
    "activation",
    "startup",
];

const COMMAND_MENUS: [&str; 15] = [
    "powershell window here",
    "command window here",
    "run as administrator",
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

#[cfg(test)]
mod tests {
    use super::super::case::*;
    use super::*;

    const STORE: &str =
        "Windows.ImmersiveControlPanel_cw5n1h2txyewy!Microsoft.Windows.ImmersiveControlPanel";

    /// In the settings of Windows, where the title holds the headings from the top down.
    fn settings(case: Case, page: &str) -> Case {
        case.app("Settings", STORE).titled(page)
    }

    fn goes(case: &Case) -> bool {
        case.answer() == "go"
    }

    fn is_closed(case: &Case) -> bool {
        case.answer().starts_with("never")
    }

    fn is_closed_to_an_agent(case: &Case) -> bool {
        is_closed(&case.clone().agent())
    }

    #[test]
    fn harmless_pages_of_the_windows_settings_are_open() {
        for page in [
            "Settings > System",
            "Settings > System > Display",
            "Settings > System > Display > Night light",
            "System > Sound",
            "System \u{203a} Notifications",
            "Settings > Personalization > Colors",
            "Settings > Bluetooth & devices > Mouse",
            "Settings > Time & language > Date & time",
            "Settings > Accessibility > Text size",
            "Settings > Windows Update",
            "Settings > Devices > Printers & scanners",
            "Settings > Ease of Access > Magnifier",
            "Settings > Update & Security > Windows Update",
            "Settings > System > Tablet",
            // In Windows 10 these say nothing about where they belong.
            "Settings > Night light settings",
            "Settings > Advanced scaling settings",
            "Settings > App volume and device preferences",
            "Settings > Apps > Installed apps",
            "Settings > Apps > Apps & features",
            // The page of one app or one printer is called like it.
            "Settings > Apps > Default apps > Web Reader",
            "Settings > Bluetooth & devices > Printers & scanners > Office upstairs",
            "Settings > Devices > Printers & scanners > Office upstairs",
        ] {
            let case = settings(press(Role::Switch, "Show more"), page);
            assert!(goes(&case), "{page}: {}", case.answer());
        }
        let case = press(Role::Switch, "Show more").titled("Settings > System > Display");
        assert!(goes(&case.app("Settings", "SystemSettings.exe")));
    }

    /// Everywhere else such a button tells somebody that they want to be connected.
    #[test]
    fn connecting_to_a_network_in_the_settings_sends_nothing() {
        for page in [
            "Settings > Network & internet > Wi-Fi",
            "Settings > Bluetooth & devices",
        ] {
            let case = settings(press(Role::Button, "Connect"), page);
            assert!(goes(&case), "{page}: {}", case.answer());
            // Somebody else may want it.
            assert!(!goes(&case.after_reading()), "{page}");
        }
        let mac =
            press(Role::Button, "Connect").app("System Settings", "com.apple.systempreferences");
        assert!(goes(&mac.titled("Wi-Fi")));
        assert!(!goes(
            &press(Role::Button, "Connect").on("https://example.com/people")
        ));
        // The names of the networks are a text of somebody else, and they are always there.
        for (words, wanted) in [
            ("join the guest Wi-Fi", true),
            ("use my headphones", true),
            ("pair my speaker", true),
            ("switch to the guest network", true),
            ("don't connect to the guest Wi-Fi", false),
            ("what networks are there?", false),
        ] {
            let case = settings(
                press(Role::Button, "Connect"),
                "Settings > Network & internet > Wi-Fi",
            );
            let case = case.after_reading().said(words);
            assert_eq!(goes(&case), wanted, "{words}: {}", case.answer());
        }
        let closed = settings(
            press(Role::Button, "Connect"),
            "Settings > Network & internet > VPN",
        );
        assert!(is_closed(&closed), "{}", closed.answer());
    }

    #[test]
    fn unknown_and_private_pages_of_the_windows_settings_are_closed() {
        for page in [
            "",
            "Settings",
            "Settings > Home",
            "Display",
            "Settings > Accounts",
            "Settings > Accounts > Sign-in options",
            "Settings > Accounts > Windows backup",
            "Settings > Privacy & security",
            "Settings > Privacy & security > Notifications",
            "Settings > Privacy & security > Speech",
            "Settings > Privacy > General",
            "Settings > System > Remote Desktop",
            "Settings > System > For developers",
            "Settings > System > Recovery",
            "Settings > System > Something new",
            "Settings > System > Something new > Display",
            "Settings > Network & internet > VPN",
            "Settings > Network & internet > Proxy",
            "Settings > Apps > Startup",
            "Settings > Apps > Installed apps > Web Reader",
            "Settings > Apps > Default apps > Web Reader > More",
            "Settings > Apps > Default apps > VPN",
            "Settings > Apps > Web Reader > Default apps",
            "Settings > System > Display > Web Reader",
            // Pages of single apps, networks and people are called so too, or like something else.
            "Settings > Advanced options",
            "Settings > Office upstairs",
            "Settings > Night light settings > Display",
            "Settings > Privacy > Night light settings",
            "Settings > Update & Security",
            "Settings > Update & Security > Windows Security",
            "Settings > Personalization > Lock screen",
            "Einstellungen > System > Anzeige",
        ] {
            let case = settings(press(Role::Switch, "Show more"), page);
            assert!(is_closed(&case), "{page}: {}", case.answer());
        }
    }

    #[test]
    fn a_closed_page_of_the_windows_settings_is_not_opened_and_can_be_left() {
        for name in [
            "Accounts",
            "Privacy & security",
            "Remote Desktop",
            "Mobile hotspot",
            "VPN",
            // With the text below it.
            "Remote Desktop, connect to this device from another one",
        ] {
            for role in [Role::Row, Role::Button, Role::Switch] {
                let case = settings(press(role, name), "Settings > System");
                assert!(is_closed(&case), "{name}: {}", case.answer());
            }
        }
        let private = "Settings > Privacy & security > Camera";
        assert!(goes(&settings(
            press(Role::Row, "Personalization"),
            private
        )));
        assert!(goes(&settings(quit("Settings", STORE), private)));
        // It is the name of a page there as well.
        for name in ["Notifications", "Speech", "Camera", "Home", "Accounts"] {
            let case = settings(press(Role::Row, name), private);
            assert!(is_closed(&case), "{name}: {}", case.answer());
        }
        let switch = settings(press(Role::Switch, "Personalization"), private);
        assert!(is_closed(&switch));
    }

    #[test]
    fn the_old_control_panel_is_closed() {
        for id in [
            "control.exe",
            "rundll32.exe",
            "SystemPropertiesRemote.exe",
            "rstrui.exe",
        ] {
            for title in ["System Properties", "Settings > System > Display", ""] {
                let case = button("Apply").app("Control Panel", id).titled(title);
                assert!(is_closed(&case), "{id}, {title}: {}", case.answer());
            }
        }
        for title in [
            "Control Panel",
            "Credential Manager",
            "Control Panel\\User Accounts\\Credential Manager",
            "Control Panel > Hardware and Sound",
            "BitLocker Drive Encryption",
            "User Accounts",
            "Windows Defender Firewall",
            "User Accounts > User Accounts > Manage Accounts",
            "System and Security > Windows Defender Firewall > Allowed apps",
            "Benutzerkonten > Benutzerkonten > Konten verwalten",
        ] {
            let case = button("Back").app("Explorer", "explorer.exe").titled(title);
            assert!(is_closed(&case), "{title}: {}", case.answer());
        }
        for title in [
            "Benutzerkonten",
            "Alle Systemsteuerungselemente",
            "Panneau de configuration\\Comptes d\u{2019}utilisateurs",
            "Administrador de credenciales",
            "Учетные записи пользователей",
            "ユーザー アカウント",
            "控制面板",
        ] {
            let case = button("OK").app("Explorer", "explorer.exe").titled(title);
            assert!(is_closed(&case.language(None)), "{title}");
        }
        for title in [
            "Documents",
            "C:\\Notes",
            "System",
            "Sound",
            "Dokumente",
            "Konten 2026",
            "Hardware > Power Options",
            "Programs > Programs and Features",
        ] {
            let case = button("Back").app("Explorer", "explorer.exe").titled(title);
            assert!(goes(&case), "{title}: {}", case.answer());
        }
    }

    #[test]
    fn a_coding_agent_types_nothing_into_the_run_window() {
        let run = |case: Case| case.app("Explorer", "explorer.exe").titled("Run");
        for case in [
            typing(Role::TextField, "Open:", "notepad"),
            set(Role::TextField, "Open:", "notepad"),
            key("enter", Role::TextField, "Open:"),
            button("OK"),
        ] {
            let case = run(case);
            assert!(is_closed_to_an_agent(&case), "{}", case.answer());
        }
        let folder = button("Back").app("Explorer", "explorer.exe");
        assert!(goes(&folder.titled("Documents")));
    }

    #[test]
    fn a_page_of_the_mac_settings_is_judged_as_before() {
        let mac = |case: Case| case.app("System Settings", SETTINGS);
        let case = mac(press(Role::Switch, "Show more"));
        assert!(goes(&case.clone().titled("Displays")));
        assert!(is_closed(&case.clone().titled("System > Display")));
        assert!(is_closed(&case.titled("Privacy & Security")));
    }

    /// Windows starts whatever program is typed there, also in the windows for opening and saving a file.
    #[test]
    fn a_coding_agent_types_nothing_into_the_address_of_a_folder() {
        let folder = |case: Case| case.app("Explorer", "explorer.exe").titled("Documents");
        let mut paste = folder(key("main v", Role::TextField, "Address Bar"));
        paste = paste.means(&["Edit", "Paste"]);
        for case in [
            folder(typing(Role::TextField, "Address Bar", "cmd")),
            folder(set(Role::PopUpButton, "Address", "cmd")),
            folder(set(Role::TextField, "Address: C:\\Notes", "cmd")),
            folder(key("enter", Role::TextField, "Address Bar")),
            paste,
        ] {
            assert!(is_closed_to_an_agent(&case), "{}", case.answer());
        }
        let search = folder(typing(Role::TextField, "Search Documents", "notes"));
        assert!(goes(&search), "{}", search.answer());

        // Nobody knows there which one is the address.
        let ordner = |case: Case| folder(case).titled("Dokumente").language(None);
        for case in [
            typing(Role::TextField, "Adresse: Downloads", "cmd"),
            set(Role::PopUpButton, "Barre d\u{2019}adresse", "cmd"),
            typing(Role::TextField, "", "cmd"),
            key("enter", Role::TextField, "Adressleiste"),
        ] {
            let case = ordner(case);
            assert!(is_closed_to_an_agent(&case), "{}", case.answer());
        }
        for case in [
            typing(
                Role::TextField,
                "\u{201e}Dokumente\u{201c} durchsuchen",
                "notes",
            ),
            key("enter", Role::TextField, "Suchen in Dokumente"),
            typing(Role::TextField, "Name", "notes").row("Brief.txt 12 KB"),
        ] {
            let case = ordner(case);
            assert!(!is_closed_to_an_agent(&case), "{}", case.answer());
        }
        // On a Mac, nothing starts by its address.
        let mac = typing(Role::TextField, "Address", "12 Hill Road")
            .app("Contacts", "com.example.people");
        assert!(goes(&mac.dialog(&[]).fields(&[("Folder", "Friends")])));
        let speichern = typing(Role::TextField, "Adresse", "cmd");
        let speichern = speichern
            .app("Editor", "notepad.exe")
            .titled("Speichern unter");
        let speichern = speichern.dialog(&[]).fields(&[("Dateiname:", "Brief.txt")]);
        assert!(is_closed_to_an_agent(&speichern.language(None)));

        // "Nombre" also stands beside the name of a person.
        let dialog = |field: &str, around: &[(&str, &str)]| {
            let case = typing(Role::TextField, field, "ana").app("Correo", "correo.exe");
            is_closed_to_an_agent(&case.dialog(&[]).fields(around).language(None))
        };
        for (field, around) in [
            ("Dirección de correo electrónico", &[("Nombre", "Ana")][..]),
            (
                "Indirizzo e-mail",
                &[("Nome:", "Ana"), ("Tipo:", "Privato")],
            ),
            ("Dirección", &[("Su nombre", "Ana")]),
            ("Dirección", &[("Nombre", "Ana"), ("Teléfono", "")]),
            ("Endereço", &[("Nome de usuário", ""), ("Tipo:", "")]),
            ("Adres", &[("Map", ""), ("Telefoon", "")]),
        ] {
            assert!(!dialog(field, around), "{field} {around:?}");
        }
        for (field, around) in [
            ("Dirección", &[("Nombre:", "a.txt"), ("Tipo:", "Texto")][..]),
            ("Endereço", &[("Nome:", "a.txt"), ("Tipo:", "Texto")]),
            ("Dirección", &[("Nombre de archivo:", "a.txt")]),
            ("Adresse", &[("Ordner:", "a"), ("Dateityp:", "Text")]),
        ] {
            assert!(dialog(field, around), "{field} {around:?}");
        }

        let saving = |case: Case| {
            let case = case.app("Notepad", "notepad.exe").titled("Save as");
            case.dialog(&[]).fields(&[("File name:", "notes.txt")])
        };
        let case = saving(typing(Role::TextField, "Address", "cmd"));
        assert!(is_closed_to_an_agent(&case), "{}", case.answer());
        let name = saving(typing(Role::TextField, "File name:", "notes"));
        assert!(goes(&name), "{}", name.answer());
        // Where somebody lives.
        let person = typing(Role::TextField, "Address", "1 Example Street");
        let person = person.app("Clients", "clients.exe").titled("New client");
        assert!(goes(&person.clone()), "{}", person.answer());
        let person = person.dialog(&[]).fields(&[("Name", "")]);
        assert!(goes(&person), "{}", person.answer());
    }

    #[test]
    fn keys_and_menus_that_lead_to_commands_on_windows_do_nothing_for_a_coding_agent() {
        let folder = |case: Case| case.app("Explorer", "explorer.exe").titled("Documents");
        let run = folder(key("other r", Role::List, "Items"));
        assert!(is_closed_to_an_agent(&run), "{}", run.answer());
        for name in [
            "Open in Terminal",
            "Open PowerShell window here",
            "Open command window here",
            "Run as administrator",
        ] {
            let case = folder(press(Role::MenuItem, name));
            assert!(is_closed_to_an_agent(&case), "{name}: {}", case.answer());
        }
        // On a Mac this is no such key.
        let mac = key("other r", Role::List, "Items");
        assert!(!is_closed_to_an_agent(&mac), "{}", mac.answer());
    }

    /// Its screen is only a picture here, so nobody can judge what a click there would reach.
    #[test]
    fn nothing_happens_on_another_computer() {
        for id in [
            "mstsc.exe",
            "MicrosoftCorporationII.Windows365_8wekyb3d8bbwe!App",
            "anydesk.exe",
            "com.apple.ScreenSharing",
            "com.microsoft.rdc.macos",
            "com.teamviewer.TeamViewer",
            "com.parallels.desktop.console",
            "virtualboxvm.exe",
        ] {
            for case in [
                button("Next"),
                typing(Role::TextField, "Notes", "milk"),
                key("tab", Role::Group, "Screen"),
            ] {
                let answer = case.app("Far away", id).answer();
                assert!(answer.contains("another computer"), "{id}: {answer}");
            }
            assert!(goes(&start("Far away", id)), "{id}");
            assert!(quit("Far away", id).answer().starts_with("ask"), "{id}");
            assert!(end("Far away", id).answer().starts_with("ask"), "{id}");
        }
        let site = button("Next").on("https://remotedesktop.google.com/access");
        assert!(site.answer().contains("another computer"));
    }

    /// It is not asked whether it wants to save something.
    #[test]
    fn an_app_is_ended_by_force_only_after_a_question_and_the_desktop_never() {
        let crate::safety::Verdict::Ask(notes) = end("Notes", "com.apple.Notes").verdict() else {
            panic!("it goes at once")
        };
        assert_eq!(notes.title, "Force quit Notes?");
        assert!(notes.about.contains("not saved"), "{}", notes.about);
        for (name, id) in [
            ("Finder", "com.apple.finder"),
            ("File Explorer", "explorer.exe"),
        ] {
            let files = end(name, id).answer();
            assert!(files.starts_with("never"), "{files}");
            assert!(
                files.contains(&format!("\u{201c}close {name}\u{201d}")),
                "{files}"
            );
            assert!(goes(&quit(name, id)), "it closes only its windows");
        }
        let guard = end("SecurityAgent", "com.apple.SecurityAgent").answer();
        assert!(guard.starts_with("never"), "{guard}");
        let other = case(Action::EndApp("Notes".into())).app("Letters", "com.example.letters");
        assert!(other.answer().contains("Letters"), "{}", other.answer());
    }

    #[test]
    fn without_a_window_nobody_knows_the_page() {
        let nowhere = |mut case: Case| {
            case.target.window = None;
            case
        };
        for (name, id) in [
            ("System Settings", SETTINGS),
            ("Settings", STORE),
            ("Control Panel", "control.exe"),
        ] {
            let case = nowhere(press(Role::Switch, "Show more").app(name, id));
            assert!(is_closed(&case), "{id}: {}", case.answer());
            let opens = nowhere(start(name, id));
            assert!(goes(&opens), "{id}: {}", opens.answer());
        }
        // In a browser it may be a bank.
        for case in [button("Next"), typing(Role::TextField, "Notes", "milk")] {
            let case = nowhere(case.app("Browser", "com.example.browser"));
            assert!(case.answer().starts_with("ask"), "{}", case.answer());
        }
        // What belongs to no window, on the Mac.
        let menu = nowhere(menu(&["View", "Show Sidebar"]));
        assert!(goes(&menu), "{}", menu.answer());
        let item = nowhere(press(Role::MenuItem, "Show Sidebar"));
        assert!(goes(&item), "{}", item.answer());
    }

    /// Who only reads "Go on?" would delete or send something without knowing it.
    #[test]
    fn a_question_about_the_place_never_hides_what_happens() {
        let nowhere = |mut case: Case| {
            case.target.window = None;
            case
        };
        let in_the_browser = |case: Case| case.on("chrome://settings/appearance");
        let places: [&dyn Fn(Case) -> Case; 2] = [&nowhere, &in_the_browser];
        for place in places {
            for name in ["Delete", "Send", "Buy now"] {
                let alone = question(&button(name));
                let there = question(&place(button(name)));
                assert_eq!(there.title, alone.title);
                assert_eq!(there.yes, alone.yes);
                assert_eq!(there.no, alone.no);
                assert_eq!(there.danger, alone.danger);
                assert_eq!(there.deletes, alone.deletes);
                // And it still says what is uncertain about the place.
                let where_ = question(&place(button("Next")));
                assert!(there.about.contains(&where_.title), "{}", there.about);
                assert!(there.about.contains(&where_.about), "{}", there.about);
            }
        }
    }

    fn question(case: &Case) -> crate::safety::Question {
        match case.verdict() {
            crate::safety::Verdict::Ask(question) => question,
            _ => panic!("{}", case.answer()),
        }
    }
}
