//! Choosing by voice how openctrl decides, and giving it a key without a keyboard. No AI hears any of it.

use super::copied::{Clipboard, Whose, whose};
use super::{
    COMPANIES, Connected, Health, NotConnected, Tries, connect, forget, is_used_up, kept_as,
    keys_there, news, source_now, sources, the_ai_needs,
};
use crate::ending::{Problem, problem};
use crate::home;
use crate::services::Keys;
use openctrl_core::ai::AiTrouble;
use openctrl_core::decisions::{Deciding, DecidingWith, DecisionsFrom, KeyOf};
use openctrl_core::settings::Settings;
use openctrl_core::task::Outcome;
use openctrl_core::{AboutDeciding, Source};
use openctrl_desktop::keep::NotCopied;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

/// What it takes to answer.
pub struct ByVoice<'a> {
    /// Where the settings are.
    pub folder: &'a Path,
    pub set: Settings,
    pub spent_today: f64,
    pub keys: &'a dyn Keys,
    pub health: &'a Health,
    pub tries: Tries<'a>,
    /// Which AI is used, in whole sentences.
    pub which_ai: String,
    pub undo: &'a Undo,
}

/// What was on before the last choice, for "undo that".
#[derive(Default)]
pub struct Undo(Mutex<Option<(Deciding, Option<DecisionsFrom>)>>);

/// What a person without a keyboard does for a key.
const COPY_ONE: &str = "Copy one, and say \u{201c}use the key I copied\u{201d}.";

impl ByVoice<'_> {
    pub fn does(
        mut self,
        about: AboutDeciding,
        clipboard: &mut dyn Clipboard,
    ) -> Result<Outcome, Problem> {
        match about {
            AboutDeciding::Which => {
                let now = self.says_what_is_on();
                Ok(Outcome::Said(format!("{now} {}", self.which_ai)))
            }
            AboutDeciding::Way(way) => self.saves(way, self.set.decisions_from),
            AboutDeciding::From(source) => {
                let way = match self.set.decides.group() {
                    DecidingWith::AiAndDecisions => self.set.decides,
                    // Nobody names a source to have it not asked.
                    DecidingWith::AiOnly => Deciding::DecisionsFirst,
                };
                self.saves_with(way, source)
            }
            AboutDeciding::WayFrom(way, source) => self.saves_with(way, source),
            AboutDeciding::AsBefore => {
                let before = self.undo.0.lock().unwrap_or_else(PoisonError::into_inner);
                let Some((way, from)) = *before else {
                    let nothing = "I have changed nothing that I could take back.";
                    return Ok(Outcome::Said(nothing.into()));
                };
                drop(before);
                self.saves(way, from)
            }
            AboutDeciding::CopiedKey(named) => self.takes(named, clipboard),
            AboutDeciding::AddKey(whose) => self.says_how_to_add(whose),
            AboutDeciding::ForgetKey(whose) => self.forgets(whose),
        }
    }

    fn saves_with(&mut self, way: Deciding, source: Source) -> Result<Outcome, Problem> {
        let there = keys_there(self.keys).map_err(|why| locked(&why))?;
        self.saves(way, source.with(&there))
    }

    fn saves(&mut self, way: Deciding, from: Option<DecisionsFrom>) -> Result<Outcome, Problem> {
        home::decide(self.folder, way, from).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            problem("I can\u{2019}t change how I decide", &why, None)
        })?;
        let before = (self.set.decides, self.set.decisions_from);
        *self.undo.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(before);
        (self.set.decides, self.set.decisions_from) = (way, from);
        // They may have added credit, and this is how they say so.
        self.health.is_to_be_tried_again();
        Ok(Outcome::Said(self.says_what_is_on()))
    }

    /// The way, who is asked, and what is missing. The first sentence is short, because it becomes the title.
    fn says_what_is_on(&self) -> String {
        let way = self.set.decides;
        let is_on = format!("\u{201c}{}\u{201d} is on.", way.name());
        let rest = match way {
            Deciding::AiOnly => "My AI decides everything.".into(),
            Deciding::AiOnlyAsBefore => {
                "My AI decides everything, and I ask it as in version 0.3.".into()
            }
            Deciding::DecisionsFirst | Deciding::Together | Deciding::SortFirst => {
                self.says_who_is_asked()
            }
        };
        format!("{is_on} {rest}")
    }

    fn says_who_is_asked(&self) -> String {
        let all = match (
            self.health.why_no_key(),
            sources(&self.set, self.keys, self.health),
        ) {
            (None, Ok(all)) => all,
            (Some(why), _) | (None, Err(why)) => {
                return format!(
                    "But I can\u{2019}t get the key for it, so my AI decides alone: {why}"
                );
            }
        };
        let with_a_key = || all.iter().filter(|it| it.has_key);
        if let Some(asked) = all.iter().find(|it| it.is_asked) {
            if is_used_up(&self.set, self.spent_today) {
                return "But the limit for today is reached, so my AI decides alone until tomorrow."
                    .into();
            }
            let others = with_a_key().filter(|it| !it.is_asked);
            return format!(
                "The decisions come from {}, with your {} key.{}",
                asked.from.name(),
                asked.from.key().name(),
                are_here_too(others.map(|it| it.from.name()))
            );
        }
        let chosen = self.set.decisions_from;
        let mut rests = with_a_key().filter(|it| chosen.is_none_or(|from| from == it.from));
        if let Some(it) = rests.next() {
            return self.says_why_it_rests(it.from, with_a_key().map(|it| it.from));
        }
        let Some(chosen) = chosen else {
            let [first, second, third] = COMPANIES.map(KeyOf::name);
            return format!(
                "But it needs a key, and there is none yet. Until then my AI decides alone. A key of {first}, {second} or {third} \
                 fits. {COPY_ONE}"
            );
        };
        let other = with_a_key().next().map(|it| {
            let other = it.from.name();
            format!(" Or say \u{201c}take the decisions from {other}\u{201d}.")
        });
        format!(
            "But for {} I need your {} key. Until then my AI decides alone. {COPY_ONE}{}",
            chosen.name(),
            chosen.key().name(),
            other.unwrap_or_default()
        )
    }

    /// Its key is there. `with_a_key` are all of which that is true.
    fn says_why_it_rests(
        &self,
        from: DecisionsFrom,
        with_a_key: impl Iterator<Item = DecisionsFrom>,
    ) -> String {
        let why = match self.health.trouble(from) {
            Some(trouble) => news::while_it_rests(from, &trouble, self.set.decides),
            None => format!(
                "But {} does not work at the moment, so my AI decides alone.",
                from.name()
            ),
        };
        let at_rest = self.health.at_rest();
        let has_another = with_a_key.into_iter().any(|it| !at_rest.contains(&it));
        match has_another {
            // Only they can say that another company may get what they say.
            true => {
                format!("{why} Or say \u{201c}take the decisions from any of them\u{201d}.")
            }
            false => why,
        }
    }

    /// Nobody can say a key aloud, and nobody has to.
    fn says_how_to_add(&self, whose: Option<KeyOf>) -> Result<Outcome, Problem> {
        let name = whose.map(KeyOf::name);
        let is_there = match whose {
            Some(whose) => self.keys.is_there(&kept_as(whose)),
            None => Ok(false),
        };
        let copy = match (name, is_there.map_err(|why| locked(&why))?) {
            (Some(name), true) => {
                format!("Your {name} key is here. For another one, copy it on the page of {name}")
            }
            (Some(name), false) => format!("Copy your key on the page of {name}"),
            (None, _) => "Copy your key on the page of the service".into(),
        };
        Ok(Outcome::Said(format!(
            "{copy}, and say \u{201c}use the key I copied\u{201d}. I try it, and keep it only in {KEY_STORE}."
        )))
    }

    /// Only its own company gets the key, and nobody sees or hears it.
    fn takes(
        &mut self,
        named: Option<KeyOf>,
        clipboard: &mut dyn Clipboard,
    ) -> Result<Outcome, Problem> {
        let copied = match clipboard.words() {
            Ok(copied) => copied,
            Err(NotCopied::Stopped) => return Ok(Outcome::Stopped),
            Err(why) => return Err(not_copied(why)),
        };
        let key = copied.trim();
        let whose = match (whose(key), named) {
            (Whose::One(whose), named) if named.is_none_or(|named| named == whose) => whose,
            (Whose::Unknown, Some(named)) => named,
            (it, named) => return Err(nobody_gets_it(it, named)),
        };
        let connected = connect(whose, self.set.decisions_from, key, self.keys, self.tries)
            .map_err(|why| not_connected(whose, why))?;
        let is_gone = match clipboard.take_away() {
            true => GONE,
            false => "I could not take it off your clipboard. Copy something else, and it is gone.",
        };
        let name = whose.name();
        let also = match the_ai_needs(whose, &self.set) {
            true => " Your AI uses it from now on, too.",
            false => "",
        };
        let text = match connected {
            Connected::Works => format!(
                "Your {name} key works. It is in {KEY_STORE} now.{also} {is_gone} {}",
                self.says_what_the_key_changes(whose)?
            ),
            Connected::WithoutCredit(trouble) => {
                let way = match self.set.decides.group() {
                    DecidingWith::AiAndDecisions => self.set.decides,
                    DecidingWith::AiOnly => Deciding::DecisionsFirst,
                };
                self.health.has_told(first_with(whose), &trouble);
                format!(
                    "Your {name} key has no credit. It is kept in {KEY_STORE}.{also} {is_gone} {} Add credit, and say \
                     \u{201c}{}\u{201d}.",
                    news::why_not(whose, trouble),
                    way.name()
                )
            }
        };
        Ok(Outcome::Said(text))
    }

    /// The key is there now. Whoever chose a source that it does not fit hears how to use it, unless it has the same model.
    fn says_what_the_key_changes(&mut self, whose: KeyOf) -> Result<String, Problem> {
        if self.set.decides.group() == DecidingWith::AiOnly {
            return Ok(format!(
                "My AI still decides alone. Say \u{201c}{}\u{201d} to change that.",
                Deciding::DecisionsFirst.name()
            ));
        }
        let asked = source_now(&self.set, self.keys, self.health);
        let asked = asked.map_err(|why| locked(&why))?;
        let this = first_with(whose).name();
        let (Some(chosen), false) = (
            self.set.decisions_from,
            asked.is_some_and(|from| from.key() == whose),
        ) else {
            return Ok(self.says_what_is_on());
        };
        if asked.is_some() {
            return Ok(format!(
                "{} Say \u{201c}take the decisions from {this}\u{201d} to use this one.",
                self.says_what_is_on()
            ));
        }
        if let Some(same) = chosen.with_key_of(whose) {
            self.saves(self.set.decides, Some(same))?;
            return Ok(self.says_what_is_on());
        }
        if self.keys.is_there(&kept_as(chosen.key())) == Ok(true) {
            return Ok(self.says_what_is_on()); // it does not work, and they hear what they can do
        }
        Ok(format!(
            "For {} I still need your {} key. Say \u{201c}take the decisions from {this}\u{201d} to use this one.",
            chosen.name(),
            chosen.key().name()
        ))
    }

    fn forgets(&mut self, whose: KeyOf) -> Result<Outcome, Problem> {
        let name = whose.name();
        let is_there = self.keys.is_there(&kept_as(whose));
        if !is_there.map_err(|why| locked(&why))? {
            return Ok(Outcome::Said(format!("There is no {name} key here.")));
        }
        forget(whose, &self.set, self.keys)
            .map_err(|why| problem(&format!("I have kept your {name} key"), &why, None))?;
        let now = self.says_what_is_on();
        Ok(Outcome::Said(format!("Your {name} key is gone. {now}")))
    }
}

/// Windows can keep a history of what was copied, and openctrl does not reach into that.
#[cfg(target_os = "windows")]
const GONE: &str = "It is no longer on your clipboard. If Windows keeps a history of what you copy, it is still in there.";
#[cfg(not(target_os = "windows"))]
const GONE: &str = "It is no longer on your clipboard.";

#[cfg(target_os = "windows")]
const KEY_STORE: &str = "the key store of Windows";
#[cfg(not(target_os = "windows"))]
const KEY_STORE: &str = "the key store of your Mac";

/// What a person can name who has this key only.
fn first_with(whose: KeyOf) -> DecisionsFrom {
    match whose {
        KeyOf::Google => DecisionsFrom::Gemini,
        KeyOf::OpenAi => DecisionsFrom::OpenAi,
        KeyOf::OpenRouter => DecisionsFrom::GeminiOverOpenRouter,
    }
}

/// So that nobody has to open the settings to know what else there is.
fn are_here_too<'a>(names: impl Iterator<Item = &'a str>) -> String {
    match &names.collect::<Vec<_>>()[..] {
        [] => String::new(),
        [one] => format!(" Your key for {one} is here, too."),
        [first @ .., last] => {
            format!(
                " Your keys for {} and {last} are here, too.",
                first.join(", ")
            )
        }
    }
}

fn locked(why: &str) -> Problem {
    problem("I can\u{2019}t look for your keys", why, None)
}

fn not_connected(whose: KeyOf, why: NotConnected) -> Problem {
    const AGAIN: &str = " It is still on your clipboard. Say it again in a moment.";
    let (why, again) = match why {
        // Each of these stays the same.
        NotConnected::Trouble(
            trouble @ (AiTrouble::KeyMissing | AiTrouble::KeyRefused | AiTrouble::Limit(_)),
        ) => (news::why_not(whose, trouble), ""),
        NotConnected::Trouble(trouble) => (news::why_not(whose, trouble), AGAIN),
        NotConnected::KeyStore(why) => (why, AGAIN),
    };
    problem(
        &format!("I can\u{2019}t use this {} key", whose.name()),
        &format!("{why} I have not kept it.{again}"),
        None,
    )
}

fn not_copied(why: NotCopied) -> Problem {
    match why {
        NotCopied::Closed if cfg!(target_os = "macos") => problem(
            "I may not read what you copied",
            "Your Mac asks you about that. Allow it, and say it again. Or allow openctrl to paste from other apps in the system \
             settings, under Privacy & Security.",
            None,
        ),
        NotCopied::Closed => problem(
            "I can\u{2019}t read what you copied",
            "Another app holds the clipboard at the moment. Please say it again.",
            None,
        ),
        NotCopied::Nothing | NotCopied::Stopped => problem(
            "I see no key that you copied",
            "Copy it on the page of the service, and say it again.",
            None,
        ),
    }
}

/// The window for the settings says the same.
pub(super) fn nobody_gets_it(whose: Whose, named: Option<KeyOf>) -> Problem {
    const KEPT: &str = "I have sent it to nobody.";
    match (whose, named) {
        (Whose::One(whose), Some(named)) => problem(
            &format!("This is no {} key", named.name()),
            &format!(
                "It looks like one of {name}. {KEPT} If you want to use it, say \u{201c}use the key I copied for {name}\u{201d}.",
                name = whose.name()
            ),
            None,
        ),
        (Whose::Unknown, None) => problem(
            "I can\u{2019}t tell whose key this is",
            &format!(
                "{KEPT} Say it with the company, such as \u{201c}use the key I copied for OpenAI\u{201d}."
            ),
            None,
        ),
        _ => {
            let [first, second, third] = COMPANIES.map(KeyOf::name);
            problem(
                "What you copied is no key that I can use",
                &format!(
                    "{KEPT} For the decisions, a key of {first}, {second} or {third} fits. Copy only the key."
                ),
                None,
            )
        }
    }
}

#[cfg(test)]
mod tests;
