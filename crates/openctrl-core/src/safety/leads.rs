//! The names of buttons that only open, show or arrange something, or play it.
//!
//! What a button does when nobody knows its name cannot be told from that name: "Flatten" closes a trade, and "Clock out" ends a working
//! day. So for whoever only chooses a name from a list, the names that are free are listed here, and not those that are dangerous. What is
//! missing in this list costs a moment, because then the AI does it. What is wrong in it can cost more, so a word belongs here only if
//! it does no harm beside each of the others.

use super::names::Name;
use super::ordered::is_in;

/// A name may begin with these, and most of them are names of their own.
const VERBS: &str = "show hide view see find search browse read learn preview expand collapse sort filter scroll open write compose new \
                     edit play pause next previous back";

/// What people look at, and in which order. "Unread" or "Newest first" is a whole name.
const PLACES: &str = "\
    home start inbox inboxes drafts sent unread read starred flagged pinned favorites favourites bookmarks archived completed hidden \
    shared recent recents recently upcoming past current opened modified added created newest oldest latest earliest newer older \
    newest first last more less all results \
    today day days week weeks month months year years agenda calendar calendars timetable \
    folders files documents notes photos pictures images videos albums songs artists playlists podcasts episodes chapters movies books \
    pages tabs windows slides sheets lists tasks projects contacts people groups friends members chats conversations messages mails \
    emails channels threads events meetings reminders recipes places courses lessons reports categories topics attachments links \
    comments reviews ratings questions answers \
    details info information about overview summary description statistics stats history activity properties options settings \
    preferences tools help menu sidebar navigation contents index library news weather map list grid icons gallery columns rows table \
    fullscreen contact imprint privacy faq \
    name names date dates size sizes type types kind title titles author subject sender alphabetical alphabetically ascending \
    descending distance duration rating popularity relevance";

/// Only behind one of the verbs. Alone, they can be a way to begin one, or to send something there.
const THINGS: &str = "note file folder tab window mail email message chat document event page picture photo video song album artist \
                      playlist podcast episode chapter movie slide sheet list task project contact group reminder recipe place \
                      course lesson thread conversation presentation cart basket reply replies item items version versions";

const SMALL: &str = "a an the my this of in by with without from only and or";

/// Several words that mean one thing. "Back up" and "open to all" would be something else.
const TOGETHER: &str = "go to, go back, back to, jump to, zoom in, zoom out, scroll up, scroll down, page up, page down, full screen, \
                        load more, opening hours, a to z, z to a";

/// "Last 7 days"
fn is_number(word: &str) -> bool {
    word.len() <= 4 && word.bytes().all(|it| it.is_ascii_digit())
}

/// `written` is the name as it stands there.
pub(super) fn only_leads_on(name: &Name, written: &str) -> bool {
    if is_for_programmers(written) {
        return false;
    }
    let words: Vec<_> = name.words.iter().map(String::as_str).collect();
    let (mut rest, mut begins, mut says_something) = (&words[..], true, false);
    while let [word, more @ ..] = rest {
        let together = TOGETHER.split(',').map(|it| it.split_whitespace());
        let together = together.map(Iterator::collect::<Vec<_>>);
        if let Some(several) = together.into_iter().find(|it| rest.starts_with(it)) {
            (rest, says_something) = (&rest[several.len()..], true);
            continue;
        }
        let is_verb = begins && is_in(VERBS, word);
        let is_thing = !begins && is_in(THINGS, word);
        let has_meaning = is_verb || is_thing || is_in(PLACES, word);
        let is_small = is_in(SMALL, word) || says_something && is_number(word);
        if !has_meaning && !is_small {
            return false;
        }
        (rest, says_something) = (more, says_something || has_meaning);
        begins = begins && is_small;
    }
    says_something
}

/// "paperplane.fill" and "new_note": the app shows what the picture on the button is called in its code.
fn is_for_programmers(written: &str) -> bool {
    let letters: Vec<_> = written.trim().chars().collect();
    let joins = |three: &[char]| {
        ['.', '_'].contains(&three[1]) && three[0].is_alphanumeric() && three[2].is_alphanumeric()
    };
    letters.windows(3).any(joins)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::{meaning, names};

    fn leads_on(text: &str) -> bool {
        only_leads_on(&names::read(text), text)
    }

    #[test]
    fn a_name_of_known_words_leads_on() {
        for text in [
            "Next",
            "Next page",
            "Back to inbox",
            "Go to the calendar",
            "Show more",
            "See all reviews",
            "New note",
            "Open",
            "Open the folder",
            "Sort by date",
            "Newest first",
            "Unread",
            "With attachments",
            "Last 7 days",
            "Zoom out",
            "Full screen",
            "Hide completed",
            "Opening hours",
            "A to Z",
        ] {
            assert!(leads_on(text), "{text}");
        }
    }

    /// Known words can mean something else together, and a thing alone says nothing of what happens to it.
    #[test]
    fn one_unknown_word_is_enough_and_so_is_a_thing_alone() {
        for text in [
            "",
            "3",
            "The",
            "Go",
            "Go home now",
            "Back up",
            "Open to all",
            "Open door",
            "Message",
            "Folder",
            "All of it",
            "Show on the big screen",
            "7 days free",
            "zoom.in",
            "show_more",
        ] {
            assert!(!leads_on(text), "{text}");
        }
    }

    /// Or one of them would make the other worthless.
    #[test]
    fn no_word_of_the_list_is_one_that_does_something() {
        let all = [VERBS, PLACES, THINGS, SMALL].map(str::split_whitespace);
        let is_risky = |word: &&str| meaning::risk(&names::read(word)).is_some();
        let risky: Vec<_> = all.into_iter().flatten().filter(is_risky).collect();
        assert!(risky.is_empty(), "{risky:?}");
    }
}
