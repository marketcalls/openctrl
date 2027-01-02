//! What somebody else gets: the answer to an invitation, an invitation, the changes of a program, or a call.

use super::super::Sensitive;
use super::super::judge::Judge;
use super::super::names::{self, shown};
use super::super::ordered::is_in;
use super::{Beside, saves};
use crate::screen::{Control, Role};

const GUESTS: &str = "guest guests invitee invitees attendee attendees participants";
/// How many of them sleep in a hotel, and not who they are.
const COUNTED: &str =
    "adult adults child children infant infants guest guests person persons people";

impl Judge<'_> {
    pub(super) fn answers(&self, control: &Control, words: &[String]) -> Option<Beside> {
        self.answers_an_invitation(control, words)
            .or_else(|| self.invites_guests(control, words))
            .or_else(|| self.brings_it_to_the_others(control, words))
            .or_else(|| calls(control))
    }

    /// Whoever invited them gets it, also a "No".
    fn answers_an_invitation(&self, control: &Control, words: &[String]) -> Option<Beside> {
        const ANSWERS: [&str; 9] = [
            "accept",
            "yes",
            "maybe",
            "tentative",
            "no",
            "decline",
            "going",
            "not going",
            "interested",
        ];
        const INVITES: &[&str] = &[
            "invited you",
            "invites you",
            "invitation from",
            "are you going",
            "will you attend",
            "are you attending",
            "rsvp",
        ];
        let asks = || {
            let around = self.texts_around(control);
            let mut texts = around.iter().map(|it| it.trim().to_lowercase());
            self.speaks_of(control, INVITES) || texts.any(|it| it == "going?" || it == "attending?")
        };
        let name = words.join(" ");
        if !self.is_button(control) || !ANSWERS.contains(&name.as_str()) || !asks() {
            return None;
        }
        match name.as_str() {
            "accept" => Beside::new(Sensitive::Sends, "Accept the invitation?", "Accept"),
            "decline" => Beside::new(Sensitive::Sends, "Decline the invitation?", "Decline"),
            _ => {
                let name = shown(&control.name, 20);
                let title = format!("Answer the invitation with \u{201c}{name}\u{201d}?");
                Beside::new(Sensitive::Sends, title, "Answer")
            }
        }
    }

    /// An appointment with guests. The calendar writes to all of them when it is saved.
    fn invites_guests(&self, control: &Control, words: &[String]) -> Option<Beside> {
        if !self.is_button(control) || !saves(words) {
            return None;
        }
        let is_for_guests = |name: &str| names::read(name).words.iter().any(|it| is_in(GUESTS, it));
        let fields = self.target.fields.iter();
        let mut fields = fields.filter(|it| is_for_guests(&it.name));
        let is_somebody = |it: &&str| !it.is_empty() && !is_a_number_of_guests(it);
        let written = fields.find_map(|it| Some(it.content.trim()).filter(is_somebody));
        // "Guests: mara@example"
        let told = || {
            let around = self.texts_around(control);
            let mut told = around.into_iter().filter_map(|it| it.split_once(':'));
            told.find_map(|(name, who)| {
                (is_for_guests(name) && who.contains('@')).then(|| who.trim().to_owned())
            })
        };
        let who = written.map(ToOwned::to_owned).or_else(told)?;
        let title = format!("Save it and invite {}?", shown(&who, 60));
        Beside::new(Sensitive::Sends, title, "Invite")
    }

    /// "Sync Changes 2" in an editor for code sends what was committed.
    fn brings_it_to_the_others(&self, control: &Control, words: &[String]) -> Option<Beside> {
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let syncs = matches!(
            words[..],
            ["sync", "changes", ..] | ["commit", "and", "sync"] | ["commit", "sync"]
        );
        let title = format!("{}?", shown(&control.name, 40));
        (self.is_button(control) && syncs).then(|| Beside::new(Sensitive::Sends, title, "Sync"))?
    }
}

/// A telephone number as a link. "4711 2208 1950" is the number of an order, and "1914-1918" are years.
fn calls(control: &Control) -> Option<Beside> {
    const SHORTEST: usize = 7;
    let name = control.name.trim();
    let is_number = name
        .chars()
        .all(|c| c.is_ascii_digit() || "+-()./ \u{a0}\u{2011}".contains(c));
    let digits = name.chars().filter(char::is_ascii_digit).count();
    let begins = name.starts_with(['+', '(']);
    let calls = control.role == Role::Link && is_number && begins && digits >= SHORTEST;
    calls.then(|| {
        Beside::new(
            Sensitive::Sends,
            format!("Call {}?", shown(name, 40)),
            "Call",
        )
    })?
}

/// "2" and "2 adults, 1 child".
fn is_a_number_of_guests(text: &str) -> bool {
    let words = names::read(text).words;
    let counts = words.iter().any(|it| is_in(COUNTED, it));
    let is_short = text.len() < 4 && text.chars().all(|it| it.is_ascii_digit());
    !text.contains('@') && (counts || is_short)
}
