//! The page about safety: when openctrl asks, and what it stays out of.

use super::*;
use crate::controls::{choice_at_first, choice_in_list};
use gpui::Stateful;
use openctrl_core::Mode;

const WHEN: &str = "When it asks you";
const IN_BOTH: &str = "In both modes";
const ABOUT_BOTH: &str = "It counts for coding agents, too. Or say “YOLO mode” or “safe mode”.";

/// When openctrl asks in this mode.
fn about(mode: Mode) -> (Icon, &'static str) {
    match mode {
        Mode::Yolo => (
            Icon::Play,
            "Never. It does what you say, from start to end.",
        ),
        Mode::Safe => (
            Icon::Bubble,
            "Before it sends, pays, deletes or changes access.",
        ),
    }
}

/// What openctrl stays out of by itself, and how much the person has added to that.
fn always(what: &str, added: usize) -> String {
    match added {
        0 => format!("{what}, always."),
        added => format!("{what}, always. You added {added} more."),
    }
}

fn heading(text: &'static str) -> Div {
    div()
        .text_size(px(15.0))
        .line_height(px(20.0))
        .font_weight(SEMIBOLD)
        .child(text)
}

impl SettingsWindow {
    pub(super) fn safety(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(self.modes(cx))
            .child(self.stays_out_of(cx))
    }

    fn modes(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = &self.theme;
        let now = self.preferences.read(cx).settings().mode();
        let choices = Mode::ALL.map(|mode| {
            let (name, (icon, text), chosen) = (mode.name(), about(mode), mode == now);
            let choose = cx.listener(move |this: &mut Self, _: &_, _, cx| {
                this.change(cx, |settings| settings.set_mode(mode));
            });
            match mode == Mode::default() {
                true => choice_at_first(name, text, icon, chosen, theme, choose),
                false => choice_in_list(name, text, icon, chosen, theme, choose),
            }
        });
        div()
            .id("when it asks")
            .role(Role::RadioGroup)
            .aria_label(WHEN)
            .aria_description(ABOUT_BOTH)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(heading(WHEN))
            .children(choices)
            .child(small(ABOUT_BOTH, theme).pt(px(4.0)))
    }

    fn stays_out_of(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = &self.theme;
        let hidden = &self.preferences.read(cx).settings().hidden;
        let sites = hidden.iter().filter(|entry| is_site(entry, self)).count();
        let apps = hidden.len() - sites;
        let list = vec![
            row(
                "Apps openctrl stays out of",
                always("Password managers and wallets", apps),
                theme,
                self.leads_to("Change", "Change the apps", View::HiddenApps, cx),
            ),
            row(
                "Sites openctrl stays out of",
                always("Banks, investing, payments and crypto", sites),
                theme,
                self.leads_to("Change", "Change the sites", View::HiddenSites, cx),
            ),
        ];
        div()
            .id("in both modes")
            .role(Role::Group)
            .aria_label(IN_BOTH)
            .child(heading(IN_BOTH))
            .child(rows(list, theme))
    }

    pub(super) fn hidden_apps(&self, cx: &mut Context<Self>) -> Div {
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

    pub(super) fn hidden_sites(&self, cx: &mut Context<Self>) -> Div {
        let hidden = self.preferences.read(cx).settings().hidden.clone();
        let sites = hidden.into_iter().filter(|entry| is_site(entry, self));
        let list = sites.map(|site| self.entry(site.clone(), site, cx));
        let list = list.collect();
        self.list_with_field(
            "Banks, investing, payments and crypto are always in it.",
            list,
        )
    }
}

/// The list holds both. Ids of apps and hosts of sites look alike, so what is an app on this computer counts as one.
fn is_site(entry: &str, window: &SettingsWindow) -> bool {
    let known = window.apps.iter().flatten().any(|app| app.id == entry);
    !known && site(entry).as_deref() == Some(entry)
}

#[cfg(test)]
mod tests {
    use super::super::chats::what_allowing_means;
    use super::super::tests::Desk;
    use super::*;
    use gpui::TestAppContext;
    use openctrl_core::settings::Settings;

    const YOLO: &str = "YOLO mode is chosen";
    const SAFE: &str = "Safe mode is chosen";

    fn mode(desk: &Desk, cx: &TestAppContext) -> Mode {
        desk.settings(cx).mode()
    }

    #[gpui::test]
    fn a_new_person_has_yolo_mode_and_can_choose_the_other_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        assert_eq!(mode(&desk, cx), Mode::Yolo);
        assert!(desk.shows(YOLO, cx) && !desk.shows(SAFE, cx));
        desk.click("Safe mode", cx);
        assert!(desk.shows(SAFE, cx) && !desk.shows(YOLO, cx));
        assert!(desk.home.kept.borrow().last().unwrap().asks);
        // It is no switch, so a second click is not the way back.
        desk.click("Safe mode", cx);
        assert_eq!(mode(&desk, cx), Mode::Safe);
        desk.click("YOLO mode", cx);
        assert_eq!(mode(&desk, cx), Mode::Yolo);
        assert!(desk.shows(YOLO, cx));
    }

    /// Nobody should believe that they are asked when they are not.
    #[gpui::test]
    fn a_mode_that_cannot_be_kept_is_not_shown_as_chosen(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        desk.home.refuses.set(true);
        desk.click("Safe mode", cx);
        assert!(desk.shows(YOLO, cx) && desk.shows("problem", cx));
    }

    /// "Safe mode", while the page is open. A task may go on for long after that, so the page does not wait for its end.
    #[gpui::test]
    fn what_was_said_shows_in_the_open_window(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        let said = |mode: Mode| {
            let mut settings = Settings::default();
            settings.set_mode(mode);
            *desk.home.changed.borrow_mut() = Some(settings);
        };
        said(Mode::Safe);
        desk.preferences.update(cx, Preferences::catch_up);
        cx.run_until_parked();
        assert!(desk.shows(SAFE, cx), "as soon as the command has ended");
        said(Mode::Yolo);
        cx.executor().advance_clock(LOOK_AGAIN);
        cx.run_until_parked();
        assert!(desk.shows(YOLO, cx), "also during a task");
    }

    #[gpui::test]
    fn the_mode_and_the_lists_can_be_reached_without_a_mouse(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("Safety", cx);
        // All pages, and then the two modes.
        desk.keys(&"tab ".repeat(Page::ALL.len() + 2), cx);
        desk.press_space(cx);
        assert_eq!(mode(&desk, cx), Mode::Safe);
        desk.keys("shift-tab", cx);
        desk.press_space(cx);
        assert_eq!(mode(&desk, cx), Mode::Yolo);
        desk.keys("tab tab", cx);
        desk.press_space(cx);
        let view = desk.window.read_with(cx, |window, _| window.view);
        assert_eq!(view.unwrap(), View::HiddenApps);
    }

    #[test]
    fn a_row_counts_only_what_the_person_added() {
        assert_eq!(always("Wallets", 0), "Wallets, always.");
        assert_eq!(always("Wallets", 2), "Wallets, always. You added 2 more.");
    }

    /// Whoever lets an agent in has to know whether somebody will ask them.
    #[test]
    fn every_page_says_what_the_mode_means_for_agents() {
        let texts = |mode| [what_allowing_means(mode), ai::about_agents(mode)];
        for text in texts(Mode::Yolo) {
            assert!(text.contains("agent"), "{text}");
            assert!(text.contains("without a question to you"), "{text}");
            assert!(!text.contains("asks you"), "{text}");
        }
        for text in texts(Mode::Safe) {
            assert!(
                text.contains("safe mode openctrl asks you before it sends"),
                "{text}"
            );
        }
        for mode in Mode::ALL {
            // Nothing tells an agent from another program of theirs, and Esc counts only while something is being done.
            for says in [
                "any other program of yours",
                "start programs",
                "say “stop”",
                "Esc twice while it works",
            ] {
                assert!(ai::about_agents(mode).contains(says), "{says}");
            }
        }
    }
}
