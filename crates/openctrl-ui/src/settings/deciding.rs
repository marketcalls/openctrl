//! How openctrl decides: with the AI alone, or with a decision model beside it. That one is asked somewhere, and needs a key there.

#[cfg(all(test, target_os = "macos"))]
mod pictures;
#[cfg(test)]
mod tests;

use crate::controls::{Pick, Picked, choice_in_list, field, row, rows, small};
use crate::home::{Changed, DecisionKeys, Preferences};
use crate::icon::Icon;
use crate::parts::{Button, Kind, SEMIBOLD};
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use gpui::{
    App, AppContext, Context, Div, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, Role, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, canvas, div, px,
};
use openctrl_core::decisions::{Deciding, DecidingWith, DecisionsFrom, KeyOf, decides_from};
use openctrl_core::settings::AiChoice;

const TITLE: &str = "How it decides";
const KEY_STORE: &str = if cfg!(target_os = "macos") {
    "your Mac’s key store"
} else {
    "the key store of Windows"
};

pub struct DecidingForm {
    preferences: Entity<Preferences>,
    /// What this page knows of. Something else was chosen elsewhere, for example by voice.
    set: Set,
    from: Entity<Pick>,
    key: Entity<TextInput>,
    /// Nothing until the key store has answered. It may also say why it does not.
    keys: Option<Result<Keys, SharedString>>,
    /// The person wants to enter another key in place of the one that is there.
    replaces: bool,
    /// Who is asked about a new key right now.
    asks: Option<KeyOf>,
    /// Why the new key was not kept.
    wrong: Option<SharedString>,
    is_shown: bool,
    theme: Theme,
    /// Moves the page that all of this stands on.
    page: ScrollHandle,
    /// Each part has the keyboard as long as something in it has it.
    parts: [FocusHandle; Part::ALL.len()],
    /// The page moves until this one can be seen.
    comes_into_view: Option<Part>,
    _looking: Task<()>,
    _asking: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// What was set, as far as it matters here. The key of the AI can be one for decisions, too.
#[derive(Clone, PartialEq)]
struct Set {
    deciding: Deciding,
    from: Option<DecisionsFrom>,
    ai: Option<AiChoice>,
}

impl Set {
    fn now(preferences: &Entity<Preferences>, cx: &App) -> Set {
        let settings = preferences.read(cx).settings();
        Set {
            deciding: settings.decides,
            from: settings.decisions_from,
            ai: settings.ai.clone(),
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct Keys {
    there: Vec<KeyOf>,
    /// The last letters of the one that is used.
    end: Option<(KeyOf, String)>,
    /// Why this source is not asked at the moment, as it is also said aloud.
    trouble: Option<(DecisionsFrom, SharedString)>,
}

/// Asks the key store. Only the key that is used is read, because the system may ask the person before it gives one away.
fn look_for_keys(store: &dyn DecisionKeys, set: &Set) -> Result<Keys, String> {
    let there = store.are_there()?;
    let Some(from) = decides_from(set.deciding, set.from, &there) else {
        return Ok(Keys {
            there,
            ..Keys::default()
        });
    };
    let end = store.end_of(from.key())?;
    let trouble = store.trouble(from, set.deciding);
    Ok(Keys {
        there,
        end: end.map(|end| (from.key(), end)),
        trouble: trouble.map(|why| (from, why.into())),
    })
}

/// What can be said about the key for the source that is shown.
#[derive(Debug, PartialEq)]
enum KeyNow<'a> {
    /// For a moment.
    Unknown,
    Locked(&'a SharedString),
    /// With its last letters, if they are known.
    Kept(Option<&'a str>),
    Asking,
    Wanted,
}

/// What comes into view as a whole.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Alone,
    WithDecisions,
    Source,
}

impl Part {
    const ALL: [Part; 3] = [Part::Alone, Part::WithDecisions, Part::Source];

    fn of(with: DecidingWith) -> Part {
        match with {
            DecidingWith::AiOnly => Part::Alone,
            DecidingWith::AiAndDecisions => Part::WithDecisions,
        }
    }
}

fn about(deciding: Deciding) -> (Icon, &'static str) {
    match deciding {
        Deciding::AiOnly => (
            Icon::Bubble,
            "Your AI decides everything else, with fewer requests.",
        ),
        Deciding::AiOnlyAsBefore => (
            Icon::Bubble,
            "The way of version 0.3. It asks your AI more often.",
        ),
        Deciding::DecisionsFirst => (
            Icon::Play,
            "Fastest in our test. Your AI is asked when they are not sure.",
        ),
        Deciding::Together => (
            Icon::Again,
            "Both begin at once. The first sure answer counts.",
        ),
        Deciding::SortFirst => (
            Icon::Screen,
            "Each order is sorted, then goes to one of the two.",
        ),
    }
}

impl DecidingForm {
    pub fn new(
        preferences: Entity<Preferences>,
        page: ScrollHandle,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> DecidingForm {
        let names = DecisionsFrom::ALL.map(|from| from.name().into());
        let from = Pick::new("Decisions from", names.into(), None, theme, cx);
        let key = cx.new(|cx| {
            TextInput::new("Paste your key", theme, cx)
                .in_window()
                .secret()
        });
        let parts = Part::ALL.map(|_| cx.focus_handle());
        let mut subscriptions = vec![
            cx.subscribe_in(&from, window, |this, _, picked: &Picked, window, cx| {
                if let Some(from) = DecisionsFrom::ALL.get(picked.0) {
                    this.ask_at(*from, window, cx);
                }
            }),
            cx.subscribe_in(&key, window, |this, _, event, window, cx| {
                if let TextEvent::Submitted(key) = event {
                    this.connect(key.clone(), window, cx);
                }
            }),
            cx.subscribe(&preferences, |this, _, _: &Changed, cx| this.follow(cx)),
        ];
        for (part, focus) in Part::ALL.into_iter().zip(&parts) {
            subscriptions.push(cx.on_focus_in(focus, window, move |_, window, cx| {
                // Whoever uses the mouse sees already what they press.
                if window.last_input_was_keyboard() {
                    // The window is still being drawn, and would not notice the change.
                    cx.defer_in(window, move |this, _, cx| {
                        this.comes_into_view = Some(part);
                        cx.notify();
                    });
                }
            }));
        }
        let form = DecidingForm {
            set: Set::now(&preferences, cx),
            preferences,
            from,
            key,
            keys: None,
            replaces: false,
            asks: None,
            wrong: None,
            is_shown: false,
            theme: *theme,
            page,
            parts,
            comes_into_view: None,
            _looking: Task::ready(()),
            _asking: Task::ready(()),
            _subscriptions: subscriptions,
        };
        form.offer(cx);
        form
    }

    pub fn set_theme(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        self.theme = *theme;
        self.from.update(cx, |from, cx| from.set_theme(theme, cx));
        self.key.update(cx, |key, cx| key.set_theme(theme, cx));
        cx.notify();
    }

    /// Whether a key was typed that is not kept yet.
    pub fn has_words(&self, cx: &App) -> bool {
        self.asks.is_some() || !self.key.read(cx).text().is_empty()
    }

    /// The page is in front of the person now, or a key may have changed. Before that, nobody needs to ask the key store.
    pub fn show(&mut self, cx: &mut Context<Self>) {
        self.is_shown = true;
        let store = self.preferences.read(cx).home().decision_keys();
        let set = self.set.clone();
        self._looking = cx.spawn(async move |this, cx| {
            let look = async move { look_for_keys(&*store, &set) };
            let keys = cx.background_spawn(look).await;
            let _ = this.update(cx, |this, cx| this.know(keys, cx));
        });
    }

    /// Another page is in front of the person. This one begins at its top when they come back.
    pub fn leave(&mut self) {
        self.is_shown = false;
        self.comes_into_view = None;
    }

    fn know(&mut self, keys: Result<Keys, String>, cx: &mut Context<Self>) {
        let keys = Some(keys.map_err(Into::into));
        if self.keys == keys {
            return;
        }
        let before = self.source();
        self.keys = keys;
        self.came_from(before, cx);
        self.offer(cx);
    }

    /// Something was set, here or elsewhere.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let source = self.source();
        let now = Set::now(&self.preferences, cx);
        if now == self.set {
            return;
        }
        let before = std::mem::replace(&mut self.set, now);
        if self.is_shown {
            let is_new = (before.deciding, before.from) != (self.set.deciding, self.set.from);
            if is_new && self.uses_decisions() {
                self.comes_into_view = Some(Part::Source);
            }
            self.show(cx);
        }
        self.came_from(source, cx);
        self.offer(cx);
    }

    /// What somebody types is for one company, and no other one may get it.
    fn came_from(&mut self, before: DecisionsFrom, cx: &mut Context<Self>) {
        if before.key() != self.source().key() {
            self.replaces = false;
            self.wrong = None;
            self.key.update(cx, |key, cx| key.clear(cx));
        }
    }

    /// What the menu says. It stays open if it is open.
    fn offer(&self, cx: &mut Context<Self>) {
        let source = self.source();
        let chosen = DecisionsFrom::ALL.iter().position(|from| *from == source);
        let words = |from: DecisionsFrom| match &self.keys {
            Some(Ok(keys)) if keys.there.contains(&from.key()) => "Your key is here".into(),
            Some(Ok(_)) => "Add a key".into(),
            _ => "".into(),
        };
        self.from.update(cx, |pick, cx| {
            pick.set(chosen, cx);
            pick.set_words(DecisionsFrom::ALL.map(words).into(), cx);
        });
        cx.notify();
    }

    fn uses_decisions(&self) -> bool {
        self.set.deciding.group() == DecidingWith::AiAndDecisions
    }

    /// Where a decision model can be asked with the keys that are there.
    fn ready(&self) -> Option<DecisionsFrom> {
        let there = match &self.keys {
            Some(Ok(keys)) => &keys.there[..],
            _ => &[],
        };
        decides_from(Deciding::DecisionsFirst, self.set.from, there)
    }

    /// The one that is shown. Without a choice and without a key it is the first one in the menu.
    fn source(&self) -> DecisionsFrom {
        let source = self.set.from.or_else(|| self.ready());
        source.unwrap_or(DecisionsFrom::ALL[0])
    }

    fn key_now(&self) -> KeyNow<'_> {
        let whose = self.source().key();
        let keys = match &self.keys {
            None => return KeyNow::Unknown,
            Some(Err(why)) => return KeyNow::Locked(why),
            Some(Ok(keys)) => keys,
        };
        if self.asks == Some(whose) {
            return KeyNow::Asking;
        }
        if self.replaces || !keys.there.contains(&whose) {
            return KeyNow::Wanted;
        }
        let end = keys.end.as_ref().filter(|(other, _)| *other == whose);
        KeyNow::Kept(end.map(|(_, end)| &**end))
    }

    fn decide(&mut self, deciding: Deciding, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.decides = deciding, cx);
        });
        self.go_to_key(window, cx);
    }

    fn ask_at(&mut self, from: DecisionsFrom, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.decisions_from = Some(from), cx);
        });
        self.go_to_key(window, cx);
        self.offer(cx); // it may not have been kept, and then the menu goes back
    }

    /// Whoever has just chosen something that needs a key can paste it at once.
    fn go_to_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow(cx);
        if self.uses_decisions() && self.key_now() == KeyNow::Wanted {
            self.focus_key(window, cx);
        }
    }

    fn change_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.replaces = true;
        self.wrong = None;
        self.comes_into_view = Some(Part::Source); // the field needs more room
        self.focus_key(window, cx);
        cx.notify();
    }

    /// The key is kept only if the company takes it. Whoever enters none goes on with the one that is there.
    fn connect(&mut self, key: String, window: &mut Window, cx: &mut Context<Self>) {
        self.wrong = None;
        cx.notify();
        let is_empty = key.trim().is_empty();
        if is_empty && !self.replaces {
            return self.focus_key(window, cx);
        }
        // The field goes away, and the keyboard has to stay here.
        window.focus(&self.parts[Part::Source as usize].clone(), cx);
        if is_empty {
            self.replaces = false;
            return;
        }
        let (to, set) = (self.source(), self.set.clone());
        let store = self.preferences.read(cx).home().decision_keys();
        self.asks = Some(to.key());
        self._asking = cx.spawn_in(window, async move |this, cx| {
            let ask = async move {
                let answer = store.connect(to, &key);
                let keys = look_for_keys(&*store, &set);
                (answer, keys, set)
            };
            let (answer, keys, set) = cx.background_spawn(ask).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.asks = None;
                this._looking = Task::ready(()); // it may have looked before the new key was there
                this.know(keys, cx);
                this.answered(to.key(), answer, window, cx);
                if this.set != set {
                    this.show(cx); // another key is used by now
                }
            });
        });
    }

    fn answered(
        &mut self,
        whose: KeyOf,
        answer: Result<(), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        if self.source().key() != whose {
            return; // they chose another company in the meantime
        }
        let Err(why) = answer else {
            self.replaces = false;
            return;
        };
        self.wrong = Some(why.into());
        self.comes_into_view = Some(Part::Source);
        // Somebody may be somewhere else with the keyboard by now.
        let waits = self.parts[Part::Source as usize].contains_focused(window, cx);
        if waits && self.key_now() == KeyNow::Wanted {
            self.focus_key(window, cx);
        }
    }

    fn focus_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.key.read(cx).focus().clone(), cx);
    }
}

// What it looks like

impl DecidingForm {
    fn button(
        &self,
        label: &'static str,
        name: impl Into<SharedString>,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, window, cx| press(this, window, cx));
        Button::new(label, Kind::Quiet, &self.theme, press)
            .named(name)
            .in_window()
    }

    /// Moves the page if somebody went here and cannot see all of it.
    fn part(
        &self,
        part: Part,
        name: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let comes = self.comes_into_view == Some(part);
        let form = cx.entity().downgrade();
        let look = canvas(
            move |place, window, cx| {
                window.defer(cx, move |_, cx| {
                    let _ = form.update(cx, |form, cx| {
                        form.comes_into_view = None;
                        show_all_of(place.top(), place.bottom(), &form.page);
                        cx.notify();
                    });
                });
            },
            |_, (), _, _| {},
        );
        let look = comes.then(|| look.absolute().size_full());
        div()
            .id(("part", part as usize))
            .role(Role::Group)
            .aria_label(name)
            .relative()
            .track_focus(&self.parts[part as usize])
            .flex()
            .flex_col()
            .children(look)
    }

    /// What stands at the end of the line with the name of a group.
    fn mark(&self, with: DecidingWith) -> &'static str {
        match with {
            DecidingWith::AiOnly => "Default",
            DecidingWith::AiAndDecisions => match self.keys {
                Some(Ok(_)) if self.ready().is_none() => "Recommended, needs a key",
                _ => "Recommended",
            },
        }
    }

    fn group(&self, with: DecidingWith, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let mark = self.mark(with);
        let heading = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(with.name()),
            )
            .child(small(mark, theme).debug_selector(|| mark.into()));
        let ways = Deciding::ALL.into_iter().filter(|it| it.group() == with);
        let ways: Vec<_> = ways
            .map(|way| {
                let (icon, text) = about(way);
                let chosen = self.set.deciding == way;
                let choose = cx.listener(move |this: &mut Self, _: &_, window, cx| {
                    this.decide(way, window, cx);
                });
                choice_in_list(way.name(), text, icon, chosen, theme, choose)
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(heading)
            .children(ways)
    }

    fn source_and_key(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let source = row(
            "Decisions from",
            "Gets your order and button names, no pictures.",
            theme,
            self.from.clone(),
        );
        let key = match self.key_now() {
            KeyNow::Unknown => return source,
            KeyNow::Asking | KeyNow::Wanted => {
                return div().child(source).child(self.key_field(cx));
            }
            KeyNow::Locked(why) => {
                let again = self.button("Try again", "Open the key store", cx, |this, _, cx| {
                    this.show(cx);
                });
                let text = "Until the key store opens, your AI decides alone.";
                let why = self.trouble(why).pb(px(14.0));
                div().child(row("Key", text, theme, again)).child(why)
            }
            KeyNow::Kept(end) => {
                let change = self.button("Change", "Change the key for decisions", cx, {
                    Self::change_key
                });
                let text = match end {
                    Some(end) => format!("Ends in {end} and stays in {KEY_STORE}."),
                    None => format!("It stays in {KEY_STORE}."),
                };
                let shown = text.clone();
                let key = row("Key", text, theme, change).debug_selector(|| shown);
                let why = self.why_it_rests().map(|why| self.trouble(why));
                div().child(key).children(why.map(|it| it.pb(px(14.0))))
            }
        };
        rows(vec![source, key], theme)
    }

    /// The key is there, and the decisions do not come all the same.
    fn why_it_rests(&self) -> Option<&SharedString> {
        let trouble = match &self.keys {
            Some(Ok(keys)) => keys.trouble.as_ref(),
            _ => None,
        };
        let trouble = trouble.filter(|(from, _)| *from == self.source());
        self.wrong.as_ref().or(trouble.map(|(_, why)| why))
    }

    fn trouble(&self, why: &SharedString) -> Div {
        small(why.clone(), &self.theme)
            .debug_selector(|| "trouble with the key for decisions".into())
            .text_color(self.theme.danger)
    }

    fn key_field(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let name = self.source().key().name();
        let asks = self.key_now() == KeyNow::Asking;
        let text = match (asks, self.replaces) {
            (true, _) => format!("Asking {name}."),
            (false, true) => "The one from before is used until a new one works.".into(),
            (false, false) => {
                format!("You get one on the website of {name}. Until then, your AI decides alone.")
            }
        };
        let connect = || {
            let connect = self.button("Connect", format!("Connect to {name}"), cx, {
                |this, window, cx| {
                    let key = this.key.update(cx, |key, cx| {
                        let text = key.text().to_string();
                        key.clear(cx);
                        text
                    });
                    this.connect(key, window, cx);
                }
            });
            let field = field(self.key.clone(), theme)
                .debug_selector(|| "key for decisions".into())
                .flex_1()
                .min_w_0();
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(field)
                .child(connect.main())
        };
        let wrong = self.wrong.as_ref().map(|why| self.trouble(why));
        let shown = text.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pt(px(10.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .font_weight(FontWeight::MEDIUM)
                    .child(format!("{name} key")),
            )
            .children((!asks).then(connect))
            .children(wrong)
            .child(small(text, theme).debug_selector(|| shown))
    }
}

/// Moves the page no further than it has to.
fn show_all_of(top: gpui::Pixels, bottom: gpui::Pixels, page: &ScrollHandle) {
    let seen = page.bounds();
    let mut moved = page.offset();
    if bottom > seen.bottom() {
        moved.y -= bottom - seen.bottom();
    } else if top < seen.top() {
        moved.y += seen.top() - top;
    }
    page.set_offset(moved);
}

impl Render for DecidingForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let heading = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .pb(px(18.0))
            .child(
                div()
                    .text_size(px(15.0))
                    .line_height(px(20.0))
                    .font_weight(SEMIBOLD)
                    .child(TITLE),
            )
            .child(small(
                "Simple orders like “open the calculator” need no AI, whatever you choose here.",
                &theme,
            ));
        let [alone, with_decisions] = DecidingWith::ALL.map(|with| {
            let name = format!("{}, {}", with.name(), self.mark(with));
            self.part(Part::of(with), name, cx)
        });
        let alone = alone
            .child(heading)
            .child(self.group(DecidingWith::AiOnly, cx));
        let with_decisions = with_decisions
            .pt(px(22.0))
            .child(self.group(DecidingWith::AiAndDecisions, cx));
        let whole = div()
            .id("how it decides")
            .role(Role::RadioGroup)
            .aria_label(TITLE)
            .flex()
            .flex_col()
            .child(alone)
            .child(with_decisions);
        if !self.uses_decisions() {
            let by_voice = small("Or say “decisions first” or “use AI only”.", &theme);
            return whole.child(by_voice.pt(px(10.0)));
        }
        let source = self.part(Part::Source, "Where decisions come from", cx);
        whole.child(source.pt(px(10.0)).child(self.source_and_key(cx)))
    }
}
