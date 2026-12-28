//! Speaking to openctrl: what understands it, the keys, the microphone and the language.

use super::*;
use crate::home::{Choice, SpeechModel, SpeechNow};
use openctrl_core::hold::HoldKey;
use openctrl_core::settings::Speech;

pub struct SpeechPage {
    /// Nothing until the system has answered.
    now: Option<SpeechNow>,
    key: Entity<Pick>,
    pub microphone: Entity<Pick>,
    language: Entity<Pick>,
    _asking: Task<()>,
    _picked: [Subscription; 3],
}

/// What a menu offers, and what each entry sets.
type Options<T> = Vec<(SharedString, T)>;

impl SpeechPage {
    pub fn new(theme: &Theme, cx: &mut Context<SettingsWindow>) -> SpeechPage {
        let key = Pick::new("Speak into any text field", vec![], None, theme, cx);
        let microphone = Pick::new("Microphone", vec![], None, theme, cx);
        let language = Pick::new("Language", vec![], None, theme, cx);
        let picked = [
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
                let set = this.speech.now.as_ref().map(languages);
                if let Some(id) = set.and_then(|set| entry(set, picked)) {
                    this.change(cx, |settings| settings.speech.language = id);
                }
            }),
        ];
        SpeechPage {
            now: None,
            key,
            microphone,
            language,
            _asking: Task::ready(()),
            _picked: picked,
        }
    }

    pub fn set_theme(&self, theme: &Theme, cx: &mut Context<SettingsWindow>) {
        for pick in [&self.key, &self.microphone, &self.language] {
            pick.update(cx, |pick, cx| pick.set_theme(theme, cx));
        }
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

fn languages(now: &SpeechNow) -> Options<Option<String>> {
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
        offer(&self.speech.language, languages(now), &set.language, cx);
    }

    pub(super) fn speech(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let Some(now) = &self.speech.now else {
            return div(); // for a moment
        };
        let mut first = vec![self.speech_model(now, cx)];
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
        let is_ready = matches!(now.model, SpeechModel::Ready | SpeechModel::NotDeleted(_));
        let listens = is_ready.then(|| {
            const NAME: &str = "Listen while the bar is open";
            row(
                NAME,
                "Without a click on the microphone. A pause starts what you said. It stops when you close the bar, type, or \
                 say nothing for a minute.",
                theme,
                switch(NAME, hands_free, theme, change_hands_free),
            )
        });
        let mut list = vec![row(
            "Give a command",
            "Hold the keys, speak and let go.",
            theme,
            key_cap(shortcut::short_name(shortcut).into(), false, theme),
        )];
        list.extend(listens);
        list.extend([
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
            row("Microphone", "", theme, self.speech.microphone.clone()),
            row("Language", "", theme, self.speech.language.clone()),
        ]);
        let when = match hands_free {
            true => "while you hold the key, or while the bar shows that it listens",
            false => "only while you hold the key",
        };
        let lock = Icon::Lock.draw(icon::SIZE, theme.text);
        let loads = !matches!(now.model, SpeechModel::Never | SpeechModel::NoLanguage);
        let license = loads.then(|| small(now.license.clone(), theme));
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(
                notice(
                    lock.into_any_element(),
                    "What you say never leaves this computer",
                    format!("openctrl turns it into text right here, and listens {when}."),
                    theme,
                )
                .debug_selector(|| when.into()),
            )
            // To be seen before anything is loaded.
            .child(rows(first, theme).children(license))
            .child(rows(list, theme))
    }

    fn speech_model(&self, now: &SpeechNow, cx: &mut Context<Self>) -> Div {
        let load = |label, cx: &mut Context<Self>| {
            self.button(label, label, cx, |this, _, cx| {
                this.preferences.read(cx).home().load_speech();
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
        let (text, button) = match &now.model {
            SpeechModel::Never => ("This build of openctrl was made without it.".into(), None),
            SpeechModel::NoLanguage => (
                "openctrl does not know the language of your system. Choose another one below."
                    .into(),
                None,
            ),
            SpeechModel::Missing { size, here: 0 } => {
                let size = megabytes(*size);
                let text = format!("{size} MB to load once. Then it works without the internet.");
                (text, Some(load("Download", cx).main()))
            }
            SpeechModel::Missing { size, here } => {
                let (here, size) = (megabytes(*here), megabytes(*size));
                let text = format!("{here} of {size} MB are here.");
                (text, Some(load("Go on", cx).main()))
            }
            SpeechModel::Loading(percent) => (format!("{percent} % is here."), Some(stop(cx))),
            SpeechModel::Unpacking => ("Almost ready.".into(), Some(stop(cx))),
            SpeechModel::Ready if !now.keys_allowed => (
                "It is loaded. Allow what is missing below.".into(),
                Some(delete(cx)),
            ),
            SpeechModel::Ready => ("Ready, also without the internet.".into(), Some(delete(cx))),
            SpeechModel::NotDeleted(why) => (why.clone(), Some(delete(cx))),
            SpeechModel::Failed(why) => (why.clone(), Some(load("Try again", cx).main())),
        };
        let shown = text.clone();
        row(
            "Understand speech",
            text,
            &self.theme,
            div().children(button),
        )
        .debug_selector(|| shown)
    }
}
