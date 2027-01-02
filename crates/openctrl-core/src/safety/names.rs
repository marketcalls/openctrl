//! Reads the name of a control as a person sees it, whatever letters it is made of.

/// The words of a name in lower case, without what nobody can see.
#[derive(Clone, Debug, Default)]
pub(super) struct Name {
    pub words: Vec<String>,
    /// The same, with names from the code taken apart: "btnDeleteAll" is "btn", "delete", "all" here.
    pub pieces: Vec<String>,
    /// Some letters were from another alphabet or a special font, and only look like these.
    pub disguised: bool,
    /// Letters that English does not have.
    pub foreign: bool,
    /// The same with the word for "&" and "+", if there is one: "Preview & post". Only for finding what is risky, because the
    /// titles of settings and windows are known without it.
    pub with_and: Option<Box<Name>>,
}

pub(super) fn read(text: &str) -> Name {
    let mut name = read_letters(text);
    name.with_and = with_and(text).map(|text| Box::new(read_letters(&text)));
    name
}

/// A plus stands for the word only between two words, not in "C++" and "+ New".
fn with_and(text: &str) -> Option<String> {
    if !text.contains(['&', '\u{ff06}', '\u{fe60}', '+', '\u{ff0b}', '\u{fe62}']) {
        return None;
    }
    let visible: Vec<_> = text.chars().filter(|&c| !is_invisible(c)).collect();
    let is_word = |c: &char| c.is_alphanumeric();
    let mut found = false;
    let mut changed = String::new();
    for (at, &c) in visible.iter().enumerate() {
        let (before, after) = (&visible[..at], &visible[at + 1..]);
        let between = before.iter().any(is_word) && after.iter().any(is_word);
        let sides = [before.last(), after.first()].map(|c| c.copied().unwrap_or_default());
        let joins = match c {
            '&' | '\u{ff06}' | '\u{fe60}' => true,
            '+' | '\u{ff0b}' | '\u{fe62}' => {
                sides.iter().all(is_word) || sides.iter().all(|c| c.is_whitespace())
            }
            _ => false,
        };
        if joins && between {
            found = true;
            changed.push_str(" and ");
        } else {
            changed.push(c);
        }
    }
    found.then_some(changed)
}

fn read_letters(text: &str) -> Name {
    let mut name = Name::default();
    let mut plain = String::new();
    let visible = text
        .chars()
        .filter(|&c| !is_invisible(c) && !is_dot_below(c));
    let visible: Vec<_> = visible.map(without_dot_below).collect();
    for (at, &c) in visible.iter().enumerate() {
        let inside = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric());
        let within = at > 0 && inside(visible.get(at - 1)) && inside(visible.get(at + 1));
        match c {
            _ if c.is_ascii_alphanumeric() => plain.push(c),
            // "Don't" is one word.
            '\'' | '\u{2019}' | '\u{2018}' | '\u{2bc}' | '`' | '\u{b4}' if within => {}
            '|' | '!' if within => plain.push('l'),
            '$' if within => plain.push('s'),
            '@' if within => plain.push('a'),
            _ if !c.is_alphanumeric() && !is_letter_like(c) => plain.push(' '),
            _ => match (looks_like(c), without_accent(c)) {
                (Some(latin), _) => {
                    name.disguised = true;
                    plain.push(latin);
                }
                (_, Some(latin)) => {
                    name.foreign = true;
                    plain.push(latin);
                }
                _ => {
                    name.foreign = true;
                    plain.push(c);
                }
            },
        }
    }
    let words = plain.split_whitespace();
    let pieces = words
        .clone()
        .flat_map(humps)
        .map(str::to_lowercase)
        .collect();
    name.words = join_letters(words.map(str::to_lowercase).collect());
    name.pieces = join_letters(pieces);
    name
}

/// Two words that a person would read as the same have the same key. A number at the end is left out, as in "Delete2".
pub(super) fn key(word: &str) -> String {
    let name = word.trim_end_matches(|c: char| c.is_ascii_digit());
    look(if name.chars().count() > 2 { name } else { word })
}

/// The same with a number at the end, which may stand for letters: "Se11".
pub(super) fn look(word: &str) -> String {
    if !word.contains(|c: char| c.is_alphabetic()) {
        return word.into();
    }
    let same = |c| match c {
        'i' | '1' => 'l',
        '0' => 'o',
        '3' => 'e',
        '5' => 's',
        '4' => 'a',
        '7' => 't',
        c => c,
    };
    let look: String = word.chars().map(same).collect();
    look.replace("rn", "m").replace("vv", "w")
}

/// For people: on one line, without anything invisible, and not longer than this.
pub(super) fn shown(text: &str, longest: usize) -> String {
    let visible: String = text
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|&c| !is_invisible(c))
        .collect();
    let line = visible.split_whitespace().collect::<Vec<_>>().join(" ");
    crate::screen::shortened(&line, longest)
}

pub(super) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

pub(super) fn is_invisible(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{34f}' | '\u{61c}' | '\u{115f}' | '\u{1160}' | '\u{17b4}' | '\u{17b5}'
        | '\u{180b}'..='\u{180f}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{3164}' | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}' | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{e0fff}'
        // Marks that are drawn over the letter before them
        | '\u{300}'..='\u{36f}' | '\u{483}'..='\u{489}' | '\u{1ab0}'..='\u{1aff}'
        | '\u{1dc0}'..='\u{1dff}' | '\u{20d0}'..='\u{20ff}' | '\u{fe20}'..='\u{fe2f}')
        || (c.is_control() && !c.is_whitespace())
}

/// The dot below a letter of an Indian script. Half of those who write "\u{916}\u{93c}\u{930}\u{940}\u{926}\u{947}\u{902}" (buy) leave it out.
fn is_dot_below(c: char) -> bool {
    matches!(
        c,
        '\u{93c}' | '\u{9bc}' | '\u{a3c}' | '\u{abc}' | '\u{b3c}' | '\u{cbc}'
    )
}

/// The same where the letter and its dot are one sign. The two marks for a vowel through the nose stand for each other, too.
fn without_dot_below(c: char) -> char {
    match c {
        '\u{901}' => '\u{902}',
        '\u{958}' => '\u{915}',
        '\u{959}' => '\u{916}',
        '\u{95a}' => '\u{917}',
        '\u{95b}' => '\u{91c}',
        '\u{95c}' => '\u{921}',
        '\u{95d}' => '\u{922}',
        '\u{95e}' => '\u{92b}',
        '\u{95f}' => '\u{92f}',
        '\u{9dc}' => '\u{9a1}',
        '\u{9dd}' => '\u{9a2}',
        '\u{9df}' => '\u{9af}',
        '\u{a33}' => '\u{a32}',
        '\u{a36}' => '\u{a38}',
        '\u{a59}' => '\u{a16}',
        '\u{a5a}' => '\u{a17}',
        '\u{a5b}' => '\u{a1c}',
        '\u{a5e}' => '\u{a2b}',
        '\u{b5c}' => '\u{b21}',
        '\u{b5d}' => '\u{b22}',
        c => c,
    }
}

/// Letters in circles and squares do not count as letters elsewhere.
fn is_letter_like(c: char) -> bool {
    matches!(c, '\u{249c}'..='\u{24e9}' | '\u{1f110}'..='\u{1f189}' | '\u{1f1e6}'..='\u{1f1ff}')
}

/// The Latin letter that this one imitates.
fn looks_like(c: char) -> Option<char> {
    let code = c as u32;
    let letter = |start: u32, count: u32| {
        let at = code.checked_sub(start).filter(|at| *at < count)? % 26;
        char::from_u32('a' as u32 + at)
    };
    let special_fonts = letter(0x1d400, 676)
        .or_else(|| letter(0x249c, 26))
        .or_else(|| letter(0x24b6, 52))
        .or_else(|| letter(0x1f110, 26))
        .or_else(|| letter(0x1f130, 26))
        .or_else(|| letter(0x1f150, 26))
        .or_else(|| letter(0x1f170, 26))
        .or_else(|| letter(0x1f1e6, 26));
    let wide = code
        .checked_sub(0xfee0)
        .filter(|plain| (0x21..0x7f).contains(plain))
        .and_then(char::from_u32);
    let digit = code
        .checked_sub(0x1d7ce)
        .filter(|at| *at < 50)
        .and_then(|at| char::from_digit(at % 10, 10));
    special_fonts.or(wide).or(digit).or_else(|| {
        let found = IMITATIONS.iter().find(|(_, others)| others.contains(c));
        found.map(|(latin, _)| *latin)
    })
}

fn without_accent(c: char) -> Option<char> {
    let found = ACCENTS.iter().find(|(_, others)| others.contains(c));
    found.map(|(latin, _)| *latin)
}

/// Mostly Cyrillic, Greek, Armenian, Cherokee, small capitals and mathematical letters. Not complete, and it need not be: a
/// button with any other foreign letter asks as well.
const IMITATIONS: [(char, &str); 26] = [
    ('a', "аАαΑɑᴀꭺᎪ⍺"),
    ('b', "ВвΒЬьʙᴃℬᏴᛒ"),
    ('c', "сСϲϹᴄⅽⅭℂℭⲥᏟ"),
    ('d', "ԁԀᴅⅾⅮⅆⅅᎠꓓժ"),
    ('e', "еЕεΕёЁᴇℯℰⅇℇᎬҽ"),
    ('f', "ғҒϝϜꜰℱᖴք"),
    ('g', "ɡԌԍɢℊᏀց"),
    ('h', "һНнΗʜℋℌℍℎᎻհ"),
    ('i', "іІιΙїЇıɪⅰⅠℐℑⅈℹӏᎥ"),
    ('j', "јЈϳͿᴊⅉᎫյ"),
    ('k', "кКκΚᴋᏦK"),
    ('l', "ӀⅼⅬʟℓℒᏞǀ∣⎸ⵏ"),
    ('m', "мМΜᴍⅿⅯℳᎷ"),
    ('n', "пΝηɴℕոռ"),
    ('o', "оОοΟσᴏℴօՕ೦०௦"),
    ('p', "рРρΡᴘℙ℘Ꮲ"),
    ('q', "ԛԚℚգզ"),
    ('r', "гʀᴦℛℜℝᎡᏒ"),
    ('s', "ѕЅꜱʂᏚՏ"),
    ('t', "тТτΤᴛᎢ"),
    ('u', "υսᴜ∪Սц"),
    ('v', "νѵѴᴠⅴⅤᏙ"),
    ('w', "ԝԜωᴡᎳɯш"),
    ('x', "хХχΧⅹⅩ᙮"),
    ('y', "уУүҮγΥʏᎩỿ"),
    ('z', "ᴢℤΖᏃʐℨ"),
];

const ACCENTS: [(char, &str); 22] = [
    ('a', "àáâãäåāăąǎÀÁÂÃÄÅĀĂĄǍạảấầậắằặæÆ"),
    ('c', "çćĉċčÇĆĈĊČ"),
    ('d', "ďđðĎĐÐ"),
    ('e', "èéêëēĕėęěÈÉÊËĒĔĖĘĚẹẻếềệ"),
    ('g', "ĝğġģĜĞĠĢ"),
    ('h', "ĥħĤĦ"),
    ('i', "ìíîïĩīĭįÌÍÎÏĨĪĬĮİịỉ"),
    ('j', "ĵĴ"),
    ('k', "ķĶ"),
    ('l', "ĺļľŀłĹĻĽĿŁ"),
    ('n', "ñńņňÑŃŅŇ"),
    ('o', "òóôõöøōŏőÒÓÔÕÖØŌŎŐọỏốồộớờợơƠœŒ"),
    ('p', "þÞ"),
    ('r', "ŕŗřŔŖŘ"),
    ('s', "śŝşšßŚŜŞŠșȘ"),
    ('t', "ţťŧŢŤŦțȚ"),
    ('u', "ùúûüũūŭůűųÙÚÛÜŨŪŬŮŰŲụủứừựưƯ"),
    ('w', "ŵŴ"),
    ('y', "ýÿŷÝŸŶ"),
    ('z', "źżžŹŻŽ"),
    ('m', "ḿḾ"),
    ('b', "ḃḂ"),
];

/// "btnDeleteAll" becomes "btn", "Delete", "All".
pub(super) fn humps(word: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let mut start = 0;
    let mut before = ' ';
    for (at, c) in word.char_indices() {
        if before.is_lowercase() && c.is_uppercase() {
            pieces.push(&word[start..at]);
            start = at;
        }
        before = c;
    }
    pieces.push(&word[start..]);
    pieces
}

/// "D e l e t e" becomes one word.
fn join_letters(words: Vec<String>) -> Vec<String> {
    if words.iter().filter(|word| word.len() < 3).count() < 3 {
        return words;
    }
    let mut joined: Vec<String> = Vec::new();
    let mut run = String::new();
    let mut count = 0;
    let close = |run: &mut String, count: &mut usize, joined: &mut Vec<String>| {
        if *count > 2 {
            joined.push(std::mem::take(run));
        } else {
            joined.extend(run.drain(..).map(String::from));
        }
        *count = 0;
    };
    for word in words {
        let mut letters = word.chars();
        match (letters.next(), letters.next()) {
            (Some(only), None) if only.is_alphabetic() => {
                run.push(only);
                count += 1;
            }
            _ => {
                close(&mut run, &mut count, &mut joined);
                joined.push(word);
            }
        }
    }
    close(&mut run, &mut count, &mut joined);
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> String {
        read(text).pieces.join(" ")
    }

    #[test]
    fn a_dot_below_an_indian_letter_makes_no_difference() {
        for (with, without) in [
            (
                "\u{916}\u{93c}\u{930}\u{940}\u{926}\u{947}\u{902}",
                "\u{916}\u{930}\u{940}\u{926}\u{947}\u{902}",
            ),
            (
                "\u{959}\u{930}\u{940}\u{926}\u{947}\u{902}",
                "\u{916}\u{930}\u{940}\u{926}\u{947}\u{902}",
            ),
            ("\u{9dc}", "\u{9a1}"),
            ("\u{939}\u{93e}\u{901}", "\u{939}\u{93e}\u{902}"),
        ] {
            assert_eq!(read(with).words, read(without).words, "{with}");
        }
    }

    #[test]
    fn reads_a_name_as_a_person_sees_it() {
        for text in [
            "Delete All",
            "  delete \u{a0} ALL\u{2026} ",
            "De\u{200b}lete A\u{2060}ll",
            "D\u{336}e\u{336}lete all",
            "\u{202e}Delete All\u{202c}",
            "\u{1f5d1}\u{fe0f} Delete all",
            "\u{ff24}elete all",
            "\u{1d403}\u{1d41e}\u{1d425}\u{1d41e}\u{1d42d}\u{1d41e} all",
            "\u{24b9}elete all",
            "D\u{435}l\u{435}t\u{435} all",
            "D.e.l.e.t.e All",
            "delete_all",
            "delete-all",
            "DeleteAll",
        ] {
            assert_eq!(words(text), "delete all", "{text}");
        }
        assert_eq!(words("Don\u{2019}t Save"), "dont save");
        assert_eq!(words("\u{1f5d1}\u{fe0f}"), "");
        assert_eq!(words("Delete (3)"), "delete 3");
    }

    #[test]
    fn tells_when_letters_are_not_what_they_seem() {
        assert!(read("D\u{435}lete").disguised);
        assert!(read("\u{ff24}elete").disguised);
        assert!(!read("Delete").disguised);
        assert!(read("L\u{f6}schen").foreign);
        assert!(read("\u{524a}\u{9664}").foreign);
        assert!(!read("Delete \u{2318}D \u{2013} \u{201c}3\u{201d}").foreign);
    }

    #[test]
    fn letters_that_look_alike_have_the_same_key() {
        for twin in ["DeIete", "De1ete", "de|ete", "D3lete", "delete2"] {
            let name = read(twin);
            assert_eq!(key(&name.words.concat()), key("delete"), "{twin}");
        }
        assert_eq!(key("rernove"), key("remove"));
        assert_eq!(key("p0st"), key("post"));
        // A number stays a number.
        assert_eq!(key("150"), "150");
    }

    #[test]
    fn a_long_name_is_cut_and_stays_on_one_line() {
        assert_eq!(shown(" one\ntwo\u{200b} ", 20), "one two");
        assert_eq!(shown("one two three", 8), "one two\u{2026}");
    }
}
