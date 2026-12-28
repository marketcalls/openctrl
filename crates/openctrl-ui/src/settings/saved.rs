//! What openctrl can do again without the AI.

use super::SettingsWindow;
use crate::controls::{row, rows, small, switch};
use gpui::{Context, Div, ParentElement, Styled, div, px};

impl SettingsWindow {
    pub(super) fn saved(&self, cx: &mut Context<Self>) -> Div {
        const SWITCH: &str = "Do them again without the AI";
        let theme = &self.theme;
        let on = self.preferences.read(cx).settings().learn;
        let tasks = self.saved.clone();
        let turn = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.learn = !on);
        });
        let mut first = vec![row(
            SWITCH,
            "What worked twice for the same words is done at once the next time, and costs nothing.",
            theme,
            switch(SWITCH, on, theme, turn),
        )];
        if !tasks.is_empty() {
            let count = match tasks.len() {
                1 => "One task is saved.".to_string(),
                count => format!("{count} tasks are saved."),
            };
            let all = "Delete all saved tasks";
            let delete = self.button("Delete all", all, cx, |this, _, cx| this.forget(None, cx));
            first.push(row("Only on this computer", count, theme, delete));
        }
        let list: Vec<_> = { tasks.into_iter() }
            .map(|task| {
                let words = task.words.clone();
                let forget = move |this: &mut Self, _: &mut _, cx: &mut Context<Self>| {
                    this.forget(Some(&words), cx);
                };
                let delete = self.button("Delete", format!("Delete {}", task.words), cx, forget);
                row(task.words, task.about, theme, delete)
            })
            .collect();
        let none = list.is_empty().then(|| {
            let text = "Nothing is saved yet. Only tasks that are the same every time will be, such as turning on a switch.";
            small(text, theme)
        });
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(rows(first, theme))
            .children(none)
            .child(rows(list, theme))
    }

    fn forget(&self, words: Option<&str>, cx: &mut Context<Self>) {
        self.preferences
            .update(cx, |preferences, cx| preferences.forget_task(words, cx));
    }
}
