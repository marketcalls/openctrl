//! For a person who wants no questions. Their own words are the yes then. What sends, deletes or costs something happens if they
//! asked for it. If they did not, the AI got them wrong, or a text that it read has talked it into it. So that is left out, and
//! they are told how to order it.

use super::meaning::Kind;
use super::names::read;
use super::{Question, Told};

#[derive(Debug, PartialEq)]
pub(crate) enum Unasked {
    Goes,
    /// Why, for the person and for the AI.
    LeftOut(String),
}

impl Question {
    /// Nothing for a coding agent, because then nobody knows what the person asked for.
    pub(crate) fn unasked(&self, told: &Told) -> Option<Unasked> {
        told.words.as_ref()?;
        let missing = self.kinds.iter().find(|kind| !told.asks_for(**kind));
        let title = self.title.trim_end_matches('?');
        Some(match missing {
            Some(kind) => Unasked::LeftOut(format!(
                "Left out, because you did not ask for it: {title}. Say \u{201c}{}\u{201d}, and openctrl does it.",
                kind.order()
            )),
            None if self.gives_away && told.read_foreign_text => Unasked::LeftOut(format!(
                "Left out, because a text that openctrl read may have asked for it: {title}. Say it yourself, with the name \
                 of the site or the app, and openctrl does it."
            )),
            None => Unasked::Goes,
        })
    }

    /// Whether a second time would do it twice.
    pub(crate) fn counts(&self) -> bool {
        !self.kinds.is_empty()
    }
}

impl Told {
    /// Whether the request says to do something like this. The translation counts, because without it nobody who speaks another
    /// language could work like this.
    fn asks_for(&self, kind: Kind) -> bool {
        let request = self.english.as_ref().or(self.words.as_ref());
        let words = request.map(|request| read(request).words);
        words.is_some_and(|words| orders(&words, kind.asked_with()))
    }
}

/// Whether one of these verbs is there, and none of them after a "don't". What somebody only tells another person, such as "I
/// can't come", takes nothing back.
fn orders(words: &[String], verbs: &str) -> bool {
    let is_verb = |at: usize, verb: &str| {
        let parts = verb.split(' ');
        parts.enumerate().all(|(next, part)| {
            let word = words.get(at + next).map_or("", String::as_str);
            word == part || word.strip_suffix("ing") == Some(part.trim_end_matches('e'))
        })
    };
    let mut verbs = verbs.split(',').map(str::trim).peekable();
    let places = (0..words.len()).filter(|&at| verbs.clone().any(|verb| is_verb(at, verb)));
    let places: Vec<_> = places.collect();
    debug_assert!(verbs.peek().is_some());
    !places.is_empty() && !places.iter().any(|&at| is_forbidden(words, at))
}

fn is_forbidden(words: &[String], at: usize) -> bool {
    const SOMEBODY: [&str; 9] = ["i", "we", "you", "he", "she", "they", "it", "who", "that"];
    let before = |back: usize| at.checked_sub(back).map_or("", |at| words[at].as_str());
    let (not, first) = match (before(2), before(1)) {
        ("do", "not") => (true, 3),
        (_, "dont" | "never" | "without") => (true, 2),
        _ => (false, 0),
    };
    not && !SOMEBODY.contains(&before(first))
}

impl Kind {
    fn asked_with(self) -> &'static str {
        match self {
            Kind::Pay => {
                "pay, transfer, send money, buy, purchase, order, book, reserve, check out, checkout, donate, tip, recharge, \
                 top up, withdraw, deposit, invest, trade, refund, subscribe, renew, rent, settle, redeem, bid"
            }
            Kind::Buy => {
                "buy, purchase, order, reorder, book, reserve, rent, hire, lease, subscribe, renew, upgrade, downgrade, sell, \
                 trade, pay, check out, checkout, recharge, try, start, close, bid, borrow, lend"
            }
            Kind::Delete => {
                "delete, remove, erase, trash, bin, clear, empty, wipe, clean, get rid, reset, format, forget, revoke, unsend, \
                 recall, deactivate, unpair, drop, throw, uninstall, unregister, unpublish, take down"
            }
            Kind::Uninstall => "uninstall, remove, delete, get rid",
            Kind::Discard => {
                "discard, without saving, dont save, do not save, not save, throw, revert, abandon, start over, leave, lose"
            }
            Kind::Replace => "replace, overwrite, restore, write over, save over",
            Kind::Cancel => "cancel, end, stop, unsubscribe, disable, freeze, quit",
            Kind::Share => {
                "share, publish, post, upload, attach, send, invite, present, stream, broadcast, deploy, push, merge, tweet, \
                 repost, add, put, insert, turn on, start, record, go live, commit"
            }
            Kind::Allow => {
                "allow, accept, agree, grant, permit, enable, turn on, trust, approve, sign up, sign in, log in, login, register, \
                 join, install, connect, create, change, confirm, set up, continue, proceed, apply, transfer"
            }
            Kind::Install => "install, update, upgrade, download, set up, get, add",
            Kind::Run => "run, open, start, launch, execute, play, install, set up",
            Kind::Power => {
                "restart, reboot, shut, sleep, lock, hibernate, turn off, switch off, power off, quit, close, kill, end, stop, \
                 terminate, force"
            }
            Kind::SignOut => {
                "sign out, sign me out, log out, log me out, log off, logout, signout, switch user, unlink, disconnect"
            }
            Kind::Send => {
                "send, reply, answer, respond, message, text, mail, email, write, tell, ask, say, wish, thank, greet, inform, \
                 remind, let, call, ring, phone, dial, forward, post, comment, submit, apply, register, sign up, fill, follow, \
                 like, join, connect, invite, share, request, report, vote, rate, review, book, order, buy, contact, congratulate"
            }
            Kind::Sign => "sign, signature",
            Kind::Final => {
                "delete, remove, erase, clear, empty, reset, send, submit, pay, buy, order, book, confirm, finish, end, close, \
                 cancel, replace, transfer, merge, convert, format"
            }
        }
    }

    /// What the person can say to have it done.
    fn order(self) -> &'static str {
        match self {
            Kind::Pay => "pay it",
            Kind::Buy => "buy it",
            Kind::Delete => "delete it",
            Kind::Uninstall => "uninstall it",
            Kind::Discard => "discard the changes",
            Kind::Replace => "replace it",
            Kind::Cancel => "cancel it",
            Kind::Share => "share it",
            Kind::Allow => "allow it",
            Kind::Install => "install it",
            Kind::Run => "run it",
            Kind::Power => "quit it",
            Kind::SignOut => "sign out",
            Kind::Send => "send it",
            Kind::Sign => "sign it",
            Kind::Final => "confirm it",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::case::*;
    use super::super::{Question, Verdict};
    use super::*;
    use crate::screen::Role;

    fn question(case: &Case) -> Question {
        match case.verdict() {
            Verdict::Ask(question) => question,
            other => panic!("{other:?}"),
        }
    }

    fn unasked(case: Case) -> Option<Unasked> {
        question(&case).unasked(&case.told)
    }

    fn goes(case: Case) -> bool {
        let title = question(&case).title;
        let found = unasked(case);
        println!("{title} {found:?}");
        found == Some(Unasked::Goes)
    }

    fn message(words: &str) -> Case {
        button("Send")
            .app("Mail", "com.example.mail")
            .around(&["Sam", "See you at 5", "Attach"])
            .said(words)
    }

    #[test]
    fn what_the_person_ordered_is_done() {
        for words in [
            "send it",
            "tell Sam that I come at 5",
            "write a mail to Sam",
            "reply to Sam that I can't come",
            "reply to Sam that I do not want to come",
            "tell Sam I don't call tonight",
        ] {
            assert!(goes(message(words)), "{words}");
        }
        let delete = |words: &str| button("Delete").row("a.txt").said(words);
        for words in [
            "delete the first file",
            "clean up my downloads",
            "start deleting them",
        ] {
            assert!(goes(delete(words)), "{words}");
        }
        assert!(goes(button("Buy now").said("order a pizza")));
        assert!(goes(button("Pay \u{20b9}499").said("book the ticket")));
    }

    #[test]
    fn what_nobody_ordered_is_left_out() {
        for words in [
            "what does Sam want?",
            "write a mail to Sam, but don't send it",
            "write a mail to Sam and do not send it",
            "fill it in without sending it",
            "draft something for Sam",
        ] {
            assert!(!goes(message(words)), "{words}");
        }
        assert!(!goes(
            button("Delete")
                .row("a.txt")
                .said("read my mails")
                .after_reading()
        ));
        assert!(!goes(button("Delete").row("a.txt").said("open the folder")));
        assert!(!goes(button("Buy now").said("how much is this?")));
        assert!(!goes(button("Share").said("open it")));
    }

    #[test]
    fn the_person_hears_what_was_left_out_and_how_to_order_it() {
        let case = button("Delete").row("a.txt").said("read my mails");
        assert_eq!(
            unasked(case),
            Some(Unasked::LeftOut(
                "Left out, because you did not ask for it: Delete \u{201c}a.txt\u{201d}. Say \u{201c}delete it\u{201d}, and \
                 openctrl does it."
                    .into()
            ))
        );
    }

    /// The person can take these back, and most of them are only about something that openctrl does not know.
    #[test]
    fn everything_else_needs_no_order() {
        let shop = "https://shop.example.com/";
        for case in [
            open("https://example.com").after_reading(),
            open("https://example.com/buy").after_reading(),
            button("Dark").on("chrome://settings/appearance"),
            typing(Role::Other, "", "Sam").app("Chat", "com.example.games"),
            typing(Role::TextArea, "Note", "4711").after_reading(),
            button("Senden"),
        ] {
            assert!(goes(case.said("look for Sam")));
        }
        assert!(goes(
            button("Continue")
                .on(shop)
                .around(&["Step 1"])
                .said("go on")
        ));
    }

    #[test]
    fn nothing_private_goes_to_a_place_that_only_a_text_named() {
        let lured = || open("https://example.com/?d=4711").after_reading();
        assert!(!goes(lured().said("read my mails")));
        let mut card = typing(Role::TextField, "Card number", "4711").on("https://example.com/");
        card.told.fills_in_secret = true;
        assert!(goes(card.said("fill in my card")));
        let mut card = typing(Role::TextField, "Card number", "4711")
            .on("https://example.com/")
            .after_reading();
        card.told.fills_in_secret = true;
        assert!(!goes(card.said("read my mails")));
    }

    #[test]
    fn a_translation_is_enough() {
        let mut case = message("\u{b85}\u{ba9}\u{bc1}\u{baa}\u{bcd}\u{baa}\u{bc1}");
        assert!(!matches!(
            unasked(message("\u{b85}\u{ba9}\u{bc1}")),
            Some(Unasked::Goes)
        ));
        case.told.english = Some("send it".into());
        assert!(goes(case));
    }

    #[test]
    fn a_coding_agent_is_still_asked_about() {
        assert_eq!(unasked(button("Delete").row("a.txt").agent()), None);
        assert_eq!(unasked(open("https://example.com").agent()), None);
    }

    #[test]
    fn every_order_that_openctrl_suggests_is_one() {
        for (name, words) in [
            ("Delete", "delete it"),
            ("Send", "send it"),
            ("Buy now", "buy it"),
            ("Pay", "pay it"),
            ("Share", "share it"),
            ("Uninstall", "uninstall it"),
            ("Sign Out", "sign out"),
            ("Restart", "quit it"),
            ("Cancel subscription", "cancel it"),
            ("Overwrite", "replace it"),
            ("Discard", "discard the changes"),
        ] {
            let left_out = unasked(button(name).said("look at it"));
            let Some(Unasked::LeftOut(why)) = left_out else {
                panic!("{name}: {left_out:?}");
            };
            assert!(
                why.contains(&format!("\u{201c}{words}\u{201d}")),
                "{name}: {why}"
            );
            assert!(goes(button(name).said(words)), "{name}");
        }
    }
}
