//! Where the decisions come from: whose keys are there, which source is asked, and what the person hears if it does not work.
//!
//! Each key is kept where the one for an AI of the same company is, so nobody has to enter it twice. With the AI alone nobody looks for a
//! key here, and nothing goes to any of these companies.

mod health;
mod news;

use crate::services::Keys;
use openctrl_core::ai::DecisionModel;
use openctrl_core::decisions::{DecidingWith, DecisionsFrom, KeyOf, decides_from_without};
use openctrl_core::settings::Settings;
use openctrl_drivers::{DecisionService, Provider};
use std::sync::Arc;

pub use health::Health;
use health::Watched;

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

/// Who is asked at the moment. Nothing if the AI decides alone. An error is in words for the person.
fn source_now(
    set: &Settings,
    keys: &dyn Keys,
    health: &Health,
) -> Result<Option<DecisionsFrom>, String> {
    if set.decides.group() == DecidingWith::AiOnly {
        return Ok(None);
    }
    let (there, at_rest) = (keys_there(keys)?, health.at_rest());
    Ok(decides_from_without(
        set.decides,
        set.decisions_from,
        &there,
        &at_rest,
    ))
}

/// The decision model for the next task. Nothing if the AI decides alone. That is also so once today's limit is reached: only the AI is
/// worth asking the person for more.
pub fn model(
    set: &Settings,
    spent_today: f64,
    keys: &dyn Keys,
    health: &Arc<Health>,
) -> Option<Arc<dyn DecisionModel>> {
    if is_used_up(set, spent_today) {
        return None;
    }
    let key = || -> Result<_, String> {
        let Some(from) = source_now(set, keys, health)? else {
            return Ok(None);
        };
        let key = keys.read(&kept_as(from.key()))?;
        Ok(key.map(|key| (from, key)))
    };
    let (from, key) = key().unwrap_or_else(|why| {
        health.key_store_is_closed(why);
        None
    })?;
    let model = Arc::new(DecisionService::new(from, &key));
    Some(Arc::new(Watched::new(model, health.clone())))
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

/// What the person has to hear at the end of a task, once.
pub fn news(set: &Settings, keys: &dyn Keys, health: &Health) -> Option<String> {
    let news = health.news()?;
    if set.decides.group() == DecidingWith::AiOnly {
        return None; // they changed it in the meantime
    }
    let next = source_now(set, keys, health).ok().flatten();
    Some(news::in_words(&news, set, next))
}

#[cfg(test)]
mod tests;
