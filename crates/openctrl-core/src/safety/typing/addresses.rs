//! What is typed into the address bar of a browser.

use super::*;

impl Judge<'_> {
    /// An address must not lead anywhere but to a website.
    pub(super) fn address_typed(&self, control: &Control, text: &str) -> Decision {
        const ORDERS: [&str; 9] = [
            "javascript",
            "vbscript",
            "data",
            "file",
            "blob",
            "view-source",
            "about",
            "chrome",
            "filesystem",
        ];
        const SEARCHES: [&str; 13] = [
            "site", "intitle", "inurl", "intext", "filetype", "ext", "define", "related", "cache",
            "weather", "map", "before", "after",
        ];
        // In a text, "About:" at the end of a line is a heading. Scripts stay out in any form.
        let heading = |scheme: &str| {
            let rest = text.trim_start().get(scheme.len()..).unwrap_or_default();
            rest.strip_prefix(':')
                .is_some_and(|rest| rest.starts_with(['\n', '\r']))
                && !scheme.ends_with("script")
        };
        if is_address_field(self, control) && is_own_page(text) {
            return Decision::Go;
        }
        let is_heading = ORDERS.iter().any(|order| {
            let start = text.trim_start().get(..order.len()).unwrap_or_default();
            start.eq_ignore_ascii_case(order) && heading(order)
        });
        if is_heading && !is_address_field(self, control) {
            return Decision::Go;
        }
        // Browsers leave these out themselves.
        let text: String = text
            .chars()
            .filter(|&c| !"\t\n\r".contains(c) && !names::is_invisible(c))
            .collect();
        let text = text.trim();
        let (scheme, rest) = text.split_once(':').unwrap_or_default();
        let scheme = scheme.to_lowercase();
        let words_follow = rest.starts_with(char::is_whitespace);
        if ORDERS.contains(&scheme.as_str()) && (is_address_field(self, control) || !words_follow) {
            return never("openctrl only opens websites.");
        }
        if !is_address_field(self, control) || SEARCHES.contains(&scheme.as_str()) {
            return Decision::Go;
        }
        match Address::read(text) {
            // A coding agent needs a yes for every site, also when a suggestion below the field opens it later.
            Some(Ok(address)) if self.told.words.is_none() => self.open(&address),
            Some(Ok(address)) => self.site(address.host()),
            Some(Err(_)) if !words_follow || rest.trim_start().starts_with('/') => {
                never("openctrl only opens websites.")
            }
            _ => Decision::Go,
        }
    }
}

pub(super) fn is_address_field(judge: &Judge, control: &Control) -> bool {
    let words = names::read(&control.name).words;
    let field = matches!(
        control.role,
        Role::TextField | Role::TextArea | Role::PopUpButton | Role::Other | Role::Group
    );
    let named = says(
        &words,
        &[
            "url",
            "address bar",
            "address and search",
            "address and search bar",
            "enter address",
            "web address",
            "location bar",
            "smart search field",
            "search or type",
        ],
    );
    judge.in_browser() && field && (named || (words == ["address"] && !judge.in_context()))
}

/// The pages on which a browser shows its downloads, what was visited, the bookmarks and most of its settings. Not those with
/// passwords and cards, and none that does something as soon as it opens.
fn is_own_page(address: &str) -> bool {
    const BROWSERS: [&str; 6] = ["chrome", "edge", "brave", "opera", "vivaldi", "arc"];
    const PAGES: [&str; 7] = [
        "downloads",
        "history",
        "bookmarks",
        "favorites",
        "newtab",
        "new-tab-page",
        "version",
    ];
    const SETTINGS: [&str; 14] = [
        "",
        "accessibility",
        "appearance",
        "clearbrowserdata",
        "content",
        "content/notifications",
        "defaultbrowser",
        "downloads",
        "languages",
        "onstartup",
        "performance",
        "search",
        "searchengines",
        "system",
    ];
    let address = address.trim().to_lowercase();
    let (scheme, rest) = address.split_once(':').unwrap_or_default();
    let page = match scheme {
        "about" => rest,
        _ if BROWSERS.contains(&scheme) => rest.strip_prefix("//").unwrap_or("none"),
        _ => return false,
    };
    let page = page.split(['?', '#']).next().unwrap_or_default();
    let (first, below) = page.split_once('/').unwrap_or((page, ""));
    match first {
        "settings" | "preferences" => SETTINGS.contains(&below.trim_end_matches('/')),
        _ => PAGES.contains(&first),
    }
}
