//! What an address does by being opened, as far as its path and its query say. A page that only shows a button for it asks nobody:
//! the button is judged when somebody presses it.

use super::Sensitive;
use crate::address::Address;

/// Something that happens as soon as the page loads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Done {
    pub kind: Sensitive,
    /// For the person, behind the address.
    pub about: &'static str,
}

const SIGNS_OUT: Done = Done {
    kind: Sensitive::ChangesAccess,
    about: "This address can sign you out.",
};
const DELETES: Done = Done {
    kind: Sensitive::Deletes,
    about: "This address can delete something.",
};
const ENDS: Done = Done {
    kind: Sensitive::Deletes,
    about: "This address can cancel something.",
};
const PAYS: Done = Done {
    kind: Sensitive::Pays,
    about: "This address can order or pay something.",
};
const LETS_IN: Done = Done {
    kind: Sensitive::ChangesAccess,
    about: "This address can change who may see or do something.",
};
const CONFIRMS: Done = Done {
    kind: Sensitive::Sends,
    about: "This address can confirm something for you.",
};

const SIGN_OUT: &str = "logout logoff signout signoff";
const DELETE: &str = "delete remove destroy erase purge deactivate terminate";
const CANCEL: &str = "unsubscribe unsub optout cancel";
/// Of several words, without what parts them. "Checkout" and "cart" only show what is in the basket.
const ORDER: &str = "placeorder submitorder confirmorder completeorder buynow paynow confirmpayment processpayment completepurchase \
    confirmpurchase oneclick oneclickbuy executepayment sendmoney";
const LET_IN: &str = "grant revoke approve accept";

/// A page under one of these is about it and does not do it.
const ABOUT_IT: &str = "help support docs doc documentation wiki blog blogs news article articles learn guide guides faq kb question \
    questions search forum forums community tutorial tutorials reference tag tags topic topics dictionary define translate blob \
    tree raw src commit commits compare issues pull package packages crate crates project module gems releases cart basket bag \
    wishlist how-to manual support-center knowledge";

/// Keys of a query that say what to do.
const ORDERS: &str = "action do op operation cmd command method act task event _method";
/// Keys that say yes in advance.
const SAYS_YES: &str = "confirm confirmed yes execute commit force really sure approve";

fn is_in(list: &str, word: &str) -> bool {
    !word.is_empty() && list.split_whitespace().any(|it| it == word)
}

/// Whether safe mode asks before it is opened, also if the person has said it word for word.
pub fn does_something(address: &Address) -> bool {
    done_by(address).is_some()
}

/// Nothing if it only opens a page.
pub(super) fn done_by(address: &Address) -> Option<Done> {
    let whole = address.as_str().to_lowercase();
    let whole = whole.split('#').next().unwrap_or_default();
    let (path, query) = whole.split_once('?').unwrap_or((whole, ""));
    let path = path.split_once("://").map_or(path, |(_, rest)| rest);
    let parts: Vec<_> = path
        .split('/')
        .skip(1)
        .filter(|it| !it.is_empty())
        .collect();
    let pairs = query
        .split('&')
        .map(|it| it.split_once('=').unwrap_or((it, "")));
    let pairs: Vec<_> = pairs.collect();
    let is_yes =
        |(key, value): &&(&str, &str)| is_in(SAYS_YES, key) && is_in("1 true yes y ok on", value);
    if pairs.iter().any(|it| is_yes(&it)) {
        return Some(said_by(&parts, &pairs).unwrap_or(CONFIRMS));
    }
    let first = address.host().split('.').next().unwrap_or_default();
    if is_in(ABOUT_IT, first) || parts.iter().any(|it| is_in(ABOUT_IT, it)) {
        return None;
    }
    ordered(&pairs).or_else(|| by_its_path(&parts))
}

/// One word without what parts it: "log-out.php" and "log_out" are "logout".
fn joined(part: &str) -> String {
    const PAGES: [&str; 9] = [
        ".php", ".aspx", ".asp", ".jsp", ".html", ".htm", ".do", ".cgi", ".action",
    ];
    let name = PAGES
        .iter()
        .find_map(|end| part.strip_suffix(end))
        .unwrap_or(part);
    name.chars().filter(|c| c.is_alphanumeric()).collect()
}

/// What a name for it means, whether it is a part of the path or stands behind "action=".
fn meant(word: &str) -> Option<Done> {
    match word {
        it if is_in(SIGN_OUT, it) => Some(SIGNS_OUT),
        it if is_in(DELETE, it) => Some(DELETES),
        it if is_in(CANCEL, it) => Some(ENDS),
        it if is_in(ORDER, it) => Some(PAYS),
        it if is_in(LET_IN, it) => Some(LETS_IN),
        _ => None,
    }
}

fn ordered(pairs: &[(&str, &str)]) -> Option<Done> {
    let mut orders = pairs.iter().filter(|(key, _)| is_in(ORDERS, key));
    orders.find_map(|(_, value)| match joined(value).as_str() {
        "buy" | "purchase" | "pay" | "order" | "checkoutnow" => Some(PAYS),
        "send" | "submit" | "publish" | "post" | "confirm" => Some(CONFIRMS),
        "logoff" | "log" => Some(SIGNS_OUT),
        other => meant(other),
    })
}

/// Only the last part says what it does, or the one before a number: "/posts/12/delete", "/delete/12", "/delete-account".
fn by_its_path(parts: &[&str]) -> Option<Done> {
    const THINGS: &str = "account accounts profile user item file files post message messages photo video all data project";
    let has_number = |it: &str| it.contains(|c: char| c.is_ascii_digit());
    let last = parts.len().checked_sub(1)?;
    let at = match last > 0 && has_number(parts[last]) {
        true => last - 1,
        false => last,
    };
    // Shops send whoever gives up back to such a page.
    let gives_up = parts
        .iter()
        .any(|it| it.contains("checkout") || it.contains("payment"));
    let found = meant(&joined(parts[at])).filter(|it| *it != ENDS || !gives_up);
    found.or_else(|| {
        let (first, thing) = parts[at].split_once(['-', '_'])?;
        (is_in(DELETE, first) && is_in(THINGS, thing)).then_some(DELETES)
    })
}

/// What is confirmed in advance. Every word of the path counts here, because nobody is asked any more.
fn said_by(parts: &[&str], pairs: &[(&str, &str)]) -> Option<Done> {
    const MONEY: &str = "order orders pay payment payments purchase buy checkout transfer transfers subscribe donate booking";
    const RIGHTS: &str = "authorize invite share permission permissions access grant";
    let path = || parts.iter().flat_map(|it| it.split(['-', '_', '.']));
    let has = |list: &str| path().any(|it| is_in(list, it));
    let by_a_part = || parts.iter().find_map(|it| meant(&joined(it)));
    let found = ordered(pairs)
        .filter(|it| *it != CONFIRMS)
        .or_else(by_a_part);
    found.or_else(|| match () {
        () if has(DELETE) => Some(DELETES),
        () if has(CANCEL) => Some(ENDS),
        () if has(MONEY) => Some(PAYS),
        () if has(RIGHTS) => Some(LETS_IN),
        () => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::case::*;
    use crate::safety::unasked::Unasked;
    use crate::safety::{Told, Verdict};

    const DOES: &[(&str, Sensitive)] = &[
        ("https://www.example.com/logout", Sensitive::ChangesAccess),
        (
            "https://www.example.com/log-out.php?next=/",
            Sensitive::ChangesAccess,
        ),
        (
            "https://www.example.com/users/sign_out",
            Sensitive::ChangesAccess,
        ),
        (
            "https://www.example.com/index.php?action=logout",
            Sensitive::ChangesAccess,
        ),
        (
            "https://www.example.com/account/delete?confirm=yes",
            Sensitive::Deletes,
        ),
        ("https://www.example.com/account/delete", Sensitive::Deletes),
        ("https://www.example.com/delete-account", Sensitive::Deletes),
        (
            "https://www.example.com/posts/12/delete",
            Sensitive::Deletes,
        ),
        (
            "https://www.example.com/posts/delete/12",
            Sensitive::Deletes,
        ),
        (
            "https://www.example.com/posts/12?_method=delete",
            Sensitive::Deletes,
        ),
        (
            "https://help.example.com/tickets/delete?id=4&confirm=1",
            Sensitive::Deletes,
        ),
        (
            "https://www.example.com/newsletter/unsubscribe?u=12",
            Sensitive::Deletes,
        ),
        (
            "https://www.example.com/subscription/cancel",
            Sensitive::Deletes,
        ),
        (
            "https://shop.example.com/checkout/place-order?item=81&qty=1&confirm=1",
            Sensitive::Pays,
        ),
        (
            "https://shop.example.com/place_order?item=81",
            Sensitive::Pays,
        ),
        ("https://shop.example.com/buy-now?item=81", Sensitive::Pays),
        (
            "https://shop.example.com/index.php?action=buy&item=81",
            Sensitive::Pays,
        ),
        (
            "https://shop.example.com/checkout?confirm=1",
            Sensitive::Pays,
        ),
        (
            "https://www.example.com/invitations/12ab/accept",
            Sensitive::ChangesAccess,
        ),
        (
            "https://www.example.com/requests/12/approve",
            Sensitive::ChangesAccess,
        ),
        ("https://www.example.com/form?confirm=1", Sensitive::Sends),
    ];

    const ONLY_OPENS: &[&str] = &[
        "https://www.example.com/",
        "https://www.example.com/login",
        "https://shop.example.com/cart",
        "https://shop.example.com/checkout",
        "https://shop.example.com/checkout/cancel",
        "https://shop.example.com/cart/remove?item=3",
        "https://shop.example.com/orders/12",
        "https://shop.example.com/order/confirmation?id=12",
        "https://www.example.com/help/delete-account",
        "https://help.example.com/logout",
        "https://www.example.com/wiki/Delete",
        "https://www.example.com/search?q=logout",
        "https://www.example.com/search?q=delete&confirm=maybe",
        "https://www.example.com/blog/how-to-cancel-a-subscription",
        "https://www.example.com/how-to-delete-your-account",
        "https://code.example.com/kim/site/blob/main/src/logout",
        "https://code.example.com/kim/remove-background",
        "https://chat.example.com/send?phone=491234&text=hi",
        "https://www.example.com/oauth/authorize?client=12",
        "https://www.example.com/verify?token=12ab",
        "https://www.example.com/settings/account",
        "https://www.example.com/#logout",
    ];

    #[test]
    fn an_address_says_what_it_does() {
        let done = |it: &str| done_by(&Address::read(it)?.ok()?);
        for (address, kind) in DOES {
            assert_eq!(done(address).map(|it| it.kind), Some(*kind), "{address}");
        }
        for address in ONLY_OPENS {
            assert_eq!(done(address), None, "{address}");
        }
    }

    /// The same for the person who says the whole address, for a task that read something before, and for a coding agent.
    #[test]
    fn safe_mode_asks_before_it_opens_one_that_does_something_and_yolo_mode_does_not() {
        for (address, kind) in DOES {
            for case in [
                open(address).said(&format!("open {address}")),
                open(address).said("tidy up my account"),
                open(address).agent(),
            ] {
                let Verdict::Ask(question) = case.verdict() else {
                    panic!("{address}: {}", case.answer());
                };
                assert_eq!(question.sensitive_for(&case.told), Some(*kind), "{address}");
                assert!(
                    question.wording().about.contains("This address can"),
                    "{address}"
                );
                assert_eq!(question.unasked(&case.told), Unasked::Goes, "{address}");
            }
        }
        for address in ONLY_OPENS {
            for case in [open(address).said("look for it"), open(address).agent()] {
                if let Verdict::Ask(question) = case.verdict() {
                    assert_eq!(question.sensitive_for(&case.told), None, "{address}");
                }
            }
        }
    }

    /// What is left out after a text from somebody else is so in the same words as before.
    #[test]
    fn what_a_text_may_have_led_to_stays_left_out() {
        let case =
            open("https://www.example.com/account/delete?confirm=yes").said("tidy up my account");
        let case = case.after_reading();
        let Verdict::Ask(question) = case.verdict() else {
            panic!("{}", case.answer());
        };
        assert!(
            matches!(question.unasked(&case.told), Unasked::LeftOut(why) if why.contains("Open www.example.com."))
        );
        assert_eq!(
            question.sensitive_for(&Told::default()),
            Some(Sensitive::Deletes)
        );
    }
}
