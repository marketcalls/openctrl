//! The list of encrypted mail and chat apps. Whoever uses openctrl themselves needs it for nothing: it is only about coding agents.

use super::*;
use openctrl_core::Mode;
use openctrl_core::safety::messenger_sites;

/// For the person who lets an agent use some of them.
pub(super) fn what_allowing_means(mode: Mode) -> &'static str {
    match mode {
        Mode::Yolo => {
            "What you ask for works in all of them. A coding agent that uses openctrl over MCP can read and use only what you allow \
             here. In YOLO mode it sends there without a question to you."
        }
        Mode::Safe => {
            "What you ask for works in all of them. A coding agent that uses openctrl over MCP can read and use only what you allow \
             here. In safe mode openctrl asks you before it sends there."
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

impl SettingsWindow {
    /// On the page about MCP.
    pub(super) fn chats(&self, cx: &mut Context<Self>) -> Div {
        let allowed = self.preferences.read(cx).settings().messengers.len();
        row(
            View::Messengers.title(),
            chat_apps(allowed),
            &self.theme,
            self.leads_to("Allow one", "Allow one", View::Messengers, cx),
        )
    }

    pub(super) fn messengers(&self, cx: &mut Context<Self>) -> Div {
        let theme = &self.theme;
        let settings = self.preferences.read(cx).settings();
        let (on, mode) = (settings.messengers.clone(), settings.mode());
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
            .child(small(what_allowing_means(mode), theme))
            .child(heading("Apps"))
            .children(found)
            .child(rows(apps, theme))
            .child(heading("Websites"))
            .child(rows(sites, theme))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Desk;
    use super::*;
    use gpui::TestAppContext;

    fn opens(desk: &Desk, cx: &mut TestAppContext) {
        desk.click("MCP", cx);
        desk.click("MCP server for coding agents", cx);
        desk.click("Allow one", cx);
    }

    /// It stands where the agents are let in, and means nothing before that.
    #[gpui::test]
    fn the_list_belongs_to_the_page_about_agents(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        desk.click("MCP", cx);
        assert!(!desk.shows("Allow one", cx));
        opens(&desk, cx);
        desk.click("back", cx);
        let view = desk.window.read_with(cx, |window, _| window.view);
        assert_eq!(view.unwrap(), View::Page(Page::Mcp));
        desk.click("Safety", cx);
        assert!(!desk.shows("Allow one", cx));
    }

    #[gpui::test]
    fn a_messenger_is_allowed_one_by_one(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        opens(&desk, cx);
        assert!(!desk.shows("Calendar", cx));
        desk.click("Letters", cx);
        assert_eq!(desk.settings(cx).messengers, ["com.example.letters"]);
        desk.click("Letters", cx);
        assert!(desk.settings(cx).messengers.is_empty());
    }

    /// Nobody should look for a switch here because they want to use their own chats.
    #[test]
    fn the_list_of_chat_apps_is_only_about_coding_agents() {
        for (count, allowed) in [(0, "may use none."), (2, "may use 2.")] {
            let text = chat_apps(count);
            assert!(text.contains("for you like any other app"), "{text}");
            assert!(text.ends_with(allowed), "{text}");
        }
        for mode in Mode::ALL {
            assert!(what_allowing_means(mode).contains("What you ask for works in all of them"));
        }
    }

    /// Many people use their messages in the browser.
    #[gpui::test]
    fn a_website_for_messages_can_be_allowed_as_well(cx: &mut TestAppContext) {
        let desk = Desk::new(cx);
        opens(&desk, cx);
        let first = openctrl_core::safety::messenger_sites()[0];
        desk.click(first, cx);
        assert_eq!(desk.settings(cx).messengers, [first]);
        desk.click(first, cx);
        assert!(desk.settings(cx).messengers.is_empty());
    }
}
