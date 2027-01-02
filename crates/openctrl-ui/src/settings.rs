//! The settings window. It shows only what already works.

mod ai;
mod deciding;
mod saved;
mod speech;
mod updates;

use crate::ai_form::{AiForm, Works, instead_of_a_limit};
use crate::controls::{
    Pick, Picked, field, notice, permission_rows, row, rows, small, switch, with,
};
use crate::home::{Changed, Connects, KnownApp, Permission, Preferences, SavedTask};
use crate::icon::{self, Icon};
use crate::panel::CAN_HIDE_FROM_OTHERS;
use crate::parts::{Button, Kind, SEMIBOLD, key_cap, pressable, reachable};
use crate::shortcut;
use crate::text_input::{TextEvent, TextInput};
use crate::theme::Theme;
use crate::updates::Updates;
use deciding::DecidingForm;
use gpui::{
    App, AppContext, Context, Div, Entity, FocusHandle, FontWeight, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Point, Render, Role, ScrollHandle, SharedString,
    Size, StatefulInteractiveElement, Styled, Subscription, Task, TitlebarOptions, Window,
    WindowOptions, div, point, prelude::FluentBuilder, px, size,
};
use openctrl_core::Address;
use openctrl_core::safety::messenger_sites;
use openctrl_core::settings::Appearance;
use std::time::Duration;

const MAC: bool = cfg!(target_os = "macos");
pub const SIZE: Size<gpui::Pixels> = size(px(760.0), px(520.0));

/// A person allows things in the system's own settings. Nothing tells openctrl about it, so it looks.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

/// More would not fit below the field, and one more letter finds the right one.
const MOST_FOUND: usize = 4;

const APPEARANCES: [(Appearance, &str); 3] = [
    (Appearance::LikeSystem, "Like the system"),
    (Appearance::Light, "Light"),
    (Appearance::Dark, "Dark"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Ai,
    Mcp,
    Speech,
    Saved,
    Safety,
    Privacy,
    Updates,
}

impl Page {
    const ALL: [Page; 8] = [
        Page::General,
        Page::Ai,
        Page::Mcp,
        Page::Speech,
        Page::Saved,
        Page::Safety,
        Page::Privacy,
        Page::Updates,
    ];

    fn name(self) -> &'static str {
        match self {
            Page::General => "General",
            Page::Ai => "Your AI",
            Page::Mcp => "MCP",
            Page::Speech => "Speech",
            Page::Saved => "Saved tasks",
            Page::Safety => "Safety",
            Page::Privacy => "Privacy",
            Page::Updates => "Updates",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::General => Icon::Settings,
            Page::Ai => Icon::Key,
            Page::Mcp => Icon::Terminal,
            Page::Speech => Icon::Microphone,
            Page::Saved => Icon::Again,
            Page::Safety => Icon::Shield,
            Page::Privacy => Icon::Lock,
            Page::Updates => Icon::Download,
        }
    }
}

/// What the window shows: a page, or a list that belongs to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Page(Page),
    Permissions,
    HiddenApps,
    HiddenSites,
    Messengers,
    UsualSites,
}

impl View {
    fn page(self) -> Page {
        match self {
            View::Page(page) => page,
            View::Permissions => Page::General,
            View::HiddenApps | View::HiddenSites | View::Messengers => Page::Safety,
            View::UsualSites => Page::Speech,
        }
    }

    /// The one that this window adds to.
    fn list(self, settings: &mut openctrl_core::settings::Settings) -> &mut Vec<String> {
        match self {
            View::UsualSites => &mut settings.speech.sites,
            _ => &mut settings.hidden,
        }
    }

    fn title(self) -> &'static str {
        match self {
            View::Page(page) => page.name(),
            View::Permissions => "Permissions",
            View::HiddenApps => "Apps openctrl stays out of",
            View::HiddenSites => "Sites openctrl stays out of",
            View::Messengers => "Encrypted mail and messaging apps",
            View::UsualSites => "Sites you say often",
        }
    }
}

pub struct SettingsWindow {
    preferences: Entity<Preferences>,
    updates: Entity<Updates>,
    view: View,
    /// How far the page was moved.
    page: ScrollHandle,
    theme: Theme,
    shortcut: Entity<Pick>,
    appearance: Entity<Pick>,
    ai: Entity<AiForm>,
    effort: Entity<Pick>,
    limit: Entity<Pick>,
    deciding: Entity<DecidingForm>,
    speech: speech::SpeechPage,
    /// The agent whose line was copied last.
    copied: Option<usize>,
    /// An app or a site to add to a list.
    add: Entity<TextInput>,
    /// Nothing until they are found.
    apps: Option<Vec<KnownApp>>,
    permissions: Vec<Permission>,
    /// As they were when the page was opened or something was changed.
    saved: Vec<SavedTask>,
    /// About what was typed last.
    wrong: Option<SharedString>,
    focus: FocusHandle,
    _looking: Task<()>,
    _subscriptions: Vec<Subscription>,
}

impl SettingsWindow {
    pub fn new(
        preferences: Entity<Preferences>,
        updates: Entity<Updates>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let theme = preferences.read(cx).theme(window);
        let settings = preferences.read(cx).settings().clone();
        let options = shortcut::CHOICES.map(|keys| shortcut::short_name(keys).into());
        let chosen = shortcut::CHOICES
            .iter()
            .position(|keys| *keys == settings.shortcut);
        let shortcut = Pick::new("Open the bar", options.to_vec(), chosen, &theme, cx);
        let options = APPEARANCES.map(|(_, name)| name.into());
        let chosen = APPEARANCES
            .iter()
            .position(|(appearance, _)| *appearance == settings.appearance);
        let appearance = Pick::new("Appearance", options.to_vec(), chosen, &theme, cx);
        let ai = cx.new(|cx| AiForm::new(preferences.clone(), &theme, window, cx));
        let effort = Pick::new("Effort", vec![], None, &theme, cx);
        let limit = Pick::new("Daily limit", vec![], None, &theme, cx);
        let page = ScrollHandle::new();
        let deciding = {
            let (preferences, page) = (preferences.clone(), page.clone());
            cx.new(|cx| DecidingForm::new(preferences, page, &theme, window, cx))
        };
        let add = cx.new(|cx| TextInput::new("", &theme, cx).in_window());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let subscriptions = vec![
            cx.subscribe(&shortcut, |this, _, picked: &Picked, cx| {
                let keys = shortcut::CHOICES[picked.0];
                this.preferences
                    .update(cx, |preferences, cx| preferences.choose_shortcut(keys, cx));
            }),
            cx.subscribe(&appearance, |this, _, picked: &Picked, cx| {
                let appearance = APPEARANCES[picked.0].0;
                this.change(cx, |settings| settings.appearance = appearance);
            }),
            cx.subscribe(&effort, |this, _, picked: &Picked, cx| {
                if let Some(effort) = ai::efforts().nth(picked.0) {
                    this.change(cx, |settings| settings.thinks = effort);
                }
            }),
            cx.subscribe(&limit, |this, _, picked: &Picked, cx| {
                let now = this.preferences.read(cx).settings().daily_limit;
                if let Some(limit) = ai::limits(now).get(picked.0).copied() {
                    this.change(cx, |settings| settings.daily_limit = limit);
                }
            }),
            cx.subscribe(&ai, |this, _, _: &Works, cx| {
                // Its key may be a new one, and can be one for decisions, too.
                if this.view == View::Page(Page::Ai) {
                    this.deciding.update(cx, |deciding, cx| deciding.show(cx));
                }
            }),
            cx.subscribe(&add, |this, _, event, cx| match event {
                TextEvent::Changed => {
                    this.wrong = None;
                    cx.notify();
                }
                TextEvent::Submitted(text) => this.submitted(text, cx),
            }),
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.follow(window, cx)
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.follow(window, cx)),
            cx.observe(&updates, |_, _, cx| cx.notify()),
        ];
        let permissions = preferences.read(cx).home().permissions();
        let settings = SettingsWindow {
            preferences,
            updates,
            view: View::Page(Page::General),
            page,
            theme,
            shortcut,
            appearance,
            ai,
            effort,
            limit,
            deciding,
            speech: speech::SpeechPage::new(&theme, window, cx),
            copied: None,
            add,
            apps: None,
            permissions,
            saved: Vec::new(),
            wrong: None,
            focus,
            _looking: Self::look(cx),
            _subscriptions: subscriptions,
        };
        settings.show_effort(cx);
        settings.show_limit(cx);
        settings
    }

    pub fn show(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if self.view != view {
            self.page.set_offset(Point::default()); // another page begins at its top
        }
        self.view = view;
        self.wrong = None;
        self.preferences
            .update(cx, |preferences, cx| preferences.set_not_again(None, cx));
        self.add.update(cx, |add, cx| {
            add.set_placeholder(match view {
                View::HiddenSites | View::UsualSites => "Add a site, such as example.com",
                _ => "Add an app",
            });
            add.clear(cx);
        });
        let focus = match view {
            View::HiddenApps | View::HiddenSites | View::UsualSites => {
                self.add.read(cx).focus().clone()
            }
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
        self.saved = self.preferences.read(cx).home().saved_tasks();
        if view == View::Page(Page::Ai) {
            self.copied = None;
            self.ai.update(cx, |ai, cx| ai.show(window, cx));
            self.deciding.update(cx, |deciding, cx| deciding.show(cx));
        } else {
            self.deciding.update(cx, |deciding, _| deciding.leave());
        }
        if view == View::Page(Page::Speech) {
            self.look_at_speech(cx);
        }
        cx.notify();
    }

    /// Whether something was typed that would be lost.
    pub fn has_words(&self, cx: &App) -> bool {
        !self.add.read(cx).text().is_empty()
            || self.speech.has_words(cx)
            || self.ai.read(cx).has_words(cx)
            || self.deciding.read(cx).has_words(cx)
    }

    fn change(
        &self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut openctrl_core::settings::Settings),
    ) {
        self.preferences
            .update(cx, |preferences, cx| preferences.change(change, cx));
    }

    /// Something was changed, here or in the system.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let preferences = self.preferences.read(cx);
        let theme = preferences.theme(window);
        let (settings, home) = (preferences.settings().clone(), preferences.home().clone());
        self.theme = theme;
        self.permissions = home.permissions();
        self.saved = home.saved_tasks();
        let keys = |keys: &openctrl_core::settings::Keys| *keys == settings.shortcut;
        let keys = shortcut::CHOICES.iter().position(keys);
        let look = APPEARANCES
            .iter()
            .position(|(look, _)| *look == settings.appearance);
        for (pick, chosen) in [(&self.shortcut, keys), (&self.appearance, look)] {
            pick.update(cx, |pick, cx| {
                pick.set_theme(&theme, cx);
                pick.set(chosen, cx);
            });
        }
        self.add.update(cx, |add, cx| add.set_theme(&theme, cx));
        self.ai.update(cx, |ai, cx| ai.set_theme(&theme, cx));
        self.deciding
            .update(cx, |deciding, cx| deciding.set_theme(&theme, cx));
        self.limit
            .update(cx, |limit, cx| limit.set_theme(&theme, cx));
        self.show_effort(cx);
        self.show_limit(cx);
        self.speech.set_theme(&theme, cx);
        self.show_speech(cx);
        if self.view == View::Page(Page::Speech) {
            self.look_at_speech(cx); // another language may need something else
        }
        cx.notify();
    }

    /// Finds the apps, and from then on looks at what can change outside of this window.
    fn look(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let find = this.update(cx, |this, cx| this.preferences.read(cx).home().apps());
            let Ok(find) = find else { return };
            let apps = cx.background_spawn(async move { find() }).await;
            let _ = this.update(cx, |this, cx| {
                this.apps = Some(apps);
                cx.notify();
            });
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let looked = this.update(cx, |this, cx| {
                    let home = this.preferences.read(cx).home().clone();
                    if this.view == View::Permissions && home.permissions() != this.permissions {
                        this.permissions = home.permissions();
                        cx.notify();
                    }
                    (this.view == View::Page(Page::Speech)).then(|| home.speech())
                });
                let find = match looked {
                    Ok(None) => continue,
                    Ok(Some(find)) => find,
                    Err(_) => return, // the window is gone
                };
                let now = cx.background_spawn(async move { find() }).await;
                let _ = this.update(cx, |this, cx| this.know_speech(now, cx));
            }
        })
    }

    /// Return was pressed in the field.
    fn submitted(&mut self, text: &str, cx: &mut Context<Self>) {
        let entry = match self.view {
            View::HiddenSites | View::UsualSites => {
                site(text).ok_or("That is not the address of a site.")
            }
            View::HiddenApps => {
                let found = self.matching(text, cx);
                let first = found.first().map(|app| app.id.clone());
                first.ok_or("No app on this computer has that name.")
            }
            _ => return,
        };
        match entry {
            Ok(entry) => self.put_in_list(entry, cx),
            Err(wrong) => self.wrong = Some(wrong.into()),
        }
        cx.notify();
    }

    fn put_in_list(&mut self, entry: String, cx: &mut Context<Self>) {
        self.wrong = None;
        let view = self.view;
        self.change(cx, |settings| {
            let list = view.list(settings);
            if !list.contains(&entry) {
                list.push(entry);
            }
        });
    }

    /// Apps with these words in their name that are not in the list yet. Nothing typed finds nothing.
    fn matching(&self, text: &str, cx: &Context<Self>) -> Vec<KnownApp> {
        let text = text.trim().to_lowercase();
        let hidden = &self.preferences.read(cx).settings().hidden;
        let fits = |app: &&KnownApp| {
            !text.is_empty() && app.name.to_lowercase().contains(&text) && !hidden.contains(&app.id)
        };
        let apps = self.apps.iter().flatten().filter(fits);
        apps.take(MOST_FOUND).cloned().collect()
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        let main = if MAC { keys.platform } else { keys.control };
        match event.keystroke.key.as_str() {
            "tab" if keys.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "w" if main => window.remove_window(),
            "escape" if !matches!(self.view, View::Page(_)) => {
                self.show(View::Page(self.view.page()), window, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// What the switch for the questions means. It counts for coding agents as well.
fn about_questions(asks: bool) -> &'static str {
    match asks {
        true => {
            "Only what you already said word for word, and to whom, goes out without a question."
        }
        false => {
            "openctrl does what you say at once, also if it heard you wrong. What you did not ask for is left out. You are not asked \
             about a coding agent that uses openctrl over MCP either."
        }
    }
}

/// About chat apps and sites.
fn what_allowing_means(asks: bool) -> &'static str {
    match asks {
        true => {
            "What you ask for works in all of them. A coding agent that uses openctrl over MCP can read and use only what you allow \
             here, and openctrl still asks you before it sends."
        }
        false => {
            "What you ask for works in all of them. A coding agent that uses openctrl over MCP can read and use only what you allow \
             here, and it can send there without a question to you."
        }
    }
}

fn chat_apps(allowed: usize) -> String {
    match allowed {
        0 => "openctrl uses them for you like any other app. Coding agents may use none.".into(),
        count => {
            format!("openctrl uses them for you like any other app. Coding agents may use {count}.")
        }
    }
}

/// The site of an address, as a person means it: everything there, with and without "www".
fn site(text: &str) -> Option<String> {
    let address = Address::read(text.trim())?.ok()?;
    let host = address.host().to_lowercase();
    Some(host.strip_prefix("www.").unwrap_or(&host).to_string())
}

impl SettingsWindow {
    fn button(
        &self,
        label: impl Into<SharedString>,
        name: impl Into<SharedString>,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, window, cx| press(this, window, cx));
        Button::new(label, Kind::Quiet, &self.theme, press)
            .named(name)
            .in_window()
    }

    fn leads_to(
        &self,
        label: &'static str,
        name: &'static str,
        view: View,
        cx: &mut Context<Self>,
    ) -> Button {
        self.button(label, name, cx, move |this, window, cx| {
            this.show(view, window, cx)
        })
    }

    fn general(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let preferences = self.preferences.read(cx);
        let login = preferences.home().opens_at_login();
        let keep_visible = preferences.settings().keep_visible;
        let place = if MAC {
            "in the menu bar"
        } else {
            "next to the clock"
        };
        let login_switch = cx.listener(move |this, _, _, cx| {
            this.preferences
                .update(cx, |preferences, cx| preferences.open_at_login(!login, cx));
        });
        let visible_switch = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.keep_visible = !keep_visible);
        });
        let mut list = vec![
            row(
                "Open at login",
                format!("openctrl waits {place} until you call it."),
                theme,
                switch("Open at login", login, theme, login_switch),
            ),
            row(
                "Open the bar",
                shortcut::where_it_is(self.preferences.read(cx).settings().shortcut),
                theme,
                self.shortcut.clone(),
            ),
            row(
                "Stop",
                "From any app. This one can’t be changed.",
                theme,
                key_cap("esc esc".into(), false, theme),
            ),
            row(
                "Keep the bar visible",
                "Otherwise it goes away 6 seconds after the work is done.",
                theme,
                switch("Keep the bar visible", keep_visible, theme, visible_switch),
            ),
            row("Appearance", "", theme, self.appearance.clone()),
        ];
        if !self.permissions.is_empty() {
            let missing = self.permissions.iter().filter(|p| !p.granted).count();
            let text = match missing {
                0 => "All are allowed.".to_string(),
                1 => format!("1 of {} is missing.", self.permissions.len()),
                missing => format!("{missing} of {} are missing.", self.permissions.len()),
            };
            let show = self.leads_to("Show", "Show the permissions", View::Permissions, cx);
            list.push(row("Permissions", text, theme, show));
        }
        rows(list, theme)
    }

    fn safety(&self, cx: &mut Context<Self>) -> Div {
        let asks = self.preferences.read(cx).settings().asks;
        let change = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.asks = !asks);
        });
        let theme = &self.theme;
        let settings = self.preferences.read(cx).settings();
        let sites = settings.hidden.iter().filter(|entry| is_site(entry, self));
        let sites = sites.count();
        let apps = settings.hidden.len() - sites;
        let messengers = settings.messengers.len();
        let added = |count: usize| match count {
            0 => "You added none.".to_string(),
            count => format!("You added {count} more."),
        };
        let list = vec![
            row(
                "Apps openctrl stays out of",
                format!("Password managers and wallets, always. {}", added(apps)),
                theme,
                self.leads_to("Change", "Change the apps", View::HiddenApps, cx),
            ),
            row(
                "Sites openctrl stays out of",
                format!(
                    "Banks, investing, payments and crypto, always. {}",
                    added(sites)
                ),
                theme,
                self.leads_to("Change", "Change the sites", View::HiddenSites, cx),
            ),
            row(
                "Encrypted mail and messaging apps",
                chat_apps(messengers),
                theme,
                self.leads_to("Allow one", "Allow one", View::Messengers, cx),
            ),
        ];
        const NAME: &str = "Ask before paying, deleting and sending";
        let first = row(
            NAME,
            about_questions(asks),
            theme,
            switch(NAME, asks, theme, change),
        );
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(rows(vec![first], theme))
            .child(rows(list, theme))
    }

    fn privacy(&self, cx: &mut Context<Self>) -> Div {
        let hides = self.preferences.read(cx).settings().hides_from_others;
        let change = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.hides_from_others = !hides);
        });
        let theme = &self.theme;
        const HIDE: &str = "Hide openctrl while you share your screen";
        const SEEN: &str = "Others can see openctrl";
        let shared = match (CAN_HIDE_FROM_OTHERS, hides) {
            (false, _) => row(
                SEEN,
                "While you share the whole screen, they read what you ask and what openctrl answers. Share one window instead.",
                theme,
                div(),
            )
            .debug_selector(|| SEEN.into()),
            (true, hides) => {
                let text = match hides {
                    true => "It is missing in your own screenshots and recordings, too.",
                    false => "Others can read what you ask and what openctrl answers.",
                };
                row(HIDE, text, theme, switch(HIDE, hides, theme, change))
            }
        };
        let ai = self.preferences.read(cx).settings().ai.as_ref();
        let ai = match ai {
            Some(ai) => format!("Now that is {}.", ai.provider),
            None => "You have not chosen one yet.".into(),
        };
        let info = Icon::Info.draw(icon::SIZE, theme.text);
        let to_the_ai = notice(
            info.into_any_element(),
            "What openctrl sees goes only to the AI you chose",
            format!(
                "{ai} Keys, tokens, ID and card numbers are masked first. openctrl collects no usage data."
            ),
            theme,
        );
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(to_the_ai)
            .child(rows(vec![shared], theme))
    }

    fn hidden_apps(&self, cx: &mut Context<Self>) -> Div {
        let hidden = self.preferences.read(cx).settings().hidden.clone();
        let apps = hidden.into_iter().filter(|entry| !is_site(entry, self));
        let list = apps.map(|id| {
            let known = self.apps.iter().flatten().find(|app| app.id == id);
            let name = known.map_or(id.clone(), |app| app.name.clone());
            self.entry(name, id, cx)
        });
        let list = list.collect();
        let text = self.add.read(cx).text().to_string();
        let found = self.matching(&text, cx).into_iter().map(|app| {
            let name = format!("Add {}", app.name);
            let add = self.button("Add", name, cx, move |this, _, cx| {
                this.add.update(cx, |add, cx| add.clear(cx));
                this.put_in_list(app.id.clone(), cx);
            });
            row(app.name, "", &self.theme, add)
        });
        let found = found.collect();
        self.list_with_field("Password managers and wallets are always in it.", list)
            .child(rows(found, &self.theme))
    }

    fn hidden_sites(&self, cx: &mut Context<Self>) -> Div {
        let hidden = self.preferences.read(cx).settings().hidden.clone();
        let sites = hidden.into_iter().filter(|entry| is_site(entry, self));
        let list = sites.map(|site| self.entry(site.clone(), site, cx));
        let list = list.collect();
        self.list_with_field(
            "Banks, investing, payments and crypto are always in it.",
            list,
        )
    }

    fn usual_sites(&self, cx: &mut Context<Self>) -> Div {
        let sites = self.preferences.read(cx).settings().speech.sites.clone();
        let list = sites
            .into_iter()
            .map(|site| self.entry(site.clone(), site, cx));
        let list = list.collect();
        self.list_with_field(
            "If you say a name that sounds almost like one of these, this one opens.",
            list,
        )
    }

    fn entry(&self, name: String, entry: String, cx: &mut Context<Self>) -> Div {
        let remove = self.button(
            "Remove",
            format!("Remove {name}"),
            cx,
            move |this, _, cx| {
                let view = this.view;
                this.change(cx, |settings| {
                    view.list(settings).retain(|other| *other != entry)
                });
            },
        );
        row(name, "", &self.theme, remove)
    }

    fn list_with_field(&self, text: &'static str, list: Vec<Div>) -> Div {
        let theme = &self.theme;
        let wrong = self.wrong.clone().map(|wrong| {
            small(wrong, theme)
                .debug_selector(|| "wrong".into())
                .text_color(theme.danger)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(small(text, theme))
            .child(field(self.add.clone(), theme))
            .children(wrong)
            .child(rows(list, theme))
    }

    fn messengers(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let settings = self.preferences.read(cx).settings();
        let (on, asks) = (settings.messengers.clone(), settings.asks);
        let entry = |name: String, id: String| {
            let (label, on) = (name.clone(), on.contains(&id));
            let click = cx.listener(move |this, _, _, cx| {
                this.change(cx, |settings| {
                    settings.messengers.retain(|other| *other != id);
                    if !on {
                        settings.messengers.push(id.clone());
                    }
                });
            });
            row(name, "", theme, switch(label, on, theme, click))
        };
        let apps = self.apps.iter().flatten().filter(|app| app.messenger);
        let apps: Vec<_> = apps
            .map(|app| entry(app.name.clone(), app.id.clone()))
            .collect();
        let sites = messenger_sites().into_iter();
        let sites = sites.map(|host| entry(host.into(), host.into())).collect();
        let found = match (&self.apps, apps.is_empty()) {
            (None, _) => Some("Looking for them."),
            (_, true) => Some("There is none on this computer."),
            _ => None,
        };
        let found = found.map(|found| small(found, theme));
        let heading = |text: &'static str| {
            div()
                .pt(px(14.0))
                .text_size(px(14.0))
                .line_height(px(20.0))
                .font_weight(SEMIBOLD)
                .child(text)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .child(small(what_allowing_means(asks), theme))
            .child(heading("Apps"))
            .children(found)
            .child(rows(apps, theme))
            .child(heading("Websites"))
            .child(rows(sites, theme))
    }

    fn side(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let pages = Page::ALL.map(|page| {
            let selected = self.view.page() == page;
            let color = if selected { theme.text } else { theme.muted };
            let item = pressable(page.name(), page.name())
                .role(Role::Tab)
                .aria_selected(selected)
                .debug_selector(move || page.name().into())
                .h(px(32.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .text_size(px(14.0))
                .line_height(px(20.0))
                .when(selected, |item| item.bg(theme.key).font_weight(SEMIBOLD))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.show(View::Page(page), window, cx)),
                )
                .child(page.icon().draw(icon::SIZE, color))
                .child(page.name());
            reachable(item, &theme)
        });
        div()
            .w(px(196.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .pt(px(if MAC { 50.0 } else { 14.0 }))
            .px(px(10.0))
            .bg(theme.side)
            .border_r_1()
            .border_color(theme.line)
            .children(pages)
    }

    fn title(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let page = self.view.page();
        let back = (self.view != View::Page(page)).then(|| {
            let back = pressable("back", format!("Back to {}", page.name()))
                .debug_selector(|| "back".into())
                .size(px(26.0))
                .ml(px(-6.0)) // so that the arrow stands above the text below
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.0))
                .hover(|style| style.bg(theme.quiet))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.show(View::Page(page), window, cx)),
                )
                .child(Icon::Back.draw(icon::SIZE, theme.text));
            reachable(back, &theme)
        });
        div()
            .h(px(60.0))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.0))
            .children(back)
            .child(
                div()
                    .text_size(px(20.0))
                    .line_height(px(26.0))
                    .font_weight(FontWeight::BOLD)
                    .child(self.view.title()),
            )
    }
}

/// The list holds both. Ids of apps and hosts of sites look alike, so what is an app on this computer counts as one.
fn is_site(entry: &str, window: &SettingsWindow) -> bool {
    let known = window.apps.iter().flatten().any(|app| app.id == entry);
    !known && site(entry).as_deref() == Some(entry)
}

impl Render for SettingsWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let content = match self.view {
            View::Page(Page::General) => self.general(cx),
            View::Page(Page::Ai) => self.your_ai(cx),
            View::Page(Page::Mcp) => self.mcp(cx),
            View::Page(Page::Speech) => self.speech(cx),
            View::Page(Page::Saved) => self.saved(cx),
            View::Page(Page::Safety) => self.safety(cx),
            View::Page(Page::Privacy) => self.privacy(cx),
            View::Page(Page::Updates) => self.updates(cx),
            View::Permissions => {
                permission_rows(&self.permissions, None, &theme, &self.preferences, cx)
            }
            View::HiddenApps => self.hidden_apps(cx),
            View::HiddenSites => self.hidden_sites(cx),
            View::UsualSites => self.usual_sites(cx),
            View::Messengers => self.messengers(cx),
        };
        let problem = self.preferences.read(cx).problem().map(|problem| {
            let warning = Icon::Warning.draw(icon::SIZE, theme.warning);
            notice(
                warning.into_any_element(),
                "That was not saved",
                problem.to_string(),
                &theme,
            )
            .debug_selector(|| "problem".into())
            .mb(px(14.0))
        });
        div()
            .id("settings")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(self.side(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .pl(px(28.0))
                    .child(self.title(cx))
                    .child(
                        div()
                            .id("page")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.page)
                            .pr(px(28.0))
                            .pb(px(26.0))
                            .children(problem)
                            .child(content),
                    ),
            )
    }
}

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("openctrl settings".into()),
            appears_transparent: MAC, // Windows draws its own above the content
            traffic_light_position: Some(point(px(18.0), px(18.0))),
        }),
        is_resizable: false,
        ..Default::default()
    }
}

#[cfg(test)]
pub mod tests {
    use super::ai::{how_to_connect, limits};
    use super::*;
    use crate::home::Costs;
    use crate::home::tests::{FakeHome, FakeShortcuts};
    use crate::home::{AboutMicrophone, Commands, OpenAgain, SpeechModel, Understands};
    use crate::updates::NewVersion;
    use crate::updates::tests::{FakeUpdater, new_version, updates};
    use gpui::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext, WindowHandle};
    use openctrl_core::ai::Thought;
    use openctrl_core::hold::HoldKey;
    use openctrl_core::settings::{Keys, Settings, SpeechBy};
    use std::rc::Rc;

    pub(in crate::settings) struct Desk {
        pub home: Rc<FakeHome>,
        updater: Rc<FakeUpdater>,
        pub preferences: Entity<Preferences>,
        pub window: WindowHandle<SettingsWindow>,
    }

    pub fn known_apps() -> Vec<KnownApp> {
        let app = |name: &str, messenger| KnownApp {
            id: format!("com.example.{}", name.to_lowercase()),
            name: name.into(),
            messenger,
        };
        vec![
            app("Calendar", false),
            app("Diary", false),
            app("Letters", true),
        ]
    }

    impl Desk {
        pub fn new(cx: &mut TestAppContext) -> Desk {
            Desk::with(FakeUpdater::default(), cx)
        }

        fn with(updater: FakeUpdater, cx: &mut TestAppContext) -> Desk {
            let home = Rc::new(FakeHome {
                known: known_apps(),
                ..FakeHome::default()
            });
            let shortcuts = Box::new(FakeShortcuts {
                taken: Some(Keys::ControlAltSpace),
                ..FakeShortcuts::default()
            });
            let for_window = home.clone();
            let preferences = cx.new(|_| Preferences::new(for_window, shortcuts));
            let updater = Rc::new(updater);
            let (shown, for_updates) = (preferences.clone(), updater.clone());
            let window = cx.add_window(|window, cx| {
                let updates = updates(for_updates, &shown, cx);
                SettingsWindow::new(shown, updates, window, cx)
            });
            cx.run_until_parked();
            Desk {
                home,
                updater,
                preferences,
                window,
            }
        }

        pub fn view<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            VisualTestContext::from_window(self.window.into(), cx).into_mut()
        }

        pub fn click(&self, name: &'static str, cx: &mut TestAppContext) {
            let view = self.view(cx);
            let place = view.debug_bounds(name).expect(name).center();
            view.simulate_click(place, Modifiers::none());
            view.run_until_parked();
        }

        pub fn shows(&self, name: &'static str, cx: &mut TestAppContext) -> bool {
            self.view(cx).debug_bounds(name).is_some()
        }

        pub fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(AnyWindowHandle::from(self.window), keys);
        }

        pub fn write(&self, text: &str, cx: &mut TestAppContext) {
            cx.simulate_input(self.window.into(), text);
            cx.run_until_parked();
        }

        fn did(&self) -> Vec<&'static str> {
            self.updater.did.lock().unwrap().clone()
        }

        pub fn settings(&self, cx: &TestAppContext) -> Settings {
            self.preferences
                .read_with(cx, |preferences, _| preferences.settings().clone())
        }

        fn problem(&self, cx: &TestAppContext) -> Option<String> {
            self.preferences
                .read_with(cx, |preferences, _| preferences.problem().map(String::from))
        }
    }

    #[gpui::test]
    fn a_switch_changes_the_setting_and_it_is_kept(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Keep the bar visible", cx);
        assert!(desk.settings(cx).keep_visible);
        assert!(desk.home.kept.borrow().last().unwrap().keep_visible);
        desk.click("Open at login", cx);
        assert!(desk.home.login.get());
    }

    #[gpui::test]
    fn what_cannot_be_kept_goes_back_and_says_why(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.home.refuses.set(true);
        desk.click("Keep the bar visible", cx);
        assert!(!desk.settings(cx).keep_visible);
        assert!(desk.shows("problem", cx));
        desk.home.refuses.set(false);
        desk.click("Keep the bar visible", cx);
        assert!(!desk.shows("problem", cx));
    }

    #[gpui::test]
    fn keys_that_another_app_uses_are_not_taken(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Open the bar", cx);
        desk.click(shortcut::short_name(Keys::ControlAltSpace), cx);
        assert_eq!(desk.settings(cx).shortcut, Keys::AltSpace);
        let name = shortcut::name(Keys::ControlAltSpace);
        assert!(desk.problem(cx).unwrap().contains(name));
        let shown = |window: &SettingsWindow, cx: &gpui::App| window.shortcut.read(cx).chosen();
        let shown = desk.window.read_with(cx, shown).unwrap();
        assert_eq!(shown, Some(0), "the menu shows the keys that work");

        desk.click("Open the bar", cx);
        desk.click(shortcut::short_name(Keys::ShiftAltSpace), cx);
        assert_eq!(desk.settings(cx).shortcut, Keys::ShiftAltSpace);
        assert_eq!(desk.problem(cx), None);
    }

    #[gpui::test]
    fn who_allowed_the_screen_can_open_openctrl_again(cx: &mut TestAppContext) {
        const AGAIN: &str = "Open openctrl again";
        let desk = Desk::new(cx);
        let wanted = Rc::new(std::cell::Cell::new(0));
        let count = wanted.clone();
        cx.update(|cx| {
            let hear = move |_, _: &OpenAgain, _: &mut App| count.set(count.get() + 1);
            cx.subscribe(&desk.preferences, hear).detach();
        });
        desk.click("Show the permissions", cx);
        assert!(!desk.shows(AGAIN, cx));
        desk.click("Allow See the screen", cx);
        assert_eq!(*desk.home.asked.borrow(), [2]);
        desk.click(AGAIN, cx);
        assert_eq!(wanted.get(), 1);
        let refuse = |preferences: &mut Preferences, cx: &mut Context<Preferences>| {
            preferences.set_not_again(Some("A task still runs."), cx);
        };
        desk.preferences.update(cx, refuse);
        cx.run_until_parked();
        assert!(desk.shows("not again", cx) && desk.shows(AGAIN, cx));
        // The next time that somebody looks here, that is long over.
        desk.click("General", cx);
        desk.click("Show the permissions", cx);
        assert!(!desk.shows("not again", cx) && desk.shows(AGAIN, cx));
    }

    #[gpui::test]
    fn a_new_version_is_offered_and_installed(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            finds: Ok(Some(new_version())),
            ..FakeUpdater::default()
        };
        let desk = Desk::with(updater, cx);
        desk.click("Updates", cx);
        assert!(!desk.shows("Update and reopen", cx));
        desk.click("Check now", cx);
        assert!(desk.shows("Update and reopen", cx));
        desk.click("Not now", cx);
        assert!(!desk.shows("Update and reopen", cx));
        desk.click("Check now", cx);
        assert_eq!(desk.did(), ["look", "look"]);
        desk.click("Update and reopen", cx);
        assert_eq!(desk.did(), ["look", "look", "install", "hand over"]);
    }

    /// What a person should know before they update often stands at the end.
    #[gpui::test]
    fn the_rest_of_long_notes_is_one_click_away(cx: &mut TestAppContext) {
        const MORE: &str = "More on the download page";
        let with_notes = |notes: String, cx: &mut TestAppContext| {
            let updater = FakeUpdater {
                finds: Ok(Some(NewVersion {
                    notes,
                    ..new_version()
                })),
                ..FakeUpdater::default()
            };
            let desk = Desk::with(updater, cx);
            desk.click("Updates", cx);
            desk.click("Check now", cx);
            desk
        };
        let desk = with_notes("- **Faster.** Much.".into(), cx);
        assert!(!desk.shows(MORE, cx));
        let desk = with_notes("- **Faster.** Much.\n".repeat(60), cx);
        desk.click(MORE, cx);
        assert_eq!(desk.did(), ["look", "page"]);
        assert!(desk.shows("Update and reopen", cx), "it is still offered");
    }

    #[gpui::test]
    fn after_a_problem_there_is_another_way(cx: &mut TestAppContext) {
        let updater = FakeUpdater {
            finds: Err("Are you online?".into()),
            ..FakeUpdater::default()
        };
        let desk = Desk::with(updater, cx);
        desk.click("Updates", cx);
        desk.click("Check now", cx);
        desk.click("Open the download page", cx);
        assert_eq!(desk.did(), ["look", "page"]);
    }

    #[gpui::test]
    fn the_daily_look_can_be_turned_off(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Updates", cx);
        desk.click("Check once a day", cx);
        assert!(!desk.settings(cx).check_for_updates);
    }

    #[gpui::test]
    fn light_and_dark_can_be_chosen(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Appearance", cx);
        desk.click("Dark", cx);
        assert_eq!(desk.settings(cx).appearance, Appearance::Dark);
        let theme = desk.window.read_with(cx, |window, _| window.theme).unwrap();
        assert_eq!(theme.surface, Theme::new(true, None).surface);
    }

    #[gpui::test]
    fn a_site_is_added_as_a_person_means_it_and_only_once(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        desk.click("Change the sites", cx);
        desk.write("https://www.Example.org/diary?day=1", cx);
        desk.keys("enter", cx);
        desk.write("example.org", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.settings(cx).hidden, ["example.org"]);
        assert!(!desk.shows("wrong", cx));

        desk.write("my bank", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.settings(cx).hidden, ["example.org"]);
        assert!(desk.shows("wrong", cx));

        desk.click("Remove example.org", cx);
        assert!(desk.settings(cx).hidden.is_empty());
    }

    #[gpui::test]
    fn a_site_that_is_said_often_is_in_a_list_of_its_own(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        desk.click("Change the sites you say often", cx);
        desk.write("https://www.Example.org/diary?day=1", cx);
        desk.keys("enter", cx);
        desk.write("my site", cx);
        desk.keys("enter", cx);
        assert!(desk.shows("wrong", cx));
        assert_eq!(desk.settings(cx).speech.sites, ["example.org"]);
        assert!(desk.settings(cx).hidden.is_empty());
        desk.click("Remove example.org", cx);
        assert!(desk.settings(cx).speech.sites.is_empty());
    }

    #[gpui::test]
    fn an_app_is_found_by_its_name_and_added(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        desk.click("Change the apps", cx);
        desk.write("dia", cx);
        assert!(!desk.shows("Add Calendar", cx));
        desk.click("Add Diary", cx);
        assert_eq!(desk.settings(cx).hidden, ["com.example.diary"]);
        assert!(!desk.shows("Add Diary", cx));

        desk.write("cal", cx);
        desk.keys("enter", cx);
        let both = ["com.example.diary", "com.example.calendar"];
        assert_eq!(desk.settings(cx).hidden, both);
        desk.click("Remove Diary", cx);
        assert_eq!(desk.settings(cx).hidden, ["com.example.calendar"]);
    }

    #[gpui::test]
    fn saved_tasks_can_be_deleted_one_by_one_and_all_at_once(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Saved tasks", cx);
        assert!(!desk.shows("Delete all saved tasks", cx));
        let task = |words: &str| SavedTask {
            words: words.into(),
            about: "2 steps. Last used today.".into(),
        };
        let tasks = [
            "Turn on the light",
            "Export harbour.png as a PDF",
            "Open my notes",
        ];
        *desk.home.saved.borrow_mut() = tasks.map(task).into();
        desk.click("Safety", cx);
        desk.click("Saved tasks", cx);
        desk.click("Delete Turn on the light", cx);
        assert!(!desk.shows("Delete Turn on the light", cx));
        assert!(desk.shows("Delete Open my notes", cx));
        let left = |desk: &Desk| desk.home.saved.borrow().len();
        assert_eq!(left(&desk), 2);

        desk.home.refuses.set(true);
        desk.click("Delete all saved tasks", cx);
        assert_eq!(desk.problem(cx).as_deref(), Some("The disk is full."));
        assert!(desk.shows("Delete Open my notes", cx));
        desk.home.refuses.set(false);
        desk.click("Delete all saved tasks", cx);
        assert_eq!(left(&desk), 0);
        assert!(!desk.shows("Delete all saved tasks", cx));
    }

    #[gpui::test]
    fn saving_tasks_can_be_turned_off(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        assert!(desk.settings(cx).learn);
        desk.click("Saved tasks", cx);
        desk.click("Do them again without the AI", cx);
        assert!(!desk.settings(cx).learn);
    }

    #[gpui::test]
    fn a_messenger_is_allowed_one_by_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        desk.click("Allow one", cx);
        assert!(!desk.shows("Calendar", cx));
        desk.click("Letters", cx);
        assert_eq!(desk.settings(cx).messengers, ["com.example.letters"]);
        desk.click("Letters", cx);
        assert!(desk.settings(cx).messengers.is_empty());
    }

    #[gpui::test]
    fn a_permission_that_was_just_allowed_shows_by_itself(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.home.granted.set([true, false, false]);
        desk.click("Show the permissions", cx);
        desk.click("Allow Notice Esc and the mouse", cx);
        assert_eq!(*desk.home.asked.borrow(), [1]);
        desk.home.granted.set([true, true, false]);
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
        assert!(!desk.shows("Allow Notice Esc and the mouse", cx));
        assert!(desk.shows("Allow See the screen", cx));
    }

    #[gpui::test]
    fn everything_can_be_reached_without_a_mouse(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        // All pages, and then the first control.
        desk.keys(&"tab ".repeat(Page::ALL.len() + 1), cx);
        let window = AnyWindowHandle::from(desk.window);
        let press = |cx: &mut TestAppContext| {
            // Letting go of the key is what presses the control.
            let keystroke = gpui::Keystroke::parse("space").unwrap();
            let view = VisualTestContext::from_window(window, cx).into_mut();
            view.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            });
            view.simulate_event(gpui::KeyUpEvent { keystroke });
            view.run_until_parked();
        };
        press(cx);
        assert!(desk.home.login.get());
        // Back to the second page.
        desk.keys(&"shift-tab ".repeat(Page::ALL.len() - 1), cx);
        press(cx);
        let view = desk.window.read_with(cx, |window, _| window.view).unwrap();
        assert_eq!(view, View::Page(Page::ALL[1]));
    }

    #[test]
    fn only_a_site_is_a_site() {
        for (text, host) in [
            ("example.org", Some("example.org")),
            (" WWW.example.org ", Some("example.org")),
            ("http://news.example.org:80/a", Some("news.example.org")),
            ("example", None),
            ("two words", None),
            ("", None),
        ] {
            assert_eq!(site(text).as_deref(), host, "{text:?}");
        }
    }

    #[gpui::test]
    fn the_daily_limit_can_be_changed_and_taken_away(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Your AI", cx);
        desk.click("Daily limit", cx);
        desk.click("$10.00", cx);
        assert_eq!(desk.settings(cx).daily_limit, Some(1000));
        desk.click("Daily limit", cx);
        desk.click("No limit", cx);
        assert_eq!(desk.settings(cx).daily_limit, None);
    }

    #[gpui::test]
    fn the_person_can_choose_how_long_the_ai_thinks(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Your AI", cx);
        assert_eq!(desk.settings(cx).thinks, None);
        desk.click("Effort", cx);
        desk.click("Extra high", cx);
        assert_eq!(desk.settings(cx).thinks, Some(Thought::VeryMuch));
        desk.click("Effort", cx);
        desk.click("Automatic", cx);
        assert_eq!(desk.settings(cx).thinks, None);
    }

    #[gpui::test]
    fn an_effort_that_was_chosen_by_voice_is_shown(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let shown = |cx: &TestAppContext| {
            let shown = desk
                .window
                .read_with(cx, |window, cx| window.effort.read(cx).chosen_name());
            shown.unwrap().unwrap()
        };
        assert_eq!(shown(cx), "Automatic");
        desk.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.thinks = Some(Thought::Most), cx);
        });
        cx.run_until_parked();
        assert_eq!(shown(cx), "Max");
    }

    /// Otherwise a person would wait for something that never comes.
    #[gpui::test]
    fn nobody_is_promised_an_effort_that_the_ai_does_not_know(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let about = |cx: &TestAppContext| {
            let about = desk
                .window
                .read_with(cx, |window, cx| window.about_effort(cx));
            about.unwrap()
        };
        let automatic = about(cx);
        assert!(automatic.contains("openctrl decides"));
        let change = |change: fn(&mut Settings), cx: &mut TestAppContext| {
            desk.preferences
                .update(cx, |preferences, cx| preferences.change(change, cx));
        };
        desk.home.fixed_effort.set(true);
        assert_eq!(about(cx), automatic, "nobody chose a service yet");
        change(|settings| settings.ai = Some(some_ai()), cx);
        assert!(about(cx).contains("doesn’t let openctrl choose"));
        desk.home.fixed_effort.set(false);
        change(|settings| settings.thinks = Some(Thought::Most), cx);
        assert!(about(cx).contains("slower"));
    }

    /// The bill would be a surprise.
    #[gpui::test]
    fn no_limit_is_promised_that_openctrl_cannot_hold(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let about = |cx: &TestAppContext| {
            let about = desk
                .window
                .read_with(cx, |window, cx| window.about_limit(cx));
            about.unwrap()
        };
        let promise = "$0.42 used today. openctrl asks before going over.";
        assert_eq!(about(cx), promise);
        desk.home.costs.set(Costs::Unknown);
        assert_eq!(about(cx), promise, "nobody chose a service yet");
        let change = |change: fn(&mut Settings), cx: &mut TestAppContext| {
            desk.preferences
                .update(cx, |preferences, cx| preferences.change(change, cx));
        };
        change(|settings| settings.ai = Some(some_ai()), cx);
        let unknown = instead_of_a_limit(Costs::Unknown).unwrap();
        assert_eq!(about(cx), unknown);
        change(|settings| settings.daily_limit = None, cx);
        assert_eq!(about(cx), unknown, "nothing is certain without one either");
        desk.home.costs.set(Costs::InPlan);
        assert_eq!(Some(&*about(cx)), instead_of_a_limit(Costs::InPlan));
        desk.home.costs.set(Costs::Known);
        assert_eq!(about(cx), "$0.42 used today. openctrl does not ask.");
    }

    #[gpui::test]
    fn a_limit_from_the_file_is_shown_as_it_is(cx: &mut TestAppContext) {
        assert_eq!(
            limits(Some(750)),
            [100, 200, 500, 750, 1000, 2000, 5000]
                .map(Some)
                .into_iter()
                .chain([None])
                .collect::<Vec<_>>()
        );
        assert_eq!(limits(None).len(), 7);
        let desk = Desk::new(cx);
        assert!(!desk.shows("No limit", cx));
    }

    #[gpui::test]
    fn agents_come_in_only_after_they_were_switched_on(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Your AI", cx);
        assert!(!desk.shows("MCP server for coding agents", cx));
        desk.click("MCP", cx);
        assert!(!desk.settings(cx).agents);
        assert!(!desk.shows("Copy MCP command for Agent One", cx));
        desk.click("MCP server for coding agents", cx);
        assert!(desk.settings(cx).agents);
        let copied = |cx: &mut TestAppContext| {
            let item = cx.read_from_clipboard().and_then(|item| item.text());
            item.unwrap_or_default()
        };
        desk.click("Copy MCP command for Agent Two", cx);
        assert_eq!(copied(cx), "agent two add openctrl");
        desk.click("Copy MCP setup for Any other app", cx);
        assert_eq!(copied(cx), "a setup with openctrl");
    }

    /// One goes into a terminal, the other into the settings of an app.
    #[test]
    fn it_says_where_the_copied_text_belongs() {
        let line = Connects::Line(String::new());
        let setup = Connects::Setup(String::new());
        for (how, place) in [(line, "terminal"), (setup, "MCP settings")] {
            for copied in [false, true] {
                let text = how_to_connect(&how, copied);
                assert!(text.contains(place), "{text}");
                assert_eq!(text.starts_with("Copied."), copied, "{text}");
            }
        }
    }

    #[gpui::test]
    fn no_service_is_asked_before_the_page_is_open(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.ai = Some(some_ai()), cx);
        });
        cx.run_until_parked();
        assert!(desk.home.tried.borrow().is_empty());
    }

    #[cfg(target_os = "macos")] // only there, pictures are drawn
    impl SettingsWindow {
        pub fn search_model(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
            self.ai
                .update(cx, |ai, cx| ai.search_for_test(text, window, cx));
        }
    }

    fn some_ai() -> openctrl_core::settings::AiChoice {
        openctrl_core::settings::AiChoice {
            provider: "Big AI".into(),
            address: None,
            model: "small".into(),
        }
    }

    fn speech(model: SpeechModel, cx: &mut TestAppContext) -> Desk {
        let desk = Desk::new(cx);
        desk.home.speech.borrow_mut().model = model;
        desk.click("Speech", cx);
        desk
    }

    fn look_again(cx: &mut TestAppContext) {
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn what_understands_speech_is_loaded_and_deleted_again(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Missing { size: 1, here: 0 }, cx);
        desk.click("Download", cx);
        assert!(
            desk.shows("Stop loading", cx),
            "at once, not a second later"
        );
        desk.click("Stop loading", cx);
        assert!(desk.shows("Go on", cx));
        desk.click("Go on", cx);
        desk.home.speech.borrow_mut().model = SpeechModel::Ready;
        assert!(!desk.shows("Delete what was loaded", cx));
        look_again(cx);
        desk.click("Delete what was loaded", cx);
        let did = desk.home.about_speech.borrow().clone();
        assert_eq!(did, ["load", "stop", "load", "delete"]);
        let in_use = SpeechModel::NotDeleted("The files are in use.".into());
        desk.home.speech.borrow_mut().model = in_use;
        look_again(cx);
        desk.click("Delete what was loaded", cx);
        assert_eq!(desk.home.about_speech.borrow().last(), Some(&"delete"));
    }

    /// Whoever loads the wrong one pays for it twice, and the first one hears only nonsense.
    #[gpui::test]
    fn it_is_known_what_language_is_loaded_before_that(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Speech", cx);
        const ENGLISH: &str = "464 MB to load once, for English only. If you want to speak another language, choose it first.";
        const ONE: &str = "For Indian languages mixed with English choose Sarvam above.";
        assert!(desk.shows(ONE, cx));
        assert!(desk.shows(ENGLISH, cx));
        let mut top = |name: &'static str| desk.view(cx).debug_bounds(name).expect(name).top();
        assert!(top("What understands speech") < top("Language"));
        assert!(top("Language") < top("Download"));
        const TWO: &str = "464 MB to load once, for Hindi, Marathi and Urdu.";
        const MANY: &str = "464 MB to load once, for Hindi and 7 other languages, English too.";
        const FEW: &str = "Open, close, stop and everyday commands such as louder or scroll down work without AI, the \
                           others in English only. For Indian languages mixed with English choose Sarvam above.";
        const NOTHING: &str = "Short commands without AI work in English only.";
        let many = ["English", "B", "C", "D", "E", "F", "G"];
        for (others, commands, texts) in [
            (&["Marathi", "Urdu"][..], Commands::Few, [TWO, FEW]),
            (&many, Commands::Nothing, [MANY, NOTHING]),
        ] {
            assert!(!texts.iter().any(|text| desk.shows(text, cx)));
            desk.home.speech.borrow_mut().understands = Some(Understands {
                language: "Hindi".into(),
                others: others.iter().map(|&name| name.into()).collect(),
                commands,
            });
            look_again(cx);
            for text in texts {
                assert!(desk.shows(text, cx), "{text}");
            }
        }
    }

    #[gpui::test]
    fn what_came_with_openctrl_is_ready_and_cannot_be_deleted(cx: &mut TestAppContext) {
        const BUTTONS: [&str; 4] = ["Download", "Go on", "Try again", "Delete what was loaded"];
        let desk = speech(SpeechModel::BuiltIn { more: false }, cx);
        assert!(desk.shows(
            "Ready, also without the internet. It came with openctrl.",
            cx
        ));
        assert!(desk.shows("Listen while the bar is open", cx));
        assert!(!BUTTONS.iter().any(|button| desk.shows(button, cx)));
        // Whoever loaded something for another language would otherwise have to choose that language to get rid of it.
        desk.home.speech.borrow_mut().model = SpeechModel::BuiltIn { more: true };
        look_again(cx);
        desk.click("Delete what was loaded", cx);
        assert_eq!(*desk.home.about_speech.borrow(), ["delete"]);
        desk.home.speech.borrow_mut().keys_allowed = false;
        look_again(cx);
        assert!(!desk.shows(
            "Ready, also without the internet. It came with openctrl.",
            cx
        ));
    }

    #[gpui::test]
    fn a_larger_model_can_be_loaded_instead(cx: &mut TestAppContext) {
        const LOAD: &str = "Load the larger model";
        const ABOUT: &str = "464 MB to load once. Try it if openctrl often misunderstands you.";
        let desk = speech(SpeechModel::BuiltIn { more: false }, cx);
        assert!(!desk.shows(LOAD, cx) && !desk.shows("A larger model", cx));
        let size = 463_945_051;
        let set = |state| desk.home.speech.borrow_mut().larger = state;
        set(Some(SpeechModel::Missing { size, here: 0 }));
        look_again(cx);
        assert!(desk.shows(ABOUT, cx));
        desk.click(LOAD, cx);
        assert!(
            desk.shows("0 % is here.", cx),
            "at once, not a second later"
        );
        assert!(
            desk.shows("Listen while the bar is open", cx),
            "the small one still works"
        );
        desk.click("Stop loading", cx);
        set(Some(SpeechModel::Missing {
            size,
            here: size / 2,
        }));
        look_again(cx);
        assert!(desk.shows("232 of 464 MB are here.", cx));
        desk.click(LOAD, cx);
        set(Some(SpeechModel::Failed("Are you online?".into())));
        look_again(cx);
        assert!(desk.shows("Are you online?", cx));
        desk.click(LOAD, cx);
        let load = "load the larger one";
        let did = desk.home.about_speech.borrow().clone();
        assert_eq!(did, [load, "stop", load, load]);
    }

    #[gpui::test]
    fn whoever_wears_a_headset_reads_which_microphone_hears_them(cx: &mut TestAppContext) {
        const INSTEAD: &str = "Uses “Built-in”, so that the music in your headset stays good. To speak into the headset, \
                               choose it here.";
        const ONLY: &str = "Your music sounds worse while openctrl listens.";
        let desk = speech(SpeechModel::Ready, cx);
        assert!(!desk.shows(INSTEAD, cx) && !desk.shows(ONLY, cx));
        let instead = AboutMicrophone::InsteadOfHeadset("Built-in".into());
        for (about, text) in [(instead, INSTEAD), (AboutMicrophone::OnlyHeadset, ONLY)] {
            desk.home.speech.borrow_mut().about_microphone = Some(about);
            look_again(cx);
            assert!(desk.shows(text, cx), "{text}");
        }
    }

    #[gpui::test]
    fn a_download_that_failed_can_be_tried_again(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Failed("Are you online?".into()), cx);
        desk.click("Try again", cx);
        assert_eq!(*desk.home.about_speech.borrow(), ["load"]);
    }

    #[gpui::test]
    fn nothing_can_be_loaded_where_it_would_be_of_no_use(cx: &mut TestAppContext) {
        for model in [SpeechModel::Never, SpeechModel::NoLanguage] {
            let desk = speech(model, cx);
            for button in ["Download", "Go on", "Try again", "Delete what was loaded"] {
                assert!(!desk.shows(button, cx), "{button}");
            }
        }
    }

    #[gpui::test]
    fn the_key_for_a_field_can_be_another_one_or_none(cx: &mut TestAppContext) {
        const PICK: &str = "Speak into any text field";
        let desk = speech(SpeechModel::Ready, cx);
        desk.click(PICK, cx);
        desk.click(shortcut::hold_name(HoldKey::RightAlt), cx);
        assert_eq!(desk.settings(cx).speech.key, Some(HoldKey::RightAlt));
        assert!(!desk.settings(cx).speech.only_bar);
        desk.click(PICK, cx);
        desk.click("Off", cx);
        assert!(desk.settings(cx).speech.only_bar);
        desk.click(PICK, cx);
        desk.click(shortcut::hold_name(HoldKey::RightCommand), cx);
        let speech = desk.settings(cx).speech;
        assert_eq!(
            (speech.key, speech.only_bar),
            (Some(HoldKey::RightCommand), false)
        );
    }

    /// Otherwise everybody in a meeting reads what they ask and what openctrl answers.
    #[gpui::test]
    fn a_person_hears_who_sees_openctrl_on_a_shared_screen(cx: &mut TestAppContext) {
        const SWITCH: &str = "Hide openctrl while you share your screen";
        let desk = Desk::new(cx);
        desk.click("Privacy", cx);
        assert!(desk.settings(cx).hides_from_others);
        if !cfg!(windows) {
            assert!(!desk.shows(SWITCH, cx), "nothing that does not work");
            assert!(desk.shows("Others can see openctrl", cx));
            return;
        }
        desk.click(SWITCH, cx);
        assert!(!desk.settings(cx).hides_from_others);
        desk.click(SWITCH, cx);
        assert!(desk.settings(cx).hides_from_others);
    }

    #[gpui::test]
    fn a_person_can_switch_the_questions_on(cx: &mut TestAppContext) {
        const SWITCH: &str = "Ask before paying, deleting and sending";
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        assert!(!desk.settings(cx).asks);
        desk.click(SWITCH, cx);
        assert!(desk.settings(cx).asks);
        desk.click(SWITCH, cx);
        assert!(!desk.settings(cx).asks);
    }

    #[gpui::test]
    fn spoken_commands_start_at_once_unless_the_person_wants_to_read_them_first(
        cx: &mut TestAppContext,
    ) {
        let desk = speech(SpeechModel::Ready, cx);
        assert!(desk.settings(cx).speech.start_at_once);
        desk.click("Start when you let go", cx);
        assert!(!desk.settings(cx).speech.start_at_once);
        desk.click("Start when you let go", cx);
        assert!(desk.settings(cx).speech.start_at_once);
    }

    /// Nobody can listen before that, so the switch would promise too much.
    #[gpui::test]
    fn listening_without_a_key_is_a_choice_for_whoever_can_be_understood(cx: &mut TestAppContext) {
        const SWITCH: &str = "Listen while the bar is open";
        let missing = SpeechModel::Missing { size: 9, here: 0 };
        assert!(!speech(missing, cx).shows(SWITCH, cx));
    }

    #[gpui::test]
    fn listening_without_a_key_can_be_turned_off_and_on(cx: &mut TestAppContext) {
        const SWITCH: &str = "Listen while the bar is open";
        let desk = speech(SpeechModel::Ready, cx);
        assert!(desk.settings(cx).speech.hands_free);
        // A click on the microphone in the bar listens also without the switch.
        let when =
            "only while you hold the key, the bar shows that it listens, or a recording runs";
        assert!(desk.shows(when, cx));
        desk.click(SWITCH, cx);
        assert!(!desk.settings(cx).speech.hands_free);
        desk.click(SWITCH, cx);
        assert!(desk.settings(cx).speech.hands_free);
    }

    /// Nobody may be surprised by a microphone that is on all day.
    #[gpui::test]
    fn listening_for_its_name_is_off_at_first_and_says_what_it_means(cx: &mut TestAppContext) {
        const SWITCH: &str = "Listen for its name";
        let desk = speech(SpeechModel::Ready, cx);
        assert!(!desk.settings(cx).speech.wakes);
        let only =
            "only while you hold the key, the bar shows that it listens, or a recording runs";
        let always = "for its name all the time, and for the rest while you hold the key, the bar shows that it listens, or a recording runs";
        assert!(desk.shows(only, cx) && !desk.shows(always, cx));
        desk.click(SWITCH, cx);
        assert!(desk.settings(cx).speech.wakes);
        assert!(desk.shows(always, cx) && !desk.shows(only, cx));
        desk.click(SWITCH, cx);
        assert!(!desk.settings(cx).speech.wakes);
    }

    #[gpui::test]
    fn a_service_never_hears_what_was_said_before_the_name(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        desk.home.speech.borrow_mut().service.has_key = true;
        desk.preferences.update(cx, |preferences, cx| {
            let change = |settings: &mut Settings| {
                settings.speech.by = SpeechBy::Sarvam;
                settings.speech.wakes = true;
            };
            preferences.change(change, cx);
        });
        look_again(cx);
        assert!(desk.shows("goes to the service, but not the name", cx));
    }

    #[gpui::test]
    fn without_the_small_model_nobody_can_choose_its_name(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        desk.home.speech.borrow_mut().can_wake = false;
        look_again(cx);
        assert!(!desk.shows("Listen for its name", cx));
        assert!(desk.shows("Listen while the bar is open", cx));
    }

    #[gpui::test]
    fn microphone_and_language_can_be_those_of_the_system_again(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        desk.click("Microphone", cx);
        desk.click("Headset", cx);
        assert_eq!(
            desk.settings(cx).speech.microphone.as_deref(),
            Some("cable")
        );
        desk.click("Microphone", cx);
        desk.click("Like the system", cx);
        assert_eq!(desk.settings(cx).speech.microphone, None);
        desk.click("Language", cx);
        desk.click("Hindi", cx);
        assert_eq!(desk.settings(cx).speech.language.as_deref(), Some("hi-IN"));
        desk.click("Language", cx);
        desk.click("Like the system: English", cx);
        assert_eq!(desk.settings(cx).speech.language, None);
    }

    #[gpui::test]
    fn a_microphone_that_is_not_connected_stays_chosen(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        desk.click("Microphone", cx);
        desk.click("Headset", cx);
        desk.home.speech.borrow_mut().microphones.pop();
        look_again(cx);
        let chosen = |window: &SettingsWindow, cx: &gpui::App| {
            window.speech.microphone.read(cx).chosen_name()
        };
        let chosen = desk.window.read_with(cx, chosen).unwrap();
        assert_eq!(chosen.as_deref(), Some("The one you chose (not connected)"));
        assert_eq!(
            desk.settings(cx).speech.microphone.as_deref(),
            Some("cable")
        );
    }

    #[gpui::test]
    fn the_microphone_is_asked_for_only_if_it_is_not_allowed(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        assert!(!desk.shows("Allow the microphone", cx));
        desk.home.speech.borrow_mut().microphone_allowed = false;
        look_again(cx);
        desk.click("Allow the microphone", cx);
        assert_eq!(*desk.home.about_speech.borrow(), ["microphone"]);
    }

    /// Holding the key does nothing without it, and nobody would know why.
    #[gpui::test]
    fn speaking_is_not_called_ready_while_nobody_notices_the_key(cx: &mut TestAppContext) {
        const READY: &str = "Ready, also without the internet.";
        let desk = speech(SpeechModel::Ready, cx);
        assert!(!desk.shows("Allow noticing the key", cx));
        assert!(desk.shows(READY, cx));
        desk.home.speech.borrow_mut().keys_allowed = false;
        look_again(cx);
        assert!(!desk.shows(READY, cx));
        assert!(
            desk.shows("Delete what was loaded", cx),
            "it is loaded all the same"
        );
        desk.click("Allow noticing the key", cx);
        assert_eq!(*desk.home.about_speech.borrow(), ["keys"]);
        desk.home.speech.borrow_mut().keys_allowed = true;
        look_again(cx);
        assert!(!desk.shows("Allow noticing the key", cx) && desk.shows(READY, cx));
    }

    fn with_service(cx: &mut TestAppContext) -> Desk {
        let desk = speech(SpeechModel::Ready, cx);
        desk.click("What understands speech", cx);
        desk.click("Sarvam, for Indian languages", cx);
        desk
    }

    /// A voice cannot be masked before it leaves the computer.
    #[gpui::test]
    fn whoever_chooses_a_service_reads_where_the_voice_goes(cx: &mut TestAppContext) {
        let desk = speech(SpeechModel::Ready, cx);
        assert_eq!(desk.settings(cx).speech.by, SpeechBy::ThisComputer);
        assert!(!desk.shows("goes to the service", cx));
        let desk = with_service(cx);
        assert_eq!(desk.settings(cx).speech.by, SpeechBy::Sarvam);
        assert!(desk.shows("goes to the service", cx));
        assert!(!desk.shows("Delete what was loaded", cx), "it is not used");
        desk.click("What understands speech", cx);
        desk.click("This computer", cx);
        assert_eq!(desk.settings(cx).speech.by, SpeechBy::ThisComputer);
        assert!(!desk.shows("goes to the service", cx));
    }

    #[gpui::test]
    fn the_key_for_speech_counts_only_if_the_service_takes_it(cx: &mut TestAppContext) {
        let desk = with_service(cx);
        let no = "Sarvam does not take this key.".to_string();
        *desk.home.refuses_speech_key.borrow_mut() = Some(no);
        desk.click("speech key", cx);
        let has_words = |cx: &TestAppContext| {
            let read = |window: &SettingsWindow, cx: &App| window.has_words(cx);
            desk.window.read_with(cx, read).unwrap()
        };
        assert!(!has_words(cx));
        desk.write("wrong", cx);
        assert!(has_words(cx), "a new start would lose it");
        desk.click("Connect to Sarvam", cx);
        assert!(desk.shows("wrong speech key", cx));
        assert!(!desk.shows("Remove the speech key", cx));
        *desk.home.refuses_speech_key.borrow_mut() = None;
        desk.write("right", cx);
        desk.keys("enter", cx);
        assert_eq!(*desk.home.speech_keys.borrow(), ["wrong", "right"]);
        assert!(!desk.shows("wrong speech key", cx) && !desk.shows("speech key", cx));
        desk.click("Remove the speech key", cx);
        assert!(desk.shows("speech key", cx));
    }

    #[gpui::test]
    fn the_service_has_languages_of_its_own_and_notices_them(cx: &mut TestAppContext) {
        let desk = with_service(cx);
        desk.click("Language", cx);
        desk.click("Tamil", cx);
        let speech = desk.settings(cx).speech;
        assert_eq!(speech.service_language.as_deref(), Some("ta-IN"));
        assert_eq!(speech.language, None, "for the model on this computer");
        desk.click("Language", cx);
        desk.click("Whatever you speak", cx);
        assert_eq!(desk.settings(cx).speech.service_language, None);
    }

    /// Nobody should look for a switch here because they want to use their own chats.
    #[test]
    fn the_list_of_chat_apps_is_only_about_coding_agents() {
        for (count, allowed) in [(0, "may use none."), (2, "may use 2.")] {
            let text = chat_apps(count);
            assert!(text.contains("for you like any other app"), "{text}");
            assert!(text.ends_with(allowed), "{text}");
        }
        for asks in [true, false] {
            assert!(what_allowing_means(asks).contains("What you ask for works in all of them"));
        }
    }

    /// Whoever lets an agent in has to know whether somebody will ask them.
    #[test]
    fn every_page_says_what_the_switch_for_the_questions_means_for_agents() {
        let texts = |asks| {
            [
                about_questions(asks),
                what_allowing_means(asks),
                ai::about_agents(asks),
            ]
        };
        for text in texts(false) {
            assert!(text.contains("agent"), "{text}");
            assert!(
                !text.contains("openctrl asks") && !text.contains("still ask"),
                "{text}"
            );
        }
        let [_, chats, agents] = texts(true);
        assert!(chats.contains("still asks you before it sends"), "{chats}");
        assert!(
            agents.contains("asks you before anything is sent"),
            "{agents}"
        );
        // Not everybody reads this page before they let an agent in.
        let without = ai::about_agents(false);
        // Nothing tells an agent from another program of theirs, and Esc counts only while something is being done.
        for says in [
            "without a question to you",
            "any other program of yours",
            "start programs",
            "say “stop”",
            "Esc twice while it works",
        ] {
            assert!(without.contains(says), "{says}");
        }
    }

    /// Many people use their messages in the browser.
    #[gpui::test]
    fn a_website_for_messages_can_be_allowed_as_well(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        desk.click("Allow one", cx);
        let first = openctrl_core::safety::messenger_sites()[0];
        desk.click(first, cx);
        assert_eq!(desk.settings(cx).messengers, [first]);
        desk.click(first, cx);
        assert!(desk.settings(cx).messengers.is_empty());
    }
}
