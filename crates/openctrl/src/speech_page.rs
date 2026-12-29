//! What the settings show about speech, and what their buttons do.

use crate::ears::Orders;
use crate::models::{Models, language};
use crate::services::Store;
use crate::speech_service;
use openctrl_core::settings::Speech;
use openctrl_desktop::hold::CHOICES;
use openctrl_desktop::microphone::{self, Microphone, Permission};
use openctrl_desktop::{apps, language as system, permissions};
use openctrl_speech::{LANGUAGES, Language, Model};
use openctrl_ui::{Choice, SpeechModel, SpeechNow, SpeechService};

#[derive(Clone)]
pub struct SpeechPage {
    models: Models,
    ears: Orders,
}

impl SpeechPage {
    pub fn new(models: Models, ears: Orders) -> SpeechPage {
        SpeechPage { models, ears }
    }

    /// Asks the system, so not on the main thread.
    pub fn now(&self, set: &Speech) -> SpeechNow {
        let language = language(set);
        let model = match language {
            _ if !cfg!(feature = "engine") => SpeechModel::Never,
            None => SpeechModel::NoLanguage,
            Some(language) => self.models.state(language),
        };
        let system = system::of_system();
        let now = about(
            model,
            language,
            system.as_deref(),
            microphone::list().unwrap_or_default(),
            microphone::permission(),
            permissions::granted(permissions::Permission::WatchInput),
        );
        SpeechNow {
            service: speech_service::about(set, &Store),
            ..now
        }
    }

    /// Asks the service, so not on the main thread.
    pub fn connect(&self, key: &str) -> Result<(), String> {
        speech_service::connect(key, &Store, openctrl_cloud_speech::check)?;
        self.ears.look();
        Ok(())
    }

    pub fn forget_key(&self) -> Result<(), String> {
        speech_service::forget(&Store)?;
        self.ears.look();
        Ok(())
    }

    /// Something was set.
    pub fn changed(&self) {
        self.ears.look();
    }

    pub fn load(&self, set: &Speech) {
        if let Some(language) = language(set) {
            let ears = self.ears.clone();
            self.models.load(language, move || ears.look());
        }
    }

    pub fn stop(&self) {
        self.models.stop();
    }

    pub fn delete(&self) {
        let ears = self.ears.clone();
        self.models.delete(move || ears.let_go());
    }
}

/// The question of the system comes only once. After that the switch is in its settings.
pub fn ask_for_microphone() {
    // Windows has no question to show, and its answer must not be waited for here, on the UI thread.
    if cfg!(target_os = "macos") && microphone::permission() == Permission::NotAsked {
        microphone::ask(|_| {});
    } else {
        apps::open_settings(microphone::SETTINGS);
    }
}

fn about(
    model: SpeechModel,
    language: Option<&Language>,
    system: Option<&str>,
    microphones: Vec<Microphone>,
    microphone: Permission,
    keys_allowed: bool,
) -> SpeechNow {
    let license = language.map(|language| {
        let model = Model::best_for(language);
        format!("{}. {}.", model.name, model.license)
    });
    let system = system.and_then(Language::read);
    let microphones = microphones.into_iter().map(|one| Choice {
        id: one.id,
        name: one.name,
    });
    let languages = LANGUAGES.iter().map(|one| Choice {
        id: one.code.into(),
        name: one.name.into(),
    });
    SpeechNow {
        model,
        license: license.unwrap_or_default(),
        microphone_allowed: microphone == Permission::Allowed,
        keys_allowed,
        keys: CHOICES.to_vec(),
        microphones: microphones.collect(),
        languages: languages.collect(),
        system_language: system.map(|language| language.name.into()),
        service: SpeechService::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_desktop::microphone::Kind;
    use openctrl_speech::MODELS;

    fn page(language: &str, system: &str, microphone: Permission) -> SpeechNow {
        let cable = Microphone {
            id: "7".into(),
            name: "Desk".into(),
            kind: Kind::Cable,
            is_default: true,
        };
        about(
            SpeechModel::Ready,
            Language::read(language),
            Some(system),
            vec![cable],
            microphone,
            true,
        )
    }

    #[test]
    fn the_license_is_the_one_of_the_model_that_would_be_loaded() {
        let page = |language| page(language, "en-US", Permission::Allowed).license;
        assert!(page("en-US").contains(MODELS[0].license));
        assert!(page("en-US").contains(MODELS[0].name));
        assert!(page("hi-IN").contains(MODELS[1].license));
        assert_eq!(page("ta-IN"), "", "nothing would be loaded");
    }

    #[test]
    fn the_language_of_the_system_is_offered_only_if_it_is_understood() {
        let page = |system| page("en-US", system, Permission::Allowed);
        assert_eq!(page("hi-IN").system_language.as_deref(), Some("Hindi"));
        assert_eq!(page("ta-IN").system_language, None);
        let languages = page("ta-IN").languages;
        assert_eq!(languages.len(), LANGUAGES.len());
        assert_eq!(
            (&*languages[0].id, &*languages[0].name),
            ("en-US", "English")
        );
    }

    #[test]
    fn a_microphone_that_was_not_allowed_yet_is_not_allowed() {
        for (permission, allowed) in [
            (Permission::Allowed, true),
            (Permission::NotAsked, false),
            (Permission::Refused, false),
        ] {
            let page = page("en-US", "en-US", permission);
            assert_eq!(page.microphone_allowed, allowed);
            assert_eq!(page.keys, CHOICES);
            let [desk] = page.microphones.as_slice() else {
                panic!("{:?}", page.microphones);
            };
            assert_eq!((&*desk.id, &*desk.name), ("7", "Desk"));
        }
    }
}
