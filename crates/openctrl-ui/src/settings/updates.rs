//! The page about new versions.

use super::*;
use crate::updates::{Known, NewVersion};

/// In letters. The rest is on the download page.
const LONGEST_NOTES: usize = 800;

/// The first lines of the notes, without the signs that format them, and whether there are more.
fn beginning(notes: &str) -> (String, bool) {
    let mut shown = String::new();
    let mut letters = 0;
    for line in notes.trim().lines() {
        let line = plain(line);
        letters += line.chars().count() + 1;
        if letters > LONGEST_NOTES {
            return (shown.trim_end().into(), true);
        }
        shown.push_str(&line);
        shown.push('\n');
    }
    (shown.trim_end().into(), false)
}

fn plain(line: &str) -> String {
    let line = line.replace("**", "").replace('`', "");
    let text = line.trim_start();
    if let Some(point) = text.strip_prefix("- ") {
        let space = &line[..line.len() - text.len()];
        return format!("{space}• {point}");
    }
    // Something like "#12" is no heading.
    match text.trim_start_matches('#').strip_prefix(' ') {
        Some(heading) => heading.trim_start().into(),
        None => line,
    }
}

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
                let (notes, more) = beginning(&new.notes);
                let notes = (!notes.is_empty()).then(|| small(notes, theme));
                let mut buttons = vec![install.main(), not_now];
                if more {
                    buttons.push(self.download_page("More on the download page", cx));
                }
                with_buttons(
                    notice(download.into_any_element(), is_here(&new), text, theme),
                    notes,
                    buttons,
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
                let page = self.download_page("Open the download page", cx);
                let warning = Icon::Warning.draw(icon::SIZE, theme.warning);
                with_buttons(
                    notice(
                        warning.into_any_element(),
                        "openctrl was not updated",
                        problem,
                        theme,
                    ),
                    None,
                    vec![page],
                )
            }
        })
    }

    fn download_page(&self, label: &'static str, cx: &mut Context<Self>) -> Button {
        self.button(label, label, cx, |this, _, cx| {
            this.updates.read(cx).updater().open_download_page();
        })
    }
}

fn with_buttons(notice: Div, more: Option<Div>, buttons: Vec<Button>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(notice)
        .children(more)
        .child(div().flex().gap(px(8.0)).children(buttons))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_shown_without_the_signs_that_format_them() {
        let notes = "\
# openctrl 0.2.0

- **Use the AI you choose,** with your own key.
- Type `side by side`.
  - Also with #3 and C#.

### Good to know
#12 is repaired. - It stays off.
";
        let plain = "\
openctrl 0.2.0

• Use the AI you choose, with your own key.
• Type side by side.
  • Also with #3 and C#.

Good to know
#12 is repaired. - It stays off.";
        assert_eq!(beginning(notes), (plain.into(), false));
        assert_eq!(beginning(" \n"), (String::new(), false));
    }

    #[test]
    fn long_notes_end_with_a_whole_line_and_say_that_there_is_more() {
        let line = format!("- {}.", "é".repeat(97)); // 100 letters, and more bytes
        let notes = |lines| vec![line.as_str(); lines].join("\n");
        let (all, more) = beginning(&notes(7));
        assert_eq!((all.lines().count(), more), (7, false));
        let (some, more) = beginning(&notes(9));
        assert_eq!((some.lines().count(), more), (7, true));
        assert!(some.lines().all(|line| line.ends_with("é.")));
        // Nothing in the middle of a sentence, not even if the first one is too long.
        assert_eq!(beginning(&"é".repeat(801)), (String::new(), true));
    }

    #[test]
    fn a_part_ends_without_empty_lines() {
        let notes = format!("Short.\n\n{}", "a".repeat(800));
        assert_eq!(beginning(&notes), ("Short.".into(), true));
    }
}
