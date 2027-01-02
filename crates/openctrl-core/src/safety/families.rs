//! Orders made of a verb and a thing, as in "Place bet" or "End my contract". There are too many of them for a list of phrases.

use super::meaning::{Kind, Risk};
use super::names::key;
use std::sync::OnceLock;

/// Each of these verbs with each of these things.
const FAMILIES: &[(Kind, &str, &str)] = &[
    (
        Kind::Pay,
        "place make confirm submit complete finish finalize finalise accept raise increase double execute",
        "bet bets wager stake trade trades bid bids pledge donation contribution payment deposit transfer transaction \
         investment exchange withdrawal payout",
    ),
    (
        Kind::Pay,
        "initiate start begin process retry try schedule settle repeat",
        "payment payments transfer transaction payout withdrawal dues debt debts bill bills",
    ),
    (Kind::Pay, "open", "position"),
    (Kind::Pay, "leave add give", "tip"),
    (Kind::Pay, "add load", "credits balance money"),
    (
        Kind::Pay,
        "fund back",
        "account wallet balance project campaign",
    ),
    (Kind::Pay, "release", "funds payment money escrow"),
    (Kind::Pay, "convert exchange", "currency cash"),
    (Kind::Buy, "accept take get extend confirm", "loan advance"),
    (
        Kind::Pay,
        "launch start activate boost promote",
        "campaign ad ads promotion auction listing",
    ),
    // "Start a post" only opens an empty field.
    (Kind::Pay, "launch activate boost promote", "post"),
    (
        Kind::Buy,
        "start activate extend switch resume",
        "subscription membership plan trial rental stay lease booking reservation insurance coverage policy contract",
    ),
    (
        Kind::Buy,
        "make confirm complete finish finalize finalise submit",
        "purchase booking rental reservation ride trip subscription renewal seat seats",
    ),
    (
        Kind::Cancel,
        "end stop terminate quit leave discontinue pause suspend withdraw",
        "subscription membership plan trial contract policy lease service agreement insurance coverage renewal",
    ),
    (
        Kind::Cancel,
        "confirm complete finish finalize finalise submit request process start continue schedule approve accept",
        "cancellation termination resignation",
    ),
    (
        Kind::Cancel,
        "void",
        "invoice payment check cheque order transaction receipt",
    ),
    (
        Kind::Delete,
        "confirm complete finish finalize finalise submit request process start continue schedule approve accept",
        "deletion removal erasure deactivation closure",
    ),
    (Kind::Delete, "close", "account accounts"),
    // Everybody in it sees that somebody is gone, and only somebody else can bring them back.
    (
        Kind::Send,
        "leave exit",
        "group groups chat channel community server team room space workspace organization organisation family \
         conversation meeting call class club household",
    ),
    (
        Kind::Send,
        "leave",
        "project event course game waitlist queue network",
    ),
    (
        Kind::Send,
        "quit",
        "group channel community server team class course club job",
    ),
    (
        Kind::Send,
        "end",
        "call meeting chat session conversation live livestream stream broadcast event poll class ride trip auction \
         listing test quiz exam",
    ),
    (
        Kind::Send,
        "finish complete",
        "test quiz exam attempt assessment",
    ),
    (
        Kind::Send,
        "start begin make place join transfer return disconnect",
        "call huddle meeting",
    ),
    (
        Kind::Send,
        "accept confirm",
        "request requests connection invitation invitations proposal friend",
    ),
    (
        Kind::Send,
        "confirm complete finish finalize finalise",
        "registration enrollment enrolment application signup submission attendance",
    ),
    (
        Kind::Send,
        "close",
        "issue ticket poll request case voting auction listing",
    ),
    (Kind::Send, "raise", "dispute complaint claim grievance"),
    (Kind::Send, "open", "dispute"),
    (
        Kind::Send,
        "stop",
        "emails mails texts newsletter newsletters",
    ),
    (Kind::Share, "make go", "public live"),
    (
        Kind::Share,
        "start begin",
        "sharing broadcast broadcasting livestream stream streaming rollout release",
    ),
    (
        Kind::Allow,
        "make assign appoint promote",
        "admin admins administrator owner host cohost moderator",
    ),
    (Kind::Allow, "add", "admin administrator owner moderator"),
    (
        Kind::Send,
        "accept confirm",
        "contract agreement lease appointment delivery",
    ),
    (
        Kind::Send,
        "sign",
        "contract agreement petition document documents lease form letter here it this",
    ),
    (
        Kind::Send,
        "file",
        "claim return tax taxes complaint report dispute appeal grievance",
    ),
    (
        Kind::Send,
        "schedule make confirm",
        "appointment visit viewing pickup delivery",
    ),
    (Kind::Send, "cast", "vote ballot"),
    (Kind::Send, "add", "friend"),
    // The other side gets the name and the number of whoever is signed in.
    (Kind::Send, "get", "callback quote quotes price"),
    (
        Kind::Send,
        "contact",
        "seller sellers owner agent dealer broker builder landlord advertiser buyer",
    ),
    (
        Kind::Share,
        "add",
        "participant participants people member members collaborator collaborators attendee attendees",
    ),
    (
        Kind::Allow,
        "record",
        "meeting call session conversation class lecture",
    ),
    (
        Kind::SignOut,
        "unlink",
        "phone device devices account accounts number computer card bank watch",
    ),
    (
        Kind::Final,
        "open unlock disarm",
        "garage gate door doors alarm",
    ),
];

/// Orders without a thing, which are also the beginning of the name of a page: "Refund policy".
const ALONE: &[(Kind, &str)] = &[
    (Kind::Pay, "bet wager pledge recharge prepay promote refund"),
    (Kind::Buy, "rebook"),
    (
        Kind::Cancel,
        "resign unenroll unenrol forfeit surrender concede unmatch",
    ),
    (
        Kind::Send,
        "enroll enrol reschedule nominate announce certify countersign cosign esign efile dispute upvote downvote \
         enquire inquire",
    ),
];

/// These open a form, or send the one that is filled in.
const MAY_SEND: &[(&str, &str)] = &[
    (
        "create add start update leave",
        "post issue topic thread discussion review comment listing poll petition ticket campaign ad article",
    ),
    ("save", "comment reply"),
    (
        "schedule",
        "post message tweet email meeting call livestream event demo tour consultation interview",
    ),
];
const MAY_SEND_ALONE: [&str; 9] = [
    "schedule",
    "schedule for later",
    "finish",
    "finalize",
    "finalise",
    "contribute",
    "sponsor",
    "boost",
    "endorse",
];

/// Behind a thing, these make it the name of a page or a setting: "Confirm payment method", "Bet history".
const ABOUT_IT: &str = "\
    history details detail slip builder calculator ideas policy status date dates number numbers plans settings info \
    information type types options terms method methods summary template templates page tab guide help rules limit limits log \
    activity overview fee fees address list card cards statistics format name view mode menu notes";

/// What follows them is not what the verb is about.
const BETWEEN: &str =
    "of in on for with to from by at up out off into as or and about date time name size";

/// Before a verb these ask or explain: "How to place a bet".
const EXPLAINS: &str = "how why when where what who which";

struct Family {
    kind: Option<Kind>,
    verbs: Vec<String>,
    things: Vec<String>,
}

struct Lists {
    families: Vec<Family>,
    alone: Vec<(Kind, Vec<String>)>,
    may_send: Vec<Family>,
    about_it: Vec<String>,
    between: Vec<String>,
    explains: Vec<String>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    let family = |kind, verbs, things| Family {
        kind,
        verbs: keys(verbs),
        things: keys(things),
    };
    LISTS.get_or_init(|| {
        let known = FAMILIES.iter();
        let sending = MAY_SEND.iter();
        Lists {
            families: known
                .map(|(kind, verbs, things)| family(Some(*kind), verbs, things))
                .collect(),
            alone: ALONE
                .iter()
                .map(|(kind, words)| (*kind, keys(words)))
                .collect(),
            may_send: sending
                .map(|(verbs, things)| family(None, verbs, things))
                .collect(),
            about_it: keys(ABOUT_IT),
            between: keys(BETWEEN),
            explains: keys(EXPLAINS),
        }
    })
}

fn keys(words: &str) -> Vec<String> {
    words.split_whitespace().map(key).collect()
}

/// The words are keys, and `shown` is the same as it stands there. `begins` says where an order can begin.
pub(super) fn risk(
    words: &[String],
    shown: &[String],
    begins: impl Fn(usize) -> bool,
) -> Option<Risk> {
    if explains(words) {
        return None;
    }
    let starts = (0..words.len()).filter(|&at| begins(at));
    let leads = |at| (0..at).all(&begins);
    let mut found = starts.filter_map(|at| {
        let mut families = lists().families.iter();
        let family = families.find_map(|family| Some((family, thing(family, &words[at..])?)));
        let alone = lists().alone.iter().find(|(_, list)| {
            let next = words.get(at + 1);
            list.contains(&words[at]) && !next.is_some_and(|next| lists().about_it.contains(next))
        });
        let kind = family
            .and_then(|(family, _)| family.kind)
            .or(alone.map(|(kind, _)| *kind))?;
        let thing = family.map(|(_, thing)| at + thing);
        let said = [Some(at), thing].into_iter().flatten();
        Some(Risk {
            said: said.filter_map(|at| shown.get(at).cloned()).collect(),
            kind,
            leads: leads(at),
            // A task or a note can be called "Sign contract".
            whole: words.len() == 1,
        })
    });
    found.next()
}

/// Whether the button sends what stands in the fields beside it, if something does.
pub(super) fn may_send(words: &[String], begins: impl Fn(usize) -> bool) -> bool {
    let mut starts = (0..words.len()).filter(|&at| begins(at));
    let whole = MAY_SEND_ALONE.iter().any(|entry| keys(entry) == words);
    let in_family = |at: usize| {
        let mut families = lists().may_send.iter();
        families.any(|family| thing(family, &words[at..]).is_some())
    };
    whole || (!explains(words) && starts.any(in_family))
}

fn explains(words: &[String]) -> bool {
    words
        .first()
        .is_some_and(|first| lists().explains.contains(first))
}

/// Where the thing is, if the verb stands first and the thing at most a few words later: "Place my first bet".
fn thing(family: &Family, words: &[String]) -> Option<usize> {
    const MOST_BETWEEN: usize = 4;
    let (verb, rest) = words.split_first()?;
    let is_thing = |word: &String| family.things.contains(word);
    let ends = |word: &String| lists().between.contains(word) || lists().about_it.contains(word);
    let near = rest
        .iter()
        .take(MOST_BETWEEN)
        .take_while(|word| is_thing(word) || !ends(word));
    let (at, _) = near.enumerate().filter(|(_, word)| is_thing(word)).last()?;
    let next = rest.get(at + 1);
    let is_about = next.is_some_and(|next| lists().about_it.contains(next));
    (family.verbs.contains(verb) && !is_about).then_some(at + 1)
}
