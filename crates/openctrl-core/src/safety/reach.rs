//! Where an action would land: which app, which website, which page of the settings, and whether commands are run there.

mod settings;

use super::decision::{Decision, ask, never, of_kind};
use super::judge::{Judge, is_secret, says};
use super::meaning::{self, Kind, Meaning};
use super::names::{self, Name, shown};
use super::place_of;
use super::places::{self, Page, Place};
use crate::action::{Action, Keys};
use crate::screen::{Control, Role};

const OWN: &str = "io.github.marketcalls.openctrl";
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
                | Action::OpenFolder(_)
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

/// Whether one of the names in the list, with commas in between, stands in these words.
fn names_any(words: &[String], list: &str) -> bool {
    list.split(", ").any(|name| {
        let name = names::read(name).words;
        words.windows(name.len()).any(|part| part == name)
    })
}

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
            ("System Settings", "com.apple.systempreferences"),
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
