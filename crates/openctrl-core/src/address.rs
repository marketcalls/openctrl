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

/// The countries, and "ac", "eu", "su" and "uk". Any other two letters are a word, as in "a red dot on the left".
const COUNTRIES: &str = "\
    ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh bi bj bm bn bo br bs bt bv bw by bz ca cc cd \
    cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de dj dk dm do dz ec ee eg er es et eu fi fj fk fm fo fr ga gb gd ge \
    gf gg gh gi gl gm gn gp gq gr gs gt gu gw gy hk hm hn hr ht hu id ie il im in io iq ir is it je jm jo jp ke kg kh ki \
    km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mp mq mr ms mt mu mv mw mx my \
    mz na nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr ps pt pw py qa re ro rs ru rw sa sb sc sd se \
    sg sh si sj sk sl sm sn so sr ss st su sv sx sy sz tc td tf tg th tj tk tl tm tn to tr tt tv tw tz ua ug uk us uy uz \
    va vc ve vg vi vn vu wf ws ye yt za zm zw";

/// Countries that people type for files.
const FILES: [&str; 6] = ["bz", "md", "ps", "py", "rs", "sh"];

pub(crate) fn is_site_ending(ending: &str) -> bool {
    let ending = ending.to_lowercase();
    let ending = ending.as_str();
    match ending.len() {
        2 => !FILES.contains(&ending) && COUNTRIES.split(' ').any(|it| it == ending),
        _ => !ending.is_ascii() || SITES.contains(&ending),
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
    fn two_letters_that_are_no_country_are_no_ending() {
        for word in [
            "red.on", "red.or", "size.of", "eye.up", "dot.we", "main.js", "main.kt", "a.zz",
        ] {
            assert_eq!(read(word), "no address", "{word}");
        }
        for site in [
            "example.uk",
            "example.eu",
            "example.ac",
            "example.by",
            "example.ZW",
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
