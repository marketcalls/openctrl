//! The address of what a browser shows.

use super::kind::Part;
use super::tree::{Node, above};
use openctrl_core::Address;
use openctrl_core::screen::Unreadable;

/// The addresses of the pages that are not inside another page. Nothing for a page that tells none.
pub fn pages(nodes: &[Node]) -> Vec<Option<String>> {
    let is_page = |it: usize| nodes[it].part == Part::Page;
    let outer = (0..nodes.len()).filter(|&it| is_page(it) && !above(nodes, it).any(is_page));
    outer.map(|it| nodes[it].address.clone()).collect()
}

/// What the window counts as, from the pages in it.
pub fn address(pages: &[Option<String>], browser: bool) -> Option<Result<String, Unreadable>> {
    let known: Vec<&String> = pages.iter().flatten().collect();
    if let Some(console) = known.iter().find(|it| it.starts_with("devtools:")) {
        return Some(Ok(console.to_string()));
    }
    let mut site: Option<(&String, Address)> = None;
    for address in &known {
        let Some(Ok(read)) = Address::read(address) else {
            continue;
        };
        match &site {
            // Two sites beside each other, and only one of them would be judged.
            Some((_, first)) if first.host() != read.host() => return Some(Err(Unreadable)),
            Some(_) => {}
            None => site = Some((address, read)),
        }
    }
    if browser && pages.contains(&None) {
        return Some(Err(Unreadable));
    }
    match site {
        Some((address, _)) => Some(Ok(address.clone())),
        None if browser => Some(known.first().map(|it| it.to_string()).ok_or(Unreadable)),
        None => None,
    }
}

/// Whether the value of a document can be the address of a page. The text of a letter can be anything, but not that.
pub fn looks_like_an_address(value: &str) -> bool {
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let known = |it: char| it.is_ascii_alphanumeric() || matches!(it, '+' | '-' | '.');
    scheme.len() > 1
        && scheme.starts_with(|it: char| it.is_ascii_alphabetic())
        && scheme.chars().all(known)
        && !rest.is_empty()
        && !rest.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;

    fn read(pages: &[&str], browser: bool) -> Option<Result<String, Unreadable>> {
        let pages = pages
            .iter()
            .map(|it| (!it.is_empty()).then(|| it.to_string()));
        address(&pages.collect::<Vec<_>>(), browser)
    }

    fn shows(address: &str) -> Option<Result<String, Unreadable>> {
        Some(Ok(address.into()))
    }

    const HIDDEN: Option<Result<String, Unreadable>> = Some(Err(Unreadable));

    #[test]
    fn a_browser_shows_the_address_of_its_page() {
        let page = "https://example.com/a";
        assert_eq!(read(&[page], true), shows(page));
        assert_eq!(read(&["about:blank"], true), shows("about:blank"));
    }

    #[test]
    fn a_browser_without_a_readable_address_counts_as_unreadable() {
        assert_eq!(read(&[], true), HIDDEN);
        assert_eq!(read(&[""], true), HIDDEN);
        assert_eq!(read(&["https://example.com/", ""], true), HIDDEN);
    }

    #[test]
    fn a_second_page_beside_the_first_cannot_hide_behind_it() {
        let first = "https://example.com/a";
        assert_eq!(read(&[first, "https://bank.example/"], true), HIDDEN);
        assert_eq!(read(&[first, "https://bank.example/"], false), HIDDEN);
        assert_eq!(read(&[first, "https://example.com/b"], true), shows(first));
        // A panel of the browser itself is no other site.
        assert_eq!(read(&["browser://list", first], true), shows(first));
    }

    #[test]
    fn the_console_for_developers_shows_its_own_address() {
        let console = "devtools://devtools/inspector";
        assert_eq!(
            read(&["https://example.com/", console], true),
            shows(console)
        );
    }

    #[test]
    fn another_app_has_an_address_only_if_it_shows_a_website() {
        assert_eq!(read(&[], false), None);
        assert_eq!(read(&["", "file:///help.html"], false), None);
        let chat = "https://chat.example.com/";
        assert_eq!(read(&[chat], false), shows(chat));
    }

    #[test]
    fn only_the_outer_page_gives_the_address() {
        let mut nodes = tree("group\n  page\n    page\n  page");
        nodes[1].address = Some("https://example.com/".into());
        nodes[2].address = Some("https://ads.example/".into());
        assert_eq!(pages(&nodes), [Some("https://example.com/".into()), None]);
    }

    #[test]
    fn a_letter_is_no_address() {
        for page in ["https://example.com/", "about:blank", "file:///C:/a.html"] {
            assert!(looks_like_an_address(page), "{page}");
        }
        for text in [
            "",
            "Dear Sam",
            "Note: call Sam",
            "C:\\Notes",
            "https:",
            "12:30",
        ] {
            assert!(!looks_like_an_address(text), "{text}");
        }
    }
}
