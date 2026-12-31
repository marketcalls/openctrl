//! Well-known sites where somebody looks something up: search, maps, shops, travel, food, weather. Such an address changes nothing
//! there and tells nobody but the site what is sought, so it may be opened whatever was read before.

use super::names;
use crate::address::Address;
use crate::screen::{Control, Role};

/// Sites that are one and the same, and where on them something is looked up. `/` is the whole site.
///
/// Only these parts, because some of the sites also lead on to others, take orders, or show texts to everybody.
const SITES: &[(&str, &str)] = &[
    (
        "google.com google.co.in google.co.uk",
        "search maps travel finance",
    ),
    ("maps.google.com translate.google.com", "/"),
    ("news.google.com", "home topstories search topics"),
    ("bing.com", "search maps"),
    ("duckduckgo.com qwant.com", "/"),
    ("ecosia.org search.brave.com", "search"),
    ("startpage.com", "do/search"),
    // Whoever wants to hear a song names no site.
    ("youtube.com", "results"),
    ("music.youtube.com open.spotify.com", "search"),
    // Shops
    (
        "amazon.com amazon.in amazon.co.uk amazon.de amazon.fr amazon.es amazon.it amazon.ca amazon.com.au amazon.ae amazon.sg",
        "s",
    ),
    (
        "flipkart.com meesho.com ajio.com walmart.com etsy.com jiomart.com",
        "search",
    ),
    ("ebay.com ebay.co.uk ebay.de", "sch"),
    // Food
    ("swiggy.com", "search"),
    // Travel
    ("booking.com", "searchresults.html"),
    ("makemytrip.com", "flight/search"),
    (
        "skyscanner.com skyscanner.net skyscanner.co.in",
        "transport",
    ),
    ("kayak.com kayak.co.in", "flights hotels"),
    ("airbnb.com airbnb.co.in", "s"),
    ("ixigo.com", "search"),
    ("railyatri.in", "live-train-status"),
    ("redbus.in", "bus-tickets"),
    ("flightradar24.com", "data/flights"),
    ("openstreetmap.org", "search directions"),
    ("bookmyshow.com in.bookmyshow.com", "explore"),
    // To know something
    ("wttr.in accuweather.com", "/"),
    ("weather.com", "weather"),
    ("xe.com", "currencyconverter"),
    ("x-rates.com goodreturns.in", "/"),
    ("timeanddate.com", "weather worldclock"),
    ("cricbuzz.com espncricinfo.com", "/"),
    ("imdb.com", "find"),
    ("stackoverflow.com", "search"),
    ("github.com", "search pulls issues"),
];

/// An encyclopedia with a site for each language.
const ENCYCLOPEDIA: &str = ".wikipedia.org";

/// What can be looked up on this site, or nothing if it is none of them.
fn parts_of(host: &str) -> Option<&'static str> {
    let host = host.strip_prefix("www.").unwrap_or(host);
    let in_a_language = host.strip_suffix(ENCYCLOPEDIA).is_some_and(|language| {
        !language.is_empty() && language.bytes().all(|it| it.is_ascii_lowercase())
    });
    if in_a_language {
        return Some("wiki");
    }
    let is_here = |hosts: &str| hosts.split(' ').any(|it| it == host);
    let mut sites = SITES.iter();
    sites.find_map(|(hosts, parts)| is_here(hosts).then_some(*parts))
}

/// Whether the address only looks something up.
pub(super) fn is_looking_up(address: &Address) -> bool {
    let Some(parts) = parts_of(address.host()) else {
        return false;
    };
    let path = address.as_str().strip_prefix("https://");
    let Some((_, path)) = path.and_then(|rest| rest.split_once('/')) else {
        return false;
    };
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let begins = |part: &str| {
        let rest = path.strip_prefix(part);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    parts == "/" || parts.split(' ').any(begins)
}

/// Whether this is the field on such a site into which somebody types what they look for. "Search for restaurants and food" is
/// one, and a field that also takes something for others to read is none.
pub(super) fn is_field_for_it(host: &str, control: &Control) -> bool {
    const FOR_OTHERS: [&str; 8] = [
        "ask", "chat", "comment", "message", "post", "reply", "review", "write",
    ];
    let words = names::read(&control.name).words;
    parts_of(host).is_some()
        && matches!(
            control.role,
            Role::TextField | Role::TextArea | Role::PopUpButton
        )
        && words.first().is_some_and(|word| word == "search")
        && !words.iter().any(|word| FOR_OTHERS.contains(&word.as_str()))
}
