//! The keys for the decisions, as the settings window shows them and takes them in.

use super::{Tries, connect, kept_as, keys_there, tries};
use crate::services::{Keys, Store};
use openctrl_core::decisions::{DecisionsFrom, KeyOf};
use openctrl_ui::DecisionKeys;

/// Those in the key store of the system.
pub struct InWindow;

impl DecisionKeys for InWindow {
    fn are_there(&self) -> Result<Vec<KeyOf>, String> {
        keys_there(&Store)
    }

    fn end_of(&self, whose: KeyOf) -> Result<Option<String>, String> {
        end_of(whose, &Store)
    }

    fn connect(&self, to: DecisionsFrom, key: &str) -> Result<(), String> {
        takes(to, key, &Store, &tries)
    }
}

const SHOWN: usize = 4;
/// Of a shorter key, the last letters would tell too much.
const LONG_ENOUGH: usize = 16;

fn end_of(whose: KeyOf, keys: &dyn Keys) -> Result<Option<String>, String> {
    let key = keys.read(&kept_as(whose))?;
    let key = key.filter(|key| key.len() >= LONG_ENOUGH);
    Ok(key.and_then(|key| key.get(key.len() - SHOWN..).map(Into::into)))
}

/// The same small question as for a key that was copied. A list of models would not show whether the key may use one that decides.
fn takes(to: DecisionsFrom, key: &str, keys: &dyn Keys, tries: Tries) -> Result<(), String> {
    connect(to.key(), Some(to), key, keys, tries)
}

#[cfg(test)]
mod tests {
    use super::super::tests::with;
    use super::*;
    use openctrl_core::ai::AiTrouble;

    const GOOGLE: &str = "https://generativelanguage.googleapis.com";
    const LONG: &str = "a-long-key-that-ends-in-4kT9";

    /// Nobody has to enter the same key twice. And nobody is asked for a password because a menu says whose key is there.
    #[test]
    fn a_key_that_an_ai_uses_already_is_there_for_decisions_too() {
        assert_eq!(keys_there(&with(&[])), Ok(vec![]));
        let store = with(&[
            "https://openrouter.ai",
            "https://api.openai.com",
            "https://api.anthropic.com",
        ]);
        let there = Ok(vec![KeyOf::OpenAi, KeyOf::OpenRouter]);
        assert_eq!(keys_there(&store), there);
        assert_eq!(store.reads(), 0);
    }

    #[test]
    fn only_the_last_letters_of_a_key_are_shown_and_none_of_a_short_one() {
        let store = with(&[]);
        let end = |key: &str| {
            store.keep(GOOGLE, key).unwrap();
            end_of(KeyOf::Google, &store).unwrap()
        };
        assert_eq!(end(LONG).as_deref(), Some("4kT9"));
        assert_eq!(end("short-4kT9"), None);
        assert_eq!(end(""), None);
        assert_eq!(end_of(KeyOf::OpenAi, &store), Ok(None));
    }

    #[test]
    fn a_new_key_is_kept_only_if_the_company_takes_it() {
        let store = with(&[]);
        store.keep(GOOGLE, "older").unwrap();
        let connect = |key: &str| {
            takes(DecisionsFrom::Gemini, key, &store, &|from, key| {
                assert_eq!(from, DecisionsFrom::Gemini);
                match key {
                    LONG => Ok(()),
                    "offline" => Err(AiTrouble::NoInternet),
                    _ => Err(AiTrouble::KeyRefused),
                }
            })
        };
        let refused = "Google does not take this key.".to_string();
        assert_eq!(connect("wrong"), Err(refused));
        let offline = "There is no internet connection.".to_string();
        assert_eq!(connect("offline"), Err(offline));
        assert_eq!(store.read(GOOGLE), Ok(Some("older".into())));
        assert_eq!(connect(&format!(" {LONG}\n")), Ok(()));
        assert_eq!(store.read(GOOGLE), Ok(Some(LONG.into())));
    }

    #[test]
    fn a_key_store_that_is_locked_says_so() {
        let store = with(&[GOOGLE]);
        store.close();
        let locked = Err("It is locked.".to_string());
        assert_eq!(end_of(KeyOf::Google, &store), locked);
        let kept = takes(DecisionsFrom::Gemini, LONG, &store, &|_, _| Ok(()));
        assert_eq!(kept, Err("It is locked.".into()));
    }
}
