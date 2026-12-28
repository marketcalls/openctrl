//! Addresses of web pages, and nothing else.

use url::Url;

/// A web page. Its host is known, so a person can be told where it really leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address(Url);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// A file, a script, an order to another app.
    NotAWebPage,
    /// Something before an @ that looks like the host, but is not.
    HidesItsHost,
}

impl Address {
    /// `None` if the word is no address at all.
    pub fn read(word: &str) -> Option<Result<Address, Refused>> {
        let url = match scheme(word) {
            Some(scheme) if WEB.contains(&scheme.to_ascii_lowercase().as_str()) => {
                Url::parse(word).ok()?
            }
            Some(_) => return Some(Err(Refused::NotAWebPage)),
            None if looks_like_a_site(word) => Url::parse(&format!("https://{word}")).ok()?,
            None => return None,
        };
        if !url.username().is_empty() || url.password().is_some() {
            return Some(Err(Refused::HidesItsHost));
        }
        url.host_str()?;
        Some(Ok(Address(url)))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    /// As the browser will use it: letters that only look like others show their real form.
    pub fn host(&self) -> &str {
        self.0.host_str().unwrap_or_default()
    }
}

const WEB: [&str; 2] = ["http", "https"];

/// The part before the first colon, unless that colon begins a port.
fn scheme(word: &str) -> Option<&str> {
    let (scheme, rest) = word.split_once(':')?;
    let named = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let port = rest.split('/').next().unwrap_or_default();
    let is_port = !port.is_empty() && port.chars().all(|c| c.is_ascii_digit());
    (named && !is_port).then_some(scheme)
}

/// Endings that only websites have. Of a longer ending that is not here, nobody can be sure, so it needs `https://`.
const SITES: [&str; 40] = [
    "academy", "agency", "app", "art", "bank", "biz", "blog", "cafe", "cloud", "club", "com",
    "design", "dev", "edu", "fun", "games", "gov", "info", "int", "life", "live", "media", "mil",
    "museum", "net", "news", "one", "online", "org", "page", "pro", "shop", "site", "store",
    "studio", "tech", "tools", "wiki", "work", "xyz",
];

/// Two letters are a country, except these, which people type for files.
const FILES: [&str; 18] = [
    "7z", "bz", "cs", "db", "gz", "hs", "js", "jl", "kt", "md", "ps", "py", "rb", "rs", "sh", "ts",
    "vb", "xz",
];

fn is_site_ending(ending: &str) -> bool {
    let ending = ending.to_lowercase();
    match ending.len() {
        2 => !FILES.contains(&ending.as_str()),
        _ => !ending.is_ascii() || SITES.contains(&ending.as_str()),
    }
}

/// Written without `https://`, it has to look like a site and nothing else.
fn looks_like_a_site(word: &str) -> bool {
    let host = word.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, _port) = host.split_once(':').unwrap_or((host, ""));
    let parts: Vec<_> = host.split('.').collect();
    parts.len() > 1
        && !word.contains(['@', '\\'])
        && parts.iter().all(|part| {
            let mut letters = part.chars();
            !part.is_empty() && letters.all(|c| c.is_alphanumeric() || c == '-')
        })
        && !parts.concat().chars().all(|c| c.is_ascii_digit())
        && is_site_ending(parts[parts.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(word: &str) -> String {
        match Address::read(word) {
            None => "no address".into(),
            Some(Err(reason)) => format!("{reason:?}"),
            Some(Ok(address)) => format!("{} at {}", address.host(), address.as_str()),
        }
    }

    #[test]
    fn an_address_may_leave_out_https() {
        assert_eq!(read("example.com"), "example.com at https://example.com/");
        assert_eq!(
            read("Example.com/News?a=B"),
            "example.com at https://example.com/News?a=B"
        );
        assert_eq!(
            read("example.com:8080"),
            "example.com at https://example.com:8080/"
        );
        assert_eq!(
            read("http://localhost:3000"),
            "localhost at http://localhost:3000/"
        );
    }

    #[test]
    fn knows_the_endings_of_websites() {
        for site in [
            "example.org",
            "example.co.uk",
            "example.in",
            "example.io",
            "example.dev",
            "beispiel.m\u{fc}nchen",
        ] {
            assert!(read(site).ends_with('/'), "{site}");
        }
    }

    #[test]
    fn a_file_is_not_a_website() {
        for file in [
            "budget.pdf",
            "notes.txt",
            "photos.zip",
            "plan.final.md",
            "budget.xls",
            "script.py",
            "main.rs",
            "backup.sh",
            "letter.odt",
        ] {
            assert_eq!(read(file), "no address", "{file}");
        }
        // Said clearly, it is one.
        assert_eq!(
            read("https://photos.zip"),
            "photos.zip at https://photos.zip/"
        );
    }

    #[test]
    fn ordinary_words_and_numbers_are_no_address() {
        for word in [
            "mail",
            "3.5",
            "e.g",
            "sam@a.1.example.com",
            "a..b",
            ".com",
            "",
        ] {
            assert_eq!(read(word), "no address", "{word}");
        }
    }

    #[test]
    fn only_web_pages() {
        for word in [
            "file:///etc/hosts",
            "javascript:alert(1)",
            "FTP://example.com",
            "data:text/html,hello",
            "x-some-settings:page",
        ] {
            assert_eq!(read(word), "NotAWebPage", "{word}");
        }
    }

    #[test]
    fn an_address_cannot_hide_where_it_leads() {
        for word in [
            "https://mybank.com@192.0.2.7",
            "https://mybank.com:80@192.0.2.7/login",
            "https://:secret@192.0.2.7",
        ] {
            assert_eq!(read(word), "HidesItsHost", "{word}");
        }
        // An @ in the path hides nothing.
        assert_eq!(
            read("https://example.com/@sam"),
            "example.com at https://example.com/@sam"
        );
        // The first letter is not a Latin a.
        assert_eq!(
            read("https://\u{430}pple.com"),
            "xn--pple-43d.com at https://xn--pple-43d.com/"
        );
    }
}
