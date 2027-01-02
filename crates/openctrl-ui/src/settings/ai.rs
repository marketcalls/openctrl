//! The pages about the AI that the bar asks and what a day may cost, and about MCP, through which coding agents use openctrl.

use super::*;
use gpui::{App, ClipboardItem};
use openctrl_core::Mode;
use openctrl_core::ai::Thought;
use openctrl_core::task::Budget;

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
            Some(_) => format!("{used} openctrl tells you before going over."),
            None => format!(
                "{used} There is no limit. openctrl tells you once it is more than ${:.2}.",
                Budget::WORTH_TELLING
            ),
        }
    }

    pub(super) fn your_ai(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        div()
            .flex()
            .flex_col()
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
            .child(
                div()
                    .border_t_1()
                    .border_color(theme.line)
                    .pt(px(20.0))
                    .child(self.deciding.clone()),
            )
    }

    /// The other way round: the person asks in their coding agent, and that one uses openctrl.
    pub(super) fn mcp(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let settings = self.preferences.read(cx).settings();
        let (agents, mode) = (settings.agents, settings.mode());
        let click = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.agents = !agents);
        });
        const LET: &str = "MCP server for coding agents";
        let mut list = vec![row(
            LET,
            about_agents(mode),
            theme,
            switch(LET, agents, theme, click),
        )];
        if agents {
            list.extend(self.agents(cx));
            list.push(self.chats(cx));
        }
        rows(list, theme)
    }

    fn agents(&self, cx: &mut Context<Self>) -> Vec<Div> {
        let theme = &self.theme;
        let home = self.preferences.read(cx).home().clone();
        let last = home.last_agent();
        let agents = home.agents().into_iter().enumerate();
        let mut list: Vec<Div> = agents
            .map(|(index, agent)| {
                let text = how_to_connect(&agent.connects, self.copied == Some(index));
                let (label, copies) = match agent.connects {
                    Connects::Line(line) => ("Copy MCP command", line),
                    Connects::Setup(setup) => ("Copy MCP setup", setup),
                };
                let name = format!("{label} for {}", agent.name);
                let copy = self.button(label, name, cx, move |this, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copies.clone()));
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

pub(super) fn how_to_connect(connects: &Connects, copied: bool) -> &'static str {
    match (connects, copied) {
        (Connects::Line(_), false) => {
            "This command adds openctrl as an MCP server. Paste it into a terminal once."
        }
        (Connects::Line(_), true) => "Copied. Now paste it into a terminal and press Return.",
        (Connects::Setup(_), false) => {
            "For apps that take MCP servers as JSON. Paste it into their MCP settings."
        }
        (Connects::Setup(_), true) => "Copied. Now paste it into the MCP settings of the app.",
    }
}

/// What it means to let agents in.
pub(super) fn about_agents(mode: Mode) -> &'static str {
    match mode {
        Mode::Yolo => {
            "Your agent, or any other program of yours, can then work your apps and start programs. In YOLO mode it also sends, pays \
             and deletes there without a question to you. To stop it, say “stop”, or press Esc twice while it works. What you chose \
             under “Your AI” works without it."
        }
        Mode::Safe => {
            "Your agent, or any other program of yours, can then work your apps and start programs. In safe mode openctrl asks you \
             before it sends, pays, deletes or changes access there, but can’t limit what the agent does with its own tools. To stop \
             it, say “stop”, or press Esc twice while it works. What you chose under “Your AI” works without it."
        }
    }
}
