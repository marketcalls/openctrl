//! The page about safety: when openctrl asks, and what it stays out of.

use super::*;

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

impl SettingsWindow {
    pub(super) fn safety(&self, cx: &mut Context<Self>) -> Div {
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
                chats::chat_apps(messengers),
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
}
