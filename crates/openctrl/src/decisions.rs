//! Where the decisions come from: whose keys are there, which source is asked, and what the person hears if it does not work.
//!
//! Each key is kept where the one for an AI of the same company is, so nobody has to enter it twice. With the AI alone nobody looks for a
//! key here, and nothing goes to any of these companies.

mod by_voice;
mod copied;
mod health;
mod in_window;
mod news;

use crate::services::{self, Keys};
use openctrl_core::AboutDeciding;
use openctrl_core::ai::{AiTrouble, DecisionModel};
use openctrl_core::decisions::{DecidingWith, DecisionsFrom, KeyOf, decides_from_without};
use openctrl_core::settings::Settings;
use openctrl_drivers::{DecisionService, Provider};
use std::sync::Arc;

pub use by_voice::{ByVoice, Undo};
pub use copied::OfTheSystem;
pub use health::Health;
use health::Watched;
pub use in_window::InWindow;

/// The name of the key in the key store.
fn kept_as(whose: KeyOf) -> String {
    Provider::of_key(whose).whose_key()
}

const COMPANIES: [KeyOf; 3] = [KeyOf::Google, KeyOf::OpenAi, KeyOf::OpenRouter];

/// Nobody reads a key for that, because the system may ask the person before it gives one away.
fn keys_there(keys: &dyn Keys) -> Result<Vec<KeyOf>, String> {
    let mut there = Vec::new();
    for whose in COMPANIES {
        if keys.is_there(&kept_as(whose))? {
            there.push(whose);
        }
    }
    Ok(there)
}

/// Every key goes through the key store, also one for an AI. What was wrong with the one before says nothing about this one.
pub fn has_new_key(kept_as: &str) {
    let whose = COMPANIES
        .into_iter()
        .find(|whose| self::kept_as(*whose) == kept_as);
    if let Some(whose) = whose {
        Health::shared().has_new_key(whose);
    }
}

/// One of the five sources, as the settings show it and as the answers by voice name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceNow {
    pub from: DecisionsFrom,
    /// Also if the person entered it for their AI.
    pub has_key: bool,
    /// The next decision comes from here. None of them if the AI decides alone.
    pub is_asked: bool,
}

/// In the order in which a person sees them. An error is in words for the person: the system does not say which keys there are.
pub fn sources(set: &Settings, keys: &dyn Keys, health: &Health) -> Result<[SourceNow; 5], String> {
    let (there, at_rest) = (keys_there(keys)?, health.at_rest());
    let asked = decides_from_without(set.decides, set.decisions_from, &there, &at_rest);
    Ok(DecisionsFrom::ALL.map(|from| SourceNow {
        from,
        has_key: there.contains(&from.key()),
        is_asked: asked == Some(from),
    }))
}

/// Who is asked at the moment. Nothing if the AI decides alone, and then nobody looks for a key.
fn source_now(
    set: &Settings,
    keys: &dyn Keys,
    health: &Health,
) -> Result<Option<DecisionsFrom>, String> {
    if set.decides.group() == DecidingWith::AiOnly {
        return Ok(None);
    }
    let all = sources(set, keys, health)?;
    Ok(all.into_iter().find(|it| it.is_asked).map(|it| it.from))
}

/// Makes the model at this source, with its key.
pub type Makes<'a> = &'a dyn Fn(DecisionsFrom, &str) -> Arc<dyn DecisionModel>;

pub fn service(from: DecisionsFrom, key: &str) -> Arc<dyn DecisionModel> {
    Arc::new(DecisionService::new(from, key))
}

/// The decision model for the next task. Nothing if the AI decides alone. That is also so once today's limit is reached: only the AI is
/// worth asking the person for more.
pub fn model(
    set: &Settings,
    spent_today: f64,
    keys: &dyn Keys,
    health: &Arc<Health>,
    makes: Makes,
) -> Option<Arc<dyn DecisionModel>> {
    if is_used_up(set, spent_today) {
        return None;
    }
    let key = || -> Result<_, String> {
        let Some(from) = source_now(set, keys, health)? else {
            return Ok(None);
        };
        let key = keys.read(&kept_as(from.key()))?;
        health.key_was_read();
        Ok(key.map(|key| (from, key)))
    };
    let (from, key) = key().unwrap_or_else(|why| {
        health.key_store_is_closed(why);
        None
    })?;
    Some(Arc::new(Watched::new(makes(from, &key), health.clone())))
}

fn is_used_up(set: &Settings, spent_today: f64) -> bool {
    let limit = set.daily_limit.map(|cents| f64::from(cents) / 100.0);
    limit.is_some_and(|limit| spent_today >= limit)
}

/// Opens the line without a key, so that the first question does not wait for it. Costs nothing.
pub fn warm_up(set: &Settings, keys: &dyn Keys, health: &Health) {
    if let Ok(Some(from)) = source_now(set, keys, health) {
        Provider::of_key(from.key()).warm_up();
    }
}

/// Whether the person can mean this. Jeff can be somebody who writes mails, and is a model only to those who have decisions on and a
/// key for it.
pub fn may_mean(about: AboutDeciding, set: &Settings, keys: &dyn Keys) -> bool {
    let has_jev = || {
        let jev = kept_as(DecisionsFrom::JevOverOpenRouter.key());
        set.decides.group() == DecidingWith::AiAndDecisions && keys.is_there(&jev) == Ok(true)
    };
    !about.is_a_guess() || has_jev()
}

/// Puts one tiny question of made-up words with this key.
pub type Tries<'a> = &'a dyn Fn(DecisionsFrom, &str) -> Result<(), AiTrouble>;

pub fn tries(from: DecisionsFrom, key: &str) -> Result<(), AiTrouble> {
    DecisionService::new(from, key).try_key()
}

/// A new key that is in the key store now.
#[derive(Debug, PartialEq)]
enum Connected {
    Works,
    /// The company knows it, and there is no credit. Kept all the same, because there was none before.
    WithoutCredit(AiTrouble),
}

/// Why a new key is not in the key store.
#[derive(Debug, PartialEq)]
enum NotConnected {
    Trouble(AiTrouble),
    /// In words for the person.
    KeyStore(String),
}

/// Keeps a key only after it has worked, so that a mistake does not replace a good one.
fn connect(
    whose: KeyOf,
    chosen: Option<DecisionsFrom>,
    key: &str,
    keys: &dyn Keys,
    tries: Tries,
) -> Result<Connected, NotConnected> {
    let key = key.trim();
    let keep = || keys.keep(&kept_as(whose), key);
    let has_one = || {
        let there = keys.is_there(&kept_as(whose));
        there.map_err(NotConnected::KeyStore)
    };
    let chosen = chosen.filter(|from| from.key() == whose);
    let others = DecisionsFrom::ALL.into_iter();
    let others = others.filter(|from| from.key() == whose && Some(*from) != chosen);
    let mut first = None;
    for from in chosen.into_iter().chain(others) {
        match tries(from, key) {
            Ok(()) => {
                keep().map_err(NotConnected::KeyStore)?;
                return Ok(Connected::Works);
            }
            // Or they would have to copy it once more after adding credit.
            Err(trouble @ AiTrouble::Limit(_)) if !has_one()? => {
                keep().map_err(NotConnected::KeyStore)?;
                return Ok(Connected::WithoutCredit(trouble));
            }
            // The key can be good, and only this model is missing there.
            Err(trouble @ AiTrouble::WrongChoice(_)) => first = first.or(Some(trouble)),
            Err(trouble) => {
                first = first.or(Some(trouble));
                break;
            }
        }
    }
    let trouble = first.unwrap_or(AiTrouble::BrokenReply);
    Err(NotConnected::Trouble(trouble))
}

/// Whether the AI that the person uses now is asked with the key of this company.
fn the_ai_needs(whose: KeyOf, set: &Settings) -> bool {
    let key = set.ai.as_ref().and_then(services::key_of);
    key.is_some_and(|key| key == kept_as(whose))
}

/// Away from the key store. An error is in words for the person.
pub fn forget(whose: KeyOf, set: &Settings, keys: &dyn Keys) -> Result<(), String> {
    if the_ai_needs(whose, set) {
        return Err("Your AI needs it, too. Choose another AI before.".into());
    }
    keys.forget(&kept_as(whose))
}

/// What the person has to hear at the end of a task, once. It waits if there is no room for it.
pub fn news(set: &Settings, keys: &dyn Keys, health: &Health, has_room: bool) -> Option<String> {
    let news = health.news(has_room)?;
    if set.decides.group() == DecidingWith::AiOnly {
        return None; // they changed it in the meantime
    }
    let next = source_now(set, keys, health).ok().flatten();
    Some(news::in_words(&news, set, next))
}

#[cfg(test)]
pub mod tests;
