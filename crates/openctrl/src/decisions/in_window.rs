//! The keys for the decisions, as the settings window shows them and takes them in.

use super::by_voice::nobody_gets_it;
use super::copied::{Whose, whose};
use super::{Connected, Health, NotConnected, Tries, connect, kept_as, keys_there, news, tries};
use crate::services::{Keys, Store};
use openctrl_core::decisions::{Deciding, DecisionsFrom, KeyOf};
use openctrl_ui::DecisionKeys;

/// Those in the key store of the system.
pub struct InWindow;

impl DecisionKeys for InWindow {
    fn are_there(&self) -> Result<Vec<KeyOf>, String> {
        keys_there(&Store)
    }

    fn end_of(&self, whose: KeyOf) -> Result<Option<String>, String> {
        let end = end_of(whose, &Store)?;
        Health::shared().key_was_read();
        Ok(end)
    }

    fn trouble(&self, from: DecisionsFrom, way: Deciding) -> Option<String> {
        let trouble = Health::shared().trouble(from)?;
        Some(news::while_it_rests(from, &trouble, way))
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
/// What is clearly the key of another company, or no key at all, goes to nobody.
fn takes(to: DecisionsFrom, key: &str, keys: &dyn Keys, tries: Tries) -> Result<(), String> {
    match whose(key.trim()) {
        Whose::Unknown => {}
        Whose::One(whose) if whose == to.key() => {}
        it => return Err(nobody_gets_it(it, Some(to.key())).words()),
    }
    match connect(to.key(), Some(to), key, keys, tries) {
        Ok(Connected::Works) => Ok(()),
        Ok(Connected::WithoutCredit(trouble)) => {
            let why = news::why_not(to.key(), trouble);
            Err(format!("{why} Your key is kept. Add credit, and it works."))
        }
        Err(NotConnected::Trouble(trouble)) => Err(news::why_not(to.key(), trouble)),
        Err(NotConnected::KeyStore(why)) => Err(why),
    }
}

#[cfg(test)]
mod tests {
    use super::super::copied::tests::made_up;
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
        // Without the beginning of any company, as far as anybody can tell.
        let [good, offline, wrong] = ["1", "2", "3"].map(made_up);
        let connect = |key: &str| {
            takes(DecisionsFrom::Gemini, key, &store, &|from, key| {
                assert_eq!(from, DecisionsFrom::Gemini);
                match key {
                    key if key == good => Ok(()),
                    key if key == offline => Err(AiTrouble::NoInternet),
                    _ => Err(AiTrouble::KeyRefused),
                }
            })
        };
        let refused = "Google does not take this key.".to_string();
        assert_eq!(connect(&wrong), Err(refused));
        let no_internet = "There is no internet connection.".to_string();
        assert_eq!(connect(&offline), Err(no_internet));
        assert_eq!(store.read(GOOGLE), Ok(Some("older".into())));
        assert_eq!(connect(&format!(" {good}\n")), Ok(()));
        assert_eq!(store.read(GOOGLE), Ok(Some(good.clone())));
    }

    /// Or a password that was pasted there by mistake would leave the computer.
    #[test]
    fn what_is_clearly_for_somebody_else_goes_to_nobody() {
        let store = with(&[]);
        let sent = |_, _: &str| panic!("somebody got it");
        for (text, expected) in [
            (made_up("sk-proj-"), "This is no Google key."),
            (
                made_up("sk-ant-api03-"),
                "What you copied is no key that I can use.",
            ),
            (
                "correct horse battery".into(),
                "What you copied is no key that I can use.",
            ),
            (
                "Blue7Garden".into(),
                "What you copied is no key that I can use.",
            ),
        ] {
            let why = takes(DecisionsFrom::Gemini, &text, &store, &sent).unwrap_err();
            assert!(why.starts_with(expected), "{why}");
            assert!(why.contains("I have sent it to nobody."), "{why}");
            assert!(!why.contains(&text));
        }
        assert_eq!(keys_there(&store), Ok(vec![]));
    }

    #[test]
    fn a_good_key_without_credit_is_kept_for_later() {
        let store = with(&[]);
        let key = made_up("AIza");
        let no_credit = || AiTrouble::Limit("Your credit there is used up.".into());
        let why = takes(
            DecisionsFrom::Gemini,
            &key,
            &store,
            &|_, _| Err(no_credit()),
        );
        let expected = "Your credit there is used up. Your key is kept. Add credit, and it works.";
        assert_eq!(why, Err(expected.into()));
        assert_eq!(store.read(GOOGLE), Ok(Some(key)));
    }

    #[test]
    fn a_key_store_that_is_locked_says_so() {
        let store = with(&[GOOGLE]);
        store.close();
        let locked = Err("It is locked.".to_string());
        assert_eq!(end_of(KeyOf::Google, &store), locked);
        let key = made_up("AIza");
        let kept = takes(DecisionsFrom::Gemini, &key, &store, &|_, _| Ok(()));
        assert_eq!(kept, Err("It is locked.".into()));
    }
}
