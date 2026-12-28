//! The page about new versions.

use super::*;
use crate::updates::{Known, NewVersion};

/// A longer one belongs on the download page.
const LONGEST_NOTES: usize = 400;

impl SettingsWindow {
    pub(super) fn updates(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let updates = self.updates.read(cx);
        let (known, now) = (updates.known().clone(), updates.updater().version());
        let daily = self.preferences.read(cx).settings().check_for_updates;
        let about = match &known {
            Known::Looking => "Looking for a newer version.",
            Known::Newest => "This is the newest version.",
            _ => "",
        };
        let look = self.button("Check now", "Check now", cx, |this, _, cx| {
            this.updates.update(cx, |updates, cx| updates.look(cx));
        });
        let switch_daily = cx.listener(move |this, _, _, cx| {
            this.change(cx, |settings| settings.check_for_updates = !daily);
        });
        let list = vec![
            row(format!("openctrl {now}"), about, theme, look),
            row(
                "Check once a day",
                "Sends nothing about you or your computer.",
                theme,
                switch("Check once a day", daily, theme, switch_daily),
            ),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(self.news(known, &now, cx))
            .child(rows(list, theme))
    }

    /// What there is to say or to decide, if anything.
    fn news(&self, known: Known, now: &str, cx: &mut Context<Self>) -> Option<Div> {
        let theme = &self.theme;
        let download = Icon::Download.draw(icon::SIZE, theme.text);
        let is_here = |new: &NewVersion| format!("openctrl {} is ready", new.version);
        Some(match known {
            Known::Nothing | Known::Looking | Known::Newest => return None,
            Known::New(new) => {
                let text = format!(
                    "You have {now}. Your settings, saved tasks and keys stay as they are."
                );
                let install = self.button(
                    "Update and reopen",
                    "Update and reopen",
                    cx,
                    |this, _, cx| {
                        this.updates.update(cx, |updates, cx| updates.install(cx));
                    },
                );
                let not_now = self.button("Not now", "Not now", cx, |this, _, cx| {
                    this.updates.update(cx, |updates, cx| updates.not_now(cx));
                });
                let notes: String = new.notes.trim().chars().take(LONGEST_NOTES).collect();
                let notes = (!notes.is_empty()).then(|| small(notes, theme));
                with_buttons(
                    notice(download.into_any_element(), is_here(&new), text, theme),
                    notes,
                    [install.main(), not_now],
                )
            }
            Known::Loading(new, percent) => notice(
                download.into_any_element(),
                format!("openctrl {} is loading", new.version),
                format!("{percent} % is here. openctrl reopens by itself."),
                theme,
            ),
            Known::Waiting(new) => notice(
                download.into_any_element(),
                is_here(&new),
                "It starts as soon as the task that runs now has ended.",
                theme,
            ),
            Known::Problem(problem) => {
                let page = self.button(
                    "Open the download page",
                    "Open the download page",
                    cx,
                    |this, _, cx| {
                        this.updates.read(cx).updater().open_download_page();
                    },
                );
                let warning = Icon::Warning.draw(icon::SIZE, theme.warning);
                with_buttons(
                    notice(
                        warning.into_any_element(),
                        "openctrl was not updated",
                        problem,
                        theme,
                    ),
                    None,
                    [page],
                )
            }
        })
    }
}

fn with_buttons<const N: usize>(notice: Div, more: Option<Div>, buttons: [Button; N]) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(notice)
        .children(more)
        .child(div().flex().gap(px(8.0)).children(buttons))
}
