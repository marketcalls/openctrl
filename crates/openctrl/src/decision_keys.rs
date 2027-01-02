//! The keys for a decision model, for the settings window. Each one is kept where the key for an AI of the same company is, so
//! nobody has to enter it twice.

use crate::services::{self, Keys, Offers, Store};
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use openctrl_drivers::Provider;
use openctrl_ui::{NotConnected, ServiceAt};

/// Those in the key store of the system.
pub struct InStore;

impl openctrl_ui::DecisionKeys for InStore {
    fn are_there(&self) -> Result<Vec<KeyOf>, String> {
        are_there(&Store)
    }

    fn end_of(&self, whose: KeyOf) -> Result<Option<String>, String> {
        end_of(whose, &Store)
    }

    fn connect(&self, to: DecisionsFrom, key: &str) -> Result<(), String> {
        connect(to, key, &Store, &Provider::offers)
    }
}

/// What the company is called in the list of services for an AI.
fn service(whose: KeyOf) -> &'static str {
    match whose {
        KeyOf::Google => "Google Gemini",
        KeyOf::OpenAi => "OpenAI",
        KeyOf::OpenRouter => "OpenRouter",
    }
}

/// The name of the key in the key store.
fn kept_as(whose: KeyOf) -> Result<String, String> {
    let provider = Provider::known(service(whose));
    let provider = provider.ok_or("This version of openctrl does not know this service.")?;
    Ok(provider.whose_key())
}

fn are_there(keys: &dyn Keys) -> Result<Vec<KeyOf>, String> {
    let mut all = DecisionsFrom::ALL.map(DecisionsFrom::key).to_vec();
    all.dedup(); // those over the same company stand together
    let mut there = Vec::new();
    for whose in all {
        if keys.is_there(&kept_as(whose)?)? {
            there.push(whose);
        }
    }
    Ok(there)
}

const SHOWN: usize = 4;
/// Of a shorter key, the last letters would tell too much.
const LONG_ENOUGH: usize = 16;

fn end_of(whose: KeyOf, keys: &dyn Keys) -> Result<Option<String>, String> {
    let key = keys.read(&kept_as(whose)?)?;
    let key = key.filter(|key| key.len() >= LONG_ENOUGH);
    Ok(key.and_then(|key| key.get(key.len() - SHOWN..).map(Into::into)))
}

/// Asks for the models of the company, as for an AI. That costs nothing and shows whether the key is right.
fn connect(to: DecisionsFrom, key: &str, keys: &dyn Keys, offers: Offers) -> Result<(), String> {
    let service = ServiceAt {
        name: service(to.key()).into(),
        address: None,
    };
    match services::connect(&service, Some(key.into()), keys, offers) {
        Ok(_) => Ok(()),
        Err(NotConnected::Failed(why)) => Err(why),
        Err(_) => Err(format!("{} did not accept this key.", service.name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::tests::FakeStore;
    use openctrl_core::ai::AiTrouble;

    const GOOGLE: &str = "https://generativelanguage.googleapis.com";
    const LONG: &str = "a-long-key-that-ends-in-4kT9";

    fn with(keys: &[(&str, &str)]) -> FakeStore {
        let store = FakeStore::default();
        for (whose, key) in keys {
            store.keep(whose, key).unwrap();
        }
        store
    }

    /// Nobody has to enter the same key twice. And nobody is asked for a password because a menu says whose key is there.
    #[test]
    fn a_key_that_an_ai_uses_already_is_there_for_decisions_too() {
        let store = with(&[]);
        assert_eq!(are_there(&store), Ok(vec![]));
        let store = with(&[
            ("https://openrouter.ai", LONG),
            ("https://api.openai.com", LONG),
            ("https://api.anthropic.com", LONG),
        ]);
        assert_eq!(
            are_there(&store),
            Ok(vec![KeyOf::OpenAi, KeyOf::OpenRouter])
        );
        assert_eq!(store.reads.get(), 0);
    }

    #[test]
    fn only_the_last_letters_of_a_key_are_shown_and_none_of_a_short_one() {
        let end = |key: &str| end_of(KeyOf::Google, &with(&[(GOOGLE, key)])).unwrap();
        assert_eq!(end(LONG).as_deref(), Some("4kT9"));
        assert_eq!(end("short-4kT9"), None);
        assert_eq!(end(""), None);
        assert_eq!(end_of(KeyOf::OpenAi, &with(&[(GOOGLE, LONG)])), Ok(None));
    }

    #[test]
    fn a_new_key_is_kept_only_if_the_company_takes_it() {
        let store = with(&[(GOOGLE, "older")]);
        let connect = |key: &str| {
            connect(
                DecisionsFrom::Gemini,
                key,
                &store,
                &|_, key: &str| match key {
                    LONG => Ok(vec![]),
                    "offline" => Err(AiTrouble::NoInternet),
                    _ => Err(AiTrouble::KeyRefused),
                },
            )
        };
        let refused = "Google Gemini did not accept this key.".to_string();
        assert_eq!(connect("wrong"), Err(refused));
        let offline = "There is no internet connection.".to_string();
        assert_eq!(connect("offline"), Err(offline));
        assert_eq!(store.read(GOOGLE), Ok(Some("older".into())));
        assert_eq!(connect(LONG), Ok(()));
        assert_eq!(store.read(GOOGLE), Ok(Some(LONG.into())));
    }

    #[test]
    fn a_key_store_that_is_locked_says_so() {
        let mut store = with(&[(GOOGLE, LONG)]);
        store.close();
        let locked = Err("It is locked.".to_string());
        assert_eq!(end_of(KeyOf::Google, &store), locked);
        let kept = connect(DecisionsFrom::Gemini, LONG, &store, &|_, _| Ok(vec![]));
        assert_eq!(kept, Err("It is locked.".into()));
    }
}
