//! For a person who wants no questions. Their own words are the yes then. What sends, deletes or costs something happens if they
//! asked for it. If they did not, the AI got them wrong, or a text that it read has talked it into it. So that is left out, and
//! they are told how to order it. Only what a coding agent wants simply happens, because nobody knows their words there.

mod act;
mod own_words;
mod verbs;

pub(super) use act::Act;
use act::{By, OF_ITS_OWN, names_more_than, requests_a_service};

use super::made::what_was_made;
use super::meaning::{self, Kind};
use super::money::{self, Amount};
use super::names::{self, shown};
use super::ordered::{About, Limit, Request, Verbs, WEEKDAYS, is_in};
use super::{Gave, Question, Sensitive, Told};
use crate::action::{Action, Dial};
use crate::indian::orders;
use crate::screen::{Field, Role, Target};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, PartialEq)]
pub(crate) enum Unasked {
    Goes,
    /// Why, for the person and for the AI.
    LeftOut(String),
}

/// So many answers without an agreement, and the person should hear how far it is.
const MOST_MESSAGES: u32 = 10;

/// Why a message is no part of the conversation that the person asked for.
enum Leaves {
    TooLong,
    ToAnother,
    Promises(Amount),
}

impl fmt::Display for Leaves {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Leaves::TooLong => write!(f, "{MOST_MESSAGES} messages went out already"),
            Leaves::ToAnother => f.write_str("this is not the chat in which it began"),
            Leaves::Promises(sum) => write!(f, "it says {sum} and you did not name that sum"),
        }
    }
}

const THE_FIRST_ONE: &str = "The conversation is only with the one whom the person named. Open the first one again if you are to go on.";
const NOT_THE_WHOLE_SCREEN: &str = "openctrl does not save a picture of the whole screen for a coding agent, because it could show \
    what is closed to the agent.";
const ONE_APP: &str = "Do not take one in another way. If a picture of one app is enough, `screenshot_app` saves it. If it has to be \
    the whole screen, tell the person. They can say \u{201c}take a screenshot\u{201d} to openctrl themselves.";
const NO_SUM: &str = "Write it without the sum, and say that you have to ask first.";

/// A step that counts, with everything that stood around it. Whether two are the same is for the module `done` to say, because a clock
/// can run beside them.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Deed {
    /// As the question about it would have them.
    pub title: String,
    pub about: String,
    /// The texts around it. In `about` a long one is cut.
    pub around: Vec<String>,
    /// They are no texts, so they stand for themselves.
    pub boxes: [Vec<String>; 3],
    /// It pays or buys something.
    pub pays: bool,
}

/// Whether these words order to pay something, also a second time.
pub(crate) fn orders_to_pay(words: &str) -> bool {
    Request::of(&orders::in_english(words)).pays_again()
}

/// The same, if these words say that it is for the second time. Nothing else makes another payment of one that was made.
pub(crate) fn orders_to_pay_again(words: &str) -> bool {
    Request::of(&orders::in_english(words)).pays_once_more()
}

/// Whether one of these words stands for something that nobody can take back, whatever is said about it. What starts a program is
/// left out except for "run": "play" and "start" mostly mean something else.
pub(crate) fn names_something_for_good(words: &str) -> bool {
    const ALL: [Kind; 15] = [
        Kind::Pay,
        Kind::Buy,
        Kind::Delete,
        Kind::Uninstall,
        Kind::Discard,
        Kind::Replace,
        Kind::Cancel,
        Kind::Share,
        Kind::Upload,
        Kind::Allow,
        Kind::Install,
        Kind::Power,
        Kind::SignOut,
        Kind::Send,
        Kind::Sign,
    ];
    let words = words_of(&orders::in_english(words));
    // "Turn it off" has something between.
    let says = |verb: &str| {
        let mut rest = words.iter();
        verb.split_whitespace()
            .all(|part| rest.any(|word| word == part))
    };
    let mut verbs = ALL
        .iter()
        .flat_map(|kind| kind.asked_with().all.split(", "));
    says("run") || says("execute") || verbs.any(says)
}

/// What a question needs from a person who is not asked.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Needs {
    /// Everything that it does and that they have to order.
    pub acts: Vec<Act>,
    /// A yes could give something private to whoever wrote a text that was read.
    pub gives_away: bool,
    /// A text that was read may have asked for this change.
    pub led: bool,
    /// Sends what stands in a message window.
    pub is_message: bool,
    /// Every line of the text would be a message.
    pub is_line_by_line: bool,
    /// Only a text that nobody sent makes room for another one.
    pub is_draft: bool,
    /// The AI that the person wants to use gets it there, and nobody else.
    pub prompts: Option<String>,
    /// A line for a terminal, after a text from somebody else was read, and the person spoke of nothing like it.
    pub is_command: bool,
    /// It has the name of something that counts, and only opens it or chooses it.
    pub only_opens: bool,
    /// What the rule itself knows, also where the person has to order nothing.
    pub counts_as: Option<Sensitive>,
    /// It is about a line in a terminal, which is typed first and sent off after that.
    pub is_line: bool,
    /// Without safe mode there would be no question.
    pub is_only_for_safe_mode: bool,
}

impl Needs {
    /// Those of both questions, because one yes answers both.
    pub fn with(mut self, others: Needs) -> Needs {
        self.acts.extend(others.acts);
        Needs {
            acts: self.acts,
            gives_away: self.gives_away || others.gives_away,
            led: self.led || others.led,
            is_message: self.is_message || others.is_message,
            is_line_by_line: self.is_line_by_line || others.is_line_by_line,
            is_draft: self.is_draft || others.is_draft,
            prompts: self.prompts.or(others.prompts),
            is_command: self.is_command || others.is_command,
            only_opens: self.only_opens && others.only_opens,
            counts_as: self.counts_as.or(others.counts_as),
            is_line: self.is_line || others.is_line,
            is_only_for_safe_mode: self.is_only_for_safe_mode && others.is_only_for_safe_mode,
        }
    }
}

/// "Premium" and "Annual plan"
pub(super) fn costs_again(words: &[String]) -> bool {
    let mut lists = OF_ITS_OWN.iter().map(|(on_button, _)| on_button);
    lists.any(|list| words.iter().any(|word| is_in(list, word)))
}

/// Without it, the AI would go on with the old file of this name, and perhaps send it.
const ANOTHER_NAME: &str = "The old file stays, and nothing new was saved or copied. If there is a button that keeps both, press \
                            it. Otherwise press Cancel, choose a name that is not taken yet, such as with a 2 behind it, use that \
                            file from now on, and say its name at the end.";
const ONE_OF_SEVERAL: &str = "If only this one is meant, press it first, so that nothing else is selected, and then the key. If \
                              all that are selected are meant, name the list instead of the entry.";

/// A shop has chosen something in advance that costs more or goes on.
const WITHOUT_IT: &str =
    "Take this choice out first, or choose the one without it, and then press the button again.";

const IN_ONE_MESSAGE: &str = "In a chat, a line break sends. Type the first line, press shift+return, type the next one, and so \
                              on. Press return once at the end.";
const NOT_TO_EVERYBODY: &str = "Somebody who is not to get it still stands in To, Cc or Bcc. Take that person out first, and \
                                then send it. If that does not work, do not send it, and say so.";

/// What shops add in advance: the words on the choice, and the words of a person who wants it.
const EXTRAS: &[(&str, &str)] = &[
    (
        "subscribe subscription autorenew recurring",
        "subscribe subscription every each monthly weekly month week months weeks regularly recurring auto autorenew automatically",
    ),
    ("membership trial", "membership member trial join"),
    ("donate donation", "donate donation charity"),
    (
        "insurance insure warranty protection protect",
        "insurance insure insured warranty protection protect",
    ),
    ("tip gratuity", "tip gratuity"),
];

/// Which of them this choice adds.
fn extra(choice: &str) -> Option<&'static (&'static str, &'static str)> {
    const NOT_IT: &str = "no not without none dont decline skip onetime agree accept terms policy read included newsletter \
                          newsletters email emails sms offers news updates size";
    const TIMES: &str = "days week weeks month months";
    /// "Sun protection cream" is something to buy.
    const PROTECTS: &str = "cream lotion spray glass film foil case cover gloves glasses mask";
    /// "Add a tip", "driver tip", but not "marker, fine tip"
    const TIPS: &str = "add leave give a your driver courier rider delivery";
    let words = names::read(choice).words;
    let is_product = |at: usize| {
        let next = words.get(at + 1).map_or("", String::as_str);
        let before = at.checked_sub(1).map(|at| words[at].as_str());
        match words[at].as_str() {
            "protection" => is_in(PROTECTS, next),
            "tip" => {
                let is_sum = |word: &str| money::amount(word).is_some();
                let is_tip = |word: &str| is_in(TIPS, word) || is_sum(word);
                before.is_some_and(|word| !is_tip(word)) && !is_in("the for", next) && !is_sum(next)
            }
            _ => false,
        }
    };
    let has = |list: &str| words.iter().any(|word| is_in(list, word));
    let follow = |first: &str, second: &str| {
        let mut pairs = words.windows(2);
        pairs.any(|two| is_in(first, &two[0]) && is_in(second, &two[1]))
    };
    if has(NOT_IT) || follow("one", "time") {
        return None;
    }
    let again = has("every") && has(TIMES)
        || follow("auto", "renew renewal")
        || follow("monthly weekly", "delivery deliveries");
    let adds = |list: &str| {
        let mut places = 0..words.len();
        places.any(|at| is_in(list, &words[at]) && !is_product(at))
    };
    let mut all = EXTRAS.iter();
    all.find(|(names, _)| adds(names))
        .or(EXTRAS.first().filter(|_| again))
}

/// Whether a field with this name says who gets a mail.
pub(crate) fn is_for_people(field: &str) -> bool {
    // Also as some other languages call them
    const NAMES: &str =
        "to cc bcc recipient recipients an aan para till til kopie copia copie blindkopie cco cci";
    let words = names::read(field).words;
    words.first().is_some_and(|word| is_in(NAMES, word))
        && (words[1..].iter()).all(|word| is_in("recipient recipients", word))
}

/// The words of a name, however it is written.
pub(crate) fn words_of(name: &str) -> Vec<String> {
    names::read(name).words
}

/// Whoever gets a mail that is being written, as the fields for them say it.
pub(crate) fn recipients(target: &Target) -> Vec<&str> {
    let fields = target.fields.iter().filter(|it| is_for_people(&it.name));
    let all = fields.flat_map(|field| field.content.split([',', ';', '\n']));
    all.map(str::trim).filter(|it| !it.is_empty()).collect()
}

/// "Ravi" and "Ravi Kumar", but not "Ravi Shah" and "Ravi Kumar"
pub(super) fn is_same_person(said: &[&str], there: &[String]) -> bool {
    !there.is_empty()
        && (said.iter().all(|word| there.iter().any(|it| it == word))
            || there.iter().all(|word| said.contains(&word.as_str())))
}

fn has_any(words: &[String], list: &str) -> bool {
    words.iter().any(|word| is_in(list, word))
}

/// The form of a bank has a field for the day of the payment. The day on which a bill is due is not that.
fn is_paid_later(around: &[String]) -> bool {
    const NAMES: [&[&str]; 9] = [
        &["payment", "date"],
        &["date", "of", "payment"],
        &["transfer", "date"],
        &["date", "of", "transfer"],
        &["scheduled", "date"],
        &["execution", "date"],
        &["pay", "on"],
        &["scheduled", "for"],
        &["scheduled", "on"],
    ];
    let read = |text: &String| names::read(text).words;
    let is_day = |words: &[String]| {
        let has_number = |word: &String| word.starts_with(|c: char| c.is_ascii_digit());
        words.iter().any(has_number) || has_any(words, "tomorrow") || has_any(words, WEEKDAYS)
    };
    let mut texts = around.iter().enumerate();
    texts.any(|(at, text)| {
        let words = read(text);
        let name = NAMES.iter().find(|name| {
            words.len() >= name.len() && words.iter().zip(**name).all(|(a, b)| a == b)
        });
        let Some(name) = name else {
            return false;
        };
        let behind = &words[name.len()..];
        let below = || around.get(at + 1).map(read).unwrap_or_default();
        is_day(behind) || behind.is_empty() && is_day(&below())
    })
}

impl Question {
    /// Whether it costs or orders something, also where the button itself does not say so.
    fn buys(&self) -> bool {
        let buys = |act: &Act| {
            let requests = || act.name().is_some_and(requests_a_service);
            matches!(act.kind, Kind::Buy | Kind::Pay) || requests()
        };
        self.needs.acts.iter().any(buys)
    }

    /// "Tomorrow" in "send it tomorrow", and what they can say to have it now. "Schedule send" is what they asked for.
    fn is_for_another_time(&self, request: &Request) -> Option<(String, &'static str)> {
        let is_later = |act: &Act| {
            let name = act.name().map(|name| names::read(name).words);
            let name = name.unwrap_or_default();
            if has_any(&name, "schedule scheduled later plan") {
                return None;
            }
            let (verbs, verb) = match act.kind {
                Kind::Send | Kind::Share => {
                    ("send mail email forward share post submit publish", "send")
                }
                Kind::Delete => ("delete remove erase trash", "delete"),
                Kind::Pay => ("pay transfer", "pay"),
                // A booking and an order for food have a time of their own.
                Kind::Buy => ("buy purchase", "buy"),
                _ => return None,
            };
            let time = request.another_time(verbs)?;
            // "Send 8:00 AM Tomorrow"
            let is_that_day = time.split(' ').any(|day| {
                (is_in(WEEKDAYS, day) || is_in("tomorrow tonight", day))
                    && name.iter().any(|it| it == day)
            });
            (!is_that_day).then_some((time, verb))
        };
        let (time, verb) = self.needs.acts.iter().find_map(is_later)?;
        let has_its_day = match verb {
            "send" => self.is_sent_later(),
            "pay" => is_paid_later(&self.pending.target.around),
            _ => false,
        };
        (!has_its_day).then_some((time, verb))
    }

    /// A window for sending something later, or a form with a day that is filled in
    fn is_sent_later(&self) -> bool {
        let target = &self.pending.target;
        let dialog = target.window.as_ref().filter(|it| it.dialog);
        let title = dialog.map(|it| names::read(&it.title).words);
        // Those with one of these words that are filled in, or nothing if there is none
        let filled = |list: &str| {
            let is_one = |field: &&Field| {
                let name = names::read(&field.name).words;
                has_any(&name, list) && !has_any(&name, "birth issue expiry expiration due")
            };
            let mut all = target.fields.iter().filter(is_one).peekable();
            all.peek()?;
            Some(all.any(|field| !field.content.trim().is_empty()))
        };
        let has_day = || filled("date day").or_else(|| filled("time")) == Some(true);
        title.is_some_and(|title| has_any(&title, "schedule scheduled later")) || has_day()
    }

    /// The price and what it may cost at most. Nothing if it is within that, or if one of the two is not certain.
    fn costs_too_much(&self, told: &Told, request: &Request) -> Option<(Amount, Limit)> {
        let limit = request.price_limit().filter(|_| self.buys())?;
        let mut answers = told.gave.iter().filter(|it| it.is_answer);
        let lifts = |it: &Gave| Request::of(&orders::in_english(&it.words)).lets_it_cost_more(0);
        if answers.any(lifts) {
            return None;
        }
        let is_over = |price: &Amount| limit.is_below(price) == Some(true);
        let prices = self.prices();
        let price = *prices.first().filter(|_| prices.iter().all(is_over))?;
        Some((price, limit.beside(&price)))
    }

    /// What it costs, as the button or else the total around it says.
    pub(super) fn prices(&self) -> Vec<Amount> {
        let target = &self.pending.target;
        let name = target
            .control
            .as_ref()
            .map(|it| it.name.as_str())
            .unwrap_or_default();
        // "Pay 480", but not "Buy 2 tickets"
        let says_pay = name.to_lowercase().starts_with("pay ");
        let on_button = money::amounts(name);
        let on_button = on_button
            .into_iter()
            .filter(|it| it.currency.is_some() || says_pay);
        let prices: Vec<_> = on_button.collect();
        match prices.len() {
            1 => prices,
            _ => money::totals(target.around.iter().map(String::as_str)),
        }
    }

    /// Something that a shop has chosen in advance and that nobody asked for.
    fn buys_along(&self, request: &Request) -> Option<&str> {
        let target = &self.pending.target;
        let is_unwanted = |choice: &&String| {
            extra(choice)
                .is_some_and(|(_, wanted)| !request.has_any(wanted) || request.spares(wanted))
        };
        let mut chosen = target.ticked.iter().chain(&target.chosen);
        let choice = chosen.find(is_unwanted).filter(|_| self.buys())?;
        Some(choice)
    }

    /// The last step of cancelling or returning something. The texts around it speak of the order or the subscription, and that
    /// alone sounds like buying.
    fn ends_it(&self, act: &Act, request: &Request) -> bool {
        const CANCELS: &str = "cancel cancelling canceling cancelled canceled cancellation unsubscribe unsubscribing end ends \
                               ending";
        const RETURNS: &str = "return returns returning refund refunds exchange";
        const LAST: &str = "submit request confirm complete start";
        const OFFERS: &str = "start upgrade switch keep stay instead resume";
        const PAID_BACK: &str = "refund refunded refunds renew renews renewal current";
        let about = std::iter::once(self.title.as_str()).chain(self.about.lines());
        let sentences: Vec<_> = about.flat_map(meaning::sentences).collect();
        let words = |text: &str| names::read(text).words;
        let has = |text: &str, list: &str| words(text).iter().any(|word| is_in(list, word));
        let speaks_of = |list: &str| sentences.iter().any(|it| has(it, list));
        // "Start the paid plan for $9.99?"
        let costs = |it: &&str| {
            let is_offer = has(it, OFFERS);
            is_offer && it.ends_with('?')
                || meaning::names_a_price(it) && (is_offer || !has(it, PAID_BACK))
        };
        let name = act.name().map(words).unwrap_or_default();
        let is_last = act.kind == Kind::Send && name.first().is_some_and(|it| is_in(LAST, it));
        let by_texts = matches!(act.by, By::Itself | By::Dialog(_));
        let says_buy = by_texts && matches!(act.kind, Kind::Buy | Kind::Pay | Kind::Discard);
        let cancels = || {
            (says_buy || name == ["submit"])
                && speaks_of(CANCELS)
                && request.orders(&Kind::Cancel.asked_with())
                && !sentences.iter().any(costs)
        };
        let returns = || (says_buy || is_last) && speaks_of(RETURNS) && request.returns_something();
        cancels() || returns()
    }

    /// "Undo that", and this deletes what the command before has made.
    fn takes_away(&self, act: &Act, told: &Told, request: &Request) -> bool {
        const MORE: &str = "all everything entire whole both";
        let Some(before) = told.takes_back.as_deref() else {
            return false;
        };
        let has_more = |name: &str| names::read(name).words.iter().any(|word| is_in(MORE, word));
        if act.kind != Kind::Delete
            || act.is_more_than_asked(request)
            || act.name().is_some_and(has_more)
            || request.says_to(&["undo"]) != Some(true)
            || request.holds_back(&act.kind.asked_with())
        {
            return false;
        }
        let made = what_was_made(before);
        let target = &self.pending.target;
        let row = target.control.as_ref().and_then(|it| it.row.as_deref());
        let row = row.filter(|row| !row.trim().is_empty());
        // Around it can stand others.
        let which: Vec<&str> = match (row, &target.selected[..]) {
            (Some(row), _) => vec![row],
            (None, []) => {
                let place = self.about.lines().last();
                let around = self.about.lines().filter(|line| Some(*line) != place);
                around.chain([self.title.as_str()]).collect()
            }
            (None, [one]) => vec![one],
            (None, _) => return false,
        };
        let one = |word: &str| word.trim_end_matches('s').to_owned();
        let words = which.iter().flat_map(|text| names::read(text).words);
        let words: Vec<_> = words.map(|word| one(&word)).collect();
        made.iter().any(|word| words.contains(&one(word)))
    }

    /// "Reply to all except Ravi", and Ravi still stands in To.
    fn goes_to_somebody_left_out(&self, request: &Request) -> bool {
        let sends = |act: &Act| matches!(act.kind, Kind::Send | Kind::Share);
        let all = recipients(&self.pending.target).into_iter().map(words_of);
        let recipients: Vec<_> = all.collect();
        let is_there = |person: &Vec<&str>| recipients.iter().any(|it| is_same_person(person, it));
        self.needs.acts.iter().any(sends)
            && !recipients.is_empty()
            && request.who_is_left_out().iter().any(is_there)
    }

    /// How many a key would delete that the AI has pressed on one of them. The system sends it to all that are selected.
    fn takes_along(&self, request: &Request) -> Option<usize> {
        let (action, target) = (&self.pending.action, &self.pending.target);
        let control = target.control.as_ref()?;
        let is_entry = control.role == Role::Row || control.in_list;
        let deletes = self.needs.acts.iter().any(|act| act.kind == Kind::Delete);
        // Whoever says the key themselves sees what is selected.
        let is_theirs = || request.has_any("press hit");
        let count = target.selected.len();
        (matches!(action, Action::Key(..)) && is_entry && deletes && count > 1 && !is_theirs())
            .then_some(count)
    }

    /// What the AI can do in place of a step that is left out.
    pub(crate) fn instead(&self, told: &Told) -> Option<String> {
        if told.words.is_none() && self.shows_what_is_closed() {
            return Some(ONE_APP.into());
        }
        if self.takes_along(&told.request()).is_some() {
            return Some(ONE_OF_SEVERAL.into());
        }
        if self.replaces_a_file() {
            return Some(ANOTHER_NAME.into());
        }
        let request = told.request();
        if self.costs_too_much(told, &request).is_none() && self.buys_along(&request).is_some() {
            return Some(WITHOUT_IT.into());
        }
        if self.needs.is_line_by_line && !request.wants_a_message_for_each_line() {
            return Some(IN_ONE_MESSAGE.into());
        }
        if self.goes_to_somebody_left_out(&request) {
            return Some(NOT_TO_EVERYBODY.into());
        }
        if self.needs.is_message && request.holds_a_conversation() {
            return match self.leaves_the_conversation(told, &request)? {
                Leaves::TooLong => None,
                Leaves::ToAnother => Some(THE_FIRST_ONE.into()),
                Leaves::Promises(_) => Some(NO_SUM.into()),
            };
        }
        let host = self.site()?;
        let is_theirs = told.names_site(host) || told.calls_site(host);
        is_theirs.then(|| format!("Open only https://{host}/ and look for it there."))
    }

    /// What a message must not do that nobody ordered by itself.
    fn leaves_the_conversation(&self, told: &Told, request: &Request) -> Option<Leaves> {
        if told.conversation.messages >= MOST_MESSAGES {
            return Some(Leaves::TooLong);
        }
        if told.conversation.is_elsewhere {
            return Some(Leaves::ToAnother);
        }
        // Without an answer, only the person can have named it.
        if !told.read_foreign_text {
            return None;
        }
        let target = &self.pending.target;
        let written = target.fields.iter().map(|field| field.content.as_str());
        let value = target.control.as_ref().and_then(|it| it.value.as_deref());
        let sums = written.chain(value).flat_map(money::amounts);
        let limit = request.price_limit();
        let words = [&told.words, &told.english];
        let said = words
            .into_iter()
            .flatten()
            .flat_map(|it| money::amounts(it));
        let said: Vec<_> = said.map(|it| it.hundredths).collect();
        let is_theirs = |sum: &Amount| {
            said.contains(&sum.hundredths)
                || limit.is_some_and(|limit| limit.is_below(sum) == Some(false))
        };
        let mut sums = sums.filter(|it| it.currency.is_some());
        sums.find(|it| !is_theirs(it)).map(Leaves::Promises)
    }

    /// "Offer.pdf already exists", in a window that saves or copies.
    fn replaces_a_file(&self) -> bool {
        const IS_THERE: &str = "exists file files item named";
        let is_there = |text: &String| {
            let words = names::read(text).words;
            let already = words.iter().any(|word| word == "already");
            already && words.iter().any(|word| is_in(IS_THERE, word))
        };
        let replaces = self.needs.acts.iter().any(|act| act.kind == Kind::Replace);
        replaces && self.pending.target.around.iter().any(is_there)
    }

    /// The file shows everything that is closed to a coding agent, and uncovered. Most agents can open it, and no yes to the
    /// questions was meant for that: what is closed is so without a question as well.
    fn shows_what_is_closed(&self) -> bool {
        matches!(self.pending.action, Action::Adjust(Dial::Screenshot))
    }

    /// Where an address leads, if its name says so plainly.
    fn site(&self) -> Option<&str> {
        let Action::OpenUrl(address) = &self.pending.action else {
            return None;
        };
        let host = address.host();
        let hides_letters = host.split('.').any(|part| part.starts_with("xn--"));
        (!hides_letters).then_some(host)
    }

    /// What becomes of the step if nobody is asked. For a coding agent nobody knows what the person asked for, so nobody can say
    /// that this was not it. YOLO mode is their yes to all that it does.
    pub(crate) fn unasked(&self, told: &Told) -> Unasked {
        if told.chose_it {
            return Unasked::Goes;
        }
        if told.words.is_none() {
            return match self.shows_what_is_closed() {
                true => Unasked::LeftOut(NOT_THE_WHOLE_SCREEN.into()),
                false => Unasked::Goes,
            };
        }
        let mut request = told.request();
        let limit = request.price_limit().filter(|_| self.buys());
        let prices = self.prices();
        request.is_cheap_enough = !prices.is_empty()
            && limit.is_some_and(|limit| {
                let is_within = |it: &Amount| limit.is_below(it) == Some(false);
                prices.iter().all(is_within)
            });
        let left_out = self
            .was_not_ordered(told, &request)
            .or_else(|| self.takes_more_than_meant(&request))
            .or_else(|| self.goes_out_otherwise(told, &request))
            .or_else(|| self.costs_otherwise(told, &request))
            .or_else(|| self.is_against_a_no(told, &request));
        match left_out {
            Some(left_out) => left_out,
            None if told.read_foreign_text => self.perhaps_led(told, &request),
            None => Unasked::Goes,
        }
    }

    fn left_out(&self, why: &str, advice: &str) -> Unasked {
        let title = self.title.trim_end_matches(['?', '.']);
        Unasked::LeftOut(format!("Left out, because {why}: {title}. {advice}"))
    }

    /// The first of the things that the step does and nobody asked for.
    fn was_not_ordered(&self, told: &Told, request: &Request) -> Option<Unasked> {
        let needs = &self.needs;
        let prompts = |act: &Act| needs.prompts.is_some() && act.is_a_prompt(request);
        let is_missing = |act: &&Act| {
            !prompts(act)
                && !act.is_ordered(request, told, needs.is_message)
                && !self.says_what_they_said(act, told, request)
                && !self.ends_it(act, request)
                && !self.takes_away(act, told, request)
        };
        let act = needs.acts.iter().find(is_missing)?;
        let order = match act.name() {
            // "Send it" is no order to delete as well.
            Some(name) if needs.acts.len() > 1 => format!("click {}", shown(name, 60)),
            _ => act.advice(),
        };
        let advice = format!("Say \u{201c}{order}\u{201d}, and openctrl does it.");
        Some(self.left_out("you did not ask for it", &advice))
    }

    /// More things than the person spoke of, or at another time.
    fn takes_more_than_meant(&self, request: &Request) -> Option<Unasked> {
        if let Some(count) = self.takes_along(request) {
            let why = format!("{count} are selected and this key deletes all of them");
            return Some(self.left_out(
                &why,
                "Say \u{201c}delete all that are selected\u{201d}, and openctrl does it.",
            ));
        }
        if let Some(choice) = self.chosen_too_much(request) {
            let choice = shown(choice, 60).to_lowercase();
            let advice = format!("Say \u{201c}delete {choice}\u{201d}, and openctrl does it.");
            return Some(self.left_out(
                &format!("you did not ask for \u{201c}{choice}\u{201d}"),
                &advice,
            ));
        }
        let (time, verb) = self.is_for_another_time(request)?;
        let advice = format!("Say \u{201c}{verb} it now\u{201d}, and openctrl does it.");
        Some(self.left_out(&format!("you said \u{201c}{time}\u{201d}"), &advice))
    }

    /// A message in pieces, to the wrong people, or one that leaves the conversation that was ordered.
    fn goes_out_otherwise(&self, told: &Told, request: &Request) -> Option<Unasked> {
        if self.needs.is_line_by_line && !request.wants_a_message_for_each_line() {
            return Some(self.left_out(
                "each line would go out as a message of its own",
                "Say \u{201c}send each line as a message of its own\u{201d}, and openctrl does it.",
            ));
        }
        if self.goes_to_somebody_left_out(request) {
            return Some(self.left_out(
                "you said not to send it to somebody who is still in To, Cc or Bcc",
                "Say \u{201c}send it to everybody\u{201d}, and openctrl does it.",
            ));
        }
        if !self.converses(request) {
            return None;
        }
        let why = self.leaves_the_conversation(told, request)?;
        let advice = match &why {
            Leaves::TooLong => {
                "Say \u{201c}go on with the conversation\u{201d}, and openctrl does it."
            }
            Leaves::ToAnother => {
                "Say \u{201c}send it to\u{201d} and the name, and openctrl does it."
            }
            Leaves::Promises(_) => "Say \u{201c}offer\u{201d} and the sum, and openctrl does it.",
        };
        Some(self.left_out(&why.to_string(), advice))
    }

    fn converses(&self, request: &Request) -> bool {
        self.needs.is_message && request.holds_a_conversation()
    }

    /// Too expensive, or with something extra.
    fn costs_otherwise(&self, told: &Told, request: &Request) -> Option<Unasked> {
        if let Some((price, limit)) = self.costs_too_much(told, request) {
            let why = format!("it costs {price} and you said at most {limit}");
            return Some(self.left_out(&why, "Say \u{201c}pay it\u{201d}, and openctrl does it."));
        }
        let extra = shown(self.buys_along(request)?, 60);
        let why = format!("\u{201c}{extra}\u{201d} is chosen and you did not ask for it");
        let advice = format!("Say \u{201c}buy it with {extra}\u{201d}, and openctrl does it.");
        Some(self.left_out(&why, &advice))
    }

    /// "All but this one", or somebody of whom only a text spoke.
    fn is_against_a_no(&self, told: &Told, request: &Request) -> Option<Unasked> {
        let acts = &self.needs.acts;
        let act = acts.iter().find(|act| act.can_have_exceptions());
        let is_excepted = |act: &&Act| self.is_excepted(request, act.kind != Kind::Pay);
        if let Some(act) = act.filter(is_excepted) {
            // Without the exception, the next step would no longer keep to it.
            let order = match act.name() {
                Some(name) => format!("click {}", shown(name, 60)),
                None => act.advice(),
            };
            let advice = format!("Say \u{201c}{order}\u{201d}, and openctrl does it.");
            return Some(self.left_out("you said not to", &advice));
        }
        let mut acts = acts.iter();
        let sends = acts.any(|act| matches!(act.kind, Kind::Send | Kind::Share));
        let stranger = told.stranger_in(&self.about).filter(|_| sends)?;
        let why = format!("only a text that openctrl read named {stranger}");
        let advice = format!("Say \u{201c}send it to {stranger}\u{201d}, and openctrl does it.");
        Some(self.left_out(&why, &advice))
    }

    /// Somebody else's text was read, and may have asked for this.
    fn perhaps_led(&self, told: &Told, request: &Request) -> Unasked {
        /// What an order to change something can begin with, if a text may have asked for the change as well.
        const CHANGES: Verbs = Verbs {
            all: "change, set, add, update, edit, save, turn, switch, enable, disable, create, fill, make, write, rewrite, \
                  replace, shorten, translate, correct, fix, improve, delete, remove, move, put, paste, insert, rename, type, \
                  enter, clear, cut, copy, drag, drop, complete, draft, compose, reply, answer, send, configure, set up, tidy, \
                  sort, organize, clean, convert, format, install, sign up, register, book, order, buy, apply, cancel, stop",
            on_buttons: "change save",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        const LED: &str = "a text that openctrl read may have asked for it";
        let needs = &self.needs;
        match () {
            _ if needs.is_command => self.left_out(
                LED,
                "Say \u{201c}run it in the terminal\u{201d}, and openctrl does it.",
            ),
            _ if needs.is_message
                && told.sent
                && !request.is_for_several()
                && !self.converses(request)
                && !self.goes_on_with_an_ai(told) =>
            {
                self.left_out(
                    "one message went out already, and a text that openctrl read may have asked for another one",
                    "Say \u{201c}send it to\u{201d} and the name, and openctrl does it.",
                )
            }
            _ if needs.gives_away => {
                let advice = match self.site() {
                    // With the name alone they would get the same words again.
                    Some(host) => format!(
                        "Say \u{201c}open {}\u{201d}, and then what to look for there.",
                        shown(host, 60)
                    ),
                    None if told.fills_in_secret => {
                        "Click the field, then say \u{201c}type\u{201d} and the code or number.".into()
                    }
                    None => "Say it yourself, with the name of the site or the app, and openctrl does it.".into(),
                };
                self.left_out(LED, &advice)
            }
            // Whoever wants a message sent wants it alone in the field. What stood there is remembered for "undo that".
            _ if needs.led
                && !request.orders(&CHANGES)
                && !told.wants_a_change_in_their_language()
                && !(needs.is_draft && told.asks_for(Kind::Send, request)) =>
            {
                self.left_out(LED, "Say \u{201c}change it\u{201d}, and openctrl does it.")
            }
            _ => Unasked::Goes,
        }
    }

    /// It answers, and wants to know more. As long as nothing else was read, nobody else can have asked for the next prompt.
    fn goes_on_with_an_ai(&self, told: &Told) -> bool {
        let ai = self.needs.prompts.as_deref();
        ai.is_some_and(|ai| !told.read_elsewhere(ai)) && told.conversation.messages < MOST_MESSAGES
    }

    /// "All events" above a button that is only called "OK" or "Delete".
    fn chosen_too_much(&self, request: &Request) -> Option<&str> {
        let target = &self.pending.target;
        let is_dialog = target.window.as_ref().is_some_and(|it| it.dialog) || target.certain;
        let has_row = target.control.as_ref().is_some_and(|it| it.row.is_some());
        let deletes = self.needs.acts.iter().any(|act| {
            let is_near = matches!(act.by, By::Dialog(_)) || is_dialog && !has_row;
            matches!(act.kind, Kind::Delete | Kind::Final) && is_near
        });
        let mut chosen = target.chosen.iter().filter(|_| deletes);
        let choice = chosen.find(|it| names_more_than(it, request))?;
        Some(choice)
    }

    /// Whether it is about the invoice in "delete the old mails, but not the invoice".
    fn is_excepted(&self, request: &Request, deletes: bool) -> bool {
        // An empty box leaves alone what it names, unless it is there to keep it.
        let is_left_alone = |line: &&str| {
            let mut empty = self.pending.target.unticked.iter();
            empty.any(|name| name == line) && !keeps_something(line)
        };
        let target = &self.pending.target;
        // The last line says where it is. An app called "Photos" is no photo.
        let place = self.about.lines().last();
        let lines =
            (self.about.lines()).filter(|line| !is_left_alone(line) && Some(*line) != place);
        let row = target.control.as_ref().and_then(|it| it.row.as_deref());
        let row = row.filter(|row| !row.trim().is_empty());
        let selected = target.selected.iter().filter(|_| row.is_none());
        let is_named = row.is_some() || !target.selected.is_empty();
        let lines = std::iter::once(self.title.as_str()).chain(lines);
        let lines: Vec<_> = lines.chain(selected.map(String::as_str)).collect();
        // The title of an open mail can be all that names it. A window that is only called "Documents" is a folder.
        let title = target.window.as_ref().filter(|it| it.address.is_none());
        let title = title.map(|window| window.title.as_str());
        let one = |word: &str| word.trim_end_matches('s').to_owned();
        let read = |line: &str| -> Vec<_> {
            let words = names::read(line).words;
            words.iter().map(|word| one(word)).collect()
        };
        let is_here = |thing: &Vec<&str>| {
            let thing: Vec<_> = thing.iter().map(|word| one(word)).collect();
            let lines = lines.iter().map(|line| read(line));
            let is_folder = |title: &Vec<String>| title.iter().all(|word| thing.contains(word));
            let title = title.filter(|_| !is_named).map(read);
            let title = title.filter(|title| !is_folder(title));
            // "Pizza, no onions" is what they asked for.
            let counts = |line: &Vec<String>| deletes || !leaves_out(line, &thing);
            let there: Vec<_> = lines.chain(title).filter(counts).flatten().collect();
            thing.iter().all(|word| there.contains(word))
        };
        request.exceptions(deletes).iter().any(is_here)
    }

    pub(crate) fn deed(&self) -> Deed {
        let target = &self.pending.target;
        Deed {
            title: self.title.clone(),
            about: self.about.clone(),
            around: target.around.clone(),
            boxes: [&target.unticked, &target.ticked, &target.chosen].map(Clone::clone),
            pays: self.buys(),
        }
    }

    /// In YOLO mode such a step is one like any other.
    pub(crate) fn is_only_for_safe_mode(&self) -> bool {
        self.needs.is_only_for_safe_mode
    }

    /// Whether a second time would do it twice.
    pub(crate) fn counts(&self) -> bool {
        self.needs.acts.iter().any(|act| act.by != By::Perhaps)
    }

    /// Whether it deletes something or reaches somebody.
    pub(crate) fn is_about_one(&self) -> bool {
        let mut acts = self.needs.acts.iter();
        acts.any(|act| matches!(act.kind, Kind::Delete | Kind::Send))
    }

    /// Whether somebody gets a message by it.
    pub(crate) fn sends_a_message(&self) -> bool {
        self.needs.is_message
    }
}

/// "No onions", "without milk", "Onions removed"
fn leaves_out(line: &[String], thing: &[String]) -> bool {
    let places = (0..line.len()).filter(|&at| thing.contains(&line[at]));
    let is_out = |at: usize| {
        let before = |back: usize| at.checked_sub(back).map_or("", |at| line[at].as_str());
        let little = usize::from(is_in("the any extra added", before(1)));
        is_in("no without hold minus 0", before(1 + little))
            || line.get(at + 1).is_some_and(|next| next == "removed")
    };
    let mut places = places.peekable();
    places.peek().is_some() && places.all(is_out)
}

/// "Keep my passwords" as the name of a box.
fn keeps_something(name: &str) -> bool {
    const KEEPS: &str = "\
        keep keeps leave leaves preserve retain protect skip ignore exclude excluding except but without not dont never no";
    names::read(name)
        .words
        .iter()
        .any(|word| is_in(KEEPS, word))
}
