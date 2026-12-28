//! The pages in a window: the address of what a browser shows, and which page something is on.

use super::tree::{Node, above, is_usable, takes_text};
use super::words::Part;
use openctrl_core::screen::{Place, Unreadable};

/// From the pages in one window that are not inside another page. `None` in the list is a page that tells no address.
pub fn address(pages: &[Option<String>], browser: bool) -> Option<Result<String, Unreadable>> {
    let known = || pages.iter().flatten();
    if let Some(console) = known().find(|it| it.starts_with("devtools:")) {
        return Some(Ok(console.clone()));
    }
    let mut sites = known().filter_map(|it| Some((it, openctrl_core::Address::read(it)?.ok()?)));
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

/// The addresses of the pages that are not inside another page.
pub fn pages(nodes: &[Node]) -> Vec<Option<String>> {
    let is_page = |index: usize| nodes[index].part == Part::Page;
    let outer = (0..nodes.len()).filter(|&it| is_page(it) && !above(nodes, it).any(is_page));
    outer.map(|index| nodes[index].address.clone()).collect()
}

/// The pages that this is on, from the inside out.
pub fn pages_around(nodes: &[Node], index: usize) -> impl Iterator<Item = usize> {
    let from_here = std::iter::once(index).chain(above(nodes, index));
    from_here.filter(|&it| nodes[it].part == Part::Page)
}

type Address = Result<String, Unreadable>;

/// The outermost page around this, and the addresses of all others, from the outside in.
pub fn inner_pages(nodes: &[Node], index: usize) -> (Option<usize>, Vec<Address>) {
    let mut pages: Vec<_> = pages_around(nodes, index).collect();
    let outer = pages.pop();
    let address = |it: &usize| nodes[*it].address.clone().ok_or(Unreadable);
    (outer, pages.iter().rev().map(address).collect())
}

/// The addresses of all pages at this point that are inside another one.
pub fn inner_pages_at(nodes: &[Node], dot: Place) -> Vec<Address> {
    let is_page = |it: usize| nodes[it].part == Part::Page;
    let inner = (0..nodes.len()).filter(|&it| is_page(it) && above(nodes, it).any(is_page));
    let here = inner.filter(|&it| overlap(nodes[it].place, dot).is_some());
    here.map(|it| nodes[it].address.clone().ok_or(Unreadable))
        .collect()
}

/// Whether this is a command for whatever is selected, as in a menu that opened or in a toolbar.
pub fn is_for_selection(nodes: &[Node], index: usize) -> bool {
    let role = nodes[index].role;
    let is_command = is_usable(role) && !takes_text(role);
    is_command && above(nodes, index).any(|it| matches!(nodes[it].part, Part::Menu | Part::Toolbar))
}

/// The part that both have, if there is one.
pub fn overlap(a: Place, b: Place) -> Option<Place> {
    let (left, top) = (a.x.max(b.x), a.y.max(b.y));
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (right > left && bottom > top).then_some(Place {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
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

    #[test]
    fn only_the_outer_page_gives_the_address() {
        let mut nodes = tree("group\n  page\n    page\n  page");
        nodes[1].address = Some("https://example.com/".into());
        nodes[2].address = Some("https://ads.example/".into());
        assert_eq!(pages(&nodes), [Some("https://example.com/".into()), None]);
    }

    #[test]
    fn what_only_touches_the_view_is_outside_of_it() {
        let place = |x, width| Place {
            x,
            y: 0.0,
            width,
            height: 10.0,
        };
        assert_eq!(overlap(place(0.0, 100.0), place(100.0, 50.0)), None);
        assert_eq!(
            overlap(place(0.0, 100.0), place(90.0, 50.0)),
            Some(place(90.0, 10.0))
        );
    }

    fn shop() -> Vec<Node> {
        let mut nodes =
            tree("group\n  page\n    button Back\n    page\n      page\n        field Code");
        nodes[1].address = Some("https://shop.example.com/".into());
        nodes[3].address = Some("https://pay.example.net/".into());
        nodes
    }

    #[test]
    fn a_control_is_on_every_page_around_it() {
        let nodes = shop();
        let pay = Ok("https://pay.example.net/".to_string());
        assert_eq!(inner_pages(&nodes, 0), (None, vec![]));
        assert_eq!(inner_pages(&nodes, 2), (Some(1), vec![]));
        assert_eq!(
            inner_pages(&nodes, 5),
            (Some(1), vec![pay.clone(), Err(Unreadable)])
        );
        // The page itself, if a point in it hit nothing else.
        assert_eq!(inner_pages(&nodes, 3), (Some(1), vec![pay]));
    }

    #[test]
    fn a_point_where_nothing_is_known_is_on_every_inner_page_that_is_there() {
        let mut nodes = shop();
        let place = |x, width| Place {
            x,
            y: 0.0,
            width,
            height: 500.0,
        };
        nodes[1].place = place(0.0, 500.0);
        nodes[3].place = place(250.0, 250.0);
        nodes[4].place = place(400.0, 100.0);
        let at = |x| {
            inner_pages_at(
                &nodes,
                Place {
                    y: 9.0,
                    height: 1.0,
                    ..place(x, 1.0)
                },
            )
            .len()
        };
        assert_eq!([at(100.0), at(300.0), at(450.0)], [0, 1, 2]);
    }

    #[test]
    fn a_command_in_a_menu_or_a_toolbar_is_for_what_is_selected() {
        let nodes = tree(
            "group\n  bar\n    button Delete\n    field Find\n  menu\n    item Delete\n  button Send",
        );
        let found: Vec<_> = (0..nodes.len())
            .filter(|&it| is_for_selection(&nodes, it))
            .collect();
        assert_eq!(found, [2, 5]);
    }
}
