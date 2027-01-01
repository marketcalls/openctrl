//! The fields and menus of the editor. They show what is set, whoever set it, and give an order when the person changes them.

use crate::controls::{Pick, Picked};
use crate::photo::PhotoWindow;
use crate::photo::rows::Words;
use crate::photo::styles::NEW_SET;
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use gpui::{App, AppContext, Context, Entity, SharedString, Subscription, Task, Window};
use openctrl_core::editor::{Effect, EffectSetting, Order, OwnStyle, Setting};

const SYSTEM_FONT: &str = "System";
const COLLECTIONS: [&str; 3] = ["Everyday", "More", "Your own"];

pub struct Fields {
    /// On the desk, for the words of a mark.
    pub typing: Entity<TextInput>,
    caption: Entity<TextInput>,
    watermark: Entity<TextInput>,
    style: Entity<TextInput>,
    set: Entity<TextInput>,
    pub font: Entity<Pick>,
    pub collection: Entity<Pick>,
    pub sets: Entity<Pick>,
    /// Empty until they are found.
    fonts: Vec<String>,
    _finding: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl Fields {
    pub fn new(theme: &Theme, window: &mut Window, cx: &mut Context<PhotoWindow>) -> Fields {
        let field = |placeholder: &'static str, cx: &mut Context<PhotoWindow>| {
            cx.new(|cx| TextInput::new(placeholder, theme, cx).in_window())
        };
        let typing = field("Type the words", cx);
        let caption = field("Words below the picture", cx);
        let watermark = field("Your name", cx);
        let (style, set) = (field("Name of the style", cx), field("Name of the set", cx));
        let words = |names: &[&'static str]| names.iter().map(|name| (*name).into()).collect();
        let font = Pick::new("Font", words(&[SYSTEM_FONT]), Some(0), theme, cx);
        let collection = Pick::new("Symbols", words(&COLLECTIONS), Some(0), theme, cx);
        let sets = Pick::new("Set of styles", Vec::new(), None, theme, cx);
        let subscriptions = vec![
            cx.subscribe_in(&typing, window, |this, _, event, window, cx| {
                this.typed(event, window, cx);
            }),
            of_field(&caption, Words::Caption, window, cx),
            of_field(&watermark, Words::Watermark, window, cx),
            of_field(&style, Words::Style, window, cx),
            of_field(&set, Words::Set, window, cx),
            cx.subscribe_in(&font, window, |this, _, picked: &Picked, window, cx| {
                let fonts = &this.fields.fonts;
                // The first is the one of the system, which has no name here.
                let font = picked.0.checked_sub(1).and_then(|place| fonts.get(place));
                let font = font.cloned().unwrap_or_default();
                this.set(Setting::Font(font), window, cx);
            }),
            cx.subscribe(&collection, |this, _, picked: &Picked, cx| {
                this.ways.collection = picked.0;
                cx.notify();
            }),
            cx.subscribe(&sets, |this, _, picked: &Picked, cx| {
                this.show_set(picked.0, cx)
            }),
        ];
        Fields {
            typing,
            caption,
            watermark,
            style,
            set,
            font,
            collection,
            sets,
            fonts: Vec::new(),
            _finding: find_fonts(cx),
            _subscriptions: subscriptions,
        }
    }

    pub fn of(&self, words: Words) -> &Entity<TextInput> {
        match words {
            Words::Caption => &self.caption,
            Words::Watermark => &self.watermark,
            Words::Style => &self.style,
            Words::Set => &self.set,
        }
    }

    pub fn words(&self, words: Words, cx: &App) -> String {
        self.of(words).read(cx).text().trim().to_string()
    }

    pub fn set_theme(&self, theme: &Theme, cx: &mut App) {
        for field in self.all_fields() {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
        for pick in [&self.font, &self.collection, &self.sets] {
            pick.update(cx, |pick, cx| pick.set_theme(theme, cx));
        }
    }

    fn all_fields(&self) -> [&Entity<TextInput>; 5] {
        [
            &self.typing,
            &self.caption,
            &self.watermark,
            &self.style,
            &self.set,
        ]
    }
}

fn of_field(
    field: &Entity<TextInput>,
    words: Words,
    window: &mut Window,
    cx: &mut Context<PhotoWindow>,
) -> Subscription {
    cx.subscribe_in(field, window, move |this, _, event, window, cx| {
        this.words_changed(words, event, window, cx);
    })
}

/// The system takes a moment to list its fonts.
fn find_fonts(cx: &mut Context<PhotoWindow>) -> Task<()> {
    let text = cx.text_system().clone();
    cx.spawn(async move |this, cx| {
        let finding = cx.background_spawn(async move {
            let mut fonts = text.all_font_names();
            // Those with a point are parts of the system that no person knows.
            fonts.retain(|font| !font.starts_with('.') && !font.trim().is_empty());
            fonts.sort_by_key(|font| font.to_lowercase());
            fonts.dedup();
            fonts
        });
        let fonts = finding.await;
        let _ = this.update(cx, |this, cx| {
            let names = [SYSTEM_FONT]
                .into_iter()
                .chain(fonts.iter().map(|it| &**it));
            let names: Vec<SharedString> = names.map(|name| name.to_string().into()).collect();
            let pick = this.fields.font.clone();
            pick.update(cx, |pick, cx| pick.set_options(names, None, cx));
            this.fields.fonts = fonts;
            this.show_what_is_set(cx);
        });
    })
}

impl PhotoWindow {
    /// Whether a field has the keyboard, so that letters and arrows belong to it.
    pub fn writes(&self, window: &Window, cx: &App) -> bool {
        let fields = self.fields.all_fields();
        fields
            .iter()
            .any(|field| field.read(cx).focus().is_focused(window))
    }

    /// Menus and fields follow whatever was changed elsewhere.
    pub fn show_what_is_set(&mut self, cx: &mut Context<Self>) {
        let style = self.work.style();
        let fonts = &self.fields.fonts;
        let font = match &style.font {
            None => Some(0),
            Some(font) => fonts
                .iter()
                .position(|it| it == font)
                .map(|place| place + 1),
        };
        let collection = Some(self.ways.collection);
        let sets = self.kept.sets(self.work.own_styles());
        let set = sets.iter().position(|set| *set == self.kept.names().1);
        let mut sets: Vec<SharedString> = sets.into_iter().map(SharedString::from).collect();
        sets.push(NEW_SET.into());
        let fields = &self.fields;
        for (pick, chosen) in [(&fields.font, font), (&fields.collection, collection)] {
            if pick.read(cx).chosen() != chosen {
                pick.update(cx, |pick, cx| pick.set(chosen, cx));
            }
        }
        fields
            .sets
            .update(cx, |pick, cx| pick.set_options(sets, set, cx));
        let whole = &self.work.sheet().whole;
        let caption = whole.caption.as_ref().map(|it| it.words.clone());
        let watermark = whole.watermark.as_ref().map(|it| it.words.clone());
        let (style, set) = self.kept.names();
        for (words, now) in [
            (Words::Caption, caption),
            (Words::Watermark, watermark),
            (Words::Style, Some(style)),
            (Words::Set, Some(set)),
        ] {
            let field = self.fields.of(words);
            // A space at the end is there while somebody types, and goes with the next word.
            if let Some(now) = now.filter(|now| field.read(cx).text().trim() != now.trim()) {
                field.update(cx, |field, cx| field.set_text(&now, cx));
            }
        }
        cx.notify();
    }

    fn words_changed(
        &mut self,
        words: Words,
        event: &TextEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = match event {
            TextEvent::Changed => self.fields.words(words, cx),
            TextEvent::Submitted(text) => text.trim().to_string(),
        };
        let is_done = matches!(event, TextEvent::Submitted(_));
        let whole = &self.work.sheet().whole;
        let (effect, now) = match words {
            Words::Style | Words::Set => {
                // A name counts when it is finished, or each letter would be a new one.
                if is_done {
                    self.rename(words, text, window, cx);
                }
                return;
            }
            Words::Caption => (Effect::Caption, whole.caption.as_ref().map(|it| &it.words)),
            Words::Watermark => (
                Effect::Watermark,
                whole.watermark.as_ref().map(|it| &it.words),
            ),
        };
        let is_new = match now {
            Some(now) => now.trim() != text,
            // The first words of a caption turn it on. A watermark has a switch and waits for it.
            None => effect == Effect::Caption && !text.is_empty(),
        };
        if is_new {
            let order = Order::Effect(effect, vec![EffectSetting::Words(text)]);
            self.steer(effect.name(), order, window, cx);
        }
        if is_done {
            self.end_series();
            self.show_what_is_set(cx);
            window.focus(&self.focus, cx);
        }
    }

    fn rename(&mut self, words: Words, to: String, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if words == Words::Set {
            let done = self.rename_set(&to);
            self.tell_what_is_not_seen(&done);
        } else {
            let (from, _) = self.kept.names();
            if !from.is_empty() && from != to {
                self.give(Order::Style(OwnStyle::Rename(from, to)), window, cx);
            }
        }
        self.show_what_is_set(cx);
    }
}
