//! Which web pages count for a window, and for what is done in it. The safety rules judge by their addresses.

use super::page::{self, pages_around};
use super::tree::Node;
use openctrl_core::screen::Unreadable;

type Address = Result<String, Unreadable>;

/// Adds the pages around something else that an action reaches too, such as the place where something is dropped. It can be on
/// another page than what is dropped there. `outer` is the address of the window.
pub fn add_pages(nodes: &[Node], index: usize, outer: Option<&Address>, inner: &mut Vec<Address>) {
    for page in pages_around(nodes, index) {
        let address = nodes[page].address.clone().ok_or(Unreadable);
        if outer != Some(&address) && !inner.contains(&address) {
            inner.push(address);
        }
    }
}

/// What a look into a window of a browser gave. `W` is how the system names a window.
pub struct Inside<W> {
    /// The addresses of its pages.
    pub pages: Vec<Option<String>>,
    /// Without any page in the list, there really is none.
    pub sure: bool,
    /// The window that this one belongs to.
    pub owner: Option<W>,
}

/// More questions never wait for each other.
const MOST_QUESTIONS: usize = 4;

/// The address that counts for a window of a browser. A question of the browser or of Windows, such as where to save a file,
/// holds no page itself. It is about the page behind it, so the rules for that page count. `behind` looks into the window that
/// it belongs to.
pub fn of_window<W>(first: Inside<W>, mut behind: impl FnMut(W) -> Option<Inside<W>>) -> Address {
    let mut inside = Some(first);
    for _ in 0..MOST_QUESTIONS {
        let Some(window) = inside.take() else { break };
        if !window.pages.is_empty() {
            return page::address(&window.pages, true).unwrap_or(Err(Unreadable));
        }
        let owner = window.owner.filter(|_| window.sure);
        inside = owner.and_then(&mut behind);
    }
    Err(Unreadable)
}

/// Asks again for each address that is missing, until all are there or there is no more time. Browsers get their pages ready for
/// others only from the first question on. One that hangs takes long for each of its windows, so the time counts for all together.
pub fn ask_again<W>(
    windows: &mut [(W, Address)],
    mut ask: impl FnMut(&W) -> Address,
    mut wait: impl FnMut(),
    has_time: impl Fn() -> bool,
) {
    while windows.iter().any(|it| it.1.is_err()) && has_time() {
        wait();
        for (window, address) in windows.iter_mut().filter(|it| it.1.is_err()) {
            if !has_time() {
                return;
            }
            *address = ask(window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tree::tests::tree;
    use super::*;
    use std::cell::Cell;

    const SHOP: &str = "https://shop.example.com/";
    const PAY: &str = "https://pay.example.net/";

    #[test]
    fn a_browser_that_wakes_up_only_when_it_is_asked_still_tells_its_address() {
        let mut asked = Vec::new();
        let mut windows = [
            ("shop", Err(Unreadable)),
            ("bank", Err(Unreadable)),
            ("pay", Ok(PAY.to_string())),
        ];
        let waits = Cell::new(0);
        let ask = |it: &&'static str| {
            asked.push(*it);
            // The first one needs two questions, and the second one never says anything.
            let is_awake = *it == "shop" && asked.iter().filter(|other| *other == it).count() == 2;
            is_awake.then(|| SHOP.to_string()).ok_or(Unreadable)
        };
        let wait = || waits.set(waits.get() + 1);
        ask_again(&mut windows, ask, wait, || waits.get() <= 4);
        assert_eq!(windows[0].1, Ok(SHOP.to_string()));
        assert_eq!(windows[1].1, Err(Unreadable));
        assert_eq!(windows[2].1, Ok(PAY.to_string()));
        assert_eq!(asked, ["shop", "bank", "shop", "bank", "bank", "bank"]);
        // Nothing is missing, so nobody waits.
        let mut known = [("pay", Ok(PAY.to_string()))];
        ask_again(&mut known, |_| unreachable!(), || unreachable!(), || true);
    }

    /// Otherwise the whole look takes too long, and then nobody gets anything of it.
    #[test]
    fn many_windows_of_a_browser_that_hangs_share_one_limit() {
        let time = Cell::new(0);
        let pass = |millis: u32| time.set(time.get() + millis);
        let mut windows: Vec<_> = (0..20).map(|it| (it, Err(Unreadable))).collect();
        let ask = |_: &i32| {
            pass(250);
            Err(Unreadable)
        };
        ask_again(&mut windows, ask, || pass(100), || time.get() < 1500);
        assert!(time.get() <= 1750, "{} ms", time.get());
    }

    /// The rules have to know both pages, or a drop could carry something from one site to another that nobody judged.
    #[test]
    fn the_pages_around_the_place_of_a_drop_count_too() {
        let drawing = "group\n  page\n    text Offer\n    page\n      page\n        field Note\n  page\n    text Chat";
        let mut nodes = tree(drawing);
        nodes[1].address = Some(SHOP.into());
        nodes[3].address = Some(PAY.into());
        nodes[6].address = Some("https://chat.example.org/".into());
        let shop = Ok(SHOP.to_string());
        let with = |index, inner: &[Address]| {
            let mut inner = inner.to_vec();
            add_pages(&nodes, index, Some(&shop), &mut inner);
            inner
        };
        let pay = Ok(PAY.to_string());
        // One of them does not say its address, and then nothing may land there.
        assert_eq!(with(5, &[]), [Err(Unreadable), pay.clone()]);
        assert_eq!(with(5, std::slice::from_ref(&pay)), [pay, Err(Unreadable)]);
        // Beside the first one.
        assert_eq!(with(7, &[]), [Ok("https://chat.example.org/".into())]);
        // The page of the window itself is known already.
        assert_eq!(with(2, &[]), []);
        assert_eq!(with(0, &[]), []);
    }

    /// Such as the one to choose a file, or `Leave this site?`. The number is the window that it belongs to.
    fn question(owner: Option<u8>) -> Inside<u8> {
        Inside {
            pages: vec![],
            sure: true,
            owner,
        }
    }

    fn browser(address: Option<&str>) -> Inside<u8> {
        Inside {
            pages: vec![address.map(String::from)],
            sure: true,
            owner: None,
        }
    }

    #[test]
    fn a_question_of_the_browser_is_judged_by_the_page_behind_it() {
        let behind = |window| (window == 1).then(|| browser(Some(SHOP)));
        assert_eq!(of_window(question(Some(1)), behind), Ok(SHOP.into()));
        // "Replace this file?" belongs to the window to save a file, and that one to the browser.
        let behind = |window| match window {
            2 => Some(question(Some(1))),
            _ => Some(browser(Some(SHOP))),
        };
        assert_eq!(of_window(question(Some(2)), behind), Ok(SHOP.into()));
    }

    #[test]
    fn a_page_is_never_judged_by_the_one_behind_it() {
        let never = |_| panic!("asked for the window behind");
        assert_eq!(of_window(browser(Some(PAY)), never), Ok(PAY.into()));
        let with_owner = |address, sure| Inside {
            owner: Some(1),
            sure,
            ..browser(address)
        };
        assert_eq!(
            of_window(with_owner(Some(PAY), true), never),
            Ok(PAY.into())
        );
        assert_eq!(of_window(with_owner(None, true), never), Err(Unreadable));
        // There can be a page in it that was not read.
        let half = Inside {
            sure: false,
            ..question(Some(1))
        };
        assert_eq!(of_window(half, never), Err(Unreadable));
    }

    #[test]
    fn a_question_stays_closed_if_nobody_knows_the_page_behind_it() {
        // It belongs to nothing.
        assert_eq!(of_window(question(None), |_| None), Err(Unreadable));
        // The window behind did not answer, has no address, or was read only in part.
        assert_eq!(of_window(question(Some(1)), |_| None), Err(Unreadable));
        let nameless = |_| Some(browser(None));
        assert_eq!(of_window(question(Some(1)), nameless), Err(Unreadable));
        let half = |_| {
            Some(Inside {
                sure: false,
                ..question(Some(2))
            })
        };
        assert_eq!(of_window(question(Some(1)), half), Err(Unreadable));
        // Two sites beside each other.
        let two = |_| {
            Some(Inside {
                pages: vec![Some(SHOP.into()), Some(PAY.into())],
                ..question(None)
            })
        };
        assert_eq!(of_window(question(Some(1)), two), Err(Unreadable));
        // Windows that belong to each other must not go on for ever.
        let round = |window| Some(question(Some(window)));
        assert_eq!(of_window(question(Some(1)), round), Err(Unreadable));
    }
}
