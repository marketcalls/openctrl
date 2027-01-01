//! Makes the name of a file out of what a person says.

/// Shorter than every disk allows, so that an ending, a number and the folders before it still fit.
const MOST_BYTES: usize = 200;
const MOST_LETTERS: usize = 100;

/// Windows keeps these for its devices, also with an ending and in small letters.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];
/// And these with a number behind them.
const PORTS: [&str; 2] = ["COM", "LPT"];

/// A name that every system allows, without its ending, from what the person said. Nothing if nothing of it is left.
pub fn name(words: &str) -> Option<String> {
    let allowed: String = words.chars().filter_map(allowed).collect();
    let words: Vec<&str> = allowed.split_whitespace().collect();
    let whole = words.join(" ");
    let short = trimmed(shortened(trimmed(&whole)));
    (!short.is_empty()).then(|| not_a_device(short))
}

/// The sign that stands for this one in a name. Nothing if it falls away.
fn allowed(sign: char) -> Option<char> {
    match sign {
        '/' | '\\' | ':' | '|' => Some('-'),
        '*' | '?' | '"' | '<' | '>' => None,
        // They turn the direction around, so that "gnp.exe" could look like "exe.png". Or nobody sees them at all.
        '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{061c}' | '\u{feff}' => None,
        '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' => None,
        sign if sign.is_whitespace() => Some(' '),
        sign if sign.is_control() => None,
        sign => Some(sign),
    }
}

/// Windows drops dots and spaces at the end, and a dot at the beginning hides a file elsewhere.
fn trimmed(name: &str) -> &str {
    // The last one joins two letters, and has nothing to join at an end.
    name.trim_matches([' ', '.', '-', '\u{200c}', '\u{200d}'])
}

/// Ends at a word if there is one, so that none is cut in two.
fn shortened(name: &str) -> &str {
    let mut ends = name
        .char_indices()
        .map(|(begin, sign)| begin + sign.len_utf8());
    let most = ends
        .by_ref()
        .take(MOST_LETTERS)
        .take_while(|end| *end <= MOST_BYTES)
        .last()
        .unwrap_or(0);
    if most == name.len() {
        return name;
    }
    let short = &name[..most];
    // Whole words, unless the last one is so long that nearly nothing would be left.
    if name[most..].starts_with(' ') {
        return short;
    }
    match short.rfind(' ') {
        Some(end) if end >= most / 2 => &short[..end],
        _ => short,
    }
}

fn not_a_device(name: &str) -> String {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let large = stem.to_uppercase();
    let port = PORTS.iter().any(|port| {
        let number = large.strip_prefix(port);
        number.is_some_and(|number| {
            let mut signs = number.chars();
            let first = signs
                .next()
                .is_some_and(|sign| "0123456789¹²³".contains(sign));
            first && signs.next().is_none()
        })
    });
    if port || DEVICES.contains(&large.as_str()) {
        format!("{stem}_{}", &name[stem.len()..])
    } else {
        name.to_owned()
    }
}
