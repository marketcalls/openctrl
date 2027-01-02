//! The service that a person can choose for speech, and its key.

use crate::services::Keys;
use openctrl_cloud_speech::{Before, LANGUAGES, Service};
use openctrl_core::settings::{Speech, SpeechBy};
use openctrl_speech::Lost;
use openctrl_ui::{Choice, SpeechService};
use std::fs;
use std::path::Path;

/// Every key is kept under the address of its service.
const WHOSE: &str = "https://api.sarvam.ai";

/// As the person knows it.
pub const NAME: &str = "Sarvam";

/// Nothing if the person did not choose it, or did not give openctrl a key. Without that choice nobody looks for a key. An error
/// has words for the person: there may be a key, and the system does not give it away.
pub fn chosen(set: &Speech, keys: &dyn Keys) -> Result<Option<Service>, String> {
    if set.by != SpeechBy::Sarvam {
        return Ok(None);
    }
    let key = keys.read(WHOSE)?;
    Ok(key.map(|key| Service::new(key, set.service_language.clone())))
}

/// Whether the person chose it and gave openctrl a key.
pub fn is_ready(set: &Speech, keys: &dyn Keys) -> bool {
    set.by == SpeechBy::Sarvam && keys.is_there(WHOSE) == Ok(true)
}

/// Holds only a code such as "ta-IN", for the first sentence after a start.
const LANGUAGE_FILE: &str = "last-spoken-language";

pub fn language_before(folder: &Path) -> Before {
    let known = fs::read_to_string(folder.join(LANGUAGE_FILE)).ok();
    Before::new(known.map(|code| code.trim().into()))
}

/// `known` is what the file says already.
pub fn keep_language(folder: &Path, before: &Before, known: &mut Option<String>) {
    let now = before.code();
    if now != *known {
        // Without it the next start only begins in Latin letters.
        let _ = fs::write(
            folder.join(LANGUAGE_FILE),
            now.as_deref().unwrap_or_default(),
        );
        *known = now;
    }
}

/// For the settings window.
pub fn about(set: &Speech, keys: &dyn Keys) -> SpeechService {
    let languages = LANGUAGES.map(|(code, name)| Choice {
        id: code.into(),
        name: name.into(),
    });
    SpeechService {
        has_key: is_ready(set, keys),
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
            Lost::TooMany => {
                "Sarvam gets too many requests from this account at the moment. Please try again in a minute."
            }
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
    fn the_language_is_known_again_after_a_start() {
        let folder =
            std::env::temp_dir().join(format!("openctrl-test-{}-spoken", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        assert_eq!(language_before(&folder).code(), None);
        let mut known = None;
        for language in [Some("ta-IN"), Some("en-IN"), None] {
            let before = Before::new(language.map(str::to_owned));
            keep_language(&folder, &before, &mut known);
            assert_eq!(language_before(&folder).code().as_deref(), language);
            assert_eq!(known.as_deref(), language);
        }
        fs::remove_dir_all(&folder).unwrap();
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
        assert_eq!(service(&set, &store).unwrap().key, "good");
        forget(&store).unwrap();
        assert!(service(&set, &store).is_none());
    }

    /// openctrl looks every minute, and the system would ask the person for their password every minute.
    #[test]
    fn nobody_reads_the_key_only_to_know_whether_there_is_one() {
        let (store, sarvam) = (FakeStore::default(), by(SpeechBy::Sarvam));
        assert!(!is_ready(&sarvam, &store));
        connect("good", &store, |_| Ok(())).unwrap();
        assert!(is_ready(&sarvam, &store));
        assert!(about(&sarvam, &store).has_key);
        assert!(!is_ready(&by(SpeechBy::ThisComputer), &store));
        assert_eq!(store.reads.get(), 0);
    }

    fn service(set: &Speech, store: &FakeStore) -> Option<Service> {
        chosen(set, store).expect("the store is open")
    }

    /// Whoever hears that there is no key enters it again, and that cannot be kept either.
    #[test]
    fn a_locked_key_store_is_not_called_a_missing_key() {
        let mut store = FakeStore::default();
        connect("good", &store, |_| Ok(())).unwrap();
        store.close();
        let locked = chosen(&by(SpeechBy::Sarvam), &store);
        assert_eq!(locked.err().as_deref(), Some("It is locked."));
        // Whoever did not choose it hears nothing of that.
        assert!(service(&by(SpeechBy::ThisComputer), &store).is_none());
    }

    /// A key alone is no choice. The voice stays here until the person says otherwise.
    #[test]
    fn no_voice_goes_to_a_service_that_nobody_chose() {
        let store = FakeStore::default();
        connect("good", &store, |_| Ok(())).unwrap();
        assert!(service(&Speech::default(), &store).is_none());
        assert!(service(&by(SpeechBy::ThisComputer), &store).is_none());
    }

    #[test]
    fn the_service_gets_its_own_language_and_not_the_one_of_the_model_here() {
        let store = FakeStore::default();
        connect("good", &store, |_| Ok(())).unwrap();
        let mut set = by(SpeechBy::Sarvam);
        set.language = Some("en-US".into());
        assert_eq!(service(&set, &store).unwrap().language, None);
        set.service_language = Some("ta-IN".into());
        let language = service(&set, &store).unwrap().language;
        assert_eq!(language.as_deref(), Some("ta-IN"));
    }
}
