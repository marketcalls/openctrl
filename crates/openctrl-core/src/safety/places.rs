//! Which apps and websites need more care than others.

use crate::address::{Address, Refused};
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// Password managers
    Passwords,
    /// Authenticators
    Codes,
    Wallets,
    /// Banks, brokers, payment and crypto
    Money,
    /// Charts, with buttons to trade among them
    Charts,
    /// The system's own questions about permissions and passwords
    Security,
    /// Terminals and script editors
    Commands,
    /// The registry, and the tools that manage the whole computer
    System,
    /// Shows the screen of another computer, or of one that runs inside this one
    Remote,
    /// Editors with a terminal inside
    Editors,
    /// What is typed there can start anything
    Launchers,
    /// Encrypted mail and messages
    Messengers,
    /// An AI answers there, and no person
    Assistants,
}

struct Lists {
    /// On the Mac
    apps: HashMap<&'static str, Place>,
    windows: HashMap<&'static str, Place>,
    sites: HashMap<&'static str, Place>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let mut lists = Lists {
            apps: HashMap::new(),
            windows: HashMap::new(),
            sites: HashMap::new(),
        };
        for host in entries(include_str!("banks-us.txt")) {
            lists.sites.insert(host, Place::Money);
        }
        for (sort, place, line) in sections(include_str!("places.txt")) {
            let list = match sort {
                "apps" => &mut lists.apps,
                _ => &mut lists.sites,
            };
            list.extend(entries(line).map(|entry| (entry, place)));
        }
        for (_, place, line) in sections(include_str!("places-windows.txt")) {
            // Names of files can hold spaces.
            let entries = line.split(',').map(str::trim);
            let entries = entries.filter(|entry| !entry.is_empty());
            lists.windows.extend(entries.map(|entry| (entry, place)));
        }
        lists
    })
}

/// Every line with the two words of the title above it.
fn sections(text: &'static str) -> impl Iterator<Item = (&'static str, Place, &'static str)> {
    let mut section = None;
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines.filter_map(move |line| {
        if let Some(title) = line.strip_prefix('[') {
            section = title.trim_end_matches(']').split_once(": ");
            return None;
        }
        section.map(|(sort, place)| (sort, named(place), line))
    })
}

fn named(section: &str) -> Place {
    match section {
        "passwords" => Place::Passwords,
        "codes" => Place::Codes,
        "wallets" => Place::Wallets,
        "money" => Place::Money,
        "charts" => Place::Charts,
        "commands" => Place::Commands,
        "system" => Place::System,
        "remote" => Place::Remote,
        "editors" => Place::Editors,
        "launchers" => Place::Launchers,
        "messengers" => Place::Messengers,
        "assistants" => Place::Assistants,
        // Also the answer to a section with a typing mistake: the strictest one.
        _ => Place::Security,
    }
}

fn entries(text: &'static str) -> impl Iterator<Item = &'static str> {
    let lines = text.lines().filter(|line| !line.starts_with('#'));
    lines.flat_map(str::split_whitespace)
}

pub(super) fn app(id: &str) -> Option<Place> {
    let id = id.trim().to_lowercase();
    if is_windows(&id) {
        return windows_app(&id);
    }
    let mut start = id.as_str();
    loop {
        if let Some(place) = lists().apps.get(start) {
            return Some(*place);
        }
        start = &start[..start.rfind(['.', '-'])?];
    }
}

/// Windows names an app by its file, or by its package in the store. The id of an app on the Mac looks like neither.
pub(super) fn is_windows(id: &str) -> bool {
    let id = id.trim().to_lowercase();
    let id = id.as_str();
    id.ends_with(".exe") || id.contains('!') || is_family(id)
}

/// The family name of a package ends with 13 letters and digits that stand for who signed it.
fn is_family(id: &str) -> bool {
    id.rsplit_once('_').is_some_and(|(_, signed)| {
        signed.len() == 13 && signed.chars().all(|c| c.is_ascii_alphanumeric())
    })
}

fn windows_app(id: &str) -> Option<Place> {
    let apps = &lists().windows;
    let id = id.rsplit(['\\', '/']).next()?;
    if let Some(place) = apps.get(id) {
        return Some(*place);
    }
    if let Some((family, _)) = id.split_once('!') {
        return apps.get(family).copied();
    }
    // "example-1.2-portable.exe" and "example (1).exe" are copies of "example.exe".
    let parted = ['-', '_', ' ', '.', '('];
    let mut name = id.strip_suffix(".exe")?;
    loop {
        let at = name.rfind(parted)?;
        if !is_version(&name[at + 1..]) {
            return None;
        }
        name = name[..at].trim_end_matches(parted);
        if let Some(place) = apps.get(format!("{name}.exe").as_str()) {
            return Some(*place);
        }
    }
}

/// What a file has behind its name when it was downloaded or unpacked by hand.
pub(super) fn is_version(part: &str) -> bool {
    let words = [
        "portable", "personal", "beta", "preview", "win", "win32", "win64", "windows", "x64",
        "x86", "arm64", "amd64",
    ];
    let number = part.strip_prefix('v').unwrap_or(part);
    number.starts_with(|c: char| c.is_ascii_digit()) || words.contains(&part)
}

/// Whether an app is called like one where commands are run, in a menu or on its picture. There is no id there.
pub(super) fn is_called_commands(name: &[String]) -> bool {
    const NAMES: [&str; 3] = ["commandprompt", "windowscommandprocessor", "scripteditor"];
    let known = |name: &str| {
        let plain = |id: &str| -> String { id.chars().filter(char::is_ascii_alphabetic).collect() };
        let mac = lists().apps.iter();
        let mac = mac.map(|(id, place)| (id.rsplit('.').next().unwrap_or_default(), place));
        let windows = lists().windows.iter();
        let windows = windows.filter_map(|(id, place)| Some((id.strip_suffix(".exe")?, place)));
        let mut ids = mac
            .chain(windows)
            .filter(|(_, place)| matches!(place, Place::Commands | Place::System));
        ids.any(|(id, _)| plain(id) == name)
    };
    let name: Vec<_> = name
        .iter()
        .map(String::as_str)
        .filter(|word| !["app", "default", "exe"].contains(word) && !is_version(word))
        .collect();
    let whole = name.concat();
    let brief = whole.trim_start_matches("windows");
    !whole.is_empty() && (NAMES.contains(&whole.as_str()) || known(&whole) || known(brief))
}

/// Whatever is typed into the "Run" window of Windows gets started. It belongs to the same app as the folders and the desktop.
pub(super) fn is_run_window(id: &str, title: &str) -> bool {
    let is = |text: &str, wanted| text.trim().eq_ignore_ascii_case(wanted);
    is(id, "explorer.exe") && is(title, "run")
}

/// Whether openctrl stays out of this app until the person allows it.
pub fn is_messenger(id: &str) -> bool {
    app(id) == Some(Place::Messengers)
}

/// Whether an app is there for commands. What matters in it stands at the end of its text.
pub fn is_terminal(id: &str) -> bool {
    app(id) == Some(Place::Commands)
}

/// Its own files, settings and programs, and nothing that somebody else has written.
pub(super) fn shows_the_computer(id: &str) -> bool {
    const SHOWS: [&str; 8] = [
        "com.apple.finder",
        "com.apple.dock",
        "com.apple.systempreferences",
        "com.apple.ActivityMonitor",
        "explorer.exe",
        "SystemSettings.exe",
        // The same settings, as Windows names the app in the frame around them.
        "windows.immersivecontrolpanel_cw5n1h2txyewy",
        "Taskmgr.exe",
    ];
    is_calculator(id) || SHOWS.iter().any(|it| is_app(id, it))
}

/// The one that comes with the system. Nothing goes out of it.
pub fn is_calculator(id: &str) -> bool {
    const CALCULATORS: [&str; 3] = [
        "com.apple.calculator",
        "calculatorapp.exe",
        "microsoft.windowscalculator_8wekyb3d8bbwe",
    ];
    CALCULATORS.iter().any(|entry| is_app(id, entry))
}

/// Whether the system shows its questions about permissions and passwords with this app.
pub(crate) fn asks_for_the_system(id: &str) -> bool {
    app(id) == Some(Place::Security)
}

/// The websites for which the same is true, by host.
pub fn messenger_sites() -> Vec<&'static str> {
    let sites = lists().sites.iter();
    let mut found: Vec<_> = sites
        .filter(|(_, place)| **place == Place::Messengers)
        .map(|(host, _)| *host)
        .collect();
    found.sort_unstable();
    found
}

/// The one of them that a host belongs to, as the settings list it.
pub fn messenger_site(host: &str) -> Option<&'static str> {
    let mut sites = messenger_sites().into_iter();
    sites.find(|site| is_site(host, site))
}

/// Whether an app is this one or belongs to it, such as a helper or another app of the same package.
pub(super) fn is_app(id: &str, entry: &str) -> bool {
    let (id, entry) = (id.trim().to_lowercase(), entry.trim().to_lowercase());
    let rest = id.strip_prefix(&entry);
    !entry.is_empty()
        && rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-', '!']))
}

/// First parts of a host that only banks use.
const BANKING: [&str; 14] = [
    "banking",
    "ebanking",
    "e-banking",
    "ibanking",
    "netbanking",
    "onlinebanking",
    "online-banking",
    "internetbanking",
    "internet-banking",
    "mobilebanking",
    "securebanking",
    "netbank",
    "ebank",
    "ibank",
];

pub(super) fn site(host: &str) -> Option<Place> {
    let host = tidy(host);
    if let Some(inner) = host.strip_suffix(".translate.goog") {
        // The page of another site, translated: "www-example-com" stands for "www.example.com".
        let inner = inner.replace("--", "\n").replace('-', ".");
        return site(&inner.replace('\n', "-"));
    }
    // Only banks can get a host with one of these endings.
    if host.ends_with(".bank") || host.ends_with(".bank.in") {
        return Some(Place::Money);
    }
    // By law only real savings banks and cooperative banks may use these names in Germany.
    let protected = |word: &str| word == "sparkasse" || word == "volksbank";
    if host.ends_with(".de") && host.split(['.', '-']).any(protected) {
        return Some(Place::Money);
    }
    let mut end = host.as_str();
    loop {
        if let Some(place) = lists().sites.get(end) {
            return Some(*place);
        }
        let (first, rest) = end.split_once('.')?;
        if BANKING.contains(&first) && rest.contains('.') {
            return Some(Place::Money);
        }
        end = rest;
    }
}

/// Whether a host is this one or belongs to it. The entry is what a person wrote, so it may be a whole address.
pub(super) fn is_site(host: &str, entry: &str) -> bool {
    let entry = match Address::read(entry.trim()) {
        Some(Ok(address)) => tidy(address.host()),
        _ => tidy(entry),
    };
    let entry = entry.strip_prefix("www.").unwrap_or(&entry);
    let host = tidy(host);
    let before = host.strip_suffix(entry);
    !entry.is_empty() && before.is_some_and(|before| before.is_empty() || before.ends_with('.'))
}

/// Whether both are the same site or app. Most sites send whoever leaves out the "www." to the address with it, or back.
pub(super) fn is_same(a: &str, b: &str) -> bool {
    let bare = |place: &str| place.strip_prefix("www.").unwrap_or(place).to_owned();
    bare(a) == bare(b)
}

/// Whether what is read there is mostly for this person alone: in an app, in mail and in chats on the web, and where nobody knows.
pub(super) fn is_private(place: &str) -> bool {
    const ENDS: &str = "com org net io in gov edu co dev app ai de uk us fr es it nl me info biz tv eu au ca jp cn br ru ch at be \
                        se no dk pl example test";
    const MAIL: &str = "mail email webmail inbox messages chat chats outlook";
    let place = place.to_lowercase();
    let mut parts = place.split('.');
    let (first, last) = (parts.next(), parts.next_back());
    // The id of an app is written the other way around: "com.example.notes"
    let is_id = place.contains(['_', '!'])
        || matches!(first, Some("com" | "org" | "net" | "io"))
        || last.is_none_or(|last| !ENDS.split_whitespace().any(|end| end == last));
    is_id
        || place
            .split('.')
            .any(|part| MAIL.split_whitespace().any(|word| word == part))
}

/// A dot at the end changes nothing for the browser.
fn tidy(host: &str) -> String {
    host.trim().trim_end_matches('.').to_lowercase()
}

/// What the window of a browser shows.
#[derive(Debug, PartialEq)]
pub(super) enum Page {
    /// With its host
    Web(String),
    /// A file, or an empty page
    Plain,
    /// A page of the browser itself about passwords, privacy or the like, or of an extension, which may be a wallet
    Closed,
    /// Another page of the browser itself, such as its settings
    Browser,
    Unreadable,
}

pub(super) fn page(address: &str) -> Page {
    let address = address.trim().to_lowercase();
    match Address::read(&address) {
        Some(Ok(address)) => return Page::Web(address.host().into()),
        None | Some(Err(Refused::HidesItsHost)) => return Page::Unreadable,
        Some(Err(Refused::NotAWebPage)) => {}
    }
    let (scheme, rest) = address.split_once(':').unwrap_or_default();
    let rest = rest.trim_matches('/');
    let empty = ["", "blank", "newtab", "new-tab-page", "home", "start"];
    // Nothing can be set there. It only says that a page did not load.
    let failed = scheme.ends_with("-error")
        || ["neterror", "certerror"]
            .iter()
            .any(|it| rest.starts_with(it));
    match scheme {
        _ if failed => Page::Plain,
        "file" => Page::Plain,
        _ if scheme.ends_with("-extension") => Page::Closed,
        "http" | "https" | "blob" | "data" | "javascript" | "view-source" => Page::Unreadable,
        _ if empty.contains(&rest) => Page::Plain,
        _ if CLOSED.iter().any(|word| rest.contains(word)) => Page::Closed,
        _ => Page::Browser,
    }
}

const CLOSED: [&str; 12] = [
    "password",
    "security",
    "privacy",
    "autofill",
    "payment",
    "certificate",
    "account",
    "people",
    "sync",
    "signin",
    "inspect",
    "extension",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Otherwise a look at them would count as a text of somebody else, and later steps would be left out.
    #[test]
    fn the_settings_and_the_calculator_show_only_the_computer() {
        const SETTINGS: &str =
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel";
        for id in [
            SETTINGS,
            "systemsettings.exe",
            "microsoft.windowscalculator_8wekyb3d8bbwe!app",
            "calculatorapp.exe",
            "com.apple.calculator",
            "explorer.exe",
        ] {
            assert!(shows_the_computer(id), "{id}");
        }
        for id in [
            "windows.immersivecontrolpanel_aaaaaaaaaaaaa!app",
            "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!mail",
            "notepad.exe",
        ] {
            assert!(!shows_the_computer(id), "{id}");
        }
    }

    #[test]
    fn an_app_is_known_by_its_id_with_all_its_helpers() {
        assert_eq!(app("com.apple.Terminal"), Some(Place::Commands));
        assert_eq!(app("COM.APPLE.TERMINAL"), Some(Place::Commands));
        assert_eq!(
            app("com.1password.1password.helper"),
            Some(Place::Passwords)
        );
        assert_eq!(
            app("org.whispersystems.signal-desktop-beta"),
            Some(Place::Messengers)
        );
        assert_eq!(app("com.apple.terminals"), None);
        assert_eq!(app("org.example.com.apple.terminal"), None);
        assert_eq!(app("com.apple.mail"), None);
        assert_eq!(app(""), None);
    }

    #[test]
    fn a_bank_is_known_by_its_real_host() {
        for host in [
            "chase.com",
            "secure.chase.com",
            "SECURE.Chase.com.",
            "example.bank",
            "my.example.bank",
            "example.bank.in",
            "netbanking.example.com",
            "banking.example.de",
            "www.sparkasse-beispiel.de",
            "volksbank-beispiel.de",
            "www-chase-com.translate.goog",
        ] {
            assert_eq!(site(host), Some(Place::Money), "{host}");
        }
        for host in [
            "notchase.com",
            "chase.com.example.org",
            "chase.org.example",
            "riverbank.org",
            "bankholidays.example.com",
            "sparkasse.example.com",
            "bank",
            "bank.in",
            "databank.example.org",
            "netbanking.com",
            "localhost",
            "192.0.2.7",
            "",
        ] {
            assert_eq!(site(host), None, "{host}");
        }
    }

    /// A company that makes tractors or cars can own a bank, and the register then names its general website.
    #[test]
    fn a_company_that_owns_a_bank_is_open_except_for_its_banking_part() {
        for host in ["shop.deere.com", "www.deere.com", "bmwusa.com"] {
            assert_eq!(site(host), None, "{host}");
        }
        for host in ["myfinancialaccounts.deere.com", "myaccount.bmwfs.com"] {
            assert_eq!(site(host), Some(Place::Money), "{host}");
        }
    }

    #[test]
    fn a_bank_that_moved_is_known_at_both_addresses() {
        for host in [
            "renasant.com",
            "renasantbank.com",
            "familybank.com",
            "familybankonline.com",
            // The register has these two with a typing mistake in front.
            "fmsbscotland.com",
            "fsbforrest.com",
        ] {
            assert_eq!(site(host), Some(Place::Money), "{host}");
        }
    }

    #[test]
    fn what_a_person_hides_may_be_written_in_any_way() {
        for entry in [
            "example.com",
            "Example.com.",
            "https://www.example.com/news",
        ] {
            assert!(is_site("example.com", entry), "{entry}");
            assert!(is_site("mail.example.com", entry), "{entry}");
            assert!(!is_site("notexample.com", entry), "{entry}");
            assert!(!is_site("example.com.example.org", entry), "{entry}");
        }
        assert!(!is_site("example.com", ""));
        assert!(is_app("com.example.mail", "com.example.Mail"));
        assert!(is_app("com.example.mail.helper", "com.example.mail"));
        assert!(!is_app("com.example.mailer", "com.example.mail"));
        assert!(!is_app("com.example.mail", ""));
    }

    #[test]
    fn knows_what_a_browser_shows() {
        let web = |host: &str| Page::Web(host.into());
        assert_eq!(page("https://Example.com/a"), web("example.com"));
        assert_eq!(page("example.com/a"), web("example.com"));
        assert_eq!(page("about:blank"), Page::Plain);
        assert_eq!(page("file:///tmp/a.html"), Page::Plain);
        assert_eq!(page("chrome-error://chromewebdata/"), Page::Plain);
        assert_eq!(page("edge-error://chromewebdata/"), Page::Plain);
        assert_eq!(
            page("about:neterror?e=dnsNotFound&u=https%3A//example.com"),
            Page::Plain
        );
        assert_eq!(page("chrome://settings/passwords"), Page::Closed);
        assert_eq!(page("moz-extension://abc/popup.html"), Page::Closed);
        assert_eq!(page("chrome://settings/appearance"), Page::Browser);
        for nothing in ["", "  ", "Loading", "data:text/html,a"] {
            assert_eq!(page(nothing), Page::Unreadable, "{nothing}");
        }
        let hides_its_host = ["https://chase.com", "example.org"].join("@");
        assert_eq!(page(&hides_its_host), Page::Unreadable);
    }

    #[test]
    fn an_app_of_windows_is_known_by_its_file_or_its_package() {
        for (id, place) in [
            ("cmd.exe", Place::Commands),
            ("CMD.EXE", Place::Commands),
            // Without the folder, whoever forgot to leave it out.
            ("C:\\Windows\\System32\\cmd.exe", Place::Commands),
            ("regedit.exe", Place::System),
            ("mmc.exe", Place::System),
            (
                "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App",
                Place::Commands,
            ),
            ("consent.exe", Place::Security),
            ("credentialuibroker.exe", Place::Security),
            ("bitwarden.exe", Place::Passwords),
            ("authenticator.exe", Place::Codes),
            ("electrum.exe", Place::Wallets),
            ("terminal64.exe", Place::Money),
            ("code - insiders.exe", Place::Editors),
            ("searchhost.exe", Place::Launchers),
            ("signal.exe", Place::Messengers),
            (
                "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App",
                Place::Messengers,
            ),
            // The id of an app inside a package can look like a file.
            (
                "haukegtze.passwordsafepoweredbyweatherlights.com_6bk20wvc8rfx2!pwsafe.exe",
                Place::Passwords,
            ),
        ] {
            assert_eq!(app(id), Some(place), "{id}");
        }
    }

    #[test]
    fn a_copy_with_a_version_in_its_name_is_the_same_app() {
        for (id, place) in [
            ("electrum-4.5.8-portable.exe", Place::Wallets),
            ("electrum-v4.exe", Place::Wallets),
            ("putty (1).exe", Place::Commands),
            ("mobaxterm_personal_25.0.exe", Place::Commands),
            ("signal beta.exe", Place::Messengers),
        ] {
            assert_eq!(app(id), Some(place), "{id}");
        }
        for id in [
            "electrum-viewer.exe",
            "my-electrum.exe",
            "electrums.exe",
            "4.5.8.exe",
            "-.exe",
            ".exe",
            "!",
            "_",
        ] {
            assert_eq!(app(id), None, "{id}");
        }
    }

    #[test]
    fn harmless_programs_of_windows_stay_open() {
        for name in [
            "update",
            "updater",
            "launcher",
            "electron",
            "setup",
            "install",
            "installer",
            "uninstall",
            "app",
            "main",
            "client",
            "start",
            "helper",
            "service",
            "host",
            "explorer",
            "applicationframehost",
            "msedgewebview2",
            "dllhost",
            "javaw",
            "pythonw",
            "notepad",
            "notepad++",
            "mspaint",
            "calculatorapp",
            "snippingtool",
            "winword",
            "excel",
            "outlook",
            "chrome",
            "msedge",
            "firefox",
            "photos",
            "vlc",
        ] {
            assert_eq!(app(&format!("{name}.exe")), None, "{name}");
        }
        for id in [
            "microsoft.windowsnotepad_8wekyb3d8bbwe!app",
            "microsoft.windowscalculator_8wekyb3d8bbwe!app",
            "appleinc.icloud_nzyj5cx40ttqa!icloudphotos",
            "microsoft.windowsterminal_example!app",
        ] {
            assert_eq!(app(id), None, "{id}");
        }
        let passwords = "appleinc.icloud_nzyj5cx40ttqa!icloudpasswords";
        assert_eq!(app(passwords), Some(Place::Passwords));
    }

    #[test]
    fn every_kind_of_app_is_listed_for_both_systems() {
        for place in [
            Place::Passwords,
            Place::Codes,
            Place::Wallets,
            Place::Money,
            Place::Charts,
            Place::Security,
            Place::Commands,
            Place::Editors,
            Place::Launchers,
            Place::Messengers,
            Place::Assistants,
        ] {
            for apps in [&lists().apps, &lists().windows] {
                assert!(apps.values().any(|&listed| listed == place), "{place:?}");
            }
        }
    }

    #[test]
    fn an_id_of_one_system_never_matches_one_of_the_other() {
        for id in lists().windows.keys() {
            assert!(is_windows(id), "{id}");
            assert!(!lists().apps.contains_key(id), "{id}");
        }
        for id in lists().apps.keys() {
            assert!(!is_windows(id), "{id}");
            assert_eq!(windows_app(id), None, "{id}");
        }
        // "electrum" and "dev.zed" are ids on the Mac, and cover what goes on with a dot or a hyphen there.
        for id in ["electrum.setup.exe", "dev.zed.exe", "electrum-notes.exe"] {
            assert_eq!(app(id), None, "{id}");
        }
    }

    /// An entry with a capital letter or without its comma would be switched off without a word.
    #[test]
    fn every_entry_for_windows_can_be_found() {
        let text = include_str!("places-windows.txt");
        let lines = text.lines().filter(|line| !line.starts_with(['#', '[']));
        let written = lines.flat_map(|line| line.split(',')).map(str::trim);
        let written: Vec<_> = written.filter(|entry| !entry.is_empty()).collect();
        assert!(written.len() > 400);
        assert_eq!(
            written.len(),
            lists().windows.len(),
            "one stands there twice"
        );
        for entry in written {
            assert_eq!(app(entry), Some(lists().windows[entry]), "{entry}");
            let package = is_family(entry.split('!').next().unwrap_or_default());
            let odd = entry.contains(['\\', '/', '[', '#', '*']) || entry.contains(".exe ");
            assert!((package || entry.ends_with(".exe")) && !odd, "{entry}");
        }
    }

    #[test]
    fn a_hidden_package_is_hidden_with_all_its_apps() {
        let package = "example.mail_8wekyb3d8bbwe";
        assert!(is_app("Example.Mail_8wekyb3d8bbwe!App", package));
        assert!(is_app("example.exe", "Example.exe"));
        assert!(!is_app("example.exe", "exam"));
        assert!(!is_app(
            "example.mail_8wekyb3d8bbwe!app",
            "example.mail_8wekyb3d8bbwe!other"
        ));
    }

    #[test]
    fn whoever_types_into_the_run_window_starts_programs() {
        assert!(is_run_window("explorer.exe", "Run"));
        assert!(is_run_window("Explorer.EXE", " run "));
        assert!(!is_run_window("explorer.exe", "Documents"));
        assert!(!is_run_window("explorer.exe", "Run list"));
        assert!(!is_run_window("notepad.exe", "Run"));
    }

    /// A capital letter or a missing dot in the list would switch an entry off without a word.
    #[test]
    fn every_entry_can_be_found() {
        assert!(lists().apps.len() > 100 && lists().sites.len() > 3_800);
        for (id, place) in &lists().apps {
            assert_eq!(app(id), Some(*place), "{id}");
        }
        for (host, place) in &lists().sites {
            assert_eq!(site(host), Some(*place), "{host}");
            assert!(host.contains('.') && !host.starts_with("www."), "{host}");
        }
    }

    /// The settings offer these, because nobody could allow them otherwise.
    #[test]
    fn everything_that_needs_a_permission_can_be_found() {
        for id in ["org.whispersystems.signal-desktop", "signal.exe"] {
            assert!(is_messenger(id), "{id}");
        }
        for id in ["com.apple.mail", "com.apple.Terminal", "bitwarden.exe", ""] {
            assert!(!is_messenger(id), "{id}");
        }
        let sites = messenger_sites();
        assert!(sites.contains(&"web.telegram.org"), "{sites:?}");
        assert!(sites.is_sorted());
        for host in &sites {
            assert_eq!(site(host), Some(Place::Messengers), "{host}");
        }
    }
}
