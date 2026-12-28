//! The address of what a browser shows.

use openctrl_core::Address;
use openctrl_core::screen::Unreadable;

/// From the pages in one window that are not inside another page. `None` in the list is a page that tells no address.
pub fn address(pages: &[Option<String>], browser: bool) -> Option<Result<String, Unreadable>> {
    let known = || pages.iter().flatten();
    if let Some(console) = known().find(|it| it.starts_with("devtools:")) {
        return Some(Ok(console.clone()));
    }
    let mut sites = known().filter_map(|it| Some((it, Address::read(it)?.ok()?)));
    let first = sites.next();
    let is_one_site = first
        .as_ref()
        .is_none_or(|(_, first)| sites.all(|(_, other)| other.host() == first.host()));
    let first = first.map(|(address, _)| address);
    match (browser, first) {
        (_, Some(_)) if !is_one_site => Some(Err(Unreadable)),
        (true, _) if pages.contains(&None) => Some(Err(Unreadable)),
        (true, None) => Some(known().next().cloned().ok_or(Unreadable)),
        (_, first) => first.cloned().map(Ok),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pages: &[&str], browser: bool) -> Option<Result<String, Unreadable>> {
        let pages: Vec<_> = pages
            .iter()
            .map(|it| (!it.is_empty()).then(|| it.to_string()))
            .collect();
        address(&pages, browser)
    }

    #[test]
    fn a_browser_shows_the_address_of_its_page() {
        let found = read(&["https://example.com/a"], true);
        assert_eq!(found, Some(Ok("https://example.com/a".into())));
        assert_eq!(read(&["about:blank"], true), Some(Ok("about:blank".into())));
    }

    #[test]
    fn a_browser_without_a_readable_address_counts_as_unreadable() {
        assert_eq!(read(&[], true), Some(Err(Unreadable)));
        assert_eq!(read(&[""], true), Some(Err(Unreadable)));
        assert_eq!(
            read(&["https://example.com/", ""], true),
            Some(Err(Unreadable))
        );
    }

    #[test]
    fn a_second_page_beside_the_first_cannot_hide_behind_it() {
        let both = read(&["https://example.com/a", "https://bank.example/"], true);
        assert_eq!(both, Some(Err(Unreadable)));
        let same = read(&["https://example.com/a", "https://example.com/b"], true);
        assert_eq!(same, Some(Ok("https://example.com/a".into())));
        // A panel of the browser itself is no other site.
        let panel = read(&["browser://reading-list", "https://example.com/"], true);
        assert_eq!(panel, Some(Ok("https://example.com/".into())));
    }

    #[test]
    fn the_console_for_developers_shows_its_own_address() {
        let found = read(
            &["https://example.com/", "devtools://devtools/inspector"],
            true,
        );
        assert_eq!(found, Some(Ok("devtools://devtools/inspector".into())));
    }

    #[test]
    fn another_app_has_an_address_only_if_it_shows_a_website() {
        assert_eq!(read(&[], false), None);
        assert_eq!(read(&["", "file:///help.html"], false), None);
        let app = read(&["https://chat.example.com/"], false);
        assert_eq!(app, Some(Ok("https://chat.example.com/".into())));
    }
}
