//! Speaking to openctrl: what understands it, the keys, the microphone and the language.

use super::*;
use crate::home::{AboutMicrophone, Choice, Commands, SpeechModel, SpeechNow, Understands};
use openctrl_core::hold::HoldKey;
use openctrl_core::settings::{Speech, SpeechBy};

pub struct SpeechPage {
    /// Nothing until the system has answered.
    now: Option<SpeechNow>,
    by: Entity<Pick>,
    /// The key for the service.
    secret: Entity<TextInput>,
    asks_service: bool,
    /// Why the service cannot be used with that key.
    wrong: Option<SharedString>,
    key: Entity<Pick>,
    pub microphone: Entity<Pick>,
    language: Entity<Pick>,
    _asking: Task<()>,
    _connecting: Task<()>,
    _subscriptions: [Subscription; 5],
}

const BY: [(&str, SpeechBy); 2] = [
    ("This computer", SpeechBy::ThisComputer),
    ("Sarvam, for Indian languages", SpeechBy::Sarvam),
];

/// What a menu offers, and what each entry sets.
type Options<T> = Vec<(SharedString, T)>;

impl SpeechPage {
    pub fn new(theme: &Theme, window: &mut Window, cx: &mut Context<SettingsWindow>) -> SpeechPage {
        let names = BY.map(|(name, _)| name.into()).into();
        let by = Pick::new("What understands speech", names, None, theme, cx);
        let secret = cx.new(|cx| TextInput::new("API key", theme, cx).in_window().secret());
        let key = Pick::new("Speak into any text field", vec![], None, theme, cx);
        let microphone = Pick::new("Microphone", vec![], None, theme, cx);
        let language = Pick::new("Language", vec![], None, theme, cx);
        let subscriptions = [
            cx.subscribe(&by, |this, _, picked: &Picked, cx| {
                if let Some((_, by)) = BY.get(picked.0) {
                    this.change(cx, |settings| settings.speech.by = *by);
                    this.show_speech(cx);
                    this.look_at_speech(cx);
                }
            }),
            cx.subscribe_in(&secret, window, |this, _, event, window, cx| {
                if let TextEvent::Submitted(key) = event {
                    this.connect_speech(key.clone(), window, cx);
                }
            }),
            cx.subscribe(&key, |this, _, picked: &Picked, cx| {
                let set = this.speech.now.as_ref().map(keys);
                if let Some(key) = set.and_then(|set| entry(set, picked)) {
                    this.change(cx, |settings| {
                        settings.speech.only_bar = key.is_none();
                        settings.speech.key = key.or(settings.speech.key);
                    });
                }
            }),
            cx.subscribe(&microphone, |this, _, picked: &Picked, cx| {
                let speech = &this.preferences.read(cx).settings().speech;
                let set = this.speech.now.as_ref().map(|now| microphones(now, speech));
                if let Some(id) = set.and_then(|set| entry(set, picked)) {
                    this.change(cx, |settings| settings.speech.microphone = id);
                }
            }),
            cx.subscribe(&language, |this, _, picked: &Picked, cx| {
                let by = this.preferences.read(cx).settings().speech.by;
                let set = this.speech.now.as_ref().map(|now| languages(now, by));
                if let Some(id) = set.and_then(|set| entry(set, picked)) {
                    this.change(cx, |settings| match by {
                        SpeechBy::ThisComputer => settings.speech.language = id,
                        SpeechBy::Sarvam => settings.speech.service_language = id,
                    });
                }
            }),
        ];
        SpeechPage {
            now: None,
            by,
            secret,
            asks_service: false,
            wrong: None,
            key,
            microphone,
            language,
            _asking: Task::ready(()),
            _connecting: Task::ready(()),
            _subscriptions: subscriptions,
        }
    }

    /// Whether a key was typed that is not kept yet.
    pub fn has_words(&self, cx: &App) -> bool {
        self.asks_service || !self.secret.read(cx).text().is_empty()
    }

    pub fn set_theme(&self, theme: &Theme, cx: &mut Context<SettingsWindow>) {
        for pick in [&self.by, &self.key, &self.microphone, &self.language] {
            pick.update(cx, |pick, cx| pick.set_theme(theme, cx));
        }
        self.secret
            .update(cx, |secret, cx| secret.set_theme(theme, cx));
    }
}

fn entry<T>(mut options: Options<T>, picked: &Picked) -> Option<T> {
    (picked.0 < options.len()).then(|| options.swap_remove(picked.0).1)
}

/// Nothing stands for no key at all.
fn keys(now: &SpeechNow) -> Options<Option<HoldKey>> {
    let keys = now.keys.iter();
    let named = keys.map(|key| (shortcut::hold_name(*key).into(), Some(*key)));
    named.chain([("Off".into(), None)]).collect()
}

fn choices(all: &[Choice]) -> impl Iterator<Item = (SharedString, Option<String>)> {
    all.iter()
        .map(|one| (one.name.clone().into(), Some(one.id.clone())))
}

fn microphones(now: &SpeechNow, set: &Speech) -> Options<Option<String>> {
    // It is used again as soon as it is there.
    let gone = set.microphone.clone().filter(|id| {
        let mut all = now.microphones.iter();
        !all.any(|one| one.id == *id)
    });
    [("Like the system".into(), None)]
        .into_iter()
        .chain(choices(&now.microphones))
        .chain(gone.map(|id| ("The one you chose (not connected)".into(), Some(id))))
        .collect()
}

/// Nobody should find out from the bill, or after a long download.
fn about_language(by: SpeechBy, set: &Speech, here: Option<&Understands>) -> &'static str {
    match (by, &set.service_language) {
        (SpeechBy::ThisComputer, _) => match here.map(|it| it.commands) {
            None | Some(Commands::All) => {
                "For Indian languages mixed with English choose Sarvam above."
            }
            Some(Commands::Few) => {
                "Open, close, stop and everyday commands such as louder or scroll down work without AI, the others in English \
                 only. For Indian languages mixed with English choose Sarvam above."
            }
            Some(Commands::Nothing) => "Short commands without AI work in English only.",
        },
        (SpeechBy::Sarvam, None) => {
            "openctrl notices it, also when you mix it with English. What you say is sent twice, once for your own words and \
             once for what they mean in English. That costs double. If you speak only English, it soon stops doing that."
        }
        (SpeechBy::Sarvam, Some(language)) if language == "en-IN" => {
            "Other languages may come out wrong."
        }
        (SpeechBy::Sarvam, Some(_)) => {
            "Mixing it with English works, too. Other languages may come out wrong. Commands are sent twice, once for your own \
             words and once for what they mean in English. That costs double."
        }
    }
}

/// Or nobody would know why they are hard to understand, or why their music sounds worse.
fn about_microphone(now: &SpeechNow) -> String {
    match &now.about_microphone {
        None => String::new(),
        Some(AboutMicrophone::InsteadOfHeadset(name)) => format!(
            "Uses “{name}”, so that the music in your headset stays good. To speak into the headset, choose it here."
        ),
        Some(AboutMicrophone::OnlyHeadset) => {
            "Your music sounds worse while openctrl listens.".into()
        }
    }
}

fn languages(now: &SpeechNow, by: SpeechBy) -> Options<Option<String>> {
    if by == SpeechBy::Sarvam {
        let any = ("Whatever you speak".into(), None);
        return [any]
            .into_iter()
            .chain(choices(&now.service.languages))
            .collect();
    }
    let system = now.system_language.as_ref();
    let system = system.map(|name| (format!("Like the system: {name}").into(), None));
    system.into_iter().chain(choices(&now.languages)).collect()
}

fn offer<T: PartialEq>(
    pick: &Entity<Pick>,
    options: Options<T>,
    set: &T,
    cx: &mut Context<SettingsWindow>,
) {
    let chosen = options.iter().position(|(_, value)| value == set);
    let names = options.into_iter().map(|(name, _)| name).collect();
    pick.update(cx, |pick, cx| pick.set_options(names, chosen, cx));
}

/// As people know it from other downloads.
fn megabytes(bytes: u64) -> u64 {
    (bytes + 500_000) / 1_000_000
}

/// More of them are counted and not named.
const NAMED: usize = 5;

/// Goes on after "464 MB to load once".
fn what_is_loaded(it: &Understands) -> String {
    let language = &it.language;
    match it.others.split_last() {
        None => format!(
            ", for {language} only. If you want to speak another language, choose it first."
        ),
        Some((last, others)) if others.len() < NAMED => {
            let others: String = others.iter().map(|name| format!(", {name}")).collect();
            format!(", for {language}{others} and {last}.")
        }
        Some(_) => {
            let english = it.others.iter().any(|name| name == "English");
            let too = if english { ", English too" } else { "" };
            let count = it.others.len();
            format!(", for {language} and {count} other languages{too}.")
        }
    }
}

/// The one for the language, or the larger one beside it.
#[derive(Clone, Copy, PartialEq)]
enum Which {
    Usual,
    Larger,
}

impl SettingsWindow {
    /// Asks the system in the background. Whatever was asked before does not count any more.
    pub(super) fn look_at_speech(&mut self, cx: &mut Context<Self>) {
        let find = self.preferences.read(cx).home().speech();
        self.speech._asking = cx.spawn(async move |this, cx| {
            let now = cx.background_spawn(async move { find() }).await;
            let _ = this.update(cx, |this, cx| this.know_speech(now, cx));
        });
    }

    /// Menus stay as they are if nothing is new, because one of them may be open.
    pub(super) fn know_speech(&mut self, now: SpeechNow, cx: &mut Context<Self>) {
        if self.speech.now.as_ref() != Some(&now) {
            self.speech.now = Some(now);
            self.show_speech(cx);
            cx.notify();
        }
    }

    /// Something was set, or is known now.
    pub(super) fn show_speech(&self, cx: &mut Context<Self>) {
        let Some(now) = &self.speech.now else { return };
        let set = self.preferences.read(cx).settings().speech.clone();
        let key = set.key.or(now.keys.first().copied());
        let key = key.filter(|_| !set.only_bar);
        offer(&self.speech.key, keys(now), &key, cx);
        let all = microphones(now, &set);
        offer(&self.speech.microphone, all, &set.microphone, cx);
        let language = match set.by {
            SpeechBy::ThisComputer => &set.language,
            SpeechBy::Sarvam => &set.service_language,
        };
        offer(&self.speech.language, languages(now, set.by), language, cx);
        offer(
            &self.speech.by,
            BY.map(|(name, by)| (name.into(), by)).into(),
            &set.by,
            cx,
        );
    }

    /// The key is kept only if the service takes it.
    fn connect_speech(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        if key.trim().is_empty() || self.speech.asks_service {
            return;
        }
        let ask = self.preferences.read(cx).home().connect_speech(key);
        self.speech.asks_service = true;
        self.speech.wrong = None;
        self.speech._connecting = cx.spawn_in(window, async move |this, cx| {
            let answer = cx.background_spawn(async move { ask() }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.speech.asks_service = false;
                if let Err(why) = answer {
                    this.speech.wrong = Some(why.into());
                    window.focus(&this.speech.secret.read(cx).focus().clone(), cx);
                }
                this.look_at_speech(cx);
                cx.notify();
            });
        });
        cx.notify();
    }

    fn forget_speech_key(&mut self, cx: &mut Context<Self>) {
        let forgotten = self.preferences.read(cx).home().forget_speech_key();
        self.speech.wrong = forgotten.err().map(Into::into);
        self.look_at_speech(cx);
        cx.notify();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "to be split, see docs/plans/code-quality.md"
    )]
    pub(super) fn speech(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let Some(now) = &self.speech.now else {
            return div(); // for a moment
        };
        let by = self.preferences.read(cx).settings().speech.by;
        let about = match by {
            SpeechBy::ThisComputer => {
                "It is private, costs nothing and works without the internet."
            }
            SpeechBy::Sarvam => {
                "For Indian languages and English, also mixed. It charges you for each minute."
            }
        };
        let mut first = vec![row(
            "What understands speech",
            about,
            theme,
            self.speech.by.clone(),
        )];
        // Before the download, because it depends on the language.
        let set = &self.preferences.read(cx).settings().speech;
        let text = about_language(by, set, now.understands.as_ref());
        let language = row("Language", text, theme, self.speech.language.clone());
        first.push(language.debug_selector(|| text.into()));
        match by {
            SpeechBy::ThisComputer => {
                first.push(self.speech_model(Which::Usual, &now.model, now, cx));
                let larger = now.larger.as_ref();
                first.extend(larger.map(|it| self.speech_model(Which::Larger, it, now, cx)));
            }
            SpeechBy::Sarvam => first.push(self.speech_key(now, cx)),
        }
        if !now.microphone_allowed {
            let allow = self.button("Allow", "Allow the microphone", cx, |this, _, cx| {
                this.preferences.read(cx).home().ask_for_microphone();
                this.look_at_speech(cx);
            });
            let text = "The system lets openctrl hear you only after you allow it.";
            first.push(row("Use the microphone", text, theme, allow));
        }
        if !now.keys_allowed {
            let name = "Allow noticing the key";
            let allow = self.button("Allow", name, cx, |this, _, cx| {
                this.preferences.read(cx).home().ask_for_keys();
                this.look_at_speech(cx);
            });
            let text = "Without this, openctrl can’t tell that you hold the key.";
            first.push(row("Notice the key", text, theme, allow));
        }
        let settings = self.preferences.read(cx).settings();
        let (shortcut, at_once) = (settings.shortcut, settings.speech.start_at_once);
        let change = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.speech.start_at_once = !at_once);
        });
        let hands_free = settings.speech.hands_free;
        let change_hands_free = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.speech.hands_free = !hands_free);
        });
        let is_ready = match by {
            SpeechBy::ThisComputer => {
                matches!(
                    now.model,
                    SpeechModel::Ready | SpeechModel::BuiltIn { .. } | SpeechModel::NotDeleted(_)
                )
            }
            SpeechBy::Sarvam => now.service.has_key,
        };
        let listens = is_ready.then(|| {
            const NAME: &str = "Listen while the bar is open";
            row(
                NAME,
                "Just talk, and a pause starts what you said. It stops when you close the bar, type, or say nothing for a \
                 minute.",
                theme,
                switch(NAME, hands_free, theme, change_hands_free),
            )
        });
        let wakes = settings.speech.wakes;
        let change_wakes = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.speech.wakes = !wakes);
        });
        let waits_for_name = (is_ready && now.can_wake).then(|| {
            const NAME: &str = "Listen for its name";
            row(
                NAME,
                "Say “Hey openctrl”, and the bar opens. The microphone stays on for that. What is said without the name is \
                 forgotten at once, and never leaves this computer.",
                theme,
                switch(NAME, wakes, theme, change_wakes),
            )
        });
        let about_microphone = about_microphone(now);
        let mut list: Vec<_> = listens.into_iter().chain(waits_for_name).collect();
        list.extend([
            row(
                "Give a command",
                "Hold the keys, speak and let go.",
                theme,
                key_cap(shortcut::short_name(shortcut).into(), false, theme),
            ),
            row(
                "Start when you let go",
                "Otherwise your words wait in the bar for Return.",
                theme,
                switch("Start when you let go", at_once, theme, change),
            ),
            row(
                "Speak into any text field",
                "Hold the key. This only types what you say.",
                theme,
                self.speech.key.clone(),
            ),
            row(
                "Microphone",
                about_microphone.clone(),
                theme,
                self.speech.microphone.clone(),
            )
            .debug_selector(|| about_microphone),
            row(
                "Sites you say often",
                match settings.speech.sites.len() {
                    0 => "Add those that are heard wrong.".to_string(),
                    1 => settings.speech.sites[0].clone(),
                    count => format!("You added {count}."),
                },
                theme,
                self.leads_to(
                    "Change",
                    "Change the sites you say often",
                    View::UsualSites,
                    cx,
                ),
            ),
        ]);
        let loads = by == SpeechBy::ThisComputer
            && !matches!(now.model, SpeechModel::Never | SpeechModel::NoLanguage);
        let license = loads.then(|| small(now.license.clone(), theme));
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(where_it_goes(by, wakes && now.can_wake, theme))
            // To be seen before anything is loaded.
            .child(rows(first, theme).children(license))
            .child(rows(list, theme))
    }

    fn speech_key(&self, now: &SpeechNow, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let wrong = self.speech.wrong.clone().map(|wrong| {
            small(wrong, theme)
                .debug_selector(|| "wrong speech key".into())
                .text_color(theme.danger)
        });
        if now.service.has_key && !self.speech.asks_service {
            let store = if cfg!(target_os = "macos") {
                "It is kept in the key store of your Mac, and nowhere else."
            } else {
                "It is kept in the key store of Windows, and nowhere else."
            };
            let remove = self.button("Remove", "Remove the speech key", cx, |this, _, cx| {
                this.forget_speech_key(cx);
            });
            return with(row("API key", store, theme, remove), wrong);
        }
        let text = match self.speech.asks_service {
            true => "Asking Sarvam.",
            false => "You get one on the website of Sarvam.",
        };
        let connect = self.button("Connect", "Connect to Sarvam", cx, |this, window, cx| {
            let key = this.speech.secret.update(cx, |secret, cx| {
                let key = secret.text().to_string();
                secret.clear(cx);
                key
            });
            this.connect_speech(key, window, cx);
        });
        let below = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(field(self.speech.secret.clone(), theme).debug_selector(|| "speech key".into()))
            .children(wrong);
        with(row("API key", text, theme, connect.main()), Some(below))
    }

    fn speech_model(
        &self,
        which: Which,
        model: &SpeechModel,
        now: &SpeechNow,
        cx: &mut Context<Self>,
    ) -> Div {
        let load = |label, cx: &mut Context<Self>| {
            let name = match which {
                Which::Usual => label,
                Which::Larger => "Load the larger model",
            };
            self.button(label, name, cx, move |this, _, cx| {
                let home = this.preferences.read(cx).home();
                match which {
                    Which::Usual => home.load_speech(),
                    Which::Larger => home.load_larger_speech(),
                }
                this.look_at_speech(cx);
            })
        };
        let stop = |cx: &mut Context<Self>| {
            self.button("Stop", "Stop loading", cx, |this, _, cx| {
                this.preferences.read(cx).home().stop_loading_speech();
                this.look_at_speech(cx);
            })
        };
        let delete = |cx: &mut Context<Self>| {
            self.button("Delete", "Delete what was loaded", cx, |this, _, cx| {
                this.preferences.read(cx).home().delete_speech();
                this.look_at_speech(cx);
            })
        };
        let (text, button) = match model {
            SpeechModel::Never => ("This build of openctrl was made without it.".into(), None),
            SpeechModel::NoLanguage => (
                "openctrl does not know the language of your system. Choose another one above."
                    .into(),
                None,
            ),
            SpeechModel::Missing { size, here: 0 } => {
                let what = match which {
                    Which::Usual => now.understands.as_ref().map(what_is_loaded),
                    Which::Larger => Some(". Try it if openctrl often misunderstands you.".into()),
                };
                let text = format!(
                    "{} MB to load once{}",
                    megabytes(*size),
                    what.unwrap_or(".".into())
                );
                (text, Some(load("Download", cx)))
            }
            SpeechModel::Missing { size, here } => {
                let (here, size) = (megabytes(*here), megabytes(*size));
                let text = format!("{here} of {size} MB are here.");
                (text, Some(load("Go on", cx)))
            }
            SpeechModel::Loading(percent) => (format!("{percent} % is here."), Some(stop(cx))),
            SpeechModel::Unpacking => ("Almost ready.".into(), Some(stop(cx))),
            SpeechModel::Ready if !now.keys_allowed => (
                "It is loaded. Allow what is missing below.".into(),
                Some(delete(cx)),
            ),
            SpeechModel::Ready => ("Ready, also without the internet.".into(), Some(delete(cx))),
            SpeechModel::BuiltIn { more } => {
                let text = match (now.keys_allowed, more) {
                    (false, _) => "It came with openctrl. Allow what is missing below.",
                    (true, false) => "Ready, also without the internet. It came with openctrl.",
                    (true, true) => {
                        "Ready, also without the internet. What you loaded besides is here, too."
                    }
                };
                (text.into(), more.then(|| delete(cx)))
            }
            SpeechModel::NotDeleted(why) => (why.clone(), Some(delete(cx))),
            SpeechModel::Failed(why) => (why.clone(), Some(load("Try again", cx))),
        };
        // Whoever has something that works does not have to press the other one.
        let loads = matches!(model, SpeechModel::Missing { .. } | SpeechModel::Failed(_));
        let button = button.map(|button| match which {
            Which::Usual if loads => button.main(),
            _ => button,
        });
        let name = match which {
            Which::Usual => "On this computer",
            Which::Larger => "A larger model",
        };
        let shown = text.clone();
        row(name, text, &self.theme, div().children(button)).debug_selector(|| shown)
    }
}

/// When openctrl listens, and where the words and their sound go. `waits_for_name` is whether it listens for its name all the time.
fn where_it_goes(by: SpeechBy, waits_for_name: bool, theme: &Theme) -> Div {
    // While a recording runs, "stop recording" is heard also with the bar closed, and always on this computer.
    const WHEN: &str =
        "only while you hold the key, the bar shows that it listens, or a recording runs";
    const ALWAYS: &str = "for its name all the time, and for the rest while you hold the key, the bar shows that it \
                          listens, or a recording runs";
    const SENT: &str = "only while you hold the key or the bar shows that it listens";
    // What waits for the name is always the small model here.
    const NAME_STAYS: &str =
        " Its name is recognized on this computer. Only the sentence with the name goes there.";
    let icon = |icon: Icon| icon.draw(icon::SIZE, theme.text).into_any_element();
    match by {
        SpeechBy::ThisComputer => {
            let when = if waits_for_name { ALWAYS } else { WHEN };
            notice(
                icon(Icon::Lock),
                "Your voice never leaves this computer",
                format!(
                    "openctrl turns it into text right here, and listens {when}. What openctrl cannot do by itself goes to your \
                     AI as text, while you still speak."
                ),
                theme,
            )
            .debug_selector(|| when.into())
        }
        SpeechBy::Sarvam => {
            let (name_stays, seen) = match waits_for_name {
                true => (NAME_STAYS, "goes to the service, but not the name"),
                false => ("", "goes to the service"),
            };
            notice(
                icon(Icon::Warning),
                "What you say goes to Sarvam",
                format!(
                    "openctrl sends your voice there {SENT}, and the sound of a clip if you ask what is said in it. It cannot \
                     hide anything in a voice, as it does in text. By default Sarvam keeps it for 30 days and trains its AI \
                     with it. You can turn that off in your account there.{name_stays}"
                ),
                theme,
            )
            .debug_selector(|| seen.into())
        }
    }
}
