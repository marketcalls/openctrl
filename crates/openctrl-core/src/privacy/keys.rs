//! Keys and tokens that their form gives away, private key blocks, and passwords in addresses.

use super::find::{Found, Kind};
use super::reader::{Fits, Reader, is_wordy};
use aho_corasick::{AhoCorasick, MatchKind};
use std::sync::LazyLock;

/// It differs, or nobody knows.
pub const ANY: usize = usize::MAX;

/// How a key begins, how many characters have to follow at least, and after how many it is complete.
const FORMS: &[(&str, usize, usize)] = &[
    // AI providers.
    ("sk-", 20, ANY),
    ("sk_", 20, ANY),
    ("gsk_", 20, 52),
    ("xai-", 20, 80),
    ("AIza", 20, 35),
    ("AQ.Ab", 20, ANY),
    ("hf_", 20, 34),
    ("r8_", 20, 37),
    ("pplx-", 20, ANY),
    ("nvapi-", 20, ANY),
    ("csk-", 20, ANY),
    ("tgp_v1_", 20, ANY),
    ("fw_", 20, ANY),
    // Code and packages.
    ("ghp_", 12, 36),
    ("gho_", 12, 36),
    ("ghu_", 12, 36),
    ("ghs_", 12, 36),
    ("ghr_", 12, 36),
    ("github_pat_", 20, 82),
    ("glpat-", 16, 20),
    ("gldt-", 16, 20),
    ("glrt-", 16, 20),
    ("glptt-", 16, 40),
    ("ATATT3", 20, ANY),
    ("ATCTT3", 20, ANY),
    ("ATBB", 20, 32),
    ("npm_", 20, 36),
    ("pypi-", 20, ANY),
    ("rubygems_", 20, 48),
    ("dckr_pat_", 20, 27),
    ("cio", 32, 32),
    // Clouds and servers.
    ("AKIA", 16, 16),
    ("ASIA", 16, 16),
    ("LTAI", 16, ANY),
    ("ya29.", 20, ANY),
    ("1//0", 30, ANY),
    ("GOCSPX-", 20, 28),
    ("dop_v1_", 20, 64),
    ("doo_v1_", 20, 64),
    ("dor_v1_", 20, 64),
    ("hvs.", 20, ANY),
    ("hvb.", 20, ANY),
    ("dp.pt.", 20, ANY),
    ("pul-", 40, 40),
    ("dapi", 32, 32),
    ("tskey-", 20, ANY),
    ("sbp_", 30, 40),
    ("NRAK-", 20, 27),
    ("glsa_", 20, 41),
    ("sntrys_", 20, ANY),
    ("sntryu_", 20, 64),
    // Messages and mail.
    ("xoxa-", 16, ANY),
    ("xoxb-", 16, ANY),
    ("xoxe", 16, ANY),
    ("xoxp-", 16, ANY),
    ("xoxr-", 16, ANY),
    ("xoxs-", 16, ANY),
    ("xapp-", 16, ANY),
    ("SG.", 40, 66),
    ("xkeysib-", 20, 81),
    ("key-", 32, 32),
    ("re_", 24, 33),
    // Payments and shops.
    ("rk_", 20, ANY),
    ("whsec_", 20, ANY),
    ("rzp_live_", 12, 14),
    ("rzp_test_", 12, 14),
    ("sq0atp-", 20, 22),
    ("sq0csp-", 20, 43),
    ("shpat_", 20, 32),
    ("shpca_", 20, 32),
    ("shppa_", 20, 32),
    ("shpss_", 20, 32),
    // Work tools.
    ("PMAK-", 20, 59),
    ("lin_api_", 20, 40),
    ("ntn_", 20, 46),
    ("secret_", 32, 43),
    ("figd_", 20, ANY),
    ("CFPAT-", 20, 43),
    ("AGE-SECRET-KEY-1", 20, 58),
    // Signed tokens, which are three such parts with dots between them.
    ("eyJ", 17, ANY),
];

const SCHEME: &str = "://";
const PRIVATE_KEY: &str = "PRIVATE KEY";

/// Finds all of these places in one go.
static PLACES: LazyLock<AhoCorasick> = LazyLock::new(|| {
    let begins = FORMS.iter().map(|form| form.0).chain([SCHEME, PRIVATE_KEY]);
    let mut builder = AhoCorasick::builder();
    builder
        .match_kind(MatchKind::LeftmostLongest)
        .build(begins)
        .expect("a short fixed list")
});

pub fn find(r: Reader, found: &mut Vec<Found>) {
    let mut blocks = Vec::new();
    let mut done = 0;
    for place in PLACES.find_iter(r.text) {
        let (at, end) = (place.start(), place.end());
        let Some(&(_, least, whole)) = FORMS.get(place.pattern().as_usize()) else {
            if &r.text[at..end] == SCHEME {
                in_address(r, end, found);
            } else {
                blocks.push(at);
            }
            continue;
        };
        if at >= done
            && r.begins_word(at)
            && let Some(end) = read(r, end, least, whole, is_in_key)
        {
            done = end;
            found.push(Found {
                place: at..end,
                kind: Kind::Key,
            });
        }
    }
    private_blocks(r, &blocks, found);
    unlisted(r, found);
}

/// So much decides whether something is a key. The rest is read only if it is one.
const DECIDES: usize = 200;

/// The end of the key that begins here, also if line breaks or a space cut it. Nothing if it is no key.
pub fn read(r: Reader, start: usize, least: usize, whole: usize, fits: Fits) -> Option<usize> {
    let mut is_key = false;
    let mut length = 0;
    let mut piece = start;
    let mut cuts = 0;
    loop {
        let mut end = r.run(piece, DECIDES, fits);
        if !is_key && length + end - piece >= least && !is_wordy(r.part(start, end)) {
            is_key = true;
        }
        if is_key {
            end = r.run(end, ANY, fits);
        }
        length += end - piece;
        let incomplete = length < if whole == ANY { least.max(20) } else { whole };
        let next = r
            .after_cut(end)
            .filter(|_| length < whole && (is_key || cuts < 4));
        let next =
            next.filter(|next| goes_on(r.part(*next, r.run(*next, DECIDES, fits)), incomplete));
        match next {
            Some(next) => piece = next,
            None => return is_key.then_some(end),
        }
        cuts += 1;
    }
}

/// Whether this is the next piece of a key, and not the next word or line.
fn goes_on(piece: &str, incomplete: bool) -> bool {
    let has = |fits: fn(&u8) -> bool| piece.as_bytes().iter().skip(1).any(fits);
    let (lower, upper) = (has(u8::is_ascii_lowercase), has(u8::is_ascii_uppercase));
    let digit = piece.bytes().any(|b| b.is_ascii_digit());
    if incomplete {
        piece.len() > 2 && ((digit && (lower || upper)) || (lower && upper) || !is_wordy(piece))
    } else {
        (piece.len() >= 8 && digit && lower && upper) || (piece.len() >= 16 && !is_wordy(piece))
    }
}

fn is_in_key(r: &Reader, at: usize) -> bool {
    match r.at(at) {
        b'_' | b'-' => true,
        b'.' => !r.ends_word(at + 1),
        b => b.is_ascii_alphanumeric(),
    }
}

/// `scheme://name:password@host`, where the name stays readable, and the key at the end of a webhook.
fn in_address(r: Reader, start: usize, found: &mut Vec<Found>) {
    let end = r.run(start, 300, |r, at| {
        !matches!(r.at(at), 0..=b' ' | b'"' | b'<' | b'>' | b'`')
    });
    let address = &r.bytes[start..end];
    let position = |part: &[u8], wanted: &[u8]| part.iter().position(|b| wanted.contains(b));
    let host_end = position(address, b"/?#").unwrap_or(address.len());
    let mut hide = |from: usize, to: usize, kind| {
        found.push(Found {
            place: start + from..start + to,
            kind,
        });
    };
    let last = address
        .iter()
        .rposition(|b| *b == b'/')
        .map_or(0, |slash| slash + 1);
    let key_end = r.run(start + last, 300, is_in_key) - start;
    let key = r.part(start + last, start + key_end);
    if r.part(start, end).contains("hooks") && key.len() >= 16 && !is_wordy(key) {
        hide(last, key_end, Kind::Key);
    }
    let colon = position(&address[..host_end], b":");
    if let Some(at) = address[..host_end].iter().rposition(|b| *b == b'@') {
        match colon.filter(|colon| *colon < at) {
            Some(colon) => hide(colon + 1, at, Kind::Password),
            None if at >= 16 && !is_wordy(r.part(start, start + at)) => hide(0, at, Kind::Key),
            None => {}
        }
        return;
    }
    // A password with a slash in it. After a colon that is no password comes a port.
    if let Some(colon) = colon.filter(|_| address[0] != b'[')
        && !address[colon + 1..host_end].iter().all(u8::is_ascii_digit)
        && let Some(at) = position(&address[host_end..], b"@")
    {
        hide(colon + 1, host_end + at, Kind::Password);
    }
}

/// From the first to the last line of a private key. If one of them is not in the text, whatever looks like a part of it.
fn private_blocks(r: Reader, places: &[usize], found: &mut Vec<Found>) {
    let mut open = None;
    let mut done = 0;
    let mut hide = |place| {
        found.push(Found {
            place,
            kind: Kind::Key,
        })
    };
    for (index, at) in places.iter().enumerate() {
        let Some((line, begins)) = block_line(r, *at) else {
            continue;
        };
        let mut after = at + PRIVATE_KEY.len();
        after += if r.bytes[after..].starts_with(b" BLOCK") {
            6
        } else {
            0
        };
        after = r.run(after, 5, |r, at| r.at(at) == b'-');
        if begins {
            let limit = places.get(index + 1).map_or(r.bytes.len(), |next| *next);
            let cut_off = body_after(r, after, limit);
            hide(line..cut_off);
            open = Some(line);
            done = cut_off;
        } else {
            let start = open.take().unwrap_or_else(|| body_before(r, line, done));
            hide(start..after);
            done = after;
        }
    }
}

/// Where the dashes before BEGIN or END start, and whether it is BEGIN.
fn block_line(r: Reader, at: usize) -> Option<(usize, bool)> {
    let before = r.part(at.saturating_sub(40), at);
    let begin = before.rfind("BEGIN ").map(|place| (place, true));
    let end = before.rfind("END ").map(|place| (place, false));
    let (place, begins) = begin.max(end)?;
    let dashes = before[..place].trim_end_matches(' ');
    let start = dashes.trim_end_matches('-').len();
    (dashes.len() - start >= 4 && !before[place..].contains('\n'))
        .then_some((at - (before.len() - start), begins))
}

fn is_in_body(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"+/=\\".contains(&byte)
}

fn is_body(line: &str) -> bool {
    let line = line.trim();
    let header = ["Proc-Type:", "DEK-Info:", "Version:", "Comment:"];
    header.iter().any(|name| line.starts_with(name)) || line.bytes().all(is_in_body)
}

fn body_after(r: Reader, start: usize, limit: usize) -> usize {
    let mut end = start;
    for line in r
        .part(start, limit)
        .split_inclusive('\n')
        .take_while(|line| is_body(line))
    {
        end += line.len();
    }
    // A line that goes on with something else, such as the quote at the end of written out data.
    let rest = r.run(end, limit - end, |r, at| is_in_body(r.at(at)));
    end = if rest >= end + 16 { rest } else { end };
    r.text[..end].trim_end().len().max(start)
}

fn body_before(r: Reader, end: usize, limit: usize) -> usize {
    let mut start = end;
    for line in r.part(limit.min(end), end).split_inclusive('\n').rev() {
        if !is_body(line) || !line.ends_with('\n') {
            break;
        }
        start -= line.len();
    }
    start
}

/// Long and random, although nobody listed its form. Never in addresses and paths: there it is the name of a document, and
/// without it the AI could not open one.
fn unlisted(r: Reader, found: &mut Vec<Found>) {
    let fits: Fits = |r, at| r.at(at).is_ascii_alphanumeric() || b"+/=_-".contains(&r.at(at));
    let mut in_address = false;
    let mut at = 0;
    while at < r.bytes.len() {
        let end = r.run(at, ANY, fits);
        if end > at && r.begins_written_out_break(at) {
            at += 1;
        }
        if end == at {
            let ends = matches!(
                r.at(at),
                0..=b' ' | b'"' | b'\'' | b'<' | b'>' | b'(' | b')'
            );
            in_address = !ends && (in_address || r.bytes[at..].starts_with(SCHEME.as_bytes()));
            at += 1;
            continue;
        }
        let run = &r.bytes[at..end];
        in_address |= run.contains(&b'/') && matches!(r.before(at), b'.' | b'~');
        if !in_address && (32..=512).contains(&run.len()) && is_random(run) {
            found.push(Found {
                place: at..end,
                kind: Kind::Key,
            });
        }
        at = end;
    }
}

/// In random text, more than every second character is of another kind than the one before. In names it is every fifth.
fn is_random(text: &[u8]) -> bool {
    let kinds = text.iter().filter_map(|b| match b {
        b'0'..=b'9' => Some(0),
        b'a'..=b'z' => Some(1),
        b'A'..=b'Z' => Some(2),
        _ => None,
    });
    let mut counts = [0; 3];
    let mut changes = 0;
    let mut last = None;
    for kind in kinds {
        counts[kind] += 1;
        changes += usize::from(last.replace(kind) != Some(kind));
    }
    counts.iter().all(|count| *count >= 2) && changes * 100 >= counts.iter().sum::<usize>() * 40
}
