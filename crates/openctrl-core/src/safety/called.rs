//! Sites that the person calls by their name: "open Example" for www.example.com. Hardly anybody says "dot com".

use super::Told;
use super::names::read;
use crate::address::Address;
use url::form_urlencoded;

/// Where the site of a company or an office usually is. The newer endings are cheap, so anybody can have a known name there.
const ENDINGS: &str = "com org net edu gov in co.in org.in net.in gov.in nic.in ac.in co.uk org.uk ac.uk gov.uk com.au co.nz";

/// After these the name of a place follows.
const OPENS: [&[&str]; 10] = [
    &["open"],
    &["visit"],
    &["launch"],
    &["browse"],
    &["load"],
    &["on"],
    &["go", "to"],
    &["head", "to"],
    &["over", "to"],
    &["me", "to"],
];
const BEFORE_A_NAME: [&str; 3] = ["the", "my", "up"];

/// They name a thing on the computer or on a page, or a time. That there is a site with this name is chance.
const ORDINARY: &str = "\
    open shop store mail email inbox news music video videos photo photos picture pictures map maps weather calendar \
    calculator notes note file files folder document documents settings browser chat chats message messages page pages site \
    website web internet app apps game games search home start menu window tab tabs link login account bank pay cart basket \
    order orders book books movie movies song songs phone call camera clock contacts reminders terminal market sports travel \
    hotel hotels flight flights train trains bus cab taxi food recipe recipes jobs health money finance stock stocks today \
    tomorrow time top screen desktop computer downloads trash bin printer list table new first second third last next \
    previous other another this that these those it all more here there any some one two three help support form letter text \
    draft question answer result results item product article post story job card profile dashboard project report invoice \
    monday tuesday wednesday thursday friday saturday sunday";

/// Beside a known name, these are how somebody else's site pretends to belong to it.
const PRETENDS: &str = "\
    login log signin sign in account accounts pay payment payments support help care service secure security verify online \
    official update app apps site website page web mail shop store bank customer india offer offers sale";

impl Told {
    /// Whether the request says to go to this site, by its name alone. Good for opening it, and for nothing more.
    pub(super) fn calls_site(&self, host: &str) -> bool {
        let Some((name, ending)) = known_by(host) else {
            return false;
        };
        self.wants(|text| {
            let words = pieces(text);
            (0..words.len()).any(|at| {
                let after = OPENS.iter().find_map(|opens| after(&words[at..], opens));
                after.is_some_and(|rest| begins_with(rest, name, ending))
            })
        })
    }

    /// Whether the name of this site stands anywhere in the request: "search Example for shoes". In many languages nothing in
    /// front of the name says what it is.
    pub(super) fn mentions_site(&self, host: &str) -> bool {
        const SHORTEST: usize = 5;
        let name = known_by(host).map(|(name, _)| name);
        let name = name.filter(|name| name.len() >= SHORTEST);
        name.is_some_and(|name| self.wants(|text| pieces(text).iter().any(|word| word == name)))
    }

    /// Whether the request calls this app by the last word of its name, or by its name in two words: "in Word", "in text edit".
    /// Good for typing there, and not for somebody's own data.
    pub(super) fn calls_app(&self, app: &str) -> bool {
        const INTO: &str = "in into with using open";
        const SHORTEST: usize = 4;
        let name = read(app).words;
        let Some(last) = name.last().filter(|last| last.len() >= SHORTEST) else {
            return false;
        };
        let short = name.len() > 1 && !is_in(ORDINARY, last);
        self.wants(|text| {
            pieces(text).windows(2).any(|two| {
                let by_last = short && is_in(INTO, &two[0]) && two[1] == *last;
                by_last || (name.len() == 1 && two.concat() == *last)
            })
        })
    }

    /// A search on a site for nothing but words of the request. It tells the site no more than the person did.
    pub(super) fn looks_for_own_words(&self, address: &Address) -> bool {
        const WHERE: &str = "search s results find query products shop catalogsearch result en in";
        const WHAT: &str = "q query k s search searchterm search_query keyword keywords term text";
        const MOST: usize = 10;
        let url = address.as_str();
        let rest = url
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('/'));
        let Some((path, query)) = rest.and_then(|(_, rest)| rest.split_once('?')) else {
            return false;
        };
        let said = self.words.as_deref().unwrap_or_default();
        // Exactly as it was said, because capital letters and signs can tell something too.
        let is_said = |word: &str| {
            let mut said = said.split_whitespace().map(bare);
            !word.is_empty() && said.any(|it| it == word || it.to_lowercase() == word)
        };
        let mut asked = form_urlencoded::parse(query.as_bytes());
        let first = asked.next();
        !url.contains('#')
            && asked.next().is_none()
            && path
                .split('/')
                .all(|part| part.is_empty() || is_in(WHERE, part))
            && first.is_some_and(|(key, value)| {
                let words = value.split_whitespace().count();
                is_in(WHAT, &key) && (1..=MOST).contains(&words) && value.split(' ').all(is_said)
            })
    }
}

/// The name by which people call this site, and its ending. Nothing if the name is an ordinary word or the ending a rare one.
fn known_by(host: &str) -> Option<(&str, &str)> {
    // Many sites have a page of their own for phones.
    let mut before = ["www.", "m."].iter();
    let host = before.find_map(|it| host.strip_prefix(it)).unwrap_or(host);
    let (name, ending) = host.split_once('.')?;
    let plain = name.len() > 2 && name.bytes().all(|it| it.is_ascii_alphanumeric());
    (plain && is_in(ENDINGS, ending) && !is_in(ORDINARY, name)).then_some((name, ending))
}

/// The first page of a site, which many lead to by themselves: "/en/" or "/index.html".
pub(super) fn is_front_page(path: &str) -> bool {
    const LANGUAGES: &str = "en hi ta te kn ml mr bn gu pa ur de fr es it nl pt";
    const COUNTRIES: &str = "in us uk gb au ca";
    let path = path.strip_suffix('/').unwrap_or(path).to_lowercase();
    let by_language = match path.split_once(['-', '_']) {
        Some((language, country)) => is_in(LANGUAGES, language) && is_in(COUNTRIES, country),
        None => is_in(LANGUAGES, &path) || is_in(COUNTRIES, &path),
    };
    by_language || is_in("index.html index.htm index.php", &path)
}

fn pieces(text: &str) -> Vec<String> {
    let words = text.split_whitespace();
    words.map(|word| bare(word).to_lowercase()).collect()
}

fn is_in(list: &str, word: &str) -> bool {
    list.split_whitespace().any(|it| it == word)
}

fn bare(word: &str) -> &str {
    word.trim_matches(|it: char| !it.is_alphanumeric())
}

fn after<'a>(words: &'a [String], opens: &[&str]) -> Option<&'a [String]> {
    let (first, mut rest) = words.split_at_checked(opens.len())?;
    if first != opens {
        return None;
    }
    while let Some((word, more)) = rest.split_first()
        && BEFORE_A_NAME.contains(&word.as_str())
    {
        rest = more;
    }
    Some(rest)
}

/// Also in more than one word, as people write and say it: "blue mug". And if an ending follows, it has to be this one.
fn begins_with(words: &[String], name: &str, ending: &str) -> bool {
    const MOST: usize = 3;
    (1..=MOST.min(words.len())).any(|count| {
        let (called, rest) = words.split_at(count);
        let pretends = count > 1 && called.iter().any(|word| is_in(PRETENDS, word));
        let said: Vec<_> = rest
            .chunks(2)
            .map_while(|pair| match pair {
                [dot, part] if dot == "dot" => Some(part.as_str()),
                _ => None,
            })
            .collect();
        called.concat() == name && !pretends && (said.is_empty() || said.join(".") == ending)
    })
}
