//! The page about the AI: what the bar asks, what a day may cost, and coding agents.

use super::*;
use gpui::{App, ClipboardItem};
use openctrl_core::ai::Thought;

/// In cents.
const LIMITS: [u32; 6] = [100, 200, 500, 1000, 2000, 5000];

/// What can be chosen, the largest last. What stands in the file is always among it.
pub(super) fn limits(now: Option<u32>) -> Vec<Option<u32>> {
    let mut limits = LIMITS.to_vec();
    if let Some(now) = now.filter(|now| !limits.contains(now)) {
        limits.push(now);
        limits.sort();
    }
    limits.into_iter().map(Some).chain([None]).collect()
}

/// What can be chosen for how long the AI thinks, in the order of the list.
pub(super) fn efforts() -> impl Iterator<Item = Option<Thought>> {
    [None].into_iter().chain(Thought::ALL.map(Some))
}

fn dollars(cents: u32) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

impl SettingsWindow {
    pub(super) fn show_limit(&self, cx: &mut Context<Self>) {
        let now = self.preferences.read(cx).settings().daily_limit;
        let limits = limits(now);
        let chosen = limits.iter().position(|limit| *limit == now);
        let name = |limit: Option<u32>| limit.map_or("No limit".into(), dollars).into();
        let names = limits.into_iter().map(name).collect();
        self.limit
            .update(cx, |limit, cx| limit.set_options(names, chosen, cx));
    }

    pub(super) fn show_effort(&self, cx: &mut Context<Self>) {
        let now = self.preferences.read(cx).settings().thinks;
        let chosen = efforts().position(|effort| effort == now);
        let name = |effort: Option<Thought>| effort.map_or("Automatic", Thought::name).into();
        let names = efforts().map(name).collect();
        self.effort
            .update(cx, |effort, cx| effort.set_options(names, chosen, cx));
    }

    pub(super) fn about_effort(&self, cx: &App) -> &'static str {
        let preferences = self.preferences.read(cx);
        if !preferences.lets_choose_effort() {
            return "This AI doesn’t let openctrl choose how long it thinks.";
        }
        match preferences.settings().thinks {
            None => {
                "How long the AI thinks. openctrl decides: little for a few presses, more when a task is hard."
            }
            Some(_) => {
                "How long the AI thinks before every step. More makes it slower, and uses more of your plan or money."
            }
        }
    }

    pub(super) fn about_limit(&self, cx: &App) -> String {
        let preferences = self.preferences.read(cx);
        if let Some(words) = instead_of_a_limit(preferences.costs()) {
            return words.into();
        }
        let used = format!("${:.2} used today.", preferences.home().spent_today());
        match preferences.settings().daily_limit {
            Some(_) => format!("{used} openctrl asks before going over."),
            None => format!("{used} openctrl does not ask."),
        }
    }

    pub(super) fn your_ai(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let agents = self.preferences.read(cx).settings().agents;
        let click = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.agents = !agents);
        });
        const LET: &str = "Let coding agents use openctrl";
        let mut list = vec![row(
            LET,
            "openctrl asks before anything is sent, paid or deleted. It can’t limit what an agent does with its own tools.",
            theme,
            switch(LET, agents, theme, click),
        )];
        if agents {
            list.extend(self.agents(cx));
        }
        div()
            .flex()
            .flex_col()
            .child(heading("When you ask in openctrl", theme))
            .child(self.ai.clone())
            .child(div().border_t_1().border_color(theme.line).child(row(
                "Effort",
                self.about_effort(cx),
                theme,
                self.effort.clone(),
            )))
            .child(div().border_t_1().border_color(theme.line).child(row(
                "Daily limit",
                self.about_limit(cx),
                theme,
                self.limit.clone(),
            )))
            .child(heading("When you ask in your coding agent", theme).mt(px(18.0)))
            .child(rows(list, theme))
    }

    fn agents(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = &self.theme;
        let home = self.preferences.read(cx).home().clone();
        let last = home.last_agent();
        let agents = home.agents().into_iter().enumerate();
        let mut list: Vec<Div> = agents
            .map(|(index, agent)| {
                let text = match self.copied == Some(index) {
                    true => "Copied. Paste it into a terminal once.",
                    false => "One line for a terminal connects it. Its sign-in stays with it.",
                };
                let name = format!("Copy the line for {}", agent.name);
                let copy = self.button("Copy the line", name, cx, move |this, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(agent.line.clone()));
                    this.copied = Some(index);
                    cx.notify();
                });
                row(agent.name.clone(), text, theme, copy)
            })
            .collect();
        if let Some(last) = last {
            let here = Icon::Check.draw(icon::SIZE, theme.success);
            list.insert(0, row(last, "Used openctrl last.", theme, here));
        }
        list
    }
}

fn heading(text: &'static str, theme: &Theme) -> Div {
    div()
        .pt(px(4.0))
        .text_size(px(13.0))
        .line_height(px(18.0))
        .font_weight(SEMIBOLD)
        .text_color(theme.muted)
        .child(text)
}
