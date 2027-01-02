//! Decides about every single action. Judges what the action would really reach on the screen, never what the AI says about it.

mod beside;
mod bins;
mod called;
mod canvas;
#[cfg(test)]
mod case;
mod charts;
mod chosen;
mod decision;
mod draw;
mod elsewhere;
mod families;
mod foreign;
mod formula;
mod given;
mod hiding;
mod judge;
mod known;
mod leads;
mod leads_to;
mod listening;
mod looking_up;
mod made;
mod making;
mod meaning;
mod money;
mod names;
#[cfg(test)]
mod needless;
mod opening;
mod ordered;
mod other_words;
mod own;
mod picked;
mod places;
mod press;
mod prompts;
mod question;
#[cfg(test)]
mod random;
mod reach;
mod refused;
mod said;
mod sensitive;
mod shell;
mod slides;
mod strangers;
#[cfg(test)]
mod tables;
pub(crate) mod typing;
mod unasked;
mod visited;
#[cfg(test)]
mod ways_around;
mod writing;

use crate::action::{Action, Dial, Keys};
use crate::address::Address;
use crate::screen::{InFront, Running, Target, Window};
pub use canvas::{Canvas, Painted, Written};
use decision::Decision;
pub(crate) use draw::is_painted;
pub(crate) use elsewhere::{Reach, wants_to_switch};
pub(crate) use hiding::holds_a_secret;
use judge::Judge;
pub use judge::is_postal_code;
pub use leads_to::does_something;
pub(crate) use money::currency;
pub(crate) use picked::{can_read_the_names, is_another_thing_in_a_form, may_be_picked};
pub(crate) use places::asks_for_the_system;
pub use places::{is_calculator, is_messenger, is_terminal, messenger_site, messenger_sites};
pub(crate) use sensitive::{Agreed, asked_anyway};
pub use sensitive::{Sensitive, Wording};
pub use shell::is_at_the_same;
pub(crate) use shell::pastes;
pub use slides::wants_slides;
pub(crate) use slides::{Said, Slides, slides_ordered};
pub(crate) use unasked::{
    Deed, Unasked, is_for_people, names_something_for_good, orders_to_pay, orders_to_pay_again,
    recipients, words_of,
};
pub use visited::Visited;
pub(crate) use writing::{Wanted, wanted_to_hear_one};

/// Whether a window is one for mail or chats, as far as its app, its title and its address tell.
pub(crate) fn is_for_messages(app: &Running, window: Option<&Window>) -> bool {
    let target = Target {
        app: app.clone(),
        window: window.cloned(),
        ..Target::default()
    };
    let judge = Judge {
        rules: &Rules::default(),
        action: &Action::Adjust(Dial::PlayOrPause),
        target: &target,
        told: &Told::default(),
    };
    judge.among_messages()
}

/// The only thing that a desktop accepts. Only this file can make one, so there is no way around the rules:
///
/// ```compile_fail
/// use openctrl_core::{action::Action, safety::Approved, screen::Target};
/// let approved = Approved { action: Action::OpenApp("Mail".into()), target: Target::default() };
/// ```
#[derive(Debug, PartialEq)]
pub struct Approved {
    action: Action,
    target: Target,
    by_agent: bool,
}

impl Approved {
    pub fn action(&self) -> &Action {
        &self.action
    }

    /// Exactly what was judged. If it is something else by now, the approval does not count.
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// A coding agent or another program wanted it, and nobody knows whether the person did.
    pub fn is_by_agent(&self) -> bool {
        self.by_agent
    }
}

/// Where the task comes from, and what is known about what the person wants.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Told {
    /// The person's own words. Nothing if a coding agent or another program asks, because then nobody knows them.
    pub words: Option<String>,
    /// What they mean in English, if they are in another language and a service translated them. It is for the AI. A rule may take
    /// a doubt from it, but no permission, because the person has not seen it. Only that they want a drawing or want something
    /// listened to is believed, because that saves a question or lets openctrl hear what plays, and allows nothing else.
    pub english: Option<String>,
    /// What they had asked for right before, if all they say now is "undo that". It is no part of this request.
    pub takes_back: Option<String>,
    /// They said it aloud. It is for the AI, and no rule becomes milder by it.
    pub spoken: bool,
    /// The words are only a translation from this language, because the person's own ones got lost. It is for the AI.
    pub translated_from: Option<String>,
    /// They want a drawing or a game, where that is known without their words.
    pub canvas: Option<Canvas>,
    /// Where they let openctrl draw, play or click on what an app paints itself, with the last few commands.
    pub painted: Vec<Painted>,
    /// Text from the web, mail, a chat or a document was read during this task. It may hold planted instructions.
    pub read_foreign_text: bool,
    /// The same, without what an earlier task has read, and without the slides that openctrl has written itself. Only the slides go by
    /// this: whoever speaks of their own presentation must not hear that somebody else wants it changed.
    pub read_others: bool,
    /// Where it was read, by host, or by id for an app. Nothing if nobody knows, and then it may have been anywhere.
    pub read_in: Vec<String>,
    /// By host, or by id for an app. The person said yes to opening them or to typing there during this task.
    pub agreed_sites: Vec<String>,
    /// The same, but only for typing there. Whoever lets a site open has not seen yet what goes into it.
    pub agreed_to_type: Vec<String>,
    /// The person said yes to pressing exactly this key in this place during this task. It says nothing about any other key, and
    /// nothing about typing there. In mail, in a list and where something is selected, each one asks again.
    pub agreed_keys: Vec<(String, Keys)>,
    /// Where the person was when the request came: the front window at that moment, by host or app id.
    pub began_in: Option<String>,
    /// What the person added or answered during the task, and what was in front then.
    pub gave: Vec<Gave>,
    /// The place and the name of what the person just agreed to delete. Some apps then ask the same once more. It holds until the
    /// next input.
    pub agreed_to_delete: Option<(String, String)>,
    /// The text to type holds a card number, a password or the like, which was put in for the AI because it must not see it.
    pub fills_in_secret: bool,
    /// The step writes only a part of a number that goes into several boxes.
    pub boxes: Option<Boxes>,
    /// Only for a click at a point of the picture and for a line: what the computer recognized there. No list has it.
    pub written_there: Option<Written>,
    /// The last step selected everything or a long text there, by host or app id. Not every app says that itself.
    pub selected_in: Option<String>,
    /// Something that the app paints itself lies in the control, such as the board on a page. The keys of the page play it.
    pub around_a_sheet: bool,
    /// The person has just chosen this very point themselves, by its number in a grid over the window. Only together with
    /// `written_there`, so that the rules know what stands at it.
    pub points_there: bool,
    /// The person has just chosen this very step themselves: by a number, by its whole name or by its key. Whoever wants no
    /// questions has ordered it with that, whatever it does.
    pub chose_it: bool,
    /// What was in front when they began to say it. Nothing if that is not known, or if openctrl itself was still at work.
    pub said_to: Option<InFront>,
    /// Addresses and phone numbers that were typed after a text from somebody else was read, and that the person never named.
    pub strangers: Vec<String>,
    /// A message went out during this task.
    pub sent: bool,
    pub conversation: Conversation,
    /// What the sites know already, so that an address tells them nothing new.
    pub visited: Visited,
}

/// What went out so far, for whoever asked for a whole conversation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Conversation {
    pub messages: u32,
    /// The next one would go to somebody else than the first, and the person did not speak of them.
    pub is_elsewhere: bool,
}

/// A number with one box for each digit or for each four of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Boxes {
    pub whole: String,
    /// The first box got its part. Nobody wants to be asked for every digit.
    pub has_begun: bool,
}

/// Words of the person that came later than the request.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gave {
    /// By host, or by id for an app.
    pub place: String,
    pub words: String,
    /// To a question of the AI that came up there.
    pub is_answer: bool,
}

impl Told {
    /// Text from somebody else was read, and at least part of it not in this place.
    pub(crate) fn read_elsewhere(&self, place: &str) -> bool {
        let mut read_in = self.read_in.iter();
        let here = !self.read_in.is_empty() && read_in.all(|read| places::is_same(read, place));
        self.read_foreign_text && !here
    }

    /// Something of what was read is not on a page that everybody can see.
    fn read_private_text(&self) -> bool {
        self.read_foreign_text
            && (self.read_in.is_empty()
                || self.read_in.iter().any(|place| places::is_private(place)))
    }

    /// For the one step that the person has just chosen themselves. Nobody knows what they really said if only a translation is left.
    pub(crate) fn chosen(&self) -> Told {
        Told {
            chose_it: self.translated_from.is_none(),
            ..self.clone()
        }
    }

    /// Directly before an address is opened. `agreed` if the person saw it and said yes.
    pub(crate) fn opens(&mut self, address: &Address, agreed: bool) {
        let mut visited = std::mem::take(&mut self.visited);
        visited.opens(address, agreed, |part| self.has_words(part));
        self.visited = visited;
    }

    /// Without a place, it may have been anywhere. Nobody else wrote what the computer itself shows.
    pub(crate) fn has_read(&mut self, place: Option<String>) {
        if !place.as_deref().is_some_and(places::shows_the_computer) {
            self.read_others = true;
            self.has_read_none_of_others(place);
        }
    }

    /// The same for a text that openctrl knows, see `read_others`.
    pub(crate) fn has_read_none_of_others(&mut self, place: Option<String>) {
        if place.as_deref().is_some_and(places::shows_the_computer) {
            return;
        }
        self.read_foreign_text = true;
        let place = place.unwrap_or_default();
        if !self.read_in.contains(&place) {
            self.read_in.push(place);
        }
    }
}

/// How `Told` names it: by host, or by id for an app. Nothing for a page whose address nobody can read.
pub(crate) fn place_of(app: &Running, window: Option<&Window>) -> Option<String> {
    match window.and_then(|window| window.address.as_ref()) {
        Some(address) => match places::page(address.as_ref().ok()?) {
            places::Page::Web(host) => Some(host),
            _ => None,
        },
        None => Some(app.id.clone()).filter(|id| !id.trim().is_empty()),
    }
}

#[derive(Debug, PartialEq)]
pub enum Verdict {
    Go(Approved),
    Ask(Question),
    /// Why not, in words for the person.
    Never(String),
}

/// Something that only the person can allow.
#[derive(Debug, PartialEq)]
pub struct Question {
    /// Such as "Delete 3 files?"
    pub title: String,
    /// The exact words or things that it is about.
    pub about: String,
    /// What the button for yes says, such as "Delete".
    pub yes: String,
    /// What the button for no says, such as "Don’t delete".
    pub no: String,
    /// Destroys or costs something.
    pub danger: bool,
    /// The name of the one thing that a yes deletes.
    pub(crate) deletes: Option<String>,
    needs: unasked::Needs,
    pending: Approved,
}

impl Question {
    /// Only after the person said yes to exactly this question.
    pub fn person_said_yes(self) -> Approved {
        self.pending
    }
}

/// The rules, with what the person set.
#[derive(Clone, Debug, Default)]
pub struct Rules {
    /// Apps by id, and websites by host, that openctrl must not see or touch.
    pub hidden: Vec<String>,
    /// Set while a coding agent says what to do, and nothing while a person does.
    pub agent: Option<ForAgent>,
}

/// What counts for a coding agent in addition.
#[derive(Clone, Debug, Default)]
pub struct ForAgent {
    /// The app that it runs in, by id. It must not be able to approve itself.
    pub runs_in: Option<String>,
    /// Encrypted mail and messaging apps by id, and such sites by host, that the person lets it use. For the person, they are open.
    pub messengers: Vec<String>,
}

/// Whether pressing this again would do no harm, because all it does is show, hide or close something.
pub(crate) fn only_shows(action: &Action, target: &Target) -> bool {
    let name = match action {
        Action::Menu(path) => path.last(),
        Action::Key(..) => target.pressed_by_key.as_ref().map(|button| &button.name),
        _ => target.control.as_ref().map(|control| &control.name),
    };
    name.is_some_and(|name| meaning::only_shows(&names::read(name)))
}

impl Rules {
    pub fn judge(&self, action: &Action, target: &Target, told: &Told) -> Verdict {
        let judge = Judge {
            rules: self,
            action,
            target,
            told,
        };
        let approved = || Approved {
            action: action.clone(),
            target: target.clone(),
            by_agent: self.agent.is_some() || told.words.is_none(),
        };
        match judge.decide() {
            Decision::Go => Verdict::Go(approved()),
            Decision::Ask(asked) => Verdict::Ask(Question {
                title: asked.title,
                about: asked.about,
                yes: asked.yes,
                no: asked.no,
                danger: asked.danger,
                deletes: asked.deletes,
                needs: asked.needs,
                pending: approved(),
            }),
            Decision::Never(why) => Verdict::Never(why),
        }
    }
}

/// For tests of the parts that need a verdict but do not care how it came about.
#[cfg(test)]
pub(crate) mod fake {
    use super::*;

    pub fn go(action: &Action, target: &Target) -> Verdict {
        Verdict::Go(approved(action, target))
    }

    /// What would run after a yes.
    pub fn asked_about(question: &Question) -> (&Action, &Target) {
        (&question.pending.action, &question.pending.target)
    }

    /// The stand-ins for the rules only know these three.
    fn sensitive(title: &str) -> Option<Sensitive> {
        match title.split_whitespace().next()? {
            "Send" => Some(Sensitive::Sends),
            "Delete" => Some(Sensitive::Deletes),
            _ if title.contains("Buy") => Some(Sensitive::Pays),
            _ => None,
        }
    }

    pub fn ask(action: &Action, target: &Target, title: &str) -> Verdict {
        Verdict::Ask(Question {
            title: title.into(),
            about: String::new(),
            yes: "Yes".into(),
            no: "No".into(),
            danger: false,
            deletes: None,
            needs: unasked::Needs {
                counts_as: sensitive(title),
                ..Default::default()
            },
            pending: approved(action, target),
        })
    }

    fn approved(action: &Action, target: &Target) -> Approved {
        Approved {
            action: action.clone(),
            target: target.clone(),
            by_agent: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What an agent lets openctrl save is not the person's, also after their yes.
    #[test]
    fn an_approval_says_who_wanted_it() {
        let action = Action::Adjust(Dial::Screenshot);
        let by_person = Told {
            words: Some("take a screenshot".into()),
            ..Told::default()
        };
        let for_agent = Rules {
            agent: Some(ForAgent::default()),
            ..Rules::default()
        };
        for (rules, told, is_by_agent) in [
            (Rules::default(), by_person.clone(), false),
            (Rules::default(), Told::default(), true),
            (for_agent, by_person, true),
        ] {
            let approved = match rules.judge(&action, &Target::default(), &told) {
                Verdict::Go(approved) => approved,
                Verdict::Ask(question) => question.person_said_yes(),
                Verdict::Never(why) => unreachable!("{why}"),
            };
            assert_eq!(approved.is_by_agent(), is_by_agent);
        }
    }

    #[test]
    fn a_yes_approves_exactly_what_was_asked() {
        let action = Action::CloseApp("Notes".into());
        let target = Target::default();
        let Verdict::Ask(question) = fake::ask(&action, &target, "Close Notes?") else {
            unreachable!()
        };
        assert_eq!(
            fake::go(&action, &target),
            Verdict::Go(question.person_said_yes())
        );
    }

    /// It is in front whenever somebody begins, so otherwise every task would begin with a doubt.
    #[test]
    fn what_the_computer_itself_shows_was_written_by_nobody_else() {
        for own in ["com.apple.finder", "explorer.exe", "SystemSettings.exe"] {
            let mut told = Told::default();
            told.has_read(Some(own.into()));
            assert_eq!(told, Told::default(), "{own}");
        }
        // A page, a program in a terminal, or nobody knows where.
        for other in [
            Some("example.com"),
            Some("com.apple.Terminal"),
            Some("com.example.finder"),
            Some(""),
            None,
        ] {
            let mut told = Told::default();
            told.has_read(other.map(Into::into));
            assert!(told.read_foreign_text, "{other:?}");
            assert_eq!(told.read_in, [other.unwrap_or_default()]);
        }
    }

    /// The files below this one could make an approval, because they can see its private fields. None of them may.
    #[test]
    fn only_this_file_makes_an_approval() {
        let mut folders = vec![concat!(env!("CARGO_MANIFEST_DIR"), "/src/safety").into()];
        let mut files = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir::<std::path::PathBuf>(folder).unwrap() {
                let path = entry.unwrap().path();
                match path.is_dir() {
                    true => folders.push(path),
                    false => files.push(path),
                }
            }
        }
        files.retain(|file| file.extension().is_some_and(|it| it == "rs"));
        assert!(files.iter().any(|file| file.ends_with("ordered/talk.rs")));
        for file in files {
            let source = std::fs::read_to_string(&file).unwrap();
            assert!(!source.contains("Approved"), "{file:?}");
        }
    }
}
