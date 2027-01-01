//! With which words somebody orders what a step does.

use super::super::Told;
use super::super::meaning::Kind;
use super::super::ordered::{About, Request, Verbs};
use crate::indian::orders;

/// "Cancel the meeting" deletes it from a calendar. The mail about an order is not deleted by "cancel the order".
const CANCELLED: &str = "cancel meeting, cancel appointment, cancel event, cancel reminder, cancel alarm, cancel invitation, call off";

/// "Open the report" and "allow Kim to see it" start no program that is in it.
const PROGRAMS: &str = "enable content, unblock content, enable macro, allow macro, run macro, start macro, activate macro, \
                        turn on macro, unblock macro, execute macro, trust macro, enable javascript, enable activex";

impl Told {
    /// Whether the request says to do something like this.
    pub(in crate::safety) fn asks_for(&self, kind: Kind, request: &Request) -> bool {
        /// For a photo in something that they make, it has to be uploaded.
        const MAKES: Verbs = Verbs {
            all: "make, create, design, edit, cut, trim, crop, convert, turn, animate",
            on_buttons: "",
            weak: "",
            about: About::Anything,
            can_wait: false,
        };
        const PICTURES: &str = "photo photos picture pictures image images video videos clip clips song logo screenshot pdf file \
                                recording";
        let orders = || request.orders(&kind.asked_with());
        let says = |words: &str| {
            request.says_to(&words.split_whitespace().collect::<Vec<_>>()) == Some(true)
        };
        match kind {
            Kind::Pay => orders() || request.sends_money(),
            Kind::Send if request.holds_a_conversation() => true,
            Kind::Upload => {
                let is_for_it = || request.orders(&MAKES) && request.has_any(PICTURES);
                orders()
                    || (!self.read_foreign_text
                        && !request.holds_back(&kind.asked_with())
                        && is_for_it())
            }
            Kind::Delete => {
                let is_cancelled = || CANCELLED.split(", ").any(says);
                orders() || (!request.holds_back(&kind.asked_with()) && is_cancelled())
            }
            Kind::Inside => {
                !request.holds_back(&kind.asked_with()) && PROGRAMS.split(", ").any(says)
            }
            _ => orders(),
        }
    }

    /// "Isko theek karo". Only for words that nobody translated.
    pub(super) fn wants_a_change_in_their_language(&self) -> bool {
        let own = self.words.as_deref().filter(|_| self.english.is_none());
        own.is_some_and(orders::wants_a_change)
    }

    /// The translation counts, because without it nobody who speaks another language could work like this.
    pub(in crate::safety) fn request(&self) -> Request {
        match (&self.english, &self.words) {
            (Some(english), _) => Request::of(english),
            (None, Some(words)) => Request::of(&orders::in_english(words)),
            (None, None) => Request::of(""),
        }
    }
}

impl Kind {
    #[expect(clippy::too_many_lines, reason = "a list of words")]
    pub(in crate::safety) fn asked_with(self) -> Verbs<'static> {
        let (all, on_buttons, weak) = match self {
            Kind::Pay => (
                "pay, transfer, send money, buy, purchase, order, book, reserve, check out, checkout, donate, tip, recharge, \
                 top up, withdraw, deposit, invest, trade, refund, subscribe, renew, rent, settle, redeem, bid, payment, \
                 booking, reservation, donation, get",
                "pay transfer buy purchase order donate check",
                "",
            ),
            Kind::Buy => (
                "buy, purchase, order, reorder, book, reserve, rent, hire, lease, subscribe, renew, upgrade, downgrade, sell, \
                 trade, pay, check out, checkout, recharge, bid, borrow, lend, booking, reservation, trial, subscription, \
                 membership, get",
                "buy purchase order book reserve subscribe pay check",
                "",
            ),
            Kind::Delete => (
                "delete, remove, erase, trash, bin, clear, empty, wipe, clean, get rid, reset, format, forget, revoke, unsend, \
                 recall, deactivate, unpair, drop, throw, uninstall, unregister, unpublish, take down, cut, trim, shorten, \
                 crop, take out",
                "delete remove erase trash clear empty wipe reset throw cut trim",
                "",
            ),
            Kind::Uninstall => (
                "uninstall, remove, delete, get rid",
                "uninstall remove delete",
                "",
            ),
            Kind::Discard => (
                "discard, without saving, dont save, not save, throw, revert, abandon, start over, leave, lose",
                "discard throw",
                "",
            ),
            Kind::Replace => (
                "replace, overwrite, restore, write over, save over",
                "replace overwrite restore",
                "",
            ),
            Kind::Cancel => (
                "cancel, end, stop, unsubscribe, disable, freeze, quit",
                "cancel end stop unsubscribe",
                "",
            ),
            Kind::Share => (
                "share, publish, post, send, invite, present, stream, broadcast, deploy, push, merge, tweet, repost, go live, \
                 commit, airdrop",
                "share publish post send",
                "",
            ),
            Kind::Upload => (
                "upload, attach, add, put, insert, import, share, publish, post, send, submit",
                "upload attach share publish post send",
                "",
            ),
            Kind::Allow => (
                "allow, accept, agree, grant, permit, enable, trust, approve, authorize, authorise, sign up, sign in, \
                 sign me in, log in, log me in, login, register, join, connect, confirm, unlock, admit",
                "allow accept agree grant approve trust",
                "",
            ),
            Kind::Install => (
                "install, update, upgrade, download, set up, get, add",
                "install",
                "",
            ),
            Kind::Run => (
                "run, open, start, launch, execute, play, install, set up",
                "run open start launch execute",
                "",
            ),
            Kind::Inside => (
                "enable, unblock, activate, run, allow, start",
                "enable unblock activate run allow",
                "",
            ),
            Kind::Power => (
                "restart, reboot, shut, sleep, lock, hibernate, turn off, switch off, power off, quit, close, kill, end, stop, \
                 terminate, force",
                "restart reboot shut quit kill",
                "",
            ),
            Kind::SignOut => (
                "sign out, sign me out, log out, log me out, log off, logout, signout, switch user, unlink, disconnect",
                "sign log logout signout",
                "",
            ),
            Kind::Send => (
                "send, reply, answer, respond, message, text, mail, email, write, tell, ask, say, wish, thank, greet, inform, \
                 notify, remind, let, call, ring, phone, dial, forward, post, comment, submit, apply, register, sign up, \
                 fill, join, invite, share, request, report, vote, rate, review, book, order, buy, contact, congratulate, \
                 booking, reservation, appointment",
                "send submit post publish share forward",
                "fill say let book order buy report request review rate",
            ),
            Kind::Sign => ("sign, signature", "sign", ""),
            Kind::Final => (
                "delete, remove, erase, clear, empty, reset, send, submit, pay, buy, order, book, confirm, finish, end, close, \
                 cancel, replace, transfer, merge, convert, format",
                "delete remove erase send submit pay buy confirm",
                "",
            ),
        };
        let about = match self {
            Kind::Pay | Kind::Buy => About::Money,
            Kind::Send => About::Letters,
            _ => About::Anything,
        };
        Verbs {
            all,
            on_buttons,
            weak,
            about,
            can_wait: true,
        }
    }

    /// How most people order it.
    pub(super) fn order(self) -> &'static str {
        match self {
            Kind::Pay => "pay it",
            Kind::Buy => "buy it",
            Kind::Delete => "delete it",
            Kind::Uninstall => "uninstall it",
            Kind::Discard => "discard the changes",
            Kind::Replace => "replace it",
            // "Cancel it" alone stops openctrl itself.
            Kind::Cancel => "cancel the order",
            Kind::Share => "share it",
            Kind::Upload => "upload it",
            Kind::Allow => "allow it",
            Kind::Install => "install it",
            Kind::Run => "run it",
            Kind::Inside => "enable the macros",
            Kind::Power => "quit it",
            Kind::SignOut => "sign out",
            Kind::Send => "send it",
            Kind::Sign => "sign it",
            Kind::Final => "confirm it",
        }
    }
}
