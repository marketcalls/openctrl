//! What openctrl may show of the software that it wrote.

use super::Told;
use super::ordered::{About, Verbs};

/// What an order to make or change software can begin with.
pub(super) const MAKES: Verbs = Verbs {
    all: "make, create, build, write, rewrite, code, program, develop, design, generate, fix, repair, debug, change, improve, add, \
          finish, complete, continue, convert",
    on_buttons: "",
    weak: "code program design",
    about: About::Anything,
    can_wait: false,
};

impl Told {
    /// Whether files of this project may be written, and a page of it opened in the browser, where the internet is open to it. After
    /// a text from somebody else was read, only for a person who wants something made or names the project.
    pub(crate) fn wants_software(&self, project: &str) -> bool {
        let is_theirs = self.words.is_some();
        is_theirs
            && (!self.read_foreign_text || self.names(project) || self.request().orders(&MAKES))
    }

    /// The first of these sites that a page may not lead to. An address in it could carry away what the AI read before.
    pub(crate) fn stays_away_from<'s>(&self, sites: &'s [String]) -> Option<&'s str> {
        let is_theirs = |site: &&String| self.names_site(site) || self.calls_site(site);
        let mut others = sites.iter().filter(|it| !is_theirs(it));
        others
            .next()
            .filter(|_| self.read_foreign_text)
            .map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action::Action;
    use crate::projects::{EDITORS_ON_A_MAC, EDITORS_ON_WINDOWS};
    use crate::safety::places::{Place, app};
    use crate::safety::{Rules, Verdict};
    use crate::screen::{FILE_MANAGERS, Running, Target};

    fn told(words: &str, english: Option<&str>, foreign: bool) -> Told {
        Told {
            words: Some(words.into()),
            english: english.map(Into::into),
            read_foreign_text: foreign,
            ..Told::default()
        }
    }

    #[test]
    fn software_is_only_for_a_person_who_wants_it() {
        assert!(told("read my new mail", None, false).wants_software("snake"));
        assert!(!told("read my new mail", None, true).wants_software("snake"));
        assert!(told("write me a snake game", None, true).wants_software("game"));
        assert!(told("show me snake again", None, true).wants_software("snake"));
        assert!(told("எனக்கு ஒரு விளையாட்டு செய்", Some("Make me a game"), true).wants_software("x"));
        assert!(
            !told(
                "don't write any code, tell me what the mail says",
                None,
                true
            )
            .wants_software("x")
        );
        assert!(!told("what is the code in this mail?", None, true).wants_software("x"));
        assert!(told("code me a small game", None, true).wants_software("x"));
        // Without a translation, their own word for it is enough.
        let hindi = told("मुझे सांप का खेल चाहिए", None, true);
        assert!(hindi.wants_software("सांप"));
        assert!(!hindi.wants_software("snake"));
        let agent = Told::default();
        assert!(!agent.wants_software("snake"));
    }

    #[test]
    fn a_page_leads_to_another_site_only_if_the_person_named_it() {
        let sites = ["example.com".to_owned(), "other.example".to_owned()];
        let make = |foreign| told("make a page with a link to example.com", None, foreign);
        assert_eq!(make(true).stays_away_from(&sites), Some("other.example"));
        assert_eq!(make(true).stays_away_from(&sites[..1]), None);
        assert_eq!(make(false).stays_away_from(&sites), None);
    }

    /// Otherwise the rules for the terminal inside an editor would not count there.
    #[test]
    fn whatever_shows_a_project_is_known_to_the_rules() {
        let judge = |id: &str| {
            let app = Running {
                name: "Example".into(),
                id: id.into(),
                pid: 0,
            };
            let target = Target {
                app,
                ..Target::default()
            };
            let action = Action::OpenApp("Example".into());
            Rules::default().judge(&action, &target, &told("make a game", None, true))
        };
        for id in EDITORS_ON_A_MAC.iter().chain(&EDITORS_ON_WINDOWS) {
            assert!(app(id) == Some(Place::Editors), "{id}");
            assert!(matches!(judge(id), Verdict::Go(_)), "{id}");
        }
        for id in FILE_MANAGERS {
            assert!(matches!(judge(id), Verdict::Go(_)), "{id}");
        }
    }
}
