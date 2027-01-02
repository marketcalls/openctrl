//! What people say about how openctrl decides, in Indian languages and mixed with English: "सिर्फ AI use करो", "decisions முதல்ல use
//! பண்ணு", "Jev se decisions lo", "jo key maine copy ki hai wo use karo".
//!
//! As with everyday orders, each word gets one plain word from a table, and the patterns say which rows of those count. One word that
//! is not in the table, and the AI gets the sentence.

mod words;

use super::everyday::words::DEEDS;
use super::everyday::{normal, split};
use super::itself::{DO_YOU, YOU, without_from_now_on};
use super::{DO, DOING, LEADS, POLITE, TAKE};
use crate::decisions::Deciding;
use crate::everyday::fits;
use crate::itself::deciding::{company, named};
use crate::itself::{AboutDeciding, Source};
use std::collections::HashMap;
use std::sync::LazyLock;
use words::{ATTACHED, COPY, DID, NAMES, NOTHING, OTHERS_DO, WORDS};

/// As in `everyday.rs`: `a|b` is one of the two, and `[a|b]` can be missing. `#` is a name from the list. "Verdict" is a decision in
/// the words of the language. In some of them that is also the verb, and "first decide" and "take the decision first" are orders of
/// every day.
const SAID: &[(Said, &[&str])] = &[
    (
        Said::Way(Deciding::AiOnlyAsBefore),
        &[
            "before only ai [use] [do]",
            "before ai only [use] [do]",
            "only ai before [use] [do]",
            "ai only before [use] [do]",
        ],
    ),
    (
        Said::Way(Deciding::AiOnly),
        &[
            "only ai [use] [do]",
            "ai only [use] [do]",
            "only ai enough",
            "ai only enough",
            "decisions off [do]",
            "decisions [use] not [do]",
            "decisions not use [do]",
        ],
    ),
    (
        Said::Way(Deciding::SortFirst),
        &["sort-first [use] [do]", "sort-first on [do]"],
    ),
    (
        Said::Way(Deciding::Together),
        &["ai [and] decisions|verdict [and] together [use] [do]"],
    ),
    (
        Said::Way(Deciding::DecisionsFirst),
        &[
            "decisions first [use|take] [do]",
            "first decisions use|take [do]",
            "first decisions do",
            "decisions on [do]",
            "decisions first on [do]",
            "ai and decisions|verdict [and] [use] [do]",
            "ai decisions|verdict use [do]",
        ],
    ),
    (
        Said::From,
        &[
            "# from decisions|verdict take|use|do [do]",
            "decisions|verdict # from take|use|do [do]",
        ],
    ),
    (
        Said::Which,
        &[
            "[you] how decide|decisions|verdict [do] you-do",
            "[you] decide|decisions|verdict how [do] you-do",
            "you how decide|decisions|verdict they-do|do",
            "[you] what use [do] you-do",
            "you what use they-do|do",
        ],
    ),
    (
        Said::CopiedKey,
        &[
            "[i] [that] [#] key [i] copied [that] use|take [do]",
            "[i] [that] # key [i] copied [that] use|take [do]",
            "[that] [i] copied [that] [#] key [that] use|take [do]",
            "[#] key copied [that] use|take [do]",
        ],
    ),
    (Said::ForgetKey, &["[i] # key forget [do]"]),
];

#[derive(Clone, Copy)]
enum Said {
    Way(Deciding),
    From,
    Which,
    CopiedKey,
    ForgetKey,
}

/// What a form says, and whether it is an Indian one. Forms can have several words.
static FORMS: LazyLock<HashMap<String, (&'static str, bool)>> = LazyLock::new(|| {
    let mut forms = HashMap::new();
    for (said, english, _) in WORDS.iter().chain(NAMES) {
        for form in each(&[english]) {
            forms.insert(form, (*said, false));
        }
    }
    let mut add = |said, all: &[&str]| {
        for form in each(all) {
            forms.entry(form).or_insert((said, true));
        }
    };
    add("they-do", OTHERS_DO);
    for (said, _, indian) in WORDS.iter().chain(NAMES) {
        add(said, indian);
    }
    for copy in each(COPY) {
        let copied: Vec<_> = each(DID).map(|did| format!("{copy} {did}")).collect();
        let copied: Vec<_> = copied.iter().map(String::as_str).collect();
        add("copied", &copied);
    }
    add("you", YOU);
    for (said, _, indian) in DEEDS
        .iter()
        .filter(|row| ["do", "take", "use"].contains(&row.0))
    {
        add(said, indian);
    }
    add("do", DO);
    add("do", DOING);
    add("you-do", DO_YOU);
    add("take", TAKE);
    for nothing in [NOTHING, LEADS, POLITE] {
        add("", nothing);
    }
    forms
});

fn each(all: &[&str]) -> impl Iterator<Item = String> {
    let forms = all.iter().flat_map(|line| line.split('|'));
    let forms = forms.map(|form| form.split(' ').map(normal).collect::<Vec<_>>().join(" "));
    forms.filter(|form| !form.is_empty())
}

/// "जो key copy की है" has the longest one, with its "है".
const MOST_IN_A_FORM: usize = 4;

/// As in `itself::deciding`: what they said, and whether nothing else can be meant. `is_spoken` says that a first name that sounds
/// like a model can be meant.
pub(crate) fn read(text: &str, is_spoken: bool) -> Option<(AboutDeciding, bool)> {
    let all = split(without_from_now_on(text));
    let all: Vec<_> = all.iter().flat_map(|word| apart(word)).collect();
    let (said, name) = plainly(&all)?;
    let fits_it = |(_, patterns): &&(Said, &[&str])| patterns.iter().any(|it| fits(it, &said));
    let (meaning, _) = SAID.iter().find(fits_it)?;
    let name = name.map(|name| [name]);
    let is_clear = match meaning {
        Said::Way(_) => said.contains(&"use") || said.contains(&"off") || said.contains(&"on"),
        _ => true,
    };
    let about = match meaning {
        Said::Way(way) => AboutDeciding::Way(*way),
        Said::Which => AboutDeciding::Which,
        Said::From => AboutDeciding::From(named(&name?, is_spoken)?),
        Said::CopiedKey => AboutDeciding::CopiedKey(match name {
            Some(name) => Some(company(&name)?),
            None => None,
        }),
        Said::ForgetKey => AboutDeciding::ForgetKey(company(&name?)?),
    };
    let is_heard = about == AboutDeciding::From(Source::HeardAsJev);
    Some((about, is_clear && !is_heard))
}

/// Whether the name of this way is among their own words. A translation alone does not tell: "पहले sort करो" is "sort first" in
/// English.
pub(crate) fn names(way: Deciding, own: &str) -> bool {
    let said = match way {
        Deciding::AiOnly | Deciding::AiOnlyAsBefore => "ai",
        Deciding::DecisionsFirst | Deciding::Together => "decisions",
        Deciding::SortFirst => "sort-first",
    };
    let words = split(own);
    let has = |length| {
        let mut all = words.windows(length).map(|some| some.join(" "));
        all.any(|form| FORMS.get(&form).is_some_and(|it| it.0 == said))
    };
    (1..=MOST_IN_A_FORM).any(has)
}

/// "जेमिनीकडून" is "from Gemini" in one word.
fn apart(word: &str) -> Vec<String> {
    let name = |ending: &String| {
        let name = word.strip_suffix(ending.as_str())?;
        let (said, _) = FORMS.get(name)?;
        NAMES
            .iter()
            .any(|(it, ..)| it == said)
            .then(|| name.to_owned())
    };
    let found = each(ATTACHED).find_map(|ending| Some(vec![name(&ending)?, ending]));
    found.unwrap_or_else(|| vec![word.to_owned()])
}

/// What each word says, and the one name among them. Nothing if a word is not known, or if all of them are English.
fn plainly(words: &[String]) -> Option<(Vec<&'static str>, Option<&'static str>)> {
    let (mut rest, mut said, mut name) = (words, Vec::new(), None);
    let mut has_indian = false;
    while !rest.is_empty() {
        let (one, is_indian, length) = (1..=MOST_IN_A_FORM).rev().find_map(|length| {
            let (one, is_indian) = FORMS.get(&rest.get(..length)?.join(" "))?;
            Some((*one, *is_indian, length))
        })?;
        rest = &rest[length..];
        has_indian |= is_indian;
        let is_name = NAMES.iter().any(|(name, ..)| *name == one);
        match one {
            "" => {}
            one if is_name && name.is_none() => {
                name = Some(one);
                said.push("#");
            }
            one => said.push(one),
        }
    }
    has_indian.then_some((said, name))
}
