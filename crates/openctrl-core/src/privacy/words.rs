//! Values that only a word next to them gives away, such as "password: ..." or "482913 is your code".

use super::find::{Found, Kind};
use super::labels::{Label, has_no_spaces, label, words};
use super::link::{Link, explained, far_links, has, link};
use super::reader::{Reader, is_digit, is_letter_or_digit, is_mixed, is_space, is_wordy};
use super::{keys, numbers};
use std::ops::Range;

/// What the text talks about anywhere, for forms that need no word directly next to them.
#[derive(Default)]
pub struct Mentioned {
    pub aadhaar: bool,
    pub social: bool,
    pub pan: bool,
    pub ifsc: bool,
    pub upi: bool,
}

pub fn find(r: Reader, found: &mut Vec<Found>) -> Mentioned {
    let mut mentioned = Mentioned::default();
    let words = words(r);
    let mut index = 0;
    let mut done = 0;
    while let Some(word) = words.get(index) {
        let Some((label, count)) = label(r, &words[index..]) else {
            index += 1;
            continue;
        };
        let place = word.start..words[index + count - 1].end;
        index += count;
        match label {
            Label::Aadhaar => mentioned.aadhaar = true,
            Label::Social => mentioned.social = true,
            Label::Pan => mentioned.pan = true,
            Label::Ifsc => mentioned.ifsc = true,
            Label::Upi => mentioned.upi = true,
            _ => {}
        }
        if place.start < done {
            continue;
        }
        for one in judge(r, label, &place) {
            done = done.max(one.place.end);
            found.push(one);
        }
    }
    mentioned
}

/// What the answer to a question is, if the question asks for something private and the answer looks like it.
pub fn answers(question: Reader, answer: &str) -> Option<Kind> {
    let words = words(question);
    let mut labels = (0..words.len()).filter_map(|index| label(question, &words[index..]));
    labels.find_map(|(label, _)| {
        let is_word = !answer.contains(char::is_whitespace) && answer.len() >= 4;
        let is_word = is_word && !has(NO_PASSWORDS, answer) && !has(REPLIES, answer);
        let first = answer.split_whitespace().next().unwrap_or_default();
        let is_phrase = answer.len() >= 8 && !has(NO_PASSWORDS, first) && !has(REPLIES, first);
        let is_number = answer
            .split_whitespace()
            .all(|part| part.contains(|c: char| c.is_ascii_digit() || c == '@'))
            && answer.len() >= 3;
        let (kind, fits) = match label {
            Label::Password | Label::Pass => (Kind::Password, is_word),
            Label::Phrase => (Kind::Password, is_phrase),
            Label::Secret => (Kind::Key, is_word),
            Label::Code { .. } | Label::Codes | Label::Pin | Label::CardCheck => {
                (Kind::Code, is_number)
            }
            Label::Number(kind, ..) => (kind, is_number),
            Label::Mixed(..) | Label::Aadhaar | Label::Social | Label::Pan => (Kind::Id, is_number),
            Label::Iban | Label::Ifsc | Label::Upi => (Kind::Account, is_number),
            Label::Named
            | Label::Authorization
            | Label::Bearer
            | Label::PinCode
            | Label::Harmless => return None,
        };
        fits.then_some(kind)
    })
}

/// Answers that are no password.
const REPLIES: &str =
    "yes nope sure okay cancel stop skip continue later i it go do nothing whatever leave keep use";

/// Looks after the label first, and then before it.
fn judge(r: Reader, label: Label, place: &Range<usize>) -> Vec<Found> {
    let link = link(r, place.end);
    // An ordinary word in other sentences: "acc to Kim", "a sin".
    let name = r.part(place.start, place.end);
    let is_sure = name == name.to_uppercase() || link.is_some_and(|link| link.signs);
    if has("acc sin dni", name) && !is_sure {
        return Vec::new();
    }
    if label == Label::Codes {
        let beside = link.map_or(Vec::new(), |link| codes(r, link.value));
        return match beside.is_empty() {
            true => list_below(r, place.end),
            false => beside,
        };
    }
    let found = link.and_then(|link| after(r, label, link, place));
    found
        .or_else(|| before(r, label, place.start))
        .into_iter()
        .collect()
}

fn after(r: Reader, label: Label, link: Link, place: &Range<usize>) -> Option<Found> {
    let name = place;
    let (place, kind) = match label {
        Label::Password => {
            let far = || far_password(r, place.end);
            (password(r, link).or_else(far)?, Kind::Password)
        }
        Label::Pass => {
            let near = r
                .part(place.start.saturating_sub(40), place.start)
                .to_lowercase();
            let beside_name = near.contains("user") || near.contains("login");
            let value = password(r, link).filter(|_| link.signs && !link.next_line)?;
            let clear = beside_name || is_mixed(r.part(value.start, value.end));
            (clear.then_some(value)?, Kind::Password)
        }
        Label::Phrase => (phrase(r, link)?, Kind::Password),
        Label::Secret => {
            let code = code_at(r, link.value, false).filter(|code| link.said && code.len() >= 6);
            let code = code.map(|code| (code, Kind::Code));
            code.or_else(|| Some((secret(r, link)?, Kind::Key)))?
        }
        Label::Named => (named(r, link, place.start)?, Kind::Key),
        Label::Authorization | Label::Bearer => (authorization(r, link, label)?, Kind::Key),
        Label::Code { .. } | Label::Pin | Label::PinCode | Label::CardCheck => {
            let code = code(r, label, link, place).or_else(|| far_code(r, label, place));
            let code =
                code.filter(|code| !is_of_a_trip(r, name, code) && !is_postal(r, name, code));
            // `code=...` in an address can be a key.
            let key = || match label {
                Label::Code { sure: false } => Some((named(r, link, place.start)?, Kind::Key)),
                _ => None,
            };
            code.map(|code| (code, Kind::Code)).or_else(key)?
        }
        Label::Number(kind, least, most) => (number(r, link.value, least, most)?, kind),
        Label::Mixed(least, most) => (letters_and_digits(r, link.value, least, most)?, Kind::Id),
        Label::Aadhaar => (number(r, link.value, 12, 16)?, Kind::Id),
        Label::Social => (number(r, link.value, 9, 9)?, Kind::Id),
        Label::Pan => (numbers::pan_in_pieces(r, link.value)?, Kind::Id),
        Label::Iban => {
            let end = numbers::iban(r, link.value, false).filter(|_| r.begins_word(link.value))?;
            (link.value..end, Kind::Account)
        }
        // Codes are a list. The others are found by their form.
        Label::Codes | Label::Ifsc | Label::Upi | Label::Harmless => return None,
    };
    Some(Found { place, kind })
}

/// The confirmation code of a flight or a stay. People need it to check in, and an airline that calls it "booking reference" does
/// not hide it either. One of digits alone can always be a code to sign in.
fn is_of_a_trip(r: Reader, label: &Range<usize>, code: &Range<usize>) -> bool {
    const TRIPS: &str = "flight flights booking reservation itinerary trip hotel stay nights airline boarding checkin";
    const NEAR: usize = 300;
    let name = r.part(label.start, label.end).to_lowercase();
    let has_letters = r.text[code.clone()].contains(|it: char| it.is_ascii_alphabetic());
    let from = r.text.floor_char_boundary(label.start.saturating_sub(NEAR));
    let to = r
        .text
        .ceil_char_boundary((label.end + NEAR).min(r.text.len()));
    let mut words = r.text[from..to].split(|it: char| !it.is_alphanumeric());
    name == "confirmation code" && has_letters && words.any(|word| has(TRIPS, word))
}

/// "PIN: 560001" in an address in India. A parcel, a door and a bank have an address, too, and their PIN is a secret.
fn is_postal(r: Reader, label: &Range<usize>, code: &Range<usize>) -> bool {
    const PLACES: &str = "city town village district road street lane nagar taluk";
    const SECRETS: &str = "your my parcel package delivery courier locker box door gate room lock alarm login log sign account \
                           code card bank wallet app collect pickup pick open enter secret";
    const NEAR: usize = 80;
    let digits = &r.bytes[code.clone()];
    let is_six = digits.len() == 6 && digits.iter().all(u8::is_ascii_digit);
    if !is_six || !r.part(label.start, label.end).eq_ignore_ascii_case("pin") {
        return false;
    }
    // The next line may be another text of the window, so not more than one on each side.
    let from = r.text.floor_char_boundary(label.start.saturating_sub(NEAR));
    let to = r
        .text
        .ceil_char_boundary((code.end + NEAR).min(r.text.len()));
    let before = r.text[from..label.start].rmatch_indices('\n').nth(1);
    let behind = r.text[code.end..to].match_indices('\n').nth(1);
    let from = before.map_or(from, |(at, _)| from + at);
    let to = behind.map_or(to, |(at, _)| code.end + at);
    let words = || r.text[from..to].split(|it: char| !it.is_alphanumeric());
    words().any(|word| has(PLACES, word)) && !words().any(|word| has(SECRETS, word))
}

/// "482913 is your verification code", "J8369854 is my passport number".
fn before(r: Reader, label: Label, place: usize) -> Option<Found> {
    let word = || word_before(r, place);
    let whole = |found: Option<Range<usize>>| found.filter(|found| Some(found) == word().as_ref());
    let (place, kind) = match label {
        Label::Password => (password_before(r, place)?, Kind::Password),
        Label::Code { sure } => (code_before(r, place, sure)?, Kind::Code),
        Label::CardCheck => (code_before(r, place, true)?, Kind::Code),
        Label::Pin => (code_before(r, place, false)?, Kind::Code),
        Label::Number(kind, least, most) => (whole(number(r, word()?.start, least, most))?, kind),
        Label::Mixed(least, most) => (
            whole(letters_and_digits(r, word()?.start, least, most))?,
            Kind::Id,
        ),
        _ => return None,
    };
    Some(Found { place, kind })
}

/// What stands after "password" when it is no password.
pub const NO_PASSWORDS: &str = "required optional forgot forgotten reset change changed show hide hidden incorrect wrong invalid \
    valid correct weak strong medium missing empty blank expired must should needs cannot please enter type choose create \
    confirm your the and not too minimum min max maximum sign login log username user email remember same none null true false \
    yes string text see ask sent set unchanged never protected needed saved copied updated accepted only this that for with \
    without being undefined nil case about stored kept somewhere written located inside under available shown displayed known \
    unknown encrypted visible generated used found given based like similar unique secure safe old new now still already also \
    just very more less longer shorter temporary from below above there here what where";

fn password(r: Reader, link: Link) -> Option<Range<usize>> {
    let value = value(r, link)?;
    if let Some(all) = several_words(r, link, &value) {
        return Some(all);
    }
    let text = r.part(value.start, value.end);
    let word = text.trim_end_matches(['?', '!']);
    let strange =
        is_mixed(text) && text.len() >= 6 && !is_time(text) && !text.contains(['&', '=', '+', '/']);
    let sure = (link.said && !link.next_line) || strange;
    let is_address = text.contains("://");
    let shown = text.chars().any(|c| {
        !matches!(
            c,
            '*' | '-' | '.' | '_' | '•' | '●' | '·' | '∙' | '…' | 'x' | 'X'
        )
    });
    (sure && shown && !is_address && !has(NO_PASSWORDS, word) && text.len() >= 3).then_some(value)
}

/// "Blue kite 42" and "abcd efgh ijkl mnop", from its first word on. Spoken words often have no comma, so "sunshine open the mail"
/// must not become one password.
fn several_words(r: Reader, link: Link, first: &Range<usize>) -> Option<Range<usize>> {
    const MOST: usize = 5;
    const GOES_ON: &str = "and or then so but please in on at if when it is go open close click press type put use enter send \
                           log sign fill write start stop show find search play call read make create delete remove copy \
                           paste scroll switch turn take book buy pay order check tell ask thank thanks you continue add \
                           connect join move save user username login email remember next";
    if link.quote.is_some() || link.equals {
        return None;
    }
    // Mail services give out four groups of four letters for one app.
    let group = |r: &Reader, at: usize| r.at(at).is_ascii_lowercase();
    let is_group = |at: usize| r.run(at, 5, group) == at + 4;
    let ends_text = matches!(
        r.at(first.start + 19),
        0..=b'\x1f' | b',' | b'.' | b'"' | b')'
    );
    let groups = [0, 5, 10, 15].map(|it| first.start + it);
    let end = first.start + 19;
    if groups.into_iter().all(is_group) && ends_text {
        return Some(first.start..end);
    }
    let word = r.part(first.start, first.end);
    let ends = matches!(r.at(first.end), b' ') && link.said && !link.next_line;
    if !ends || is_mixed(word) || has(NO_PASSWORDS, word) && word != "correct" {
        return None;
    }
    let line = r.run(first.start, 80, |r, at| {
        !matches!(
            r.at(at),
            0..=b'\x1f'
                | b','
                | b'.'
                | b';'
                | b'!'
                | b'?'
                | b'('
                | b')'
                | b'|'
                | b'<'
                | b'"'
                | b':'
        )
    });
    let line = r.text.floor_char_boundary(line);
    let text = r.text[first.start..line].trim_end();
    let words: Vec<_> = text.split(' ').collect();
    let least = if word == "correct" { 3 } else { 2 };
    let is_one = (least..=MOST).contains(&words.len())
        && r.at(line) != b':'
        && words[1..]
            .iter()
            .all(|word| !word.is_empty() && !has(GOES_ON, word) && !has(NO_PASSWORDS, word));
    is_one.then(|| first.start..first.start + text.len())
}

/// "90days" and "10am" are no passwords.
fn is_time(text: &str) -> bool {
    let unit = text.trim_start_matches(|c: char| c.is_ascii_digit());
    unit.len() < text.len()
        && has(
            "am pm day days min mins hours chars characters -character -digit",
            unit,
        )
}

fn far_password(r: Reader, from: usize) -> Option<Range<usize>> {
    // "The password for ... is" leads to it. In other sentences only something that no word looks like counts.
    let leads = leads(r, from);
    let fits = |value: &Range<usize>| leads || is_mixed(r.part(value.start, value.end));
    far_links(r, from).find_map(|link| password(r, link).filter(fits))
}

/// Whether the sentence goes on with what a password or a code is for.
fn leads(r: Reader, from: usize) -> bool {
    [" for ", " of ", " to "]
        .iter()
        .any(|word| r.part(from, from + word.len()) == *word)
}

/// "hunter2 is my password": where the word before that begins and ends.
fn word_before(r: Reader, label: usize) -> Option<Range<usize>> {
    let before = r.part(label.saturating_sub(80), label);
    let end = &before[..explained(before, false).filter(|_| !before.ends_with(" is "))?];
    let word = end
        .rsplit([' ', '\n', '"', '\''])
        .find(|word| !word.is_empty())?;
    let start = label - before.len() + end.rfind(word)?;
    Some(start..start + word.len())
}

fn password_before(r: Reader, label: usize) -> Option<Range<usize>> {
    word_before(r, label).filter(|place| {
        let word = &r.text[place.clone()];
        is_mixed(word) && word.len() >= 6 && !is_time(word)
    })
}

/// Up to the quote that closes it, or to the next space.
fn value(r: Reader, link: Link) -> Option<Range<usize>> {
    let start = link.value;
    if let Some(quote) = link.quote {
        let line = &r.bytes[start..r.run(start, 200, |r, at| r.at(at) != b'\n')];
        let closed = line.iter().enumerate().position(|(index, b)| {
            let inside_word = *b == b'\'' && !r.ends_word(start + index + 1);
            *b == quote && !inside_word
        });
        if let Some(length) = closed {
            // Quotes inside of quotes: the second one has a backslash too.
            let inside = r.before(start - 1) == b'\\' && length > 0 && line[length - 1] == b'\\';
            let length = length - usize::from(inside);
            return (length > 0).then(|| start..start + length);
        }
    }
    let mut end = r.run(start, 200, |r, at| {
        let written_out = r.at(at) == b'\\' && matches!(r.at(at + 1), b'n' | b'r' | b't' | b'"');
        let tag = r.at(at) == b'<' && r.at(at + 1) == b'/';
        !matches!(r.at(at), 0..=b' ' | b'"') && !written_out && !tag
    });
    // "hunter2です": the sentence goes on without a space.
    if r.at(start).is_ascii() {
        let goes_on = |at: &usize| has_no_spaces(&r.bytes[*at..]);
        end = (start..end).find(goes_on).unwrap_or(end);
    }
    if link.equals {
        let next = r.bytes[start..end]
            .iter()
            .position(|b| matches!(b, b'&' | b';'));
        end = next.map_or(end, |next| start + next);
    }
    while end > start
        && matches!(
            r.bytes[end - 1],
            b'.' | b',' | b';' | b':' | b')' | b']' | b'}' | b'\'' | b'>'
        )
    {
        end -= 1;
    }
    (end > start).then(|| start..r.text.ceil_char_boundary(end))
}

fn phrase(r: Reader, link: Link) -> Option<Range<usize>> {
    // Twelve or more simple words, often numbered and over several lines.
    if let Some(words) = twelve_words(r, link.value) {
        return Some(words);
    }
    if link.quote.is_some() || !link.said || link.next_line {
        let below = lines_below(r, link.value).find_map(|at| twelve_words(r, at));
        return below.or_else(|| password(r, link));
    }
    let line = r
        .part(
            link.value,
            r.run(link.value, 300, |r, at| r.at(at) != b'\n'),
        )
        .trim_end();
    let first = line.split(' ').next().unwrap_or_default();
    // The best known example of a good one begins with "correct".
    let is_one = line.len() >= 8 && (first == "correct" || !has(NO_PASSWORDS, first));
    is_one.then(|| link.value..link.value + line.len())
}

/// Where the next lines begin.
fn lines_below(r: Reader, from: usize) -> impl Iterator<Item = usize> {
    const FAR: usize = 600;
    let to = r.text.len().min(from + FAR);
    let breaks = (from..to).filter(move |at| r.at(*at) == b'\n');
    breaks.map(|at| at + 1)
}

/// Twelve or more simple words that begin here.
fn twelve_words(r: Reader, from: usize) -> Option<Range<usize>> {
    // The number of the first one, such as "1."
    let number = r.run(from, 2, is_digit);
    let from = match number > from && matches!(r.at(number), b'.' | b')') {
        true => r.run(number + 1, 4, is_space),
        false => from,
    };
    let (mut at, mut end) = (from, from);
    let mut count = 0;
    for _ in 0..80 {
        let word = r.run(at, 9, |r, at| r.at(at).is_ascii_lowercase());
        if (3..=8).contains(&(word - at)) && r.ends_word(word) {
            (count, end) = (count + 1, word);
        } else if word > at {
            break;
        }
        at = r.run(word, 6, |r, at| {
            matches!(
                r.at(at),
                b' ' | b'\n' | b'\r' | b'\t' | b',' | b'.' | b')' | b'0'..=b'9'
            )
        });
        if at == word || count == 24 {
            break;
        }
    }
    (count >= 12).then_some(from..end)
}

fn secret(r: Reader, link: Link) -> Option<Range<usize>> {
    let value = value(r, link)?;
    let text = r.part(value.start, value.end);
    let long = text.len() >= 16 && (!is_wordy(text) || is_serial(text));
    let strange = is_mixed(text) && !is_wordy(text);
    let sure = if link.said {
        long || is_serial(text) || (text.len() >= 8 && strange)
    } else {
        text.len() >= 16 && strange
    };
    if !sure || is_program(text) {
        return None;
    }
    // A long one may go on in the next line.
    let fits = |r: &Reader, at: usize| is_letter_or_digit(r, at) || b"+/=_-.~%".contains(&r.at(at));
    let cut = keys::read(r, value.start, 16, keys::ANY, fits).unwrap_or(0);
    let cut = if link.quote.is_some() {
        0
    } else {
        r.text[..cut].trim_end_matches('.').len()
    };
    Some(value.start..value.end.max(cut))
}

/// An address, or a piece of a program that only names or fetches the key.
fn is_program(text: &str) -> bool {
    ["://", "::", "(", "<", "${", "$("]
        .iter()
        .any(|sign| text.contains(sign))
        || text.starts_with(['$', '&', '*', '{'])
}

/// Groups of capitals and digits, such as `ABCDE-12345-FGHIJ`.
fn is_serial(text: &str) -> bool {
    let is_group = |group: &str| {
        (4..=8).contains(&group.len())
            && group
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
    };
    text.split('-').count() >= 3
        && text.split('-').all(is_group)
        && text.bytes().any(|b| b.is_ascii_digit())
}

/// `key=...`, `sig=...` or `code=...`, if the value is random. After a colon it has to be longer.
fn named(r: Reader, link: Link, label: usize) -> Option<Range<usize>> {
    let value = value(r, link)?;
    let text = r.part(value.start, value.end);
    let least = if link.equals && matches!(r.before(label), b'?' | b'&' | b'_' | b'-') {
        10
    } else {
        16
    };
    let random = text.len() >= least && is_mixed(text) && !is_wordy(text) && !is_program(text);
    (link.said && random).then_some(value)
}

/// "Authorization: Basic ..." and "Bearer ...".
fn authorization(r: Reader, link: Link, label: Label) -> Option<Range<usize>> {
    let is_token =
        |r: &Reader, at: usize| !matches!(r.at(at), 0..=b' ' | b'"' | b'\'' | b',' | b'\\');
    let mut start = link.value;
    if label == Label::Authorization {
        let scheme = r.run(start, 12, |r, at| r.at(at).is_ascii_alphabetic());
        if r.at(scheme) == b' ' {
            start = scheme + 1;
        }
    }
    let end = r.run(start, 200, is_token);
    let text = r.part(start, end);
    let is_one = text.len() >= 8 && !is_wordy(text) && (link.said || label == Label::Bearer);
    let cut = keys::read(r, start, 16, keys::ANY, is_token).unwrap_or(0);
    is_one.then(|| start..end.max(cut))
}

fn code(r: Reader, label: Label, link: Link, place: &Range<usize>) -> Option<Range<usize>> {
    if label == Label::CardCheck
        && let Some(check) = card_check(r, link.value)
    {
        return Some(check);
    }
    // `error_code = 4096` and `@code10129` are names in a program.
    let in_name = is_letter_or_digit(&r, place.start.wrapping_sub(1))
        || r.before(place.start) == b'_'
        || link.value == place.end;
    if label == (Label::Code { sure: false }) && in_name {
        return None;
    }
    let yours = is_yours(r, place.start);
    let sure =
        matches!(label, Label::Code { sure: true } | Label::CardCheck) || (yours && link.said);
    if let Some(code) = spelled_out(r, link.value).filter(|_| sure || link.said) {
        return Some(code);
    }
    let code = code_at(r, link.value, sure)?;
    let text = &r.text[code.clone()];
    let after = r.run(code.end, 2, is_space);
    // "OTP to 98450 12345" names a phone.
    let more = after > code.end && is_digit(&r, after) && !link.said;
    let digits = text.bytes().all(|b| b.is_ascii_digit());
    let year = digits && text.len() == 4 && (text.starts_with("19") || text.starts_with("20"));
    let fits = match label {
        Label::PinCode => text.len() < 6,
        Label::Pin => {
            let word = r.part(place.start, place.end);
            // "ATM pin" and "mpin" mean nothing else.
            let is_whole = word.contains(' ') || has("mpin tpin", word);
            link.said || (!year && (is_whole || word.ends_with("PIN") || word.ends_with("TAN")))
        }
        _ => link.said || !year,
    };
    (fits && !more).then_some(code)
}

const YOURS: &str = "your ihr ihre dein deine votre ton tu su tuo suo seu आपका உங்கள்";

/// Whether "your" stands in front of this place.
fn is_yours(r: Reader, at: usize) -> bool {
    let before = r.part(at.saturating_sub(16), at);
    let last = before.split_whitespace().last();
    last.is_some_and(|word| has(YOURS, word))
}

fn is_year(r: Reader, code: &Range<usize>) -> bool {
    let text = &r.text[code.clone()];
    text.len() == 4 && (text.starts_with("19") || text.starts_with("20"))
}

/// "OTP for the payment of Rs 500 is 482913", "the PIN for my card is 4821", "your code is below:".
fn far_code(r: Reader, label: Label, name: &Range<usize>) -> Option<Range<usize>> {
    let sure = label == (Label::Code { sure: true });
    let leads = || leads(r, name.end) || is_yours(r, name.start);
    let may_be = sure || (matches!(label, Label::Pin | Label::Code { .. }) && leads());
    let mut links = far_links(r, name.end).take_while(|_| may_be);
    links.find_map(|link| code_at(r, link.value, sure).filter(|code| sure || !is_year(r, code)))
}

/// "4 8 2 9 1 3" or "48-29-13", as in a row of small fields.
fn spelled_out(r: Reader, start: usize) -> Option<Range<usize>> {
    let size = r.run(start, 3, is_digit) - start;
    let mut end = start + size;
    let mut length = size;
    while matches!(size, 1 | 2)
        && matches!(r.at(end), b' ' | b'\n' | b'-')
        && r.run(end + 1, 3, is_digit) == end + 1 + size
    {
        end += 1 + size;
        length += size;
    }
    let separate = matches!(r.at(end), b' ' | b'-' | b'/' | b':') && is_digit(&r, end + 1);
    ((4..=8).contains(&length) && length >= 3 * size && r.ends_word(end) && !separate)
        .then_some(start..end)
}

fn card_check(r: Reader, at: usize) -> Option<Range<usize>> {
    let end = r.run(at, 5, is_digit);
    ((3..=4).contains(&(end - at)) && r.ends_word(end)).then_some(at..end)
}

/// Four to eight digits, also in two halves. `letters`: or a few characters with at least two digits among them.
fn code_at(r: Reader, start: usize, letters: bool) -> Option<Range<usize>> {
    // The G of "G-482913".
    let prefix = r.run(start, 3, |r, at| r.at(at).is_ascii_uppercase());
    let has_prefix = prefix > start && r.at(prefix) == b'-' && is_digit(&r, prefix + 1);
    let number = if has_prefix { prefix + 1 } else { start };
    let mut end = r.run(number, 11, is_digit);
    let first = end - number;
    let half = r.run(end + 1, 5, is_digit);
    let is_pair =
        matches!(first, 3 | 4) && matches!(r.at(end), b' ' | b'-') && half == end + 1 + first;
    if is_pair {
        // Three groups or more are another kind of number.
        let goes_on = matches!(r.at(half), b' ' | b'-') && is_digit(&r, half + 1);
        end = half;
        if goes_on {
            return None;
        }
    }
    // Nobody writes a one-time code with a fraction, but Chinese puts no space behind a comma.
    let goes_on = matches!(r.at(end), b'.' | b':' | b'/' | b'-') || (r.at(end) == b',' && !letters);
    let part_of_more = goes_on && is_digit(&r, end + 1);
    if (is_pair || (4..=8).contains(&first))
        && r.ends_word(end)
        && r.at(end) != b'%'
        && !part_of_more
    {
        return Some(number..end);
    }
    let mut end = r.run(start, 11, is_letter_or_digit);
    if (3..=5).contains(&(end - start))
        && r.at(end) == b'-'
        && r.run(end + 1, 6, is_letter_or_digit) - end <= 6
    {
        end = r.run(end + 1, 6, is_letter_or_digit);
    }
    let word = &r.text[start..end];
    let digits = word.bytes().filter(u8::is_ascii_digit).count();
    let one_case = word == word.to_uppercase() || word == word.to_lowercase();
    let letter = word.bytes().any(|b| b.is_ascii_alphabetic());
    let long = (5..=11).contains(&word.len()) && r.ends_word(end);
    let is_code = long && digits >= 2 && letter && one_case && !is_time(word);
    (letters && is_code).then_some(start..end)
}

fn code_before(r: Reader, place: usize, sure: bool) -> Option<Range<usize>> {
    let from = r.text.ceil_char_boundary(place.saturating_sub(80));
    let before = &r.text[from..place];
    let sentence = before.rfind(['\n', '?', '!']).map_or(0, |end| end + 1);
    let before = &before[sentence..];
    let end = explained(before, sure)?;
    let begins = |end: usize| {
        let sign = before[..end].rfind([' ', '"', '\'', ':', '(']);
        sign.map_or(0, |sign| sign + 1)
    };
    let start = begins(end);
    // "482 913 is your code"
    let half = begins(start.saturating_sub(1));
    let end = from + sentence + end;
    let mut codes = [half, start].into_iter().filter_map(|start| {
        let code = code_at(r, from + sentence + start, false)?;
        (code.end == end && (sure || !is_year(r, &code))).then_some(code)
    });
    codes.next()
}

/// Between "Save your backup codes" and the codes there is often a sentence. A list is what begins with three of the same length.
fn list_below(r: Reader, label: usize) -> Vec<Found> {
    let is_list = |found: &Vec<Found>| {
        let first = found.first().map(|it| it.place.len());
        found.len() > 2 && found[..3].iter().all(|it| Some(it.place.len()) == first)
    };
    let mut lists = lines_below(r, label).map(|at| codes(r, at));
    lists.find(is_list).unwrap_or_default()
}

/// A list of codes to print or to write down.
fn codes(r: Reader, start: usize) -> Vec<Found> {
    let between = |r: &Reader, at: usize| {
        matches!(
            r.at(at),
            b' ' | b'\n' | b'\r' | b'\t' | b',' | b'*' | b'-' | 0x80..
        )
    };
    let in_code = |r: &Reader, at: usize| is_letter_or_digit(r, at) || r.at(at) == b'-';
    let mut found = Vec::new();
    let mut at = start;
    loop {
        at = r.run(at, 12, between);
        // The number of a line, such as "3." or "3)".
        let digits = r.run(at, 2, is_digit);
        if digits > at && matches!(r.at(digits), b'.' | b')') {
            at = r.run(digits + 1, 4, between);
        }
        let end = r.run(at, 24, in_code);
        let text = &r.text[at..end];
        let digits = text.bytes().filter(u8::is_ascii_digit).count();
        // Among many of them, one can be without a digit.
        let is_alike = found.len() > 2
            && text.len() >= 8
            && found.iter().all(|it: &Found| it.place.len() == text.len());
        if text.len() < 4 || digits < 2 && !is_alike || !r.ends_word(end) {
            return found;
        }
        found.push(Found {
            place: at..end,
            kind: Kind::Code,
        });
        at = end;
    }
}

/// So many digits, with the spaces and dashes that people put into long numbers.
fn number(r: Reader, start: usize, least: usize, most: usize) -> Option<Range<usize>> {
    let first = r.run(start, most + 1, is_digit);
    let (mut length, mut size, mut end) = (first - start, first - start, first);
    let mut groups = 1;
    while length > 0 && length < most {
        let next = r.run(end, 3, |r, at| {
            matches!(r.at(at), b' ' | b'-' | b'\n' | b'\r')
        });
        let next_end = r.run(next, most + 1, is_digit);
        let next_size = next_end - next;
        let same = next_size == size || (groups > 1 && next_size < size);
        if next == end || next_size == 0 || length + next_size > most || !(length < least || same) {
            break;
        }
        (length, size, end) = (length + next_size, next_size, next_end);
        groups += 1;
    }
    let fraction = r.at(end) == b'.' && is_digit(&r, end + 1);
    ((least..=most).contains(&length) && r.ends_word(end) && !fraction).then_some(start..end)
}

/// The number of a document: letters and at least five digits, perhaps in groups.
fn letters_and_digits(r: Reader, start: usize, least: usize, most: usize) -> Option<Range<usize>> {
    let mut end = r.run(start, most + 1, is_letter_or_digit);
    let mut length = end - start;
    let mut size = 0;
    // Driving licences begin with letters, and their last group can be longer or shorter than the one before.
    let begins_with_letters = r.at(start).is_ascii_alphabetic();
    const LAST_GROUP: usize = 5;
    while length > 0 {
        let next = r.run(end, 2, |r, at| matches!(r.at(at), b' ' | b'-'));
        let next_end = r.run(next, most + 1, is_letter_or_digit);
        let next_size = next_end - next;
        let has_digit = r.bytes[next..next_end].iter().any(u8::is_ascii_digit);
        let is_number = r.bytes[next..next_end].iter().all(u8::is_ascii_digit);
        let is_year = next_size == 4 && matches!(&r.bytes[next..next + 2], b"19" | b"20");
        let is_joined = r.at(end) == b'-' && next == end + 1;
        // "DL-14 2011 0012345 28/12/2030" ends before the day.
        let is_part = is_number && (is_joined || next_size > 2 && !is_year);
        let is_last = begins_with_letters && size > 0 && (next_size >= LAST_GROUP || is_part);
        let goes_on = length < least || next_size == size || is_last;
        if next == end || !has_digit || !goes_on || length + next_size > most {
            break;
        }
        (length, size, end) = (length + next_size, next_size, next_end);
    }
    let digits = r.bytes[start..end]
        .iter()
        .filter(|b| b.is_ascii_digit())
        .count();
    let is_one = (least..=most).contains(&length) && digits >= 5 && r.ends_word(end);
    is_one.then_some(start..end)
}
