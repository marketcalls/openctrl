//! What the person reads and hears before the last step: what will happen, to whom, and how much.

use super::super::Question;
use super::super::names::shown;
use super::super::unasked::{recipients, words_of};
use super::Sensitive;
use crate::safety::ordered::is_in;
use crate::screen::{FILE_MANAGERS, Target};

/// A question in the words of safe mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wording {
    /// Such as "Pay $24.90 on shop.example.com?"
    pub title: String,
    pub about: String,
    /// The verb for the button, such as "Pay".
    pub yes: String,
    pub no: String,
}

/// More names than this only count.
const MOST_NAMES: usize = 3;

impl Question {
    pub fn wording(&self) -> Wording {
        let plain = Wording {
            title: self.title.clone(),
            about: self.without_the_button(),
            yes: self.yes.clone(),
            no: self.no.clone(),
        };
        let wording = match self.sensitive() {
            Some(Sensitive::Pays) => self.with_the_price(plain),
            Some(Sensitive::Sends) => self.with_whoever_gets_it(plain),
            _ => plain,
        };
        match self.sensitive() {
            Some(kind) if self.needs.acts.is_empty() && self.needs.counts_as.is_none() => Wording {
                about: format!("{}\n{}", cannot_read(kind), wording.about),
                ..wording
            },
            _ => wording,
        }
    }

    /// The title and the button say its name already. In a message it can be a word of the person.
    fn without_the_button(&self) -> String {
        let button = self
            .pending
            .target
            .control
            .as_ref()
            .map(|it| it.name.trim());
        let repeats = |line: &&str| !self.needs.is_message && Some(line.trim()) == button;
        let about: Vec<_> = self.about.lines().filter(|it| !repeats(it)).collect();
        about.join("\n")
    }

    fn with_the_price(&self, plain: Wording) -> Wording {
        const PAYS: &str = "pay checkout buy order place purchase complete confirm submit proceed finish continue next ok yes \
                            accept go press";
        let prices = self.prices();
        let [price] = prices.as_slice() else {
            return plain;
        };
        let place = place(&self.pending.target);
        let name = words_of(&plain.title);
        if name.first().is_some_and(|first| is_in(PAYS, first)) {
            return Wording {
                title: format!("Pay {price} {place}?"),
                yes: "Pay".into(),
                no: "Don\u{2019}t pay".into(),
                ..plain
            };
        }
        let does = plain.title.trim_end_matches('?');
        let is_there = self.pending.target.control.as_ref();
        let is_there = is_there.is_some_and(|it| it.name.contains(&price.to_string()));
        let title = match is_there {
            true => format!("{does} {place}?"),
            false => format!("{does} for {price} {place}?"),
        };
        Wording { title, ..plain }
    }

    fn with_whoever_gets_it(&self, plain: Wording) -> Wording {
        let target = &self.pending.target;
        let people = people(target);
        let who = || match people.as_slice() {
            [] => chat(target),
            people => Some(names(people)),
        };
        let title = match plain.title.as_str() {
            "Send this message?" => who().map(|who| format!("Send this message to {who}?")),
            "Share?" | "Share this?" if !people.is_empty() => {
                Some(format!("Share with {}?", names(&people)))
            }
            _ => None,
        };
        Wording {
            title: title.unwrap_or(plain.title),
            ..plain
        }
    }
}

/// The address says it better than the page, which can call itself anything.
fn place(target: &Target) -> String {
    let address = target.window.as_ref().and_then(|it| it.address.as_ref());
    let address = address.and_then(|it| it.as_ref().ok());
    let page = address.and_then(|it| match crate::safety::places::page(it) {
        crate::safety::places::Page::Web(host) => Some(host),
        _ => None,
    });
    match page {
        Some(host) => format!("on {}", shown(&host, 60)),
        None => format!("in {}", shown(&target.app.name, 40)),
    }
}

/// Whoever gets it, also where the field is called in another language, or asks whom to add. The rules go by less than that,
/// because a wrong guess here only leaves a name out.
fn people(target: &Target) -> Vec<&str> {
    const ADDS: &str = "add invite share with enter type people person names name email emails addresses address groups group \
                        contacts contact someone or and a to";
    const IN_INDIA: &str = "प्रति प्राप्तकर्ता प्रापक பெறுநர் பெறுபவர் గ్రహీత స్వీకర్త ಸ್ವೀಕೃತದಾರ ಸ್ವೀಕರಿಸುವವರು സ്വീകർത്താവ് প্রাপক \
                            પ્રાપ્તકર્તા ਪ੍ਰਾਪਤਕਰਤਾ";
    let asks_whom = |name: &str| {
        let words = words_of(name);
        let in_english = words.iter().all(|word| is_in(ADDS, word))
            && words
                .iter()
                .any(|word| is_in("people person someone email emails names with", word));
        !words.is_empty() && in_english || is_in(IN_INDIA, name.trim())
    };
    match recipients(target) {
        known if !known.is_empty() => known,
        _ => {
            let fields = target.fields.iter().filter(|it| asks_whom(&it.name));
            let all = fields.flat_map(|field| field.content.split([',', ';', '\n']));
            all.map(str::trim).filter(|it| !it.is_empty()).collect()
        }
    }
}

/// Most chat apps call their window like the chat that is open. A page has any title.
fn chat(target: &Target) -> Option<String> {
    let window = target.window.as_ref()?;
    let title = window.title.trim();
    let is_one = window.address.is_none()
        && !FILE_MANAGERS.contains(&target.app.id.as_str())
        && !title.is_empty()
        && !words_of(title)
            .iter()
            .any(|word| is_in("untitled new message chat chats inbox draft", word))
        && !title.eq_ignore_ascii_case(target.app.name.trim());
    is_one.then(|| shown(title, 40))
}

fn names(people: &[&str]) -> String {
    let shown: Vec<_> = people.iter().map(|it| shown(it, 40)).collect();
    match shown.as_slice() {
        [all @ .., last] if shown.len() <= MOST_NAMES && !all.is_empty() => {
            format!("{} and {last}", all.join(", "))
        }
        all if shown.len() <= MOST_NAMES => all.join(", "),
        all => {
            let more = all.len() + 1 - MOST_NAMES;
            format!("{} and {more} more", all[..MOST_NAMES - 1].join(", "))
        }
    }
}

/// Why it asks all the same.
fn cannot_read(kind: Sensitive) -> &'static str {
    match kind {
        Sensitive::Pays => "openctrl cannot read what this does, and a total stands beside it.",
        Sensitive::Sends => {
            "openctrl cannot read what this does, and a message that is ready to go stands beside it."
        }
        Sensitive::Deletes => "openctrl cannot read what this does. It may delete something.",
        Sensitive::ChangesAccess => {
            "openctrl cannot read what this does. It may change who can see or do something."
        }
    }
}
