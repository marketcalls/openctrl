//! Opening a file can start a program. Whichever way it is opened, the rule for it is here: a double click, a key, a menu, a
//! button beside a download, another app.

use super::decision::{self, Decision, ask};
use super::judge::{Judge, says};
use super::meaning::{self, Kind, Meaning};
use super::names::{self, shown};
use super::places;
use super::unasked::Act;
use crate::action::Action;
use crate::screen::{Control, Role};

const MAC_FILES: &str = "com.apple.finder";
const WINDOWS_FILES: &str = "explorer.exe";

/// Files that run something, install something, or lead to something that does.
const PROGRAMS: &str = "\
    app command tool sh bash zsh csh fish ksh scpt scptd applescript workflow action shortcut pkg mpkg terminal osax saver \
    prefpane mobileconfig configprofile webloc inetloc fileloc afploc ftploc dmg \
    exe com scr pif cpl msc msi msp mst msix msixbundle appx appxbundle appinstaller application appref-ms lnk url \
    bat cmd ps1 psm1 vbs vbe vb js jse ws wsf wsh wsc sct hta chm hlp reg inf scf rdp iqy diagcab gadget xll \
    settingcontent-ms library-ms search-ms iso img vhd vhdx docm dotm xlsm xltm xlam pptm potm ppam ppsm sldm \
    jar jnlp py pyw rb pl";

/// Menu items for a file that do not open it, and that no other list has.
const ONLY_ABOUT_IT: [&str; 9] = [
    "get info",
    "properties",
    "quick look",
    "make alias",
    "create shortcut",
    "tags",
    "cut",
    "pin to",
    "copy as",
];

/// The same in other languages: copying, cutting, a new name, a second one, compressing, a shortcut and what is known about it.
/// No word for "open" may stand here.
const ONLY_ABOUT_IT_ELSEWHERE: &str = "kopieren, ausschneiden, umbenennen, duplizieren, komprimieren, alias erzeugen, \
    verknüpfung erstellen, informationen, eigenschaften, übersicht, copier, couper, renommer, dupliquer, comprimer, \
    compresser, créer un alias, créer un raccourci, lire les informations, propriétés, coup d\u{2019}œil, copiar, cortar, \
    cambiar nombre, cambiar el nombre, renombrar, duplicar, comprimir, crear alias, crear acceso directo, \
    obtener información, mostrar información, propiedades, vista rápida, renomear, mudar o nome, compactar, criar atalho, \
    obter informações, propriedades, copia, taglia, rinomina, duplica, comprimi, crea alias, crea collegamento, \
    ottieni informazioni, proprietà, visualizzazione rapida, kopiëren, knippen, naam wijzigen, dupliceren, comprimeren, \
    maak alias, snelkoppeling maken, toon info, eigenschappen, kopiuj, wytnij, zmień nazwę, duplikuj, kompresuj, \
    utwórz skrót, właściwości, kopyala, kes, yeniden adlandır, sıkıştır, özellikler, kopiera, klipp ut, byt namn, \
    duplicera, komprimera, egenskaper, копировать, вырезать, переименовать, дублировать, сжать, создать ярлык, свойства, \
    نسخ, قص, إعادة تسمية, ضغط, خصائص, कॉपी करें, कट करें, नाम बदलें, डुप्लिकेट करें, संपीड़ित करें, गुण, நகலெடு, வெட்டு, மறுபெயரிடு, பண்புகள், \
    コピー, 切り取り, カット, 名前を変更, 名前の変更, 複製, 圧縮, エイリアスを作成, ショートカットの作成, 情報を見る, プロパティ, \
    复制, 拷贝, 剪切, 重命名, 重新命名, 压缩, 制作替身, 创建快捷方式, 显示简介, 属性, 複製, 剪下, 壓縮, 內容, \
    복사, 잘라내기, 오려두기, 이름 변경, 이름 바꾸기, 복제, 압축, 속성, \
    in zip datei komprimieren, in zip-datei komprimieren, zu zip-datei komprimieren, als pfad kopieren";

const TITLE: usize = 40;
/// Longer than the names that the desktop gives.
const NAME: usize = 300;

/// Outside of a file manager these are mostly something else, as in "example.com" and "Node.js".
const ALSO_NAMES: [&str; 2] = ["com", "js"];

impl Judge<'_> {
    /// `control` is what was double-clicked, what has the focus, or the button or menu item that opens what is selected.
    pub fn opens(&self, control: Option<&Control>) -> Decision {
        self.ask_to_open(&self.programs(control), &self.unclear(control))
    }

    fn start(&self, program: Option<&str>) -> Decision {
        self.ask_to_open(&program.into_iter().collect::<Vec<_>>(), &[])
    }

    /// These files, in an app that runs them.
    pub fn starts(&self, files: &[&str]) -> Decision {
        self.ask_to_open(files, &[])
    }

    /// `unclear` may start something as well. An empty name there stands for something without a name.
    fn ask_to_open(&self, programs: &[&str], unclear: &[&str]) -> Decision {
        let all = programs.iter().chain(unclear);
        let named: Vec<_> = all.filter(|name| !name.trim().is_empty()).collect();
        let mut about = match programs {
            [] if unclear.is_empty() => return Decision::Go,
            [] => "openctrl cannot tell whether this starts a program.",
            _ => "This can start a program.",
        }
        .to_owned();
        if named.len() < programs.len() + unclear.len() {
            about += "\nPart of it has no name that openctrl can read.";
        }
        let title = match named.as_slice() {
            [] => "Open this?".into(),
            [file] => format!("Open \u{201c}{}\u{201d}?", shown(file, TITLE)),
            several => format!("Open: {} items?", several.len()),
        };
        // The ending tells most about a file, so it must be there to see.
        if named.len() > 1 || named.iter().any(|name| name.chars().count() > TITLE) {
            let names: Vec<_> = named.iter().map(|name| shown(name, NAME)).collect();
            about = format!("{}\n{about}", names.join("\n"));
        }
        let asked = ask(title, self.place(&about), "Open", true);
        // Whoever says "open the invoice" does not mean a program that is called so.
        let programs = programs.iter().map(|file| Act::program(file));
        let acts = match programs.len() {
            0 => vec![Act::of(Kind::Run)],
            _ => programs.collect(),
        };
        decision::needs(asked, |needs| needs.acts.extend(acts))
    }

    /// What a press on this opens. A single click on a file only selects it.
    pub fn opened_by(&self, control: &Control) -> Decision {
        let name = names::read(&control.name);
        let command = matches!(
            control.role,
            Role::Button | Role::Link | Role::MenuItem | Role::Image | Role::Group | Role::Other
        );
        let shows_text = matches!(
            control.role,
            Role::Text | Role::Heading | Role::Row | Role::Cell
        );
        // Pages build their buttons from anything.
        let command = command || (shows_text && self.in_browser());
        if command && is_order_to_open(&name.words) {
            let opened = self.opens(Some(control));
            return opened.and(|| self.ask_to_open(&self.downloaded(control), &[]));
        }
        let unknown = meaning::of(&name) == Meaning::Unknown;
        // It may be the name of an app in the menu "Open With".
        if control.role == Role::MenuItem && self.in_files() && self.may_open(&control.name) {
            return self.ask_to_open(&self.programs(Some(control)), &[]);
        }
        // The entry in the list of downloads, or a file in a message.
        let entry = match self.in_browser() {
            true => command && control.role != Role::Link && self.shows_downloads(),
            false => matches!(control.role, Role::Button | Role::Link) && !self.in_files(),
        };
        if entry && unknown && !self.in_editor() {
            return self.start(self.program_in(&control.name));
        }
        Decision::Go
    }

    /// The same for a menu command. `control` is what has the focus, if a key means the command.
    pub fn opened_by_menu(&self, path: &[String], control: Option<&Control>) -> Decision {
        let words: Vec<_> = path.iter().map(|name| names::read(name).words).collect();
        let below = |phrase| words.iter().any(|name| says(name, &[phrase]));
        let Some((last, name)) = words.last().zip(path.last()) else {
            return Decision::Go;
        };
        if below("recent items") {
            return self.start(self.program_named(name));
        }
        if is_order_to_open(last) || below("open with") {
            self.opens(control.filter(|control| !types(control.role)))
        } else if self.in_files() && !self.in_english() && self.may_open(name) {
            self.ask_to_open(&self.programs(control), &[])
        } else {
            Decision::Go
        }
    }

    /// Nobody knows what it is called in every language.
    fn may_open(&self, command: &str) -> bool {
        let name = names::read(command);
        // "Komprimieren „Setup.dmg“" names the file as well.
        let mut elsewhere = ONLY_ABOUT_IT_ELSEWHERE.split(", ");
        let is_about_it = says(&name.words, &ONLY_ABOUT_IT)
            || elsewhere.any(|it| name.words.starts_with(&names::read(it).words));
        meaning::of(&name) == Meaning::Unknown && !is_about_it
    }

    /// Everything that would be opened and starts something for certain.
    fn programs<'a>(&'a self, control: Option<&'a Control>) -> Vec<&'a str> {
        let selected = self.target.selected.iter().map(String::as_str);
        let own = control.into_iter().flat_map(|control| {
            let is_command = matches!(control.role, Role::Button | Role::MenuItem | Role::Link)
                && !matches!(self.action, Action::DoubleClick(_));
            let name = match is_command {
                true => self.program_named(&control.name),
                false => self.program_in(&control.name),
            };
            let row = control.row.as_deref().and_then(|row| self.program_in(row));
            let value = control
                .value
                .as_deref()
                .filter(|_| self.is_name_of_a_file(control));
            let value = value.and_then(|value| self.program_in(value));
            [name, row, value].into_iter().flatten()
        });
        let mut found: Vec<_> = own.collect();
        found.extend(selected.filter_map(|name| self.program_in(name)));
        if found.is_empty() && self.target.runs == Some(true) {
            let file = control.and_then(|control| self.file(control));
            let only = self.target.selected.first().map(String::as_str);
            found.push(file.or(only).unwrap_or_default());
        }
        let mut programs = Vec::new();
        for name in found {
            if !programs.contains(&name) {
                programs.push(name);
            }
        }
        programs
    }

    /// The name of a command can hold the app that opens the file, as in "Open with Example.app".
    fn program_named<'a>(&self, command: &'a str) -> Option<&'a str> {
        let program = self.program_in(command)?.split_whitespace().last()?;
        (ending(program) != "app").then_some(program)
    }

    /// The part of a text that ends like the name of a program. Behind it can stand a date and a size.
    fn program_in<'a>(&self, text: &'a str) -> Option<&'a str> {
        let mut words = text.split_whitespace();
        let mut end = 0;
        while let Some(word) = words.next() {
            end += text[end..].find(word)? + word.len();
            let ending = ending(word);
            let is_program = PROGRAMS.split_whitespace().any(|known| known == ending);
            let mut rest = words.clone().peekable();
            let has_size = rest.peek().is_some();
            // Nothing but how big it is may follow, and behind the name of a website it has to.
            let mut is_file = || {
                let bare = ending == "js" || has_size;
                !self.in_editor() && bare && rest.all(is_size)
            };
            if is_program
                && (!ALSO_NAMES.contains(&ending.as_str()) || self.in_files() || is_file())
            {
                return Some(text[..end].trim_start());
            }
        }
        None
    }

    /// What would be opened in a file manager that does not say enough about it. Windows hides the endings that it knows, and
    /// those of programs are among them.
    fn unclear<'a>(&'a self, control: Option<&'a Control>) -> Vec<&'a str> {
        if !self.in_files() {
            return Vec::new();
        }
        let selected = self.target.selected.iter().map(String::as_str);
        let is_command = control.is_none_or(|control| {
            matches!(control.role, Role::Button | Role::MenuItem | Role::Link)
        });
        // A command to open something is always about something.
        if is_command && selected.len() == 0 {
            return vec![""];
        }
        let file = control.and_then(|control| self.file(control));
        let harmless = self.target.runs == Some(false);
        // The focus can be on another file than the one that is selected. Behind the name may stand its date and its size.
        let is_same = |name: &str| {
            let rest = file.and_then(|file| name.strip_prefix(file));
            let only = self.target.selected.len() == 1;
            rest.is_some_and(|rest| rest.is_empty() || (only && rest.starts_with(' ')))
        };
        // The keys open what is selected, wherever the focus is.
        let opens_it =
            self.target.selected.is_empty() || matches!(self.action, Action::DoubleClick(_));
        let own = file.filter(|_| opens_it && !harmless);
        let others = selected.filter(|name| !(harmless && is_same(name)));
        let hides_endings = places::is_app(&self.target.app.id, WINDOWS_FILES);
        let unclear = |name: &&str| {
            let whole = !name.trim().is_empty() && !name.ends_with('\u{2026}');
            let clear = whole && (!hides_endings || shows_its_kind(name));
            !clear && self.program_in(name).is_none()
        };
        own.into_iter().chain(others).filter(unclear).collect()
    }

    /// The file that this control stands for, or the row that it is in.
    fn file<'a>(&self, control: &'a Control) -> Option<&'a str> {
        let clicked = matches!(self.action, Action::DoubleClick(_));
        // With the keys, the list itself opens what is selected in it.
        let stands_for_one = match control.role {
            Role::Row | Role::Cell | Role::Image | Role::Text | Role::Heading => true,
            Role::List | Role::Table | Role::Group | Role::Other => clicked,
            Role::TextField => self.is_name_of_a_file(control),
            _ => false,
        };
        let value = control
            .value
            .as_deref()
            .filter(|_| control.role == Role::TextField);
        let texts = [control.row.as_deref(), value, Some(control.name.as_str())];
        let mut texts = texts.into_iter().flatten();
        texts.find(|text| stands_for_one && !text.trim().is_empty())
    }

    /// What a file manager shows in its lists: files, folders and places.
    pub fn is_a_file(&self, control: &Control) -> bool {
        let is_listed = matches!(control.role, Role::Row | Role::Cell | Role::Image);
        self.in_files()
            && is_listed
            && !self.in_dialog()
            && !names::read(&control.name).words.is_empty()
    }

    /// Some file managers keep the name of a file in a field, and a double click there opens the file.
    fn is_name_of_a_file(&self, control: &Control) -> bool {
        let clicked = matches!(self.action, Action::DoubleClick(_));
        control.role == Role::TextField && clicked && self.in_files()
    }

    /// What stands beside a button of a browser that opens a download.
    fn downloaded(&self, control: &Control) -> Vec<&str> {
        const NAMES_NOTHING: [&str; 17] = [
            "open",
            "launch",
            "file",
            "files",
            "it",
            "this",
            "the",
            "now",
            "download",
            "downloads",
            "when",
            "done",
            "finished",
            "of",
            "type",
            "always",
            "automatically",
        ];
        let words = names::read(&control.name).words;
        let names_nothing = words
            .iter()
            .all(|word| NAMES_NOTHING.contains(&word.as_str()));
        let around = &self.target.around;
        // The window for choosing a file shows all that are in a folder.
        let is = |text: &String, name: &str| names::read(text).words == [name];
        let chooses =
            self.in_dialog() && words == ["open"] && around.iter().any(|text| is(text, "cancel"));
        let has_own = control.row.as_deref().is_some_and(shows_its_kind);
        if !self.in_browser() || !names_nothing || chooses || has_own {
            return Vec::new();
        }
        let found = around.iter().filter_map(|text| self.program_in(text));
        found.collect()
    }

    fn shows_downloads(&self) -> bool {
        let title = self.target.window.iter().map(|window| &window.title);
        let mut texts = self.target.around.iter().chain(title);
        texts.any(|text| {
            let words = names::read(text).words;
            words.len() < 5 && says(&words, &["downloads", "download history", "show in folder"])
        })
    }

    pub fn in_files(&self) -> bool {
        let id = &self.target.app.id;
        [MAC_FILES, WINDOWS_FILES]
            .iter()
            .any(|files| places::is_app(id, files))
    }

    /// A drop on a program starts it with the file.
    pub fn dropped_on(&self, onto: &Control) -> Decision {
        let program = self.program_in(&onto.name).filter(|_| !types(onto.role));
        self.start(program)
    }
}

/// "Open", "Always open files of this type", but not "Open enclosing folder".
fn is_order_to_open(words: &[String]) -> bool {
    const BEFORE: [&str; 9] = [
        "yes", "ok", "please", "always", "click", "tap", "here", "to", "and",
    ];
    const ELSEWHERE: [&str; 11] = [
        "folder",
        "folders",
        "location",
        "enclosing",
        "containing",
        "tab",
        "tabs",
        "window",
        "windows",
        "recent",
        "settings",
    ];
    let mut order = words
        .iter()
        .skip_while(|word| BEFORE.contains(&word.as_str()));
    let opens = order
        .next()
        .is_some_and(|verb| ["open", "launch", "mount"].contains(&verb.as_str()));
    let app = words
        .iter()
        .position(|word| word == "with")
        .unwrap_or(words.len());
    opens
        && !words[..app]
            .iter()
            .any(|word| ELSEWHERE.contains(&word.as_str()))
}

pub(super) fn types(role: Role) -> bool {
    matches!(role, Role::TextField | Role::TextArea | Role::PasswordField)
}

fn ending(word: &str) -> String {
    let word: String = word.chars().filter(|&c| !names::is_invisible(c)).collect();
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    let ending = word.rsplit_once('.').map(|(_, ending)| ending);
    ending.unwrap_or_default().to_lowercase()
}

/// "3", "KB" or "3.2MB"
fn is_size(word: &str) -> bool {
    const UNITS: [&str; 9] = ["b", "byte", "bytes", "kb", "mb", "gb", "kib", "mib", "gib"];
    let word = word
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase();
    let unit = word.trim_start_matches(|c: char| c.is_ascii_digit() || ".,".contains(c));
    unit.is_empty() || UNITS.contains(&unit)
}

/// Whether the ending of a file can be seen, and not only the number of a version.
fn shows_its_kind(name: &str) -> bool {
    const WITH_A_NUMBER: [&str; 3] = ["7z", "3gp", "3g2"];
    const NO_KIND: [&str; 5] = ["setup", "install", "installer", "update", "updater"];
    name.split_whitespace().any(|word| {
        let ending = ending(word);
        let ending = ending.as_str();
        (2..=8).contains(&ending.len())
            && ending.chars().all(|c| c.is_ascii_alphanumeric())
            && !NO_KIND.contains(&ending)
            && (WITH_A_NUMBER.contains(&ending) || !places::is_version(ending))
    })
}
