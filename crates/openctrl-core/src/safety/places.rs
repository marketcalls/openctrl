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
    /// The system's own questions about permissions and passwords
    Security,
    /// Terminals and script editors
    Commands,
    /// Editors with a terminal inside
    Editors,
    /// What is typed there can start anything
    Launchers,
    /// Encrypted mail and messages
    Messengers,
}

struct Lists {
    apps: HashMap<&'static str, Place>,
    sites: HashMap<&'static str, Place>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| {
        let mut lists = Lists {
            apps: HashMap::new(),
            sites: HashMap::new(),
        };
        for host in entries(include_str!("banks-us.txt")) {
            lists.sites.insert(host, Place::Money);
        }
        let mut section = None;
        for line in include_str!("places.txt").lines() {
            if let Some(title) = line.strip_prefix('[') {
                section = title.trim_end_matches(']').split_once(": ");
            } else if let Some((sort, place)) = section {
                let place = named(place);
                let list = match sort {
                    "apps" => &mut lists.apps,
                    _ => &mut lists.sites,
                };
                list.extend(entries(line).map(|entry| (entry, place)));
            }
        }
        lists
    })
}

fn named(section: &str) -> Place {
    match section {
        "passwords" => Place::Passwords,
        "codes" => Place::Codes,
        "wallets" => Place::Wallets,
        "money" => Place::Money,
        "commands" => Place::Commands,
        "editors" => Place::Editors,
        "launchers" => Place::Launchers,
        "messengers" => Place::Messengers,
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
    let mut start = id.as_str();
    loop {
        if let Some(place) = lists().apps.get(start) {
            return Some(*place);
        }
        start = &start[..start.rfind(['.', '-'])?];
    }
}

/// Whether an app is this one or belongs to it, such as a helper.
pub(super) fn is_app(id: &str, entry: &str) -> bool {
    let (id, entry) = (id.trim().to_lowercase(), entry.trim().to_lowercase());
    let rest = id.strip_prefix(&entry);
    !entry.is_empty() && rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '-']))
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
    match scheme {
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
        assert_eq!(page("chrome://settings/passwords"), Page::Closed);
        assert_eq!(page("moz-extension://abc/popup.html"), Page::Closed);
        assert_eq!(page("chrome://settings/appearance"), Page::Browser);
        for nothing in ["", "  ", "Loading", "data:text/html,a"] {
            assert_eq!(page(nothing), Page::Unreadable, "{nothing}");
        }
        let hides_its_host = ["https://chase.com", "example.org"].join("@");
        assert_eq!(page(&hides_its_host), Page::Unreadable);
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
}
