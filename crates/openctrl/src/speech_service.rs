//! The service that a person can choose for speech, and its key.

use crate::services::Keys;
use openctrl_cloud_speech::{LANGUAGES, Service};
use openctrl_core::settings::{Speech, SpeechBy};
use openctrl_speech::Lost;
use openctrl_ui::{Choice, SpeechService};

/// Every key is kept under the address of its service.
const WHOSE: &str = "https://api.sarvam.ai";

/// Nothing if the person did not choose it, or did not give openctrl a key. Without that choice nobody looks for a key.
pub fn chosen(set: &Speech, keys: &dyn Keys) -> Option<Service> {
    if set.by != SpeechBy::Sarvam {
        return None;
    }
    let key = keys.read(WHOSE).ok().flatten()?;
    Some(Service::new(key, set.service_language.clone()))
}

/// For the settings window.
pub fn about(set: &Speech, keys: &dyn Keys) -> SpeechService {
    let languages = LANGUAGES.map(|(code, name)| Choice {
        id: code.into(),
        name: name.into(),
    });
    SpeechService {
        has_key: chosen(set, keys).is_some(),
        languages: languages.into(),
    }
}

/// Keeps the key only after the service took it, so that a mistake does not replace one that works.
pub fn connect(
    key: &str,
    keys: &dyn Keys,
    check: impl Fn(&Service) -> Result<(), Lost>,
) -> Result<(), String> {
    let key = key.trim();
    check(&Service::new(key.into(), None)).map_err(|why| {
        match why {
            Lost::KeyRefused => "Sarvam does not take this key.",
            Lost::NoCredit => "The credit of this account is used up.",
            Lost::Offline => "openctrl can’t reach Sarvam. Please check your internet connection.",
            _ => "Sarvam has a problem at the moment. Please try again.",
        }
        .to_string()
    })?;
    keys.keep(WHOSE, key)
}

pub fn forget(keys: &dyn Keys) -> Result<(), String> {
    keys.forget(WHOSE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::tests::FakeStore;
    use openctrl_cloud_speech::ADDRESS;

    fn by(by: SpeechBy) -> Speech {
        Speech {
            by,
            ..Speech::default()
        }
    }

    #[test]
    fn the_key_is_kept_where_the_service_is() {
        assert!(ADDRESS.starts_with(&format!("{WHOSE}/")));
    }

    #[test]
    fn only_a_key_that_works_is_kept() {
        let store = FakeStore::default();
        let set = by(SpeechBy::Sarvam);
        assert!(!about(&set, &store).has_key);
        connect("  good\n", &store, |service| {
            assert_eq!(service.key, "good");
            Ok(())
        })
        .unwrap();
        assert!(about(&set, &store).has_key);
        let refused = connect("bad", &store, |_| Err(Lost::KeyRefused));
        assert_eq!(refused, Err("Sarvam does not take this key.".into()));
        assert_eq!(chosen(&set, &store).unwrap().key, "good");
        forget(&store).unwrap();
        assert!(chosen(&set, &store).is_none());
    }

    /// A key alone is no choice. The voice stays here until the person says otherwise.
    #[test]
    fn no_voice_goes_to_a_service_that_nobody_chose() {
        let store = FakeStore::default();
        connect("good", &store, |_| Ok(())).unwrap();
        assert!(chosen(&Speech::default(), &store).is_none());
        assert!(chosen(&by(SpeechBy::ThisComputer), &store).is_none());
    }

    #[test]
    fn the_service_gets_its_own_language_and_not_the_one_of_the_model_here() {
        let store = FakeStore::default();
        connect("good", &store, |_| Ok(())).unwrap();
        let mut set = by(SpeechBy::Sarvam);
        set.language = Some("en-US".into());
        assert_eq!(chosen(&set, &store).unwrap().language, None);
        set.service_language = Some("ta-IN".into());
        let language = chosen(&set, &store).unwrap().language;
        assert_eq!(language.as_deref(), Some("ta-IN"));
    }
}
