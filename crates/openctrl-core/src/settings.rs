//! What a person can set, and how it is kept in a file.

use crate::ai::Thought;
use crate::decisions::{Deciding, DecisionsFrom};
use crate::hold::HoldKey;
use crate::preset::{Preset, Presets};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Settings {
    pub first_start_done: bool,
    /// The first start has asked for an AI, and goes on after that. The answer can be that the person wants none yet.
    pub ai_asked: bool,
    pub shortcut: Keys,
    /// The bar stays when the work is done.
    pub keep_visible: bool,
    pub appearance: Appearance,
    pub ai: Option<AiChoice>,
    /// The ones before it, the last one first. Going back to one needs no choosing.
    pub ais_before: Vec<AiChoice>,
    /// How long the AI thinks for each request. Nothing means that openctrl decides.
    pub thinks: Option<Thought>,
    /// Who decides what comes next: the AI alone, or a decision model together with it.
    pub decides: Deciding,
    /// Where the decision model is asked. Nothing means the first one that there is a key for.
    pub decisions_from: Option<DecisionsFrom>,
    /// In cents. openctrl asks before a day costs more. Nothing means no limit.
    pub daily_limit: Option<u32>,
    /// Before openctrl sends, deletes or buys something, and where it is not certain. Otherwise the person's words are the yes to
    /// all that they asked for, and what they did not ask for is left out.
    pub asks: bool,
    /// Whoever sees the shared screen does not see openctrl. Only Windows can do that.
    pub hides_from_others: bool,
    /// Coding agents on this computer may work through openctrl.
    pub agents: bool,
    /// Apps by id, and websites by host, that openctrl stays out of, besides those that it always does.
    pub hidden: Vec<String>,
    /// Encrypted mail and messaging apps by id that openctrl may use.
    pub messengers: Vec<String>,
    /// Do again without the AI what worked before for the same words.
    pub learn: bool,
    pub check_for_updates: bool,
    pub speech: Speech,
    /// Ways of taking pictures and videos that have a name.
    pub presets: Presets,
    /// What a newer version wrote. It is still there after going back to this one and forward again.
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// What turns speech into text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeechBy {
    /// Nothing leaves it.
    #[default]
    ThisComputer,
    /// A service for Indian languages, with the person's own key. It gets the voice.
    Sarvam,
}

/// How a person speaks to openctrl.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Speech {
    pub by: SpeechBy,
    /// Held to speak into the field with the caret. Nothing means the first of those that the system offers.
    pub key: Option<HoldKey>,
    /// Only the bar listens, no field.
    pub only_bar: bool,
    /// A command that was spoken to the bar starts when the keys go up. Otherwise it waits for Return.
    pub start_at_once: bool,
    /// The bar listens from the moment when it opens, without a key being held. Only once something understands speech.
    pub hands_free: bool,
    /// Listens for its name while the bar is closed, on this computer only. The microphone is on all the time then.
    pub wakes: bool,
    /// By id. Nothing means the one that the system uses.
    pub microphone: Option<String>,
    /// As a code such as "hi-IN". Nothing means the language of the system.
    pub language: Option<String>,
    /// The same for the service. Nothing means that it notices the language by itself.
    pub service_language: Option<String>,
    /// By host. A name that sounds almost like one of these is meant for it.
    pub sites: Vec<String>,
}

impl Default for Speech {
    fn default() -> Speech {
        Speech {
            by: SpeechBy::ThisComputer,
            key: None,
            only_bar: false,
            start_at_once: true,
            hands_free: true,
            wakes: false,
            microphone: None,
            language: None,
            service_language: None,
            sites: Vec::new(),
        }
    }
}

/// Which keys open the bar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Keys {
    #[default]
    AltSpace,
    ControlAltSpace,
    ShiftAltSpace,
    /// With Command on a Mac, with Control elsewhere.
    MainShiftSpace,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Appearance {
    #[default]
    LikeSystem,
    Light,
    Dark,
}

/// Never holds the key. That is in the key store of the system.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiChoice {
    pub provider: String,
    /// Only for a service that openctrl does not know by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<String>,
    pub model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            first_start_done: false,
            ai_asked: false,
            shortcut: Keys::default(),
            keep_visible: false,
            appearance: Appearance::default(),
            ai: None,
            ais_before: Vec::new(),
            thinks: None,
            decides: Deciding::default(),
            decisions_from: None,
            daily_limit: Some(500),
            asks: false,
            hides_from_others: true,
            agents: false,
            hidden: Vec::new(),
            messengers: Vec::new(),
            learn: true,
            check_for_updates: true,
            speech: Speech::default(),
            presets: Presets::default(),
            unknown: Map::new(),
        }
    }
}

impl Settings {
    /// Also returns the names of what could not be read. Those have their first value again, the others stay.
    pub fn read(text: &str) -> (Settings, Vec<String>) {
        let Ok(Value::Object(entries)) = serde_json::from_str(text) else {
            return (Settings::default(), vec!["everything".into()]);
        };
        let mut file = File {
            entries,
            lost: Vec::new(),
        };
        let first = Settings::default();
        let settings = Settings {
            first_start_done: file.take("first_start_done", first.first_start_done),
            ai_asked: file.take("ai_asked", first.ai_asked),
            shortcut: file.take("shortcut", first.shortcut),
            keep_visible: file.take("keep_visible", first.keep_visible),
            appearance: file.take("appearance", first.appearance),
            ai: file.take("ai", first.ai),
            ais_before: file.take("ais_before", first.ais_before),
            thinks: file.take("thinks", first.thinks),
            decides: file.take("decides", first.decides),
            decisions_from: file.take("decisions_from", first.decisions_from),
            daily_limit: file.take("daily_limit", first.daily_limit),
            asks: file.take("asks", first.asks),
            hides_from_others: file.take("hides_from_others", first.hides_from_others),
            agents: file.take("agents", first.agents),
            hidden: file.take_list("hidden"),
            messengers: file.take_list("messengers"),
            learn: file.take("learn", first.learn),
            check_for_updates: file.take("check_for_updates", first.check_for_updates),
            speech: file.take("speech", first.speech),
            presets: file.take_list::<Preset>("presets").into(),
            unknown: file.entries,
        };
        (settings, file.lost)
    }

    /// Uses this AI from now on, and keeps the one before for whoever wants to go back.
    pub fn think_with(&mut self, ai: AiChoice) {
        let before = self.ai.replace(ai.clone());
        let is_other = |it: &AiChoice| (&it.provider, &it.address) != (&ai.provider, &ai.address);
        let all = before.into_iter().chain(self.ais_before.drain(..));
        let mut kept = Vec::<AiChoice>::new();
        for one in all.filter(is_other) {
            let same = |it: &AiChoice| (&it.provider, &it.address) == (&one.provider, &one.address);
            if !kept.iter().any(same) {
                kept.push(one);
            }
        }
        kept.truncate(MOST_BEFORE);
        self.ais_before = kept;
    }

    pub fn write(&self) -> String {
        serde_json::to_string_pretty(self).expect("only text, numbers and lists")
    }
}

const MOST_BEFORE: usize = 8;

struct File {
    entries: Map<String, Value>,
    lost: Vec<String>,
}

impl File {
    fn take<T: DeserializeOwned>(&mut self, name: &str, first: T) -> T {
        match self.entries.remove(name).map(serde_json::from_value) {
            None => first,
            Some(Ok(value)) => value,
            Some(Err(_)) => {
                self.lost.push(name.into());
                first
            }
        }
    }

    /// Every entry counts for itself. Some of these lists say what openctrl must not touch.
    fn take_list<T: DeserializeOwned>(&mut self, name: &str) -> Vec<T> {
        let list: Vec<Value> = self.take(name, Vec::new());
        let count = list.len();
        let entries = list.into_iter().map(serde_json::from_value::<T>);
        let entries: Vec<T> = entries.filter_map(Result::ok).collect();
        if entries.len() < count {
            self.lost.push(name.into());
        }
        entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preset::{Way, What};

    #[test]
    fn the_ai_before_is_kept_with_its_model() {
        let ai = |provider: &str, model: &str| AiChoice {
            provider: provider.into(),
            address: None,
            model: model.into(),
        };
        let mut settings = Settings::default();
        settings.think_with(ai("One", "small"));
        assert_eq!(settings.ais_before, []);
        settings.think_with(ai("One", "large"));
        assert_eq!(settings.ais_before, [], "another model is no other AI");
        settings.think_with(ai("Two", "quick"));
        settings.think_with(ai("Three", "deep"));
        assert_eq!(
            settings.ais_before,
            [ai("Two", "quick"), ai("One", "large")]
        );
        settings.think_with(ai("One", "large"));
        assert_eq!(settings.ai, Some(ai("One", "large")));
        assert_eq!(
            settings.ais_before,
            [ai("Three", "deep"), ai("Two", "quick")]
        );
        for number in 0..20 {
            settings.think_with(ai(&number.to_string(), "any"));
        }
        assert_eq!(settings.ais_before.len(), MOST_BEFORE);
    }

    fn changed() -> Settings {
        Settings {
            first_start_done: true,
            ai_asked: true,
            shortcut: Keys::ControlAltSpace,
            appearance: Appearance::Dark,
            ai: Some(AiChoice {
                provider: "local".into(),
                address: Some("http://localhost:8080".into()),
                model: "small".into(),
            }),
            decides: Deciding::Together,
            decisions_from: Some(DecisionsFrom::OpenAiOverOpenRouter),
            daily_limit: None,
            asks: false,
            hides_from_others: false,
            hidden: vec!["com.example.diary".into(), "example.org".into()],
            learn: false,
            speech: Speech {
                key: Some(HoldKey::RightAlt),
                language: Some("hi-IN".into()),
                start_at_once: false,
                hands_free: false,
                wakes: true,
                ..Speech::default()
            },
            presets: vec![Preset {
                name: "report picture".into(),
                way: Way {
                    what: What::Window,
                    wait_seconds: 3,
                    ..Way::default()
                },
            }]
            .into(),
            ..Settings::default()
        }
    }

    /// A person who has to hold a key first cannot just talk.
    #[test]
    fn the_bar_listens_unless_the_person_turns_that_off() {
        assert!(Settings::default().speech.hands_free);
        let off = r#"{"speech": {"hands_free": false}}"#;
        assert!(!Settings::read(off).0.speech.hands_free);
    }

    #[test]
    fn everything_comes_back_as_it_was_written() {
        for settings in [Settings::default(), changed()] {
            assert_eq!(Settings::read(&settings.write()), (settings, vec![]));
        }
    }

    #[test]
    fn one_damaged_entry_does_not_take_the_others_with_it() {
        let text = changed().write().replace("\"control_alt_space\"", "7");
        let (settings, lost) = Settings::read(&text);
        assert_eq!(lost, ["shortcut"]);
        assert_eq!(settings.shortcut, Keys::AltSpace);
        assert_eq!(settings.hidden, changed().hidden);
        assert_eq!(settings.appearance, Appearance::Dark);
    }

    /// Nobody who updates finds openctrl working in another way, or a second service asked.
    #[test]
    fn after_an_update_the_ai_decides_alone() {
        let of_the_last_version = r#"{"first_start_done": true, "thinks": "more", "asks": true}"#;
        let (settings, lost) = Settings::read(of_the_last_version);
        assert_eq!(settings.decides, Deciding::AiOnly);
        assert_eq!(settings.decisions_from, None);
        assert!(settings.asks && lost.is_empty());
    }

    #[test]
    fn every_way_to_decide_has_its_word_in_the_file() {
        let words = |it: Value| it.as_str().unwrap().to_owned();
        let ways = Deciding::ALL.map(|it| words(serde_json::to_value(it).unwrap()));
        assert_eq!(
            ways,
            [
                "ai_only",
                "ai_only_as_before",
                "decisions_first",
                "together",
                "sort_first"
            ]
        );
        let sources = DecisionsFrom::ALL.map(|it| words(serde_json::to_value(it).unwrap()));
        assert_eq!(
            sources,
            [
                "gemini",
                "openai",
                "gemini_over_openrouter",
                "openai_over_openrouter",
                "jev_over_openrouter"
            ]
        );
    }

    /// Such as after going back from a version that knows one more.
    #[test]
    fn a_way_to_decide_that_nobody_knows_leaves_the_rest_as_it_is() {
        let text = r#"{"decides": "by_dice", "decisions_from": "somewhere", "thinks": "most", "learn": false}"#;
        let (settings, lost) = Settings::read(text);
        assert_eq!(lost, ["decides", "decisions_from"]);
        let wanted = Settings {
            thinks: Some(Thought::Most),
            learn: false,
            ..Settings::default()
        };
        assert_eq!(settings, wanted);
    }

    #[test]
    fn a_list_keeps_what_can_still_be_read() {
        let text = r#"{"hidden": ["com.example.diary", 5, "example.org"]}"#;
        let (settings, lost) = Settings::read(text);
        assert_eq!(settings.hidden, changed().hidden);
        assert_eq!(lost, ["hidden"]);
    }

    #[test]
    fn a_way_of_taking_pictures_that_is_too_new_does_not_take_the_others_with_it() {
        let text = r#"{"presets": [{"name": "lesson", "way": {"what": "dream"}}, {"name": "report picture"}]}"#;
        let (settings, lost) = Settings::read(text);
        assert_eq!(lost, ["presets"]);
        assert_eq!(settings.presets.all().len(), 1);
        assert_eq!(settings.presets.all()[0].way, Way::default());
    }

    /// With this very word, or whoever updates openctrl loses their voice notes.
    #[test]
    fn a_way_to_record_only_sound_stands_beside_the_others() {
        let text = r#"{"presets": [{"name": "voice note", "way": {"what": "only_sound", "my_voice": true}}, {"name": "lesson video", "way": {"what": "video_of_window"}}]}"#;
        let (settings, lost) = Settings::read(text);
        assert_eq!(lost, Vec::<String>::new());
        let whats: Vec<_> = settings
            .presets
            .all()
            .iter()
            .map(|it| it.way.what)
            .collect();
        assert_eq!(whats, [What::OnlySound, What::VideoOfWindow]);
        assert!(settings.presets.all()[0].way.my_voice);
        assert!(settings.write().contains("\"only_sound\""));
    }

    #[test]
    fn a_file_that_is_no_settings_file_is_said_to_be_lost() {
        for text in ["", "{", "[1]", "\u{0}\u{0}"] {
            let (settings, lost) = Settings::read(text);
            assert_eq!(settings, Settings::default());
            assert_eq!(lost, ["everything"], "{text:?}");
        }
    }

    #[test]
    fn what_is_missing_has_its_first_value_and_is_not_lost() {
        assert_eq!(Settings::read("{}"), (Settings::default(), vec![]));
    }

    #[test]
    fn going_back_to_an_older_version_keeps_what_the_newer_one_wrote() {
        let (settings, lost) = Settings::read(r#"{"voice": {"on": true}}"#);
        assert!(lost.is_empty());
        assert!(settings.write().contains(r#""voice""#));
    }

    /// The owner wants it so: whoever installs openctrl works without questions. What nobody asked for is still left out.
    #[test]
    fn nobody_is_asked_for_a_yes_at_first() {
        assert!(!Settings::default().asks);
        let on = r#"{"asks": true}"#;
        assert!(Settings::read(on).0.asks, "whoever wants them keeps them");
    }

    #[test]
    fn nothing_risky_is_on_at_first() {
        let first = Settings::default();
        assert!(!first.agents);
        assert!(!first.speech.wakes, "nobody expects an open microphone");
        assert!(first.messengers.is_empty());
        assert!(first.daily_limit.is_some());
    }
}
