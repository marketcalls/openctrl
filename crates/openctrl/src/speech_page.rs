//! What the settings show about speech, and what their buttons do.

use crate::ears::Orders;
use crate::models::{Models, language};
use crate::services::Store;
use crate::speech_service;
use openctrl_core::settings::Speech;
use openctrl_desktop::hold::CHOICES;
use openctrl_desktop::microphone::{self, Microphone, Permission, Why, choose};
use openctrl_desktop::{apps, language as system, permissions};
use openctrl_speech::{LANGUAGES, Language, Model};
use openctrl_ui::{
    AboutMicrophone, Choice, Commands, SpeechModel, SpeechNow, SpeechService, Understands,
};
use std::collections::HashSet;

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
            set.microphone.as_deref(),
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

/// The part of the code or the name that is the same for English in India and in the United States.
fn without_region<'a>(text: &'a str, begin: &str) -> &'a str {
    text.split(begin).next().unwrap_or(text)
}

fn understands(language: &Language) -> Understands {
    let all = Model::best_for(language).languages();
    let all: HashSet<_> = all.map(|one| without_region(one.code, "-")).collect();
    Understands {
        language: without_region(language.name, " (").into(),
        others: all.len() - 1,
        commands: match without_region(language.code, "-") {
            "en" => Commands::All,
            "hi" => Commands::Few,
            _ => Commands::Nothing,
        },
    }
}

fn about(
    model: SpeechModel,
    language: Option<&Language>,
    system: Option<&str>,
    microphones: Vec<Microphone>,
    wanted: Option<&str>,
    microphone: Permission,
    keys_allowed: bool,
) -> SpeechNow {
    let license = language.map(|language| {
        let model = Model::best_for(language);
        format!("{}. {}.", model.name, model.license)
    });
    let system = system.and_then(Language::read);
    let about_microphone = choose(&microphones, wanted).and_then(|used| match used.why {
        Why::Wanted | Why::System => None,
        Why::InsteadOfHeadset => {
            let name = used.microphone.name.clone();
            Some(AboutMicrophone::InsteadOfHeadset(name))
        }
        Why::OnlyHeadset => Some(AboutMicrophone::OnlyHeadset),
    });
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
        understands: language.map(understands),
        license: license.unwrap_or_default(),
        microphone_allowed: microphone == Permission::Allowed,
        keys_allowed,
        keys: CHOICES.to_vec(),
        microphones: microphones.collect(),
        about_microphone,
        languages: languages.collect(),
        system_language: system.map(|language| language.name.into()),
        service: SpeechService::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::{App, Meaning, Wish, understand};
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
            None,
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

    /// Nobody would find out why they are hard to understand.
    #[test]
    fn a_microphone_that_is_not_the_one_of_the_system_is_named() {
        let microphone = |id: &str, kind, is_default| Microphone {
            id: id.into(),
            name: format!("{id} microphone"),
            kind,
            is_default,
        };
        let headset = || microphone("Headset", Kind::Bluetooth, true);
        let inside = |is_default| microphone("Inside", Kind::BuiltIn, is_default);
        let told = |all, wanted| {
            let page = about(
                SpeechModel::Ready,
                None,
                None,
                all,
                wanted,
                Permission::Allowed,
                true,
            );
            page.about_microphone
        };
        let another = AboutMicrophone::InsteadOfHeadset("Inside microphone".into());
        assert_eq!(told(vec![headset(), inside(false)], None), Some(another));
        assert_eq!(told(vec![headset(), inside(false)], Some("Headset")), None);
        assert_eq!(
            told(vec![headset()], None),
            Some(AboutMicrophone::OnlyHeadset)
        );
        assert_eq!(told(vec![inside(true)], None), None);
        assert_eq!(told(vec![], None), None);
    }

    #[test]
    fn it_is_known_what_a_model_understands_before_it_is_loaded() {
        let page = |language| page(language, "en-US", Permission::Allowed).understands;
        for (code, language, others, commands) in [
            ("en-US", "English", 0, Commands::All),
            ("en-GB", "English", 0, Commands::All),
            ("hi-IN", "Hindi", 27, Commands::Few),
            ("fr-CA", "French", 27, Commands::Nothing),
        ] {
            let known = Understands {
                language: language.into(),
                others,
                commands,
            };
            assert_eq!(page(code), Some(known));
        }
        assert_eq!(page("ta-IN"), None);
    }

    /// What the page says about commands without an AI.
    #[test]
    fn open_close_and_stop_work_in_hindi() {
        let app = App {
            name: "Calculator".into(),
            path: "Calculator".into(),
        };
        let means = |words: &str| understand(words, std::slice::from_ref(&app));
        assert_eq!(means("Calculator खोलो"), Meaning::Open(app.clone()));
        assert!(matches!(means("Calculator बंद करो"), Meaning::Do(_)));
        assert!(Wish::spoken("रुको", None).short().is_some());
        assert_eq!(means("नीचे स्क्रॉल करो"), Meaning::Unknown);
        assert_eq!(means("Öffne Calculator"), Meaning::Unknown);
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
