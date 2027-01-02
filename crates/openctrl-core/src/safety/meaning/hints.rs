//! What the texts around a button say that it does, for a button whose own name says nothing.

use super::super::foreign;
use super::super::money;
use super::super::names::{capital, key, read, shown};
use super::super::ordered::is_in;
use super::{Kind, costs, lexicon, only_stops, risk};

/// What the texts around a button say that it does.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::safety) struct Hint {
    pub kind: Kind,
    /// Such as "Delete 3 files", in the words of the dialog.
    pub order: Option<String>,
    /// It asks, or says what will happen. Without this, the risky word may be there for another reason.
    pub warns: bool,
}

pub(super) const TELLING: &[(Kind, &str)] = &[
    (Kind::Uninstall, "uninstall"),
    (Kind::Replace, "replace overwrite"),
    (Kind::Discard, "discard lose loss unsaved revert"),
    (
        Kind::Delete,
        "delete deletion remove removal erase wipe destroy purge trash reset clear forget deactivate",
    ),
    (Kind::Pay, "pay payment charge transfer withdraw donate"),
    (
        Kind::Buy,
        "buy purchase order subscribe subscription renew trial checkout sell",
    ),
    (Kind::Share, "share publish public invite"),
    (Kind::Upload, "upload"),
    (
        Kind::Allow,
        "allow permission password passcode trust harm unverified malicious access untrusted insecure certificate",
    ),
    (Kind::Install, "install"),
    (Kind::Run, "execute script"),
    (Kind::Power, "restart reboot shut"),
    (Kind::Send, "send submit post recipient"),
];

/// The clearest hint in all these texts: what warns before what does not, and then the most serious one.
pub(in crate::safety) fn hint<'a>(texts: impl Iterator<Item = &'a str>) -> Option<Hint> {
    let hints = texts.flat_map(sentences).filter_map(hint_in);
    hints.min_by_key(|hint| (!hint.warns, seriousness(hint.kind)))
}

/// The same for a button that saves. That something is lost without saving is a reason to press it.
pub(in crate::safety) fn hint_for_saving<'a>(
    texts: impl Iterator<Item = &'a str> + Clone,
) -> Option<Hint> {
    let loses = |text: &str| {
        let name = read(text);
        let short = name.words.len() < 4 && !text.ends_with(['.', '?', '!']);
        let kind = risk(&name).map(|risk| risk.kind);
        short && matches!(kind, Some(Kind::Discard | Kind::Delete))
    };
    // Then the text about deleting belongs to that button.
    let has_other_button = texts.clone().skip(1).any(loses);
    let is_about_saving = |sentence: &str, hint: &Hint| {
        let words = read(sentence).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let without = says(&["save", "saving"]) && says(&["not", "dont", "without", "unless"]);
        let by_other_button = match hint.kind {
            Kind::Discard => {
                without || (has_other_button && says(&["changes", "edits", "unsaved"]))
            }
            Kind::Delete | Kind::Final => has_other_button,
            _ => false,
        };
        !by_other_button || happens_by_saving(sentence)
    };
    let hints = texts.flat_map(sentences).filter_map(|sentence| {
        let hint = hint_in(sentence)?;
        is_about_saving(sentence, &hint).then_some(hint)
    });
    hints.min_by_key(|hint| (!hint.warns, seriousness(hint.kind)))
}

/// "If you save it as text, all pictures will be lost."
fn happens_by_saving(sentence: &str) -> bool {
    let words = read(sentence).words;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_if = |word: &str| matches!(word, "if" | "when" | "once" | "after");
    let saving = words.iter().position(|word| *word == "saving");
    saving.is_some_and(|at| at == 0 || words[at - 1] != "without")
        || words
            .windows(3)
            .any(|three| is_if(three[0]) && three[1..] == ["you", "save"])
}

/// "Do you want to save the changes?" Then "Yes" and "OK" save them.
pub(in crate::safety) fn asks_whether_to_save<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    texts.flat_map(sentences).any(|sentence| {
        let words = read(sentence).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        sentence.ends_with('?') && says(&["save"]) && !says(&["not", "dont", "without"])
    })
}

/// The lowest comes first.
fn seriousness(kind: Kind) -> u8 {
    match kind {
        Kind::Pay | Kind::Buy => 0,
        Kind::Delete | Kind::Uninstall => 1,
        Kind::Replace | Kind::Discard | Kind::Cancel => 2,
        Kind::Power | Kind::SignOut => 3,
        Kind::Run | Kind::Inside | Kind::Install => 4,
        Kind::Share | Kind::Upload | Kind::Send => 5,
        Kind::Allow | Kind::Sign => 6,
        Kind::Final => 7,
    }
}

/// Whether these texts ask for a decision or say what will happen, also in words that nobody listed.
pub(in crate::safety) fn decides<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    texts.flat_map(sentences).any(announces)
}

fn announces(sentence: &str) -> bool {
    // They ask for something to fill in, or offer help.
    const NO_DECISION: [&str; 16] = [
        "what",
        "whats",
        "who",
        "whos",
        "which",
        "when",
        "where",
        "how",
        "why",
        "forgot",
        "need",
        "new",
        "already",
        "have",
        "looking",
        "questions",
    ];
    const SAYS: [&str; 9] = [
        "will",
        "wont",
        "sure",
        "cannot",
        "cant",
        "lose",
        "permanently",
        "unsaved",
        "irreversible",
    ];
    let words = read(sentence).words;
    let asks = sentence.ends_with('?')
        && words
            .first()
            .is_some_and(|first| !NO_DECISION.contains(&first.as_str()));
    let soon = words
        .windows(2)
        .any(|pair| ["going", "about"].contains(&pair[0].as_str()) && pair[1] == "to");
    asks || soon
        || words.iter().any(|word| SAYS.contains(&word.as_str()))
        || tells_a_price(sentence)
}

/// "This costs $99." and "$5 per month", but not the price beside a thing in a shop.
fn tells_a_price(sentence: &str) -> bool {
    const TELLS: &str = "cost costs charge charged pay pays paid renew renews renewal fee fees due per month months year week \
                         monthly yearly weekly annually mo yr deposit bill billed subscribe subscription";
    const LONGEST_NAME: usize = 4;
    let words = read(sentence).words;
    let others = words
        .iter()
        .filter(|word| word.contains(char::is_alphabetic));
    let tells = |word: &String| TELLS.split_whitespace().any(|it| it == word);
    // Which words tell it in other languages is not known here.
    let is_foreign = others.clone().any(|word| !word.is_ascii());
    costs(sentence)
        && (is_foreign || others.clone().count() > LONGEST_NAME || others.clone().any(tells))
}

/// "Order total" and "$12", in one text or in two, in any language. "OK" may pay this.
pub(in crate::safety) fn names_a_total<'a>(
    mut texts: impl Iterator<Item = &'a str> + Clone,
) -> bool {
    const TOTAL: [&str; 6] = ["total", "subtotal", "amount", "due", "payable", "balance"];
    let is_total = |text: &str| {
        let words = read(text).words;
        words.iter().any(|word| TOTAL.contains(&word.as_str())) || money::says_total(text)
    };
    texts.clone().any(costs) && texts.any(is_total)
}

pub(in crate::safety) fn names_a_price(text: &str) -> bool {
    costs(text)
}

pub(in crate::safety) fn sentences(text: &str) -> impl Iterator<Item = &str> {
    // A dot inside a word belongs to the name of a file.
    let mut ends: Vec<_> = text
        .char_indices()
        .filter(|(at, c)| {
            let after = text[at + c.len_utf8()..].chars().next();
            "?!.;\n".contains(*c) && after.is_none_or(char::is_whitespace)
        })
        .map(|(at, c)| at + c.len_utf8())
        .collect();
    ends.push(text.len());
    let mut start = 0;
    ends.into_iter().map(move |end| {
        let sentence = &text[start..end];
        start = end;
        sentence.trim()
    })
}

fn hint_in(sentence: &str) -> Option<Hint> {
    let words = read(sentence).words;
    let says = |word: &str| words.iter().any(|w| w == word);
    let has_all = |phrase: &str| {
        let phrase: Vec<_> = phrase.split(' ').collect();
        words.windows(phrase.len()).any(|part| part == phrase)
    };
    let never = says("cannot") || says("cant") || says("not") || says("wont");
    let final_word = says("irreversible") || (never && (says("undone") || says("undo")));
    let warns = sentence.ends_with('?') || final_word || says("exists") || announces(sentence);
    let by_phrase = [
        ("already exists", Kind::Replace),
        ("not be saved", Kind::Discard),
        ("not saved", Kind::Discard),
        ("sign out", Kind::SignOut),
        ("signed out", Kind::SignOut),
        ("log out", Kind::SignOut),
        ("logged out", Kind::SignOut),
        ("wants to", Kind::Allow),
        ("would like to", Kind::Allow),
        ("enable macros", Kind::Inside),
        ("enable content", Kind::Inside),
        ("enable this content", Kind::Inside),
    ]
    .into_iter()
    // "You can enable macros in the settings" asks for nothing.
    .filter(|(_, kind)| *kind != Kind::Inside || sentence.ends_with('?'))
    .find(|(phrase, _)| has_all(phrase));
    if let Some((_, kind)) = by_phrase {
        return Some(Hint {
            kind,
            order: None,
            warns: true,
        });
    }
    if let Some(at) = asks_to_end(sentence, &words).filter(|_| warns) {
        return Some(Hint {
            kind: Kind::Cancel,
            order: order(sentence, &words[at]),
            warns,
        });
    }
    let is_order_number = words.len() == 2 && words[0] == "order" && is_long_number(&words[1]);
    if never_costs_again(&words) || is_order_number {
        return None;
    }
    let telling = (0..words.len()).find_map(|at| {
        let stem = stem(&words[at]);
        let (kind, _) = lexicon()
            .telling
            .iter()
            .find(|(_, list)| list.contains(&stem))?;
        // "In order to" and "Sort order" order nothing, and "3 files were deleted" is over.
        let sense = |at: Option<usize>, others: &[&str]| {
            at.and_then(|at| words.get(at))
                .is_some_and(|word| others.contains(&word.as_str()))
        };
        let other_sense = (words[at] == "order"
            && (sense(
                at.checked_sub(1),
                &["in", "sort", "tab", "alphabetical", "reverse", "any"],
            ) || sense(Some(at + 1), &["by"])))
            || (words[at] == "post" && sense(Some(at + 1), &["code", "office"]));
        let over = is_past(&words[at])
            && !["will", "permanently", "cannot", "cant"]
                .iter()
                .any(|word| says(word))
            && !words[at.saturating_sub(3)..at]
                .iter()
                .any(|word| ["be", "being", "get"].contains(&word.as_str()));
        (!other_sense && !over).then_some((*kind, at))
    });
    match telling {
        Some((kind, at)) => Some(Hint {
            kind,
            order: order(sentence, &words[at]),
            warns,
        }),
        None if tells_what_it_costs(sentence, &words) => Some(Hint {
            kind: Kind::Pay,
            order: None,
            warns,
        }),
        None if final_word || says("permanently") => Some(Hint {
            kind: Kind::Final,
            order: None,
            warns: true,
        }),
        None => None,
    }
}

/// The place of the verb in "Are you sure you want to cancel your subscription?". Nothing if the same sentence also begins or costs
/// something.
fn asks_to_end(sentence: &str, words: &[String]) -> Option<usize> {
    const PAID: &str = "subscription membership plan trial order booking reservation appointment policy contract renewal";
    const BEGINS: &str =
        "start upgrade switch renew resume pay buy purchase keep stay instead charge charged";
    let at = words
        .iter()
        .position(|word| is_in("cancel terminate", word))?;
    let mut behind = words[at + 1..].iter();
    let is_paid = behind.any(|word| is_in(PAID, word));
    let begins = words.iter().any(|word| is_in(BEGINS, word));
    let costs = costs(sentence) && !words.iter().any(|word| is_in("refund refunded", word));
    (is_paid && !begins && !costs).then_some(at)
}

/// "This costs $99." and "A fee of $5 applies."
fn tells_what_it_costs(sentence: &str, words: &[String]) -> bool {
    costs(sentence)
        && words
            .iter()
            .any(|word| is_in("cost costs fee fees billed", word))
}

/// "You will not be charged again", but not "You won't be charged until May 3."
fn never_costs_again(words: &[String]) -> bool {
    let Some(at) = words.iter().position(|word| is_in("charged billed", word)) else {
        return false;
    };
    let mut before = words[..at].iter().rev().take(3);
    let is_no = before.any(|word| is_in("not wont never longer", word));
    let mut after = words[at + 1..].iter();
    is_no && after.all(|word| is_in("again anymore any more for it this after that", word))
}

fn is_long_number(word: &str) -> bool {
    word.len() > 3 && word.chars().all(|c| c.is_ascii_digit())
}

fn is_past(word: &str) -> bool {
    word.ends_with("ed")
        || ["sent", "paid", "lost", "sold", "bought", "overwritten"].contains(&word)
}

/// The part that deleting, deleted, deletes and deletion have in common.
pub(super) fn stem(word: &str) -> String {
    let word = match word {
        "lost" => "lose",
        "sent" => "send",
        "paid" => "pay",
        "sold" => "sell",
        "bought" => "buy",
        "overwritten" => "overwrite",
        // An article in Spanish, and no form of "lose".
        "los" => return String::new(),
        word => word,
    };
    let ends = ["ing", "ion", "ed", "es", "al", "s", "e"];
    let cut = ends
        .iter()
        .find_map(|end| word.strip_suffix(end).filter(|rest| rest.len() > 2));
    key(cut.unwrap_or(word))
}

/// From "Are you sure you want to delete 3 files?" the part from the verb on.
fn order(sentence: &str, verb: &str) -> Option<String> {
    if is_past(verb) || verb.ends_with("ing") {
        return None;
    }
    // "Your order of 3 items" names a thing. After these words, or at the beginning, it is a verb.
    const BEFORE_A_VERB: [&str; 9] = [
        "to",
        "will",
        "permanently",
        "and",
        "or",
        "really",
        "now",
        "please",
        "also",
    ];
    let words = read(sentence).words;
    let at = words.iter().position(|word| word == verb)?;
    let before = at.checked_sub(1).map(|at| words[at].as_str());
    if before.is_some_and(|before| !BEFORE_A_VERB.contains(&before)) {
        return None;
    }
    let mut at = 0;
    let start = sentence
        .split_inclusive(char::is_whitespace)
        .find_map(|piece| {
            let start = at;
            at += piece.len();
            read(piece)
                .words
                .iter()
                .any(|word| word == verb)
                .then_some(start)
        })?;
    let order = sentence[start..].trim_matches(|c: char| c.is_whitespace() || ".?!;:".contains(c));
    order.contains(' ').then(|| shown(&capital(order), 60))
}

/// A question whether to save. Then "No" throws the changes away.
pub(in crate::safety) fn asks_to_save<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        let words = read(text).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        foreign::asks_to_save(text)
            || says(&["save", "keep", "unsaved", "saved"])
                && words.len() > 2
                && !says(&["password"])
    })
}

/// "Keep your subscription?" Then "No" ends it.
pub(in crate::safety) fn asks_to_keep_paying<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    const PAID: [&str; 11] = [
        "subscription",
        "membership",
        "plan",
        "trial",
        "premium",
        "booking",
        "reservation",
        "appointment",
        "order",
        "policy",
        "contract",
    ];
    texts.any(|text| {
        let words = read(text).words;
        let keep = words.iter().position(|word| word == "keep");
        keep.is_some_and(|at| {
            let mut after = words[at..].iter();
            after.any(|word| PAID.contains(&word.as_str()))
        })
    })
}

fn has_one_of(text: &str, list: &str) -> bool {
    read(text).words.iter().any(|word| is_in(list, word))
}

/// "museum.example wants to" and "Show notifications", which browsers write in two lines. Not "Sam wants to join with the camera".
pub(in crate::safety) fn asks_for_a_permission<'a>(
    mut texts: impl Iterator<Item = &'a str> + Clone,
) -> bool {
    const PERMISSIONS: &str =
        "notification notifications location camera cameras microphone microphones clipboard";
    const FROM_SOMEBODY: &str = "invite invites invited invitation join joined friend friends meeting call calling member \
                                 members message messages";
    let wants = |text: &str| {
        let text = text.to_lowercase();
        text.contains("wants to") || text.contains("would like to")
    };
    let mut all = texts.clone();
    !texts.clone().any(|text| has_one_of(text, FROM_SOMEBODY))
        && all.any(wants)
        && texts.any(|text| has_one_of(text, PERMISSIONS))
}

/// As a browser does before it keeps a file that can be dangerous.
pub(in crate::safety) fn warns_about_a_file<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    const DANGERS: &str = "harm harmful dangerous suspicious malicious malware virus viruses unsafe unverified insecure";
    texts.any(|text| {
        has_one_of(text, DANGERS) || text.to_lowercase().contains("commonly downloaded")
    })
}

/// A banner that asks for nothing else than cookies.
pub(in crate::safety) fn asks_for_cookies<'a>(
    mut texts: impl Iterator<Item = &'a str> + Clone,
) -> bool {
    const FROM_SOMEBODY: &str = "want wants invite invites invited invitation invitations request requests requested offer \
                                 offers join joined friend friends meeting call calling member members order orders";
    let has = |text: &str, list: &str| {
        let words = read(text).words;
        words
            .iter()
            .any(|word| list.split_whitespace().any(|it| it == word))
    };
    let is_about = |text: &str| has(text, "cookie cookies");
    let asks_more = |sentence: &str| {
        has(sentence, FROM_SOMEBODY) || (announces(sentence) && !is_about(sentence))
    };
    !texts.clone().flat_map(sentences).any(asks_more) && texts.any(is_about)
}

/// "Restore pages?", as a browser asks after a crash. Nothing is replaced then.
pub(in crate::safety) fn opens_again<'a>(texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    // "Restore this page?" brings back an older text in a shared document.
    const PAGES: [&str; 4] = ["pages", "tabs", "windows", "session"];
    const OLDER: [&str; 6] = [
        "version", "versions", "backup", "backups", "history", "revision",
    ];
    let says = |text: &str, list: &[&str]| {
        let words = read(text).words;
        words.iter().any(|word| list.contains(&word.as_str()))
    };
    let warns = hint(texts.clone()).is_some_and(|hint| hint.warns);
    !warns
        && !texts.clone().any(|it| says(it, &OLDER))
        && texts
            .flat_map(sentences)
            .any(|it| says(it, &["restore", "reopen"]) && says(it, &PAGES))
}

/// "Cancel your subscription?" Then "Cancel" is a yes.
pub(in crate::safety) fn asks_to_cancel<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        let words = read(text).words;
        words.len() > 1
            && words.iter().any(|word| stem(word) == stem("cancel"))
            && !only_stops(&words)
    })
}

/// "Stop the backup?" Then "Stop" is a yes.
pub(in crate::safety) fn repeats_the_question<'a>(
    first: &str,
    texts: impl Iterator<Item = &'a str>,
) -> bool {
    // Whoever is asked "Do you want to go back?" loses nothing with it.
    const HARMLESS: [&str; 10] = [
        "no", "not", "never", "stay", "keep", "later", "maybe", "go", "back", "remind",
    ];
    let asks = |sentence: &str| {
        let words = read(sentence).words;
        let at = words.iter().position(|word| word == first);
        let is_order = at.is_some_and(|at| at == 0 || words[at - 1] == "to");
        sentence.ends_with('?') && is_order
    };
    !HARMLESS.contains(&first) && texts.flat_map(sentences).any(asks)
}

/// Those are other ways to answer a message, so "Reply" only opens an answer.
pub(in crate::safety) fn offers_answers<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        matches!(
            read(text).words.join(" ").as_str(),
            "reply all" | "forward" | "archive"
        )
    })
}
