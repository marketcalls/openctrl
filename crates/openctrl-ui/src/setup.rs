//! The first start: choose an AI, connect it, allow what the system asks for, and try something.

use crate::ai_form::{AiForm, UNKNOWN_COSTS, Works};
use crate::controls::{choice_row, notice, permission_rows, row, rows, small};
use crate::home::{Changed, KnownAgent, KnownApp, Permission, Preferences};
use crate::icon::{self, Icon};
use crate::parts::{Button, Kind, key_cap};
use crate::shortcut;
use crate::theme::Theme;
use gpui::{
    App, AppContext, ClickEvent, ClipboardItem, Context, Div, Entity, EventEmitter, FocusHandle,
    FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, SharedString,
    Size, StatefulInteractiveElement, Styled, Subscription, Task, TitlebarOptions, Window,
    WindowOptions, div, point, px, size,
};
use std::time::Duration;

/// Nothing tells openctrl what a person allowed in the system or that an agent called, so it looks.
const LOOK_AGAIN: Duration = Duration::from_secs(1);

pub const SIZE: Size<gpui::Pixels> = size(px(520.0), px(540.0));

/// Commands that need no AI, first as a person reads them and then as they are typed. An app opens only by its name, so
/// `calculator` is what it is called on this computer.
fn examples(calculator: Option<&str>) -> Vec<(&'static str, String)> {
    let open = calculator.map(|name| ("Open the calculator", format!("open {name}")));
    let others = [
        ("Turn on dark mode", "dark mode"),
        ("Put two windows side by side", "side by side"),
    ];
    let others = others.map(|(name, command)| (name, command.into()));
    open.into_iter().chain(others).collect()
}

/// The one that comes with the system, whatever its name is there.
fn is_calculator(app: &KnownApp) -> bool {
    let id = app.id.to_lowercase();
    id == "com.apple.calculator" || id.starts_with("microsoft.windowscalculator_")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Choose,
    Key,
    Agent,
    Allow,
    Try,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Agent,
    Key,
}

pub struct SetupWindow {
    preferences: Entity<Preferences>,
    step: Step,
    /// The steps before this one, for the way back.
    before: Vec<Step>,
    way: Way,
    /// The one whose line is shown.
    agent: usize,
    copied: bool,
    /// The agent that called, by the name it gives itself.
    connected: Option<String>,
    ai: Entity<AiForm>,
    permissions: Vec<Permission>,
    /// Its name on this computer. Nothing until it is found, and if there is none.
    calculator: Option<String>,
    theme: Theme,
    focus: FocusHandle,
    _looking: Task<()>,
    _finding: Task<()>,
    _subscriptions: Vec<Subscription>,
}

/// What the person wants next. The window closes itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wants {
    /// With these words in it.
    Bar(String),
    Settings,
}

impl EventEmitter<Wants> for SetupWindow {}

impl SetupWindow {
    pub fn new(
        preferences: Entity<Preferences>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> SetupWindow {
        let theme = preferences.read(cx).theme(window);
        let ai = cx.new(|cx| AiForm::new(preferences.clone(), &theme, window, cx));
        let subscriptions = vec![
            cx.observe(&ai, |_, _, cx| cx.notify()),
            cx.subscribe_in(&ai, window, |this, _, _: &Works, window, cx| {
                window.focus(&this.focus, cx); // so that Return goes on
            }),
            cx.subscribe_in(&preferences, window, |this, _, _: &Changed, window, cx| {
                this.renew_theme(window, cx);
            }),
            cx.observe_window_appearance(window, |this, window, cx| this.renew_theme(window, cx)),
        ];
        let settings = preferences.read(cx).settings();
        let has_ai = settings.ai_asked || settings.ai.is_some() || settings.agents;
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let finding = Self::find_calculator(&preferences, cx);
        let mut setup = SetupWindow {
            permissions: preferences.read(cx).home().permissions(),
            preferences,
            step: Step::Choose,
            before: vec![],
            way: Way::Agent,
            agent: 0,
            copied: false,
            connected: None,
            ai,
            calculator: None,
            theme,
            focus,
            _looking: Self::look(cx),
            _finding: finding,
            _subscriptions: subscriptions,
        };
        if has_ai {
            // One of the permissions needed a new start, and this is it.
            setup.step = setup.after_the_ai();
        }
        setup
    }

    fn renew_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.preferences.read(cx).theme(window);
        self.theme = theme;
        self.ai.update(cx, |ai, cx| ai.set_theme(&theme, cx));
        cx.notify();
    }

    fn look(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(LOOK_AGAIN).await;
                let looked = this.update(cx, |this, cx| {
                    let home = this.preferences.read(cx).home().clone();
                    let now = (home.permissions(), home.last_agent());
                    if now != (this.permissions.clone(), this.connected.clone()) {
                        (this.permissions, this.connected) = now;
                        cx.notify();
                    }
                });
                if looked.is_err() {
                    return; // the window is gone
                }
            }
        })
    }

    fn find_calculator(preferences: &Entity<Preferences>, cx: &mut Context<Self>) -> Task<()> {
        let find = preferences.read(cx).home().apps();
        cx.spawn(async move |this, cx| {
            let apps = cx.background_spawn(async move { find() }).await;
            let _ = this.update(cx, |this, cx| {
                this.calculator = apps.into_iter().find(is_calculator).map(|app| app.name);
                cx.notify();
            });
        })
    }

    // The way through

    fn all_allowed(&self) -> bool {
        self.permissions.iter().all(|permission| permission.granted)
    }

    fn after_the_ai(&self) -> Step {
        match self.all_allowed() {
            true => Step::Try,
            false => Step::Allow,
        }
    }

    fn pass_the_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.ai_asked = true, cx);
        });
        self.go_to(self.after_the_ai(), window, cx);
    }

    /// Whether something was typed that would be lost.
    pub fn has_words(&self, cx: &App) -> bool {
        self.ai.read(cx).has_words(cx)
    }

    /// Such as "1 of 3".
    fn count(&self) -> Option<String> {
        let all = if self.permissions.is_empty() { 2 } else { 3 };
        let step = match self.step {
            Step::Choose => 1,
            Step::Key | Step::Agent => 2,
            Step::Allow => 3,
            Step::Try => return None,
        };
        Some(format!("{step} of {all}"))
    }

    fn go_to(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.before.push(self.step);
        self.turn_to(step, window, cx);
    }

    fn turn_to(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
        self.step = step;
        self.preferences
            .update(cx, |preferences, cx| preferences.set_not_again(None, cx));
        window.focus(&self.focus, cx);
        if step == Step::Key {
            self.ai.update(cx, |ai, cx| ai.show(window, cx));
        }
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let step = self.before.pop().unwrap_or(Step::Choose);
        self.turn_to(step, window, cx);
    }

    /// The main button, also with Return.
    fn go_on(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.step {
            Step::Choose => {
                let step = match self.way {
                    Way::Agent => Step::Agent,
                    Way::Key => Step::Key,
                };
                self.go_to(step, window, cx);
            }
            Step::Key if self.ai.read(cx).works(cx) => self.pass_the_ai(window, cx),
            Step::Agent if self.copied || self.connected.is_some() => self.pass_the_ai(window, cx),
            Step::Agent => self.copy_line(cx),
            Step::Allow if self.all_allowed() => self.go_to(Step::Try, window, cx),
            Step::Key | Step::Allow => {}
            Step::Try => self.finish(None, window, cx),
        }
    }

    fn finish(&mut self, wants: Option<Wants>, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.first_start_done = true, cx);
        });
        if let Some(wants) = wants {
            cx.emit(wants);
        }
        // Not before somebody heard it.
        cx.defer_in(window, |_, window, _| window.remove_window());
    }

    fn known_agents(&self, cx: &Context<Self>) -> Vec<KnownAgent> {
        self.preferences.read(cx).home().agents()
    }

    /// Whoever pastes the line somewhere wants agents to come in.
    fn copy_line(&mut self, cx: &mut Context<Self>) {
        let agents = self.known_agents(cx);
        let Some(agent) = agents.get(self.agent) else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(agent.line.clone()));
        self.copied = true;
        self.preferences.update(cx, |preferences, cx| {
            preferences.change(|settings| settings.agents = true, cx);
        });
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = event.keystroke.modifiers;
        let main = match cfg!(target_os = "macos") {
            true => keys.platform,
            false => keys.control,
        };
        // A control that has the keyboard uses Return itself.
        let here = self.focus.is_focused(window) && !event.is_held;
        match event.keystroke.key.as_str() {
            "tab" if keys.shift => window.focus_prev(cx),
            "tab" => window.focus_next(cx),
            "w" if main => window.remove_window(),
            "enter" if here => self.go_on(window, cx),
            "up" if here && self.step == Step::Choose => self.way = Way::Agent,
            "down" if here && self.step == Step::Choose => self.way = Way::Key,
            _ => return,
        }
        cx.notify();
        cx.stop_propagation();
    }

    // What it looks like

    fn button(
        &self,
        label: impl Into<SharedString>,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> Button {
        let press = cx.listener(move |this, _, window, cx| press(this, window, cx));
        Button::new(label, Kind::Quiet, &self.theme, press).in_window()
    }

    fn main_button(&self, label: &'static str, cx: &mut Context<Self>) -> Button {
        self.button(label, cx, Self::go_on).main().shortcut("↩")
    }

    fn choose(&self, cx: &mut Context<Self>) -> Page {
        let theme = &self.theme;
        let way = |way: Way| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, window, cx| {
                this.way = way;
                window.focus(&this.focus, cx);
                cx.notify();
            })
        };
        let agent = choice_row(
            "Coding agent",
            "Claude Code or Codex. You ask there, and it works your apps through openctrl. It uses the plan you have.",
            Icon::Terminal,
            self.way == Way::Agent,
            theme,
            way(Way::Agent),
        );
        let key = choice_row(
            "API key",
            "You ask in openctrl. Any service, or a model on your own computer.",
            Icon::Key,
            self.way == Way::Key,
            theme,
            way(Way::Key),
        );
        Page {
            title: "Which AI should openctrl use?".into(),
            text: "You can change this at any time, or use both.".into(),
            content: div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(agent)
                .child(key),
            buttons: vec![
                self.main_button("Continue", cx),
                self.button("Try it without AI first", cx, Self::pass_the_ai),
            ],
        }
    }

    fn about_limit(&self, cx: &App) -> String {
        let preferences = self.preferences.read(cx);
        match preferences.settings().daily_limit {
            _ if !preferences.knows_costs() => UNKNOWN_COSTS.into(),
            Some(cents) => format!(
                "openctrl asks before a day costs more than {}.",
                dollars(cents)
            ),
            None => "There is no limit for a day. You can set one in the settings.".into(),
        }
    }

    fn connect_with_key(&self, cx: &mut Context<Self>) -> Page {
        let mut buttons = vec![];
        if self.ai.read(cx).works(cx) {
            buttons.push(self.main_button("Continue", cx));
        }
        buttons.push(self.button("Back", cx, Self::back));
        Page {
            title: "Connect with your API key".into(),
            text: self.about_limit(cx).into(),
            content: div().child(self.ai.clone()),
            buttons,
        }
    }

    fn connect_agent(&self, cx: &mut Context<Self>) -> Page {
        let theme = &self.theme;
        let agents = self.known_agents(cx);
        let shown = agents.get(self.agent);
        let name = shown.map_or("your agent", |agent| &agent.name).to_string();
        let line = shown.map(|agent| agent.line.clone()).unwrap_or_default();
        let line = div()
            .p(px(12.0))
            .rounded(px(6.0))
            .bg(theme.quiet)
            .font_family(if cfg!(target_os = "macos") {
                "Menlo"
            } else {
                "Consolas"
            })
            .text_size(px(12.0))
            .line_height(px(18.0))
            .child(line);
        let state = match (&self.connected, self.copied) {
            (Some(name), _) => div()
                .debug_selector(|| "connected".into())
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(Icon::Check.draw(icon::SIZE, theme.success))
                .child(format!("{name} is connected.")),
            (None, true) => div().child(format!(
                "Copied. Paste it, start {name}, and say: “Use openctrl to look at my screen.”"
            )),
            (None, false) => div().child("Its sign-in stays with it. openctrl never sees it."),
        };
        let warning = Icon::Info.draw(icon::SIZE, theme.text);
        let content = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(line)
            .child(
                state
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(theme.text),
            )
            .child(notice(
                warning.into_any_element(),
                "openctrl asks before anything is sent, paid or deleted",
                "It can’t limit what the agent does with its own tools.",
                theme,
            ));
        let mut buttons = vec![];
        if self.copied || self.connected.is_some() {
            buttons.push(self.main_button("Continue", cx));
            buttons.push(self.button("Copy the line", cx, |this, _, cx| this.copy_line(cx)));
        } else {
            buttons.push(self.main_button("Copy the line", cx));
        }
        let others = agents.iter().enumerate();
        for (index, other) in others.filter(|(index, _)| *index != self.agent) {
            let show = move |this: &mut Self, _: &mut Window, cx: &mut Context<Self>| {
                (this.agent, this.copied) = (index, false);
                cx.notify();
            };
            let button = self.button(format!("Show {}", other.name), cx, show);
            buttons.push(button.named(format!("Show the line for {}", other.name)));
        }
        buttons.push(self.button("Back", cx, Self::back));
        Page {
            title: format!("Connect {name}").into(),
            text: "Paste this line into a terminal once.".into(),
            content,
            buttons,
        }
    }

    fn allow(&self, cx: &mut Context<Self>) -> Page {
        let missing = self.permissions.iter().position(|it| !it.granted);
        let content = permission_rows(
            &self.permissions,
            missing,
            &self.theme,
            &self.preferences,
            cx,
        );
        let next = match missing {
            None => self.main_button("Continue", cx),
            Some(_) => self.button("I’ll do this later", cx, |this, window, cx| {
                this.go_to(Step::Try, window, cx);
            }),
        };
        Page {
            title: "Allow openctrl to work".into(),
            text: "You can take this back in System Settings at any time.".into(),
            content,
            buttons: vec![next, self.button("Back", cx, Self::back)],
        }
    }

    fn try_it(&self, cx: &mut Context<Self>) -> Page {
        let theme = &self.theme;
        let shortcut = self.preferences.read(cx).settings().shortcut;
        let keys = shortcut::name(shortcut);
        let examples = examples(self.calculator.as_deref());
        let examples = examples.into_iter().map(|(name, command)| {
            let open = self.button("Try it", cx, move |this, window, cx| {
                this.finish(Some(Wants::Bar(command.clone())), window, cx);
            });
            row(name, "", theme, open.named(format!("Try {name}")))
        });
        let mut list: Vec<Div> = examples.collect();
        list.push(row(
            "Open the bar",
            shortcut::where_it_is(shortcut),
            theme,
            key_cap(keys.into(), false, theme),
        ));
        list.push(row(
            "Stop at any moment",
            "Moving the mouse pauses.",
            theme,
            key_cap("esc esc".into(), false, theme),
        ));
        Page {
            title: "Try your first command".into(),
            text: "These run on your computer, without AI and without cost.".into(),
            content: div().child(rows(list, theme)),
            buttons: vec![
                self.main_button("Done", cx),
                self.button("Open settings", cx, |this, window, cx| {
                    this.finish(Some(Wants::Settings), window, cx);
                }),
            ],
        }
    }
}

struct Page {
    title: SharedString,
    text: SharedString,
    content: Div,
    buttons: Vec<Button>,
}

fn dollars(cents: u32) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

pub fn window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some("Welcome to openctrl".into()),
            appears_transparent: cfg!(target_os = "macos"),
            traffic_light_position: Some(point(px(18.0), px(16.0))),
        }),
        is_resizable: false,
        ..Default::default()
    }
}

impl Render for SetupWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let page = match self.step {
            Step::Choose => self.choose(cx),
            Step::Key => self.connect_with_key(cx),
            Step::Agent => self.connect_agent(cx),
            Step::Allow => self.allow(cx),
            Step::Try => self.try_it(cx),
        };
        let problem = self.preferences.read(cx).problem().map(|problem| {
            let warning = Icon::Warning.draw(icon::SIZE, theme.warning);
            let (title, text) = ("That was not saved", problem.to_string());
            notice(warning.into_any_element(), title, text, &theme)
        });
        let count = self.count().map(|count| small(count, &theme));
        div()
            .id("setup")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.surface)
            .text_color(theme.text)
            .child(
                div()
                    .h(px(44.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_end()
                    .px(px(20.0))
                    .children(count),
            )
            .child(
                div()
                    .id("page")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(32.0))
                    .pt(px(14.0))
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(20.0))
                                    .line_height(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(page.title),
                            )
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .line_height(px(21.0))
                                    .text_color(theme.muted)
                                    .child(page.text),
                            ),
                    )
                    .children(problem)
                    .child(page.content),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(8.0))
                    .px(px(32.0))
                    .pt(px(18.0))
                    .pb(px(28.0))
                    .children(page.buttons),
            )
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::home::tests::{FakeHome, preferences};
    use crate::home::{Connected, Model};
    use gpui::{Modifiers, TestAppContext, VisualTestContext, WindowHandle};
    use openctrl_core::settings::{AiChoice, Settings};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct Desk {
        home: Rc<FakeHome>,
        preferences: Entity<Preferences>,
        window: WindowHandle<SetupWindow>,
        wants: Rc<RefCell<Vec<Wants>>>,
    }

    impl Desk {
        fn new(cx: &mut TestAppContext) -> Desk {
            Desk::with(FakeHome::default(), cx)
        }

        fn with(home: FakeHome, cx: &mut TestAppContext) -> Desk {
            let model = Model {
                id: "small".into(),
                name: "The small one".into(),
                first: true,
                ..Model::default()
            };
            let works = Connected {
                models: vec![model],
                has_key: true,
            };
            home.answers.borrow_mut().insert("Router".into(), Ok(works));
            let home = Rc::new(home);
            let preferences = cx.update(|cx| preferences(home.clone(), cx));
            let shown = preferences.clone();
            let window = cx.add_window(|window, cx| SetupWindow::new(shown, window, cx));
            let wants = Rc::new(RefCell::new(Vec::new()));
            let (heard, root) = (wants.clone(), window.root(cx).unwrap());
            cx.update(|cx| {
                cx.subscribe(&root, move |_, event: &Wants, _| {
                    heard.borrow_mut().push(event.clone());
                })
                .detach();
            });
            cx.run_until_parked();
            Desk {
                home,
                preferences,
                window,
                wants,
            }
        }

        fn view<'a>(&self, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
            let view = VisualTestContext::from_window(self.window.into(), cx).into_mut();
            view.simulate_resize(SIZE);
            view
        }

        fn click(&self, name: &'static str, cx: &mut TestAppContext) {
            let view = self.view(cx);
            let place = view.debug_bounds(name).expect(name).center();
            view.simulate_click(place, Modifiers::none());
            view.run_until_parked();
        }

        fn shows(&self, name: &'static str, cx: &mut TestAppContext) -> bool {
            self.view(cx).debug_bounds(name).is_some()
        }

        fn keys(&self, keys: &str, cx: &mut TestAppContext) {
            cx.simulate_keystrokes(self.window.into(), keys);
            cx.run_until_parked();
        }

        fn step(&self, cx: &TestAppContext) -> Step {
            self.window.read_with(cx, |setup, _| setup.step).unwrap()
        }

        fn count(&self, cx: &TestAppContext) -> Option<String> {
            self.window.read_with(cx, |setup, _| setup.count()).unwrap()
        }

        fn settings(&self, cx: &TestAppContext) -> Settings {
            self.preferences
                .read_with(cx, |preferences, _| preferences.settings().clone())
        }

        fn is_open(&self, cx: &TestAppContext) -> bool {
            self.window.read_with(cx, |_, _| ()).is_ok()
        }
    }

    fn some_ai() -> AiChoice {
        AiChoice {
            provider: "Router".into(),
            address: None,
            model: "small".into(),
        }
    }

    #[gpui::test]
    fn openctrl_can_be_tried_without_an_ai(cx: &mut TestAppContext) {
        let home = FakeHome {
            known: vec![calculator("com.apple.calculator", "Calculator")],
            ..FakeHome::default()
        };
        let desk = Desk::with(home, cx);
        assert_eq!(desk.count(cx).as_deref(), Some("1 of 3"));
        desk.click("Try it without AI first", cx);
        assert_eq!(desk.step(cx), Step::Allow);
        assert_eq!(desk.count(cx).as_deref(), Some("3 of 3"));
        desk.click("I’ll do this later", cx);
        assert_eq!((desk.step(cx), desk.count(cx)), (Step::Try, None));
        assert!(!desk.settings(cx).first_start_done);
        desk.click("Try Open the calculator", cx);
        assert_eq!(*desk.wants.borrow(), [Wants::Bar("open Calculator".into())]);
        let settings = desk.settings(cx);
        assert!(settings.first_start_done && settings.ai.is_none() && !settings.agents);
        assert!(!desk.is_open(cx));
    }

    #[gpui::test]
    fn with_a_key_it_goes_on_only_after_the_key_worked(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("API key", cx);
        desk.keys("enter", cx);
        assert_eq!(desk.step(cx), Step::Key);
        assert!(!desk.shows("Continue", cx));
        desk.keys("enter", cx);
        assert_eq!(desk.step(cx), Step::Key);
        desk.click("Service", cx);
        desk.click("Router", cx);
        assert_eq!(desk.settings(cx).ai, Some(some_ai()));
        assert!(desk.shows("Continue", cx));
        desk.keys("enter", cx);
        assert_eq!(desk.step(cx), Step::Allow);
        desk.click("Back", cx);
        assert_eq!(desk.step(cx), Step::Key);
        desk.click("Back", cx);
        assert_eq!(desk.step(cx), Step::Choose);
    }

    /// The bill would be a surprise.
    #[gpui::test]
    fn no_limit_is_promised_that_openctrl_cannot_hold(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        let about = |cx: &TestAppContext| {
            let about = desk.window.read_with(cx, |setup, cx| setup.about_limit(cx));
            about.unwrap()
        };
        let promise = "openctrl asks before a day costs more than $5.00.";
        desk.click("API key", cx);
        desk.click("Continue", cx);
        assert_eq!(about(cx), promise);
        desk.home.hides_costs.set(true);
        assert_eq!(about(cx), promise, "nobody chose a service yet");
        desk.click("Service", cx);
        desk.click("Router", cx);
        assert_eq!(about(cx), UNKNOWN_COSTS);
        desk.home.hides_costs.set(false);
        assert_eq!(about(cx), promise);
    }

    /// Whoever only looks at the line has not allowed anything yet.
    #[gpui::test]
    fn copying_the_line_lets_agents_in(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Coding agent", cx);
        desk.click("Continue", cx);
        assert_eq!(desk.step(cx), Step::Agent);
        assert!(!desk.settings(cx).agents);
        desk.click("Show the line for Agent Two", cx);
        desk.click("Copy the line", cx);
        let copied = cx.read_from_clipboard().and_then(|item| item.text());
        assert_eq!(copied.as_deref(), Some("agent two add openctrl"));
        assert!(desk.settings(cx).agents);
        assert!(!desk.shows("connected", cx));
        *desk.home.agent.borrow_mut() = Some("Agent Two".into());
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
        assert!(desk.shows("connected", cx));
        desk.click("Continue", cx);
        assert_eq!(desk.step(cx), Step::Allow);
    }

    #[gpui::test]
    fn it_notices_what_the_person_allowed(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Try it without AI first", cx);
        desk.click("Allow See the screen", cx);
        assert_eq!(*desk.home.asked.borrow(), [2]);
        assert!(!desk.shows("Continue", cx));
        desk.home.granted.set([true; 3]);
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
        assert!(!desk.shows("I’ll do this later", cx));
        desk.click("Continue", cx);
        assert_eq!(desk.step(cx), Step::Try);
        desk.click("Open settings", cx);
        assert_eq!(*desk.wants.borrow(), [Wants::Settings]);
        assert!(desk.settings(cx).first_start_done);
    }

    /// The system ends openctrl after one of the permissions was given.
    #[gpui::test]
    fn after_a_restart_it_goes_on_where_it_was(cx: &mut TestAppContext) {
        let known = |granted| {
            let home = FakeHome {
                first: Settings {
                    ai: Some(some_ai()),
                    ..Settings::default()
                },
                ..FakeHome::default()
            };
            home.granted.set(granted);
            home
        };
        let desk = Desk::with(known([true, false, true]), cx);
        assert_eq!(desk.step(cx), Step::Allow);
        let desk = Desk::with(known([true; 3]), cx);
        assert_eq!(desk.step(cx), Step::Try);
    }

    /// The same for people who want no AI yet. They have answered that question.
    #[gpui::test]
    fn nobody_is_asked_twice_for_an_ai(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Try it without AI first", cx);
        let first = desk.settings(cx);
        assert!(!first.first_start_done);
        for (granted, step) in [([true, true, false], Step::Allow), ([true; 3], Step::Try)] {
            let home = FakeHome {
                first: first.clone(),
                ..FakeHome::default()
            };
            home.granted.set(granted);
            let desk = Desk::with(home, cx);
            assert_eq!(desk.step(cx), step);
        }
    }

    /// The system goes on saying no until then, whatever the person has allowed.
    #[gpui::test]
    fn a_permission_that_needs_a_new_start_offers_one(cx: &mut TestAppContext) {
        const AGAIN: &str = "Open openctrl again";
        let desk = Desk::new(cx);
        desk.click("Try it without AI first", cx);
        desk.click("Allow Control other apps", cx);
        assert!(!desk.shows(AGAIN, cx), "that one counts at once");
        desk.click("Allow See the screen", cx);
        assert!(desk.shows(AGAIN, cx) && !desk.shows("Allow See the screen", cx));
        desk.home.granted.set([true; 3]);
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
        assert!(!desk.shows(AGAIN, cx) && desk.shows("Continue", cx));
    }

    #[gpui::test]
    fn a_system_without_permissions_has_a_step_less(cx: &mut TestAppContext) {
        let desk = Desk::with(
            FakeHome {
                allows_everything: true,
                ..FakeHome::default()
            },
            cx,
        );
        assert_eq!(desk.count(cx).as_deref(), Some("1 of 2"));
        desk.click("Try it without AI first", cx);
        assert_eq!(desk.step(cx), Step::Try);
        desk.click("Done", cx);
        assert!(desk.settings(cx).first_start_done && desk.wants.borrow().is_empty());
        assert!(!desk.is_open(cx));
    }

    /// Then it comes again at the next start.
    #[gpui::test]
    fn closing_it_early_does_not_count_as_done(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.keys(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-w"
            },
            cx,
        );
        assert!(!desk.is_open(cx));
        assert!(!desk.settings(cx).first_start_done);
    }

    pub fn calculator(id: &str, name: &str) -> KnownApp {
        KnownApp {
            id: id.into(),
            name: name.into(),
            messenger: false,
        }
    }

    /// In every language the system calls it something else.
    #[gpui::test]
    fn the_calculator_opens_by_the_name_that_it_has_here(cx: &mut TestAppContext) {
        for (id, name) in [
            ("com.apple.calculator", "Rechner"),
            (
                "microsoft.windowscalculator_8wekyb3d8bbwe!app",
                "Calculatrice",
            ),
        ] {
            let home = FakeHome {
                known: vec![
                    calculator("com.example.calculator", "Calculator"),
                    calculator(id, name),
                ],
                ..FakeHome::default()
            };
            home.granted.set([true; 3]);
            let desk = Desk::with(home, cx);
            desk.click("Try it without AI first", cx);
            desk.click("Try Open the calculator", cx);
            let wanted = Wants::Bar(format!("open {name}"));
            assert_eq!(*desk.wants.borrow(), [wanted]);
        }
    }

    #[gpui::test]
    fn without_a_calculator_nobody_is_told_to_open_it(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Try it without AI first", cx);
        desk.click("I’ll do this later", cx);
        assert!(!desk.shows("Try Open the calculator", cx));
        assert!(desk.shows("Try Turn on dark mode", cx));
    }

    /// They are for people who have no AI yet.
    #[test]
    fn every_example_works_without_an_ai() {
        use openctrl_core::{App, Meaning, understand};
        let names = [
            "Calculator",
            "Rechner",
            "Máy tính",
            "Калькулятор",
            "कैलकुलेटर",
            "கால்குலேட்டர்",
            "电子计算器",
        ];
        for name in names {
            let calculator = App {
                name: name.into(),
                path: "Calculator".into(),
            };
            let apps = [calculator.clone()];
            let commands = examples(Some(name));
            let mut meant = commands
                .iter()
                .map(|(_, command)| understand(command, &apps));
            assert_eq!(meant.next(), Some(Meaning::Open(calculator)));
            assert_eq!(meant.clone().count(), 2);
            assert!(
                meant.all(|meaning| matches!(meaning, Meaning::Do(_))),
                "{commands:?}"
            );
        }
    }

    #[cfg(target_os = "macos")] // only there, pictures are drawn
    impl SetupWindow {
        pub fn show_step(&mut self, step: Step, window: &mut Window, cx: &mut Context<Self>) {
            self.copied = false;
            self.turn_to(step, window, cx);
        }
    }
}
