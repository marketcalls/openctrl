//! What a file holds: a piece of it, one passage in it, and the sites it leads to.

use super::MOST_AT_ONCE;
use url::Host;

/// A part of a file that the AI reads at once.
pub(crate) struct Piece<'t> {
    pub text: &'t str,
    /// The line where the rest begins.
    pub next: Option<usize>,
    /// One line is longer than a whole piece, so its end is missing.
    pub is_cut: bool,
}

/// Whole lines, beginning with this one. The first one is 1. Nothing if there is no such line.
pub(crate) fn piece(text: &str, line: usize) -> Option<Piece<'_>> {
    let before = line.checked_sub(1)?;
    let start: usize = text.split_inclusive('\n').take(before).map(str::len).sum();
    let rest = &text[start..];
    if text.split_inclusive('\n').count().max(1) < line {
        return None;
    }
    let mut end = 0;
    let mut letters = 0;
    let mut count = 0;
    for line in rest.split_inclusive('\n') {
        letters += line.chars().count();
        if letters > MOST_AT_ONCE {
            break;
        }
        end += line.len();
        count += 1;
    }
    let is_cut = count == 0 && !rest.is_empty();
    if is_cut {
        end = rest
            .char_indices()
            .nth(MOST_AT_ONCE)
            .map_or(rest.len(), |(at, _)| at);
        count = 1;
    }
    let goes_on = match is_cut {
        true => rest.split_inclusive('\n').nth(1).is_some(),
        false => end < rest.len(),
    };
    Some(Piece {
        text: &rest[..end],
        next: goes_on.then_some(line + count),
        is_cut,
    })
}

/// The text with `new` in the place of `old`, which has to be in it exactly once. Says for the AI what is wrong.
pub(crate) fn changed(text: &str, old: &str, new: &str) -> Result<String, String> {
    if old.trim().is_empty() {
        return Err("Name the words that are to be replaced.".into());
    }
    let lines = |it: &str| it.replace("\r\n", "\n").replace('\n', "\r\n");
    let (old, new) = match text.contains("\r\n") {
        true => (lines(old), lines(new)),
        false => (old.to_owned(), new.to_owned()),
    };
    let Some(at) = text.find(&old) else {
        return Err("These words are not in it. Read the file, and copy exactly what is there, with every space.".into());
    };
    // The next one can begin within this one.
    let begins = text[at..].chars().next().map_or(1, char::len_utf8);
    if text[at + begins..].contains(&old) {
        return Err(
            "These words are in it more than once. Take more of what stands around them.".into(),
        );
    }
    Ok([&text[..at], &new, &text[at + old.len()..]].concat())
}

/// The sites whose addresses stand in it. The name of a format looks like an address and leads nowhere.
pub(crate) fn leads_to(text: &str) -> Vec<String> {
    const FORMATS: &str = "www.w3.org";
    let small = text.to_lowercase();
    let mut sites = Vec::new();
    for (at, _) in small.match_indices("//") {
        let before = &small[..at];
        let is_whole = ["http:", "https:", "ws:", "wss:"]
            .iter()
            .any(|it| before.ends_with(it));
        // Without its beginning, only where an address can stand. Everywhere else it begins a remark.
        if !is_whole && !before.ends_with(['"', '\'', '`', '(', '=']) {
            continue;
        }
        let rest = &small[at + 2..];
        let is_end = |it: char| it.is_whitespace() || "/?#\"'`()<>\\,;:".contains(it);
        let host = rest[..rest.find(is_end).unwrap_or(rest.len())]
            .rsplit('@')
            .next();
        let host = host.unwrap_or_default().trim_matches('.');
        let is_here = match Host::parse(host) {
            Ok(Host::Ipv4(address)) => address.is_loopback(),
            Ok(_) => host == "localhost" || host == FORMATS || !is_whole && !host.contains('.'),
            Err(_) => host.is_empty(),
        };
        if !is_here && !sites.iter().any(|it| it == host) {
            sites.push(host.to_owned());
        }
    }
    sites
}
