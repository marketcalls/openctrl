//! Choosing by voice how openctrl decides, and giving it a key without a keyboard. No AI hears any of it.

use super::copied::{Clipboard, Whose, whose};
use super::{
    COMPANIES, Health, Tries, connect, forget, is_used_up, kept_as, keys_there, source_now,
    the_ai_needs,
};
use crate::ending::{Problem, problem};
use crate::home;
use crate::services::Keys;
use openctrl_core::AboutDeciding;
use openctrl_core::decisions::{Deciding, DecidingWith, DecisionsFrom, KeyOf};
use openctrl_core::settings::Settings;
use openctrl_core::task::Outcome;
use openctrl_desktop::keep::NotCopied;
use std::path::Path;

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
}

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
                let there = keys_there(self.keys).map_err(|why| locked(&why))?;
                let way = match self.set.decides.group() {
                    DecidingWith::AiAndDecisions => self.set.decides,
                    // Nobody names a source to have it not asked.
                    DecidingWith::AiOnly => Deciding::DecisionsFirst,
                };
                self.saves(way, source.with(&there))
            }
            AboutDeciding::CopiedKey(named) => self.takes(named, clipboard),
            AboutDeciding::ForgetKey(whose) => self.forgets(whose),
        }
    }

    fn saves(&mut self, way: Deciding, from: Option<DecisionsFrom>) -> Result<Outcome, Problem> {
        home::decide(self.folder, way, from).map_err(|error| {
            let why = format!("Your settings could not be saved: {error}.");
            problem("I can\u{2019}t change how I decide", &why, None)
        })?;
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
        let chosen = self.set.decisions_from;
        let (from, there) = match (
            source_now(&self.set, self.keys, self.health),
            keys_there(self.keys),
        ) {
            (Ok(from), Ok(there)) => (from, there),
            (Err(why), _) | (_, Err(why)) => {
                return format!(
                    "But I can\u{2019}t get the key for it, so my AI decides alone: {why}"
                );
            }
        };
        match (from, chosen) {
            (Some(_), _) if is_used_up(&self.set, self.spent_today) => {
                "But the limit for today is reached, so my AI decides alone until tomorrow.".into()
            }
            (Some(from), _) => {
                let whose = from.key().name();
                let also = others(from, &there);
                format!(
                    "The decisions come from {}, with your {whose} key.{also}",
                    from.name()
                )
            }
            (None, Some(chosen)) if there.contains(&chosen.key()) => format!(
                "But {} does not work at the moment, so my AI decides alone.",
                chosen.name()
            ),
            (None, Some(chosen)) => {
                let whose = chosen.key().name();
                let other = there.first().map(|whose| {
                    let other = first_with(*whose).name();
                    format!(" Or say \u{201c}take the decisions from {other}\u{201d}.")
                });
                format!(
                    "But for {} I need your {whose} key. Until then my AI decides alone. {COPY_ONE}{}",
                    chosen.name(),
                    other.unwrap_or_default()
                )
            }
            (None, None) if !there.is_empty() => {
                "But no source works at the moment, so my AI decides alone.".into()
            }
            (None, None) => {
                let [first, second, third] = COMPANIES.map(KeyOf::name);
                format!(
                    "But it needs a key, and there is none yet. Until then my AI decides alone. A key of {first}, {second} or {third} \
                     fits. {COPY_ONE}"
                )
            }
        }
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
        connect(whose, self.set.decisions_from, key, self.keys, self.tries).map_err(|why| {
            let why = format!("{why} I have not kept it.");
            problem(
                &format!("I can\u{2019}t use this {} key", whose.name()),
                &why,
                None,
            )
        })?;
        let is_gone = match clipboard.take_away() {
            true => "It is no longer on your clipboard.",
            false => "I could not take it off your clipboard. Copy something else, and it is gone.",
        };
        let next = match source_now(&self.set, self.keys, self.health) {
            Ok(Some(from)) if from.key() == whose => self.says_what_is_on(),
            _ if self.set.decides.group() == DecidingWith::AiOnly => format!(
                "My AI still decides alone. Say \u{201c}{}\u{201d} to change that.",
                Deciding::DecisionsFirst.name()
            ),
            _ => format!(
                "{} Say \u{201c}take the decisions from {}\u{201d} to use this one.",
                self.says_what_is_on(),
                first_with(whose).name()
            ),
        };
        let name = whose.name();
        let also = match the_ai_needs(whose, &self.set) {
            true => " Your AI uses it from now on, too.",
            false => "",
        };
        Ok(Outcome::Said(format!(
            "Your {name} key works. It is in {KEY_STORE} now.{also} {is_gone} {next}"
        )))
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
fn others(from: DecisionsFrom, there: &[KeyOf]) -> String {
    let others = DecisionsFrom::ALL.into_iter();
    let others = others.filter(|it| *it != from && there.contains(&it.key()));
    let names: Vec<_> = others.map(DecisionsFrom::name).collect();
    match &names[..] {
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

fn nobody_gets_it(whose: Whose, named: Option<KeyOf>) -> Problem {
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
