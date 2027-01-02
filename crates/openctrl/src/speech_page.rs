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
            None => SpeechModel::NoLanguage,
            Some(language) => self.models.state(language),
        };
        let larger = language.and_then(|language| self.models.larger(language));
        let system = system::of_system();
        let now = about(
            (model, larger),
            language,
            system.as_deref(),
            microphone::list().unwrap_or_default(),
            set.microphone.as_deref(),
            microphone::permission(),
            permissions::granted(permissions::Permission::WatchInput),
        );
        SpeechNow {
            service: speech_service::about(set, &Store),
            can_wake: self.models.ready_for_the_name().is_some(),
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

    pub fn load_larger(&self, set: &Speech) {
        if let Some(language) = language(set) {
            let ears = self.ears.clone();
            self.models.load_larger(language, move || ears.look());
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

/// Of everything that the page offers.
fn license(language: &Language, larger: Option<&SpeechModel>) -> String {
    let larger = larger.and_then(|_| Model::larger_for(language));
    let models = [Model::best_for(language)].into_iter().chain(larger);
    let lines = models.map(|model| format!("{}. {}.", model.name, model.license));
    lines.collect::<Vec<_>>().join(" ")
}

fn understands(language: &Language) -> Understands {
    let name = without_region(language.name, " (");
    let all = Model::best_for(language).languages();
    let mut others: Vec<&str> = all.map(|one| without_region(one.name, " (")).collect();
    others.sort_unstable();
    others.dedup();
    others.retain(|other| *other != name);
    Understands {
        language: name.into(),
        others: others.into_iter().map(String::from).collect(),
        commands: match without_region(language.code, "-") {
            "en" => Commands::All,
            // In the others, one of the three is missing among the words that openctrl knows, or the usual way to say it. The word
            // for "open" in Tamil was understood wrong each time that it was tried.
            "hi" | "mr" | "bn" | "gu" | "pa" => Commands::Few,
            _ => Commands::Nothing,
        },
    }
}

/// `state` is the one of the model for the language, and the one of a larger model that could be loaded instead.
fn about(
    state: (SpeechModel, Option<SpeechModel>),
    language: Option<&Language>,
    system: Option<&str>,
    microphones: Vec<Microphone>,
    wanted: Option<&str>,
    microphone: Permission,
    keys_allowed: bool,
) -> SpeechNow {
    let license = language.map(|language| license(language, state.1.as_ref()));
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
        model: state.0,
        larger: state.1,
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
        can_wake: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openctrl_core::{App, Meaning, Wish, understand};
    use openctrl_desktop::microphone::Kind;

    fn page(language: &str, system: &str, microphone: Permission) -> SpeechNow {
        let cable = Microphone {
            id: "7".into(),
            name: "Desk".into(),
            kind: Kind::Cable,
            is_default: true,
        };
        about(
            (SpeechModel::Ready, None),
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
        let of = |id| {
            let model = Model::from_id(id).unwrap();
            format!("{}. {}.", model.name, model.license)
        };
        assert_eq!(page("en-US"), of("small-en-es-it-pt"));
        assert_eq!(page("pl-PL"), of("languages-1"));
        assert_eq!(page("sa-IN"), "", "nothing would be loaded");
    }

    /// Nobody should load half a gigabyte before they can read whose it is.
    #[test]
    fn the_license_of_a_larger_model_is_there_as_soon_as_that_is_offered() {
        let hindi = Language::read("hi-IN").unwrap();
        let missing = SpeechModel::Missing { size: 9, here: 0 };
        let offered = license(hindi, Some(&missing));
        let [small, large] =
            ["small-hi-mr-ur", "languages-1"].map(|id| Model::from_id(id).unwrap());
        assert!(offered.contains(small.license) && offered.contains(large.license));
        assert!(!license(hindi, None).contains(large.license));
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
                (SpeechModel::Ready, None),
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
        let with_english = ["Spanish", "Italian", "Portuguese"];
        for (code, language, others, commands) in [
            ("en-US", "English", &with_english[..], Commands::All),
            ("en-IN", "English", &with_english, Commands::All),
            ("hi-IN", "Hindi", &["Marathi", "Urdu"], Commands::Few),
            ("ur-IN", "Urdu", &["Hindi", "Marathi"], Commands::Nothing),
            ("bn-IN", "Bengali", &[], Commands::Few),
            ("fr-CA", "French", &["German"], Commands::Nothing),
        ] {
            let known = page(code).unwrap();
            assert_eq!((&*known.language, known.commands), (language, commands));
            let mut names = known.others;
            names.sort();
            let mut others = others.to_vec();
            others.sort_unstable();
            assert_eq!(names, others, "{code}");
        }
        assert_eq!(page("pl-PL").unwrap().others.len(), 27);
        assert_eq!(page("sa-IN"), None);
    }

    /// What the page says about commands without an AI.
    #[test]
    fn open_close_and_stop_work_in_some_languages_of_india() {
        let app = App {
            name: "Calculator".into(),
            path: "Calculator".into(),
        };
        let means = |words: &str| understand(words, std::slice::from_ref(&app));
        assert_eq!(means("Calculator खोलो"), Meaning::Open(app.clone()));
        assert!(matches!(means("Calculator बंद करो"), Meaning::Do(_)));
        assert!(Wish::spoken("रुको", None).short().is_some());
        assert!(matches!(means("नीचे स्क्रॉल करो"), Meaning::Do(_)));
        assert_eq!(means("नीचे क्या लिखा है"), Meaning::Unknown);
        for (code, open, close, stop) in [
            ("mr-IN", "उघडा", "बंद करा", "थांबा"),
            ("bn-IN", "খোলো", "বন্ধ করো", "থামো"),
            ("gu-IN", "ખોલો", "બંધ કરો", "રોકો"),
            ("pa-IN", "ਖੋਲ੍ਹੋ", "ਬੰਦ ਕਰੋ", "ਰੁਕੋ"),
        ] {
            let page = page(code, "en-US", Permission::Allowed);
            assert_eq!(page.understands.unwrap().commands, Commands::Few, "{code}");
            // With a full stop, as the models write it.
            let open = means(&format!("Calculator {open}."));
            assert_eq!(open, Meaning::Open(app.clone()), "{code}");
            let close = means(&format!("Calculator {close}."));
            assert!(matches!(close, Meaning::Do(_)), "{code}");
            assert!(
                Wish::spoken(&format!("{stop}."), None).short().is_some(),
                "{code}"
            );
        }
        assert_eq!(means("Öffne Calculator"), Meaning::Unknown);
    }

    #[test]
    fn the_language_of_the_system_is_offered_only_if_it_is_understood() {
        let page = |system| page("en-US", system, Permission::Allowed);
        assert_eq!(page("hi-IN").system_language.as_deref(), Some("Hindi"));
        assert_eq!(page("sa-IN").system_language, None);
        let languages = page("sa-IN").languages;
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
