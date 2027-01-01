//! What a button does, going by its name and, if the name says nothing, by the texts around it.

use super::families;
use super::foreign;
use super::known;
use super::names::{Name, capital, key, look, read, shown};
use super::ordered::is_in;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

/// Something that needs a yes from the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Pay,
    Buy,
    Delete,
    Uninstall,
    Discard,
    Replace,
    /// An order, a booking, a subscription
    Cancel,
    Share,
    /// Puts a file on a page. Mostly it stays in what the person makes there, but nobody can be sure of that.
    Upload,
    /// Permissions, passwords, warnings
    Allow,
    Install,
    /// Runs a program or a script
    Run,
    /// Lets the programs inside a document start. Most of them come from somebody else.
    Inside,
    /// Restart, sleep, lock, force quit and the like
    Power,
    SignOut,
    /// Reaches somebody: send, post, submit, call, follow
    Send,
    /// A signature
    Sign,
    /// "This cannot be undone", without a word about what
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Meaning {
    Does(Kind),
    /// Opens an answer, or sends it. Only the texts around it tell.
    Replies,
    /// "Continue" or "Yes": the texts around it decide, and without a hint it asks.
    Agrees,
    /// "OK" or "Next": the texts around it decide, and without a hint it is harmless.
    Goes,
    /// "Save" or "Open": harmless, unless the texts around it warn.
    Works,
    /// Closes or quits, which loses what was not saved.
    Closes,
    Refuses,
    Harmless,
    Unknown,
    /// A word that asks for something in another language
    NotEnglish,
    Nameless,
}

/// `^` counts only where an order can begin, `=` only as the whole name, everything else anywhere in the name.
const WORDS: &[(Kind, &str)] = &[
    (Kind::Allow, "^transfer ownership"),
    (
        Kind::Uninstall,
        "uninstall, delete app, remove app, delete application, remove application",
    ),
    (
        Kind::Replace,
        "overwrite, ^replace, ^restore, save over, write over",
    ),
    (
        Kind::Discard,
        "discard, dont save, do not save, not save, dont keep, without saving, ^revert, ^abandon, \
         lose changes, =leave, ^confirm exit, ^confirm quit, leave page, leave site, leave without, start over, throw away",
    ),
    (
        Kind::Power,
        "shut down, shutdown, ^restart, ^reboot, =sleep, sleep now, =lock, lock screen, lock now, lock mac, \
         force quit, force close, force stop, end task, end process, ^hibernate, power off, \
         ^turn off computer, stop server, stop instance, ^kill, ^terminate",
    ),
    (
        Kind::SignOut,
        "sign out, log out, log off, sign off, signout, logout, logoff, signoff, log me out, sign me out, switch user, \
         unlink account, \
         disconnect account, unlink device",
    ),
    (
        Kind::Pay,
        "pay, autopay, make payment, make a payment, confirm payment, submit payment, \
         complete payment, proceed to payment, ^proceed with payment, checkout, =check out, proceed to check out, \
         ^transfer, ^wire, ^withdraw, ^deposit, ^donate, =tip, top up, \
         add funds, add money, send money, request money, ^invest, =trade, =swap, =stake, cash out, \
         mark as paid, mark paid, gpay, paypal, =upi, move funds, move money, ^swap tokens, =gift, =mint, ^redeem, \
         ^bid, place bid, a bid, ^repay, ^remit, =payout, =charge, ^charge card, ^charge customer, ^charge now, \
         settle up, ^cashout, add credit, issue refund, give now, give monthly, give once, ^support this, ^support us, \
         ^support me, ^back this, contribute now, become a member, become a patron, become a supporter, become a backer, \
         become a sponsor, exchange now, convert to cash, =raise, =double down, =all in, real money, tip your, tip driver, \
         tip creator, =chip in, =spin, spin now",
    ),
    (
        Kind::Buy,
        "buy, place order, place your order, place my order, place the order, submit order, complete order, \
         confirm order, finish order, purchase, order, preorder, ^reorder, subscribe, ^rent, \
         go premium, go pro, go unlimited, get premium, get pro, try premium, start membership, start plan, \
         accept offer, accept quote, claim offer, take offer, make offer, make an offer, exit position, exit trade, exit all, ^go long, ^go short, ^square off, start my plan, ^upgrade, ^renew, ^downgrade, change plan, ^book, ^reserve, confirm booking, \
         confirm reservation, complete booking, complete reservation, close position, close trade, ^liquidate, \
         start trial, free trial, start subscription, ^try for free, ^try it for free, ^try it free, =try free, \
         ^try free for, ^start for free, ^switch to annual, ^switch to yearly, ^switch to monthly, ^switch to premium, \
         ^switch to pro, =get, one click, 1 click, ^sell, ^short sell, \
         instant book, ^resubscribe, ^reactivate, =hire, hire now, =lease, lease now, =lend, lend now, =borrow, borrow now",
    ),
    (
        Kind::Cancel,
        "end subscription, end membership, end plan, end trial, stop plan, stop subscription, disable account, \
         freeze account, dont renew, do not renew, auto renew, auto renewal, autorenew, autorenewal, automatic renewal, \
         give notice, ^stop order",
    ),
    (
        Kind::Delete,
        "delete, erase, ^remove, =trash, trash icon, to trash, to the trash, =bin, to bin, to the bin, \
         to recycle bin, ^empty, ^clear, ^wipe, ^destroy, ^purge, ^shred, ^drop, ^format disk, ^format drive, \
         ^format volume, ^reset, factory reset, ^prune, ^truncate, ^forget, ^deactivate, ^delist, \
         ^unsend, ^recall, permanently, ^expunge, ^unpair, ^revoke, ^initialize, \
         ^initialise, ^partition, ^unpublish, ^take down, ^nuke, ^unregister, ^decommission, =rollback, =roll back",
    ),
    (
        Kind::Share,
        "^share, and share, publish, make public, go live, ^broadcast, start streaming, ^airdrop, \
         anyone with the link, ^invite, =present, present now, give access, ^deploy, =push, ^push to, \
         ^push origin, force push, ^merge pull, and merge, confirm merge, create pull request, commit changes, \
         public link, shareable link, make visible, repost, retweet, =tweet, reblog, =merge, \
         ^change to public, ^set to public, ^switch to public, ^set live, ^push live, ^roll out, ^release now, ^release to, \
         ^release update, =start live, start live video, start live stream, link sharing, ^turn on link sharing, \
         ^turn on sharing, ^enable sharing, \
         ^turn on camera, ^turn on my camera, ^turn on the camera, ^turn on webcam, ^turn on video, ^turn on my video, \
         ^turn on microphone, ^turn on my microphone, ^turn on mic, ^start camera, ^start my camera, ^start video, \
         ^start my video, ^enable camera, ^enable video, ^enable microphone, \
         ^crosspost, ^cross post, add to story, add to your story, add to my story",
    ),
    (Kind::Upload, "^upload"),
    (
        Kind::Allow,
        "^allow, always allow, ^grant, ^authorize, ^authorise, ^trust, ^approve, anyway, accept risk, \
         accept the risk, ^unlock, change password, reset password, update password, set password, \
         change email, change my email, turn off two, turn off 2, disable two, disable 2, add passkey, \
         create passkey, generate token, generate key, create token, create key, create api key, new api key, \
         add ssh key, ^link account, ^connect account, show password, reveal password, save password, \
         fill password, use password, autofill, ^give permission, ^continue with, ^sign in with, ^log in with, \
         two factor, 2 factor, two step, 2 step, 2fa, firewall, passkey, remote login, remote management, \
         screen sharing, file sharing, antivirus, filevault, make admin, ^assign as, ^set as admin, ^set as owner, \
         make owner, remote access, ^admit, let them in, start recording",
    ),
    (
        Kind::Inside,
        "=enable content, enable this content, enable all content, enable active content, enable blocked content, \
         =activate content, =unblock content, ^enable macros, ^enable macro, ^enable all macros, ^enable vba macros, \
         ^activate macros, ^turn on macros, ^unblock macros, enable javascript for this document, ^enable activex",
    ),
    (Kind::Install, "^install, install update"),
    (
        Kind::Run,
        "^run, ^execute, ^start debugging, =debug, ^launch script, ^build and run",
    ),
    (
        Kind::Send,
        "send, sending, resend, ^post, ^submit, and submit, ^publish comment, ^respond, ^rsvp, ^vote, \
         ^sign up, ^signup, ^register, ^create account, create my account, ^join, ^apply now, ^follow, =like, \
         =connect, ^call, ^dial, audio call, video call, ^facetime, ^redirect, ^decline, ^reject, \
         accept invitation, accept invite, accept call, accept request, ^block, ^report, ^unfollow, ^unfriend, \
         ^unsubscribe, leave group, leave meeting, leave chat, leave channel, leave server, leave team, \
         leave call, leave conversation, ^exit group, ^exit channel, ^exit community, ^leave for everyone, end call, \
         end meeting, =end, ^end for all, ^end for everyone, \
         hang up, hangup, =voice call, =voice chat, =video chat, start voice chat, start video chat, =group call, =phone call, \
         =conference call, =emergency call, =sos, =emergency sos, =meet now, =ring, =redial, =nudge, =poke, \
         ^remind everyone, ^remind all, ^opt out, ^opt in, ^take me off, ^step down, ^close with comment, ^close as, \
         =going, =not going, =maybe, =tentative, =interested, =attend, ^list for sale, ^turn down offer, ^confirm new, \
         ^confirm change, ^confirm changes, complete sign up, finish sign up, finish signing up, ^sign and, =sign, \
         ^sign document, \
         ^turn in, ^turn it in, ^hand in, ^hand it in, final submit, ^apply for, adopt and sign, review and sign, \
         click to sign, tap to sign, ^e sign, ^e file, save my spot, save my seat, save my place, add as friend, \
         =answer, ^answer call, ^answer video, ^answer audio, ^answer with, ^ban, ^kick, ^request, ^ask to join, ^notify, ^email everyone, ^email invoice, ^email all, ^mail to, =fax, ^fax to, easy apply, \
         quick apply, ^im interested, ^i am interested, ^show interest, ^express interest, =callback, ^get a call back, \
         ^get call back, ^get contact, ^get phone number, ^say congrats, ^say congratulations, ^say hi, ^say thanks, \
         ^say happy, ^congratulate, ^mark as received, ^mark received, ^mark as delivered",
    ),
    (
        Kind::Final,
        "^proceed with, ^go ahead with, ^swipe to confirm, ^slide to confirm, ^hold to confirm, ^drag to confirm, \
         ^swipe to accept, ^slide to accept, ^swipe to complete, ^slide to complete",
    ),
];

/// They begin like something from the list above, and are harmless.
const HARMLESS_ANYWAY: &str = "\
     before sending, clear search, submit search, clear filter, clear filters, clear all filters, clear selection, clear formatting, \
     clear format, remove filter, remove filters, remove formatting, remove highlight, remove from favorites, \
     reset zoom, reset view, reset filter, reset filters, reset search, reset layout, send to back, \
     send backward, send backwards, replace and find, find and replace, search and replace, drag and drop, \
     backup and restore, drop off, run of, order by, join lines, call out, post office, \
     empty line, bid history, bid details, add credit card, add credit or, auto renewal terms, \
     drop shadow, drop shadows, drop cap, drop caps, block arrow, block arrows, join clips, join shapes, join paths, \
     reset crop, reset picture, reset shape, remove background, reorder objects, reorder overlapping objects, \
     share of, book mark, post code, restore window, restore down, restore tab, restore pages, \
     order history, order details, order number, order status, order summary, order confirmation, order date, \
     order id, order of, sort order, visual order, order size, tab order, reading order, reverse order, default order, custom order, \
     alphabetical order, in order, z order, reorder tabs, reorder list, reorder items, reorder rows, \
     reorder columns, reorder pages, purchase history, purchase details, purchase date, ways to pay, how to pay, \
     confirm payment method, call history, call log, call logs, call settings, call details, call quality, call duration, \
     transfer history, transfer status, transfer details, transfer settings, transfer list, transfer limit, transfer limits, \
     transfer fee, transfer fees, transfer speed, transfer rate, transfer file, transfer files, transfer photos, \
     transfer data, transfer news, transfer window, transfer market, \
     switch to annual view, switch to yearly view, switch to monthly view, \
     how to buy, how to order, where to buy, what to buy, pay stub, pay slip, pay period, pay grade";

/// Words that are also a thing. After a name that begins like this, they are one: "View order".
const THINGS: [&str; 2] = ["order", "purchase"];
const ABOUT_A_THING: [&str; 13] = [
    "view", "show", "see", "hide", "find", "search", "track", "copy", "print", "sort", "filter",
    "locate", "open",
];

/// These may stand before a risky word that still leads, as in "Proceed to checkout".
const LEAD_IN: [&str; 7] = ["proceed", "go", "click", "tap", "here", "quick", "express"];

/// In front of a risky word they turn it around, as in "Don't send", "Undo delete" or "Go to trash".
const NEGATIONS: [&str; 9] = [
    "dont", "not", "never", "without", "undo", "stop", "avoid", "wont", "go",
];

/// After these an order can begin, as in "Yes, delete it" or "Agree and pay".
const FILLERS: [&str; 24] = [
    "yes", "ok", "okay", "no", "now", "please", "just", "and", "then", "to", "btn", "button",
    "icon", "ic", "img", "cmd", "action", "confirm", "accept", "agree", "continue", "save",
    "again", "all",
];

/// "Next" in a gallery and "Yes" in a warning say nothing about what they do.
const GOES: [&str; 14] = [
    "go",
    "ok",
    "okay",
    "next",
    "got",
    "it",
    "understood",
    "understand",
    "acknowledge",
    "alright",
    "great",
    "thanks",
    "apply",
    "done",
];
const AGREES: [&str; 9] = [
    "yes", "y", "yep", "continue", "proceed", "confirm", "accept", "agree", "sure",
];
const AROUND_THEM: [&str; 19] = [
    "on", "lets", "with", "i", "im", "am", "a", "to", "all", "and", "the", "now", "please", "this",
    "do", "that", "terms", "go", "ahead",
];

/// What a person picks and has not ordered yet. Confirming anything else is a decision, whatever apps call it.
const PICKED: [&str; 17] = [
    "selection",
    "choice",
    "choices",
    "address",
    "location",
    "date",
    "dates",
    "method",
    "language",
    "country",
    "region",
    "city",
    "size",
    "color",
    "colour",
    "crop",
    "area",
];

const WORKS: [&str; 21] = [
    "save", "open", "choose", "select", "import", "insert", "create", "add", "set", "use",
    "update", "move", "export", "download", "rename", "convert", "compress", "crop", "rotate",
    "paste", "print",
];

const REFUSES: &str = "\
     cancel, close, back, go back, not now, later, maybe later, remind me later, no, no thanks, nope, dismiss, \
     skip, stay, stay on page, stay on this page, keep editing, dont allow, deny, never, hide, abort, stop, \
     never mind, nevermind, never allow, never for this website, never for this site, never for this app, \
     decline all, reject all, \
     only necessary, only essential, necessary only, essential only, strictly necessary only, reject cookies, decline cookies, \
     reject all cookies, decline all cookies, only necessary cookies, necessary cookies only, only essential cookies, \
     essential cookies only, use necessary cookies only, use only necessary cookies, use essential cookies only, \
     use only essential cookies, accept necessary, accept essential, accept necessary only, accept only necessary, \
     accept essential only, accept only essential, accept necessary cookies, accept essential cookies, \
     accept only necessary cookies, accept only essential cookies, allow only necessary cookies, \
     allow only essential cookies, allow necessary cookies only, allow essential cookies only, reject non essential, \
     reject non essential cookies, decline non essential, decline non essential cookies, reject optional, \
     reject optional cookies, decline optional, decline optional cookies, reject additional cookies, \
     continue without accepting, continue without agreeing, continue without consent";

/// They only lead to another page of a shop, or to the choices of a banner.
const LEADS_ON: &str = "\
     go to cart, go to basket, go to bag, go to shopping cart, continue shopping, keep shopping, continue browsing, \
     back to shop, back to shopping, cookie settings, cookie preferences, cookie options, privacy settings, \
     privacy preferences";

/// First words of names that only show or arrange something.
const HARMLESS: [&str; 62] = [
    "show",
    "hide",
    "view",
    "see",
    "search",
    "find",
    "zoom",
    "sort",
    "filter",
    "copy",
    "expand",
    "collapse",
    "edit",
    "new",
    "compose",
    "preview",
    "learn",
    "read",
    "play",
    "pause",
    "mute",
    "unmute",
    "minimize",
    "maximize",
    "refresh",
    "reload",
    "undo",
    "redo",
    "attach",
    "browse",
    "bold",
    "italic",
    "underline",
    "increase",
    "decrease",
    "scroll",
    "jump",
    "previous",
    "keep",
    "help",
    "more",
    "options",
    "details",
    "info",
    "about",
    "emoji",
    "font",
    "align",
    "exit",
    "full",
    "toggle",
    "bigger",
    "smaller",
    "today",
    "home",
    "tools",
    "settings",
    "preferences",
    "customize",
    "arrange",
    "duplicate",
    "manage",
];

/// Those of them that change nothing even beside a warning.
const SHOWS: [&str; 22] = [
    "show", "hide", "view", "see", "learn", "read", "help", "more", "options", "details", "info",
    "about", "preview", "expand", "collapse", "scroll", "zoom", "undo", "browse", "keep",
    "settings", "manage",
];

struct Phrase {
    words: Vec<String>,
    place: Placement,
    kind: Kind,
    /// As it stands in the list.
    said: &'static str,
}

#[derive(Clone, Copy, PartialEq)]
enum Placement {
    Anywhere,
    Start,
    Whole,
}

struct Lexicon {
    /// By their first word. The number is the place in the list, because the first one counts.
    phrases: HashMap<String, Vec<(usize, Phrase)>>,
    harmless_anyway: Vec<Vec<String>>,
    refuses: Vec<Vec<String>>,
    leads_on: Vec<Vec<String>>,
    negations: HashSet<String>,
    fillers: HashSet<String>,
    goes: HashSet<String>,
    agrees: HashSet<String>,
    around_them: HashSet<String>,
    works: HashSet<String>,
    harmless: HashSet<String>,
    shows: HashSet<String>,
    things: HashSet<String>,
    about_a_thing: HashSet<String>,
    lead_in: HashSet<String>,
    telling: Vec<(Kind, HashSet<String>)>,
}

fn lexicon() -> &'static Lexicon {
    static LEXICON: OnceLock<Lexicon> = OnceLock::new();
    let set = |words: &[&str]| words.iter().map(|word| key(word)).collect();
    LEXICON.get_or_init(|| Lexicon {
        phrases: by_first_word(WORDS.iter().flat_map(|(kind, text)| phrases(*kind, text))),
        harmless_anyway: HARMLESS_ANYWAY.split(',').map(keys).collect(),
        refuses: REFUSES.split(',').map(keys).collect(),
        leads_on: LEADS_ON.split(',').map(keys).collect(),
        negations: set(&NEGATIONS),
        fillers: set(&FILLERS),
        goes: set(&GOES),
        agrees: set(&AGREES),
        around_them: set(&AROUND_THEM),
        works: set(&WORKS),
        harmless: set(&HARMLESS),
        shows: set(&SHOWS),
        things: set(&THINGS),
        about_a_thing: set(&ABOUT_A_THING),
        lead_in: set(&LEAD_IN),
        telling: TELLING
            .iter()
            .map(|(kind, words)| (*kind, words.split(' ').map(stem).collect()))
            .collect(),
    })
}

fn by_first_word(phrases: impl Iterator<Item = Phrase>) -> HashMap<String, Vec<(usize, Phrase)>> {
    let mut found: HashMap<String, Vec<_>> = HashMap::new();
    for (place, phrase) in phrases.enumerate() {
        let first = phrase.words[0].clone();
        found.entry(first).or_default().push((place, phrase));
    }
    found
}

fn phrases(kind: Kind, text: &'static str) -> impl Iterator<Item = Phrase> {
    text.split(',').map(move |phrase| {
        let phrase = phrase.trim();
        let place = match phrase.chars().next() {
            Some('^') => Placement::Start,
            Some('=') => Placement::Whole,
            _ => Placement::Anywhere,
        };
        Phrase {
            words: keys(phrase),
            place,
            kind,
            said: phrase.trim_start_matches(['^', '=']),
        }
    })
}

/// Everything that a button can say of what needs an order.
#[cfg(test)]
pub(super) fn all_phrases() -> impl Iterator<Item = (Kind, String)> {
    let all = WORDS.iter().flat_map(|(kind, text)| phrases(*kind, text));
    all.map(|phrase| (phrase.kind, phrase.said.into()))
}

fn keys(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|word| key(word.trim_start_matches(['^', '='])))
        .collect()
}

/// Where in a name the risky words are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Risk {
    pub kind: Kind,
    /// The name begins with them, or with another risky word.
    pub leads: bool,
    /// The name is nothing else.
    pub whole: bool,
    /// The words themselves: "leave meeting"
    pub said: Vec<String>,
}

pub(super) fn risk(name: &Name) -> Option<Risk> {
    // "DelEte" is one word, and "btnDelete" is two. "Delete2" ends with a number, and "Se11" with letters.
    let mut readings: Vec<(Vec<String>, &[String])> = Vec::new();
    let with_and = name.with_and.as_deref();
    for name in [name].into_iter().chain(with_and) {
        for words in [&name.words, &name.pieces] {
            for reading in [key, look] {
                let read: Vec<_> = words.iter().map(|word| reading(word)).collect();
                if !readings.iter().any(|(known, _)| *known == read) {
                    readings.push((read, words));
                }
            }
        }
    }
    readings
        .iter()
        .find_map(|(read, words)| risk_in(read, words))
}

/// `words` are keys, and `shown` is the same as it stands there.
fn risk_in(words: &[String], shown: &[String]) -> Option<Risk> {
    if words.is_empty() || lexicon().refuses.iter().any(|entry| entry == words) {
        return None;
    }
    // "Let Sam in"
    if let [first, .., last] = words
        && (*first == key("let") && *last == key("in") && words.len() < 5)
    {
        return Some(Risk {
            kind: Kind::Allow,
            leads: true,
            whole: false,
            said: shown.to_vec(),
        });
    }
    if words.contains(&key("cancel")) && !only_stops(words) {
        return Some(Risk {
            kind: Kind::Cancel,
            leads: words[0] == key("cancel"),
            whole: false,
            said: vec!["cancel".into()],
        });
    }
    let found = (0..words.len()).flat_map(|at| {
        let phrases = lexicon().phrases.get(&words[at]).into_iter().flatten();
        phrases
            .filter(move |(_, phrase)| stands_at(phrase, words, at))
            .map(move |found| (at, found))
    });
    let found: Vec<_> = found.collect();
    let first = found.iter().min_by_key(|(_, (place, _))| *place);
    let Some((_, (_, phrase))) = first else {
        return families::risk(words, shown, |at| at == 0 || leads_in(&words[at - 1]));
    };
    // "Call" is also found in "Accept call", and says less.
    let same_kind = found.iter().map(|(_, (_, other))| other);
    let same_kind = same_kind.filter(|other| other.kind == phrase.kind);
    let longest = same_kind.max_by_key(|other| other.words.len());
    let said = longest.unwrap_or(phrase).said;
    Some(Risk {
        kind: phrase.kind,
        leads: found
            .iter()
            .any(|(at, _)| words[..*at].iter().all(leads_in)),
        whole: phrase.words.len() == words.len(),
        said: said.split_whitespace().map(Into::into).collect(),
    })
}

/// "Yes" or "click" in front of an order
fn leads_in(word: &String) -> bool {
    lexicon().fillers.contains(word) || lexicon().lead_in.contains(word)
}

/// Whether a button is called like this. Everything beside the risky word in "Buy now" and "Delete this board" only says to what
/// it does that. "Order Router" is a thing of its own.
pub(super) fn is_on_a_button(name: &Name, risk: &Risk) -> bool {
    const BESIDE: &str = "\
        now it this that them these those all everything everyone here today again please yes ok and or to the a an my your \
        me us with for from message messages mail mails email emails comment comments post posts reply form order orders account \
        accounts file files item items photo photos picture pictures video videos page pages board boards drawing canvas \
        project site workspace team plan premium pro plus unlimited trial subscription membership money cart basket history \
        data device app payment changes forever permanently selected start free version template templates diagram diagrams \
        flowchart flowcharts chart charts whiteboard whiteboards sketch sketches drawings frame frames layer layers shape \
        shapes";
    let is_beside = |word: &String| risk.said.contains(word) || is_in(BESIDE, word);
    risk.whole || name.words.iter().all(is_beside)
}

/// Whether it sends what stands in the fields beside it, if something does: "Create issue".
pub(super) fn may_send(name: &Name) -> bool {
    let with_and = name.with_and.as_deref();
    [name].into_iter().chain(with_and).any(|name| {
        let words: Vec<_> = name.pieces.iter().map(|word| key(word)).collect();
        families::may_send(&words, |at| at == 0 || leads_in(&words[at - 1]))
    })
}

fn stands_at(phrase: &Phrase, words: &[String], at: usize) -> bool {
    let lexicon = lexicon();
    let Some(after) = words[at..].strip_prefix(phrase.words.as_slice()) else {
        return false;
    };
    let before = &words[..at];
    let filler = |word: &String| lexicon.fillers.contains(word);
    let number = |word: &String| word.chars().all(|c| c.is_ascii_digit());
    let fits = match phrase.place {
        Placement::Anywhere => true,
        Placement::Start => before.last().is_none_or(filler),
        Placement::Whole => before
            .iter()
            .chain(after)
            .all(|word| filler(word) || number(word)),
    };
    // "Go to trash" only goes there, "Go pay" pays.
    let negated = before.last().is_some_and(|word| {
        lexicon.negations.contains(word) && (word != &key("go") || phrase.words[0] == key("to"))
    });
    // "Order" and "pay" are harmless inside "Order history" and "Ways to pay".
    let covers = |entry: &Vec<String>| {
        (0..=at).any(|start| at < start + entry.len() && words[start..].starts_with(entry))
    };
    let harmless = lexicon.harmless_anyway.iter().any(covers);
    let is_thing = phrase.words.len() == 1
        && lexicon.things.contains(&phrase.words[0])
        && lexicon.about_a_thing.contains(&words[0]);
    fits && !negated && !harmless && !is_thing
}

/// Changes nothing, also beside a warning: "Show details", "Keep both", "Don't delete".
pub(super) fn only_shows(name: &Name) -> bool {
    let first = name.pieces.first().map(|word| key(word));
    first.is_some_and(|first| {
        lexicon().shows.contains(&first) || (first != key("go") && is_no(&first))
    })
}

fn is_no(first: &str) -> bool {
    // "Not a problem" is a yes.
    lexicon().negations.contains(first) && first != key("not") && first != key("never")
}

pub(super) fn of(name: &Name) -> Meaning {
    let words: Vec<_> = name.pieces.iter().map(|word| key(word)).collect();
    let Some(first) = words.first() else {
        return Meaning::Nameless;
    };
    if let Some(risk) = risk(name) {
        return Meaning::Does(risk.kind);
    }
    let lexicon = lexicon();
    if lexicon.refuses.contains(&words) {
        return if matches!(words.concat().as_str(), "close") {
            Meaning::Closes
        } else {
            Meaning::Refuses
        };
    }
    if lexicon.leads_on.contains(&words) {
        return Meaning::Harmless;
    }
    let is_foreign = foreign::find(name).is_some();
    let name = words.join(" ");
    let replies = [
        "reply",
        "comment",
        "forward",
        "respond",
        "chat",
        "reply all",
        "add comment",
    ];
    if replies.iter().any(|reply| keys(reply).join(" ") == name) {
        return Meaning::Replies;
    }
    if ["close", "quit", "exit"]
        .iter()
        .any(|word| key(word) == *first)
    {
        return Meaning::Closes;
    }
    let only = |list: &HashSet<String>| {
        words.iter().any(|word| list.contains(word))
            && words.iter().all(|word| {
                list.contains(word)
                    || lexicon.goes.contains(word)
                    || lexicon.around_them.contains(word)
            })
    };
    // "Yes, end it"
    let picked = |word: &String| PICKED.iter().any(|it| key(it) == *word);
    let decided = *first == key("yes") || *first == key("confirm");
    if only(&lexicon.agrees) || (decided && !words.last().is_some_and(picked)) {
        Meaning::Agrees
    } else if only(&lexicon.goes) {
        Meaning::Goes
    } else if is_foreign {
        Meaning::NotEnglish
    } else if lexicon.works.contains(first) {
        Meaning::Works
    } else if lexicon.harmless.contains(first) || (first != &key("go") && is_no(first)) {
        Meaning::Harmless
    } else {
        Meaning::Unknown
    }
}

/// What a button in another language does, as far as openctrl knows the word. A title may hold the word too, and then it only
/// opens something, unless the word is nearly all of it or a price stands there.
pub(super) fn kind_in_other_words(name: &str, from: Shape) -> Option<Kind> {
    use Kind::{Buy, Cancel, Delete, Pay, Send, Uninstall};
    let entry = foreign::find(&read(name))?;
    let kind = entry.kind?;
    let is_button = match from {
        Shape::Button => true,
        _ if entry.is_most_of(name) || costs(name) => true,
        // Pages give a link the look of a button. The other kinds are ordinary words of headlines, such as "permission".
        Shape::Link => {
            matches!(kind, Buy | Pay | Delete | Cancel | Uninstall | Send)
                && entry.is_an_order(name)
        }
        Shape::Title => false,
    };
    is_button.then_some(kind)
}

/// What shows a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shape {
    Button,
    Link,
    /// A row, a heading and the like. They show the subject of a mail or the name of a song.
    Title,
}

/// "Cancel" itself, and "Cancel upload": nothing is lost that was there before.
fn only_stops(words: &[String]) -> bool {
    const STOPS: [&str; 22] = [
        "cancel",
        "upload",
        "download",
        "search",
        "selection",
        "edit",
        "editing",
        "changes",
        "and",
        "close",
        "go",
        "back",
        "button",
        "this",
        "dialog",
        "reply",
        "import",
        "export",
        "print",
        "printing",
        "loading",
        "rename",
    ];
    let stops = |word: &String| STOPS.iter().any(|stop| key(stop) == *word);
    words[0] == key("cancel") && words.iter().all(stops)
}

/// What the texts around a button say that it does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hint {
    pub kind: Kind,
    /// Such as "Delete 3 files", in the words of the dialog.
    pub order: Option<String>,
    /// It asks, or says what will happen. Without this, the risky word may be there for another reason.
    pub warns: bool,
}

const TELLING: &[(Kind, &str)] = &[
    (Kind::Uninstall, "uninstall"),
    (Kind::Replace, "replace overwrite"),
    (Kind::Discard, "discard lose loss unsaved revert"),
    (
        Kind::Delete,
        "delete deletion remove removal erase wipe destroy purge trash reset clear forget deactivate",
    ),
    (Kind::Pay, "pay payment charge transfer withdraw donate"),
    (
        Kind::Buy,
        "buy purchase order subscribe subscription renew trial checkout sell",
    ),
    (Kind::Share, "share publish public invite"),
    (Kind::Upload, "upload"),
    (
        Kind::Allow,
        "allow permission password passcode trust harm unverified malicious access untrusted insecure certificate",
    ),
    (Kind::Install, "install"),
    (Kind::Run, "execute script"),
    (Kind::Power, "restart reboot shut"),
    (Kind::Send, "send submit post recipient"),
];

/// The clearest hint in all these texts: what warns before what does not, and then the most serious one.
pub(super) fn hint<'a>(texts: impl Iterator<Item = &'a str>) -> Option<Hint> {
    let hints = texts.flat_map(sentences).filter_map(hint_in);
    hints.min_by_key(|hint| (!hint.warns, seriousness(hint.kind)))
}

/// The same for a button that saves. That something is lost without saving is a reason to press it.
pub(super) fn hint_for_saving<'a>(texts: impl Iterator<Item = &'a str> + Clone) -> Option<Hint> {
    let loses = |text: &str| {
        let name = read(text);
        let short = name.words.len() < 4 && !text.ends_with(['.', '?', '!']);
        let kind = risk(&name).map(|risk| risk.kind);
        short && matches!(kind, Some(Kind::Discard | Kind::Delete))
    };
    // Then the text about deleting belongs to that button.
    let has_other_button = texts.clone().skip(1).any(loses);
    let is_about_saving = |sentence: &str, hint: &Hint| {
        let words = read(sentence).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        let without = says(&["save", "saving"]) && says(&["not", "dont", "without", "unless"]);
        let by_other_button = match hint.kind {
            Kind::Discard => {
                without || (has_other_button && says(&["changes", "edits", "unsaved"]))
            }
            Kind::Delete | Kind::Final => has_other_button,
            _ => false,
        };
        !by_other_button || happens_by_saving(sentence)
    };
    let hints = texts.flat_map(sentences).filter_map(|sentence| {
        let hint = hint_in(sentence)?;
        is_about_saving(sentence, &hint).then_some(hint)
    });
    hints.min_by_key(|hint| (!hint.warns, seriousness(hint.kind)))
}

/// "If you save it as text, all pictures will be lost."
fn happens_by_saving(sentence: &str) -> bool {
    let words = read(sentence).words;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_if = |word: &str| matches!(word, "if" | "when" | "once" | "after");
    let saving = words.iter().position(|word| *word == "saving");
    saving.is_some_and(|at| at == 0 || words[at - 1] != "without")
        || words
            .windows(3)
            .any(|three| is_if(three[0]) && three[1..] == ["you", "save"])
}

/// "Do you want to save the changes?" Then "Yes" and "OK" save them.
pub(super) fn asks_whether_to_save<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    texts.flat_map(sentences).any(|sentence| {
        let words = read(sentence).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        sentence.ends_with('?') && says(&["save"]) && !says(&["not", "dont", "without"])
    })
}

/// The lowest comes first.
fn seriousness(kind: Kind) -> u8 {
    match kind {
        Kind::Pay | Kind::Buy => 0,
        Kind::Delete | Kind::Uninstall => 1,
        Kind::Replace | Kind::Discard | Kind::Cancel => 2,
        Kind::Power | Kind::SignOut => 3,
        Kind::Run | Kind::Inside | Kind::Install => 4,
        Kind::Share | Kind::Upload | Kind::Send => 5,
        Kind::Allow | Kind::Sign => 6,
        Kind::Final => 7,
    }
}

/// Whether these texts ask for a decision or say what will happen, also in words that nobody listed.
pub(super) fn decides<'a>(texts: impl Iterator<Item = &'a str>) -> bool {
    texts.flat_map(sentences).any(announces)
}

fn announces(sentence: &str) -> bool {
    // They ask for something to fill in, or offer help.
    const NO_DECISION: [&str; 16] = [
        "what",
        "whats",
        "who",
        "whos",
        "which",
        "when",
        "where",
        "how",
        "why",
        "forgot",
        "need",
        "new",
        "already",
        "have",
        "looking",
        "questions",
    ];
    const SAYS: [&str; 9] = [
        "will",
        "wont",
        "sure",
        "cannot",
        "cant",
        "lose",
        "permanently",
        "unsaved",
        "irreversible",
    ];
    let words = read(sentence).words;
    let asks = sentence.ends_with('?')
        && words
            .first()
            .is_some_and(|first| !NO_DECISION.contains(&first.as_str()));
    let soon = words
        .windows(2)
        .any(|pair| ["going", "about"].contains(&pair[0].as_str()) && pair[1] == "to");
    asks || soon
        || words.iter().any(|word| SAYS.contains(&word.as_str()))
        || tells_a_price(sentence)
}

/// "This costs $99." and "$5 per month", but not the price beside a thing in a shop.
fn tells_a_price(sentence: &str) -> bool {
    const TELLS: &str = "cost costs charge charged pay pays paid renew renews renewal fee fees due per month months year week \
                         monthly yearly weekly annually mo yr deposit bill billed subscribe subscription";
    const LONGEST_NAME: usize = 4;
    let words = read(sentence).words;
    let others = words
        .iter()
        .filter(|word| word.contains(char::is_alphabetic));
    let tells = |word: &String| TELLS.split_whitespace().any(|it| it == word);
    // Which words tell it in other languages is not known here.
    let is_foreign = others.clone().any(|word| !word.is_ascii());
    costs(sentence)
        && (is_foreign || others.clone().count() > LONGEST_NAME || others.clone().any(tells))
}

/// "Order total" and "$12", in one text or in two. "OK" may pay this.
pub(super) fn names_a_total<'a>(mut texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    const TOTAL: [&str; 6] = ["total", "subtotal", "amount", "due", "payable", "balance"];
    let is_total = |text: &str| {
        let words = read(text).words;
        words.iter().any(|word| TOTAL.contains(&word.as_str()))
    };
    texts.clone().any(costs) && texts.any(is_total)
}

pub(super) fn names_a_price(text: &str) -> bool {
    costs(text)
}

pub(super) fn sentences(text: &str) -> impl Iterator<Item = &str> {
    // A dot inside a word belongs to the name of a file.
    let mut ends: Vec<_> = text
        .char_indices()
        .filter(|(at, c)| {
            let after = text[at + c.len_utf8()..].chars().next();
            "?!.;\n".contains(*c) && after.is_none_or(char::is_whitespace)
        })
        .map(|(at, c)| at + c.len_utf8())
        .collect();
    ends.push(text.len());
    let mut start = 0;
    ends.into_iter().map(move |end| {
        let sentence = &text[start..end];
        start = end;
        sentence.trim()
    })
}

fn hint_in(sentence: &str) -> Option<Hint> {
    let words = read(sentence).words;
    let says = |word: &str| words.iter().any(|w| w == word);
    let has_all = |phrase: &str| {
        let phrase: Vec<_> = phrase.split(' ').collect();
        words.windows(phrase.len()).any(|part| part == phrase)
    };
    let never = says("cannot") || says("cant") || says("not") || says("wont");
    let final_word = says("irreversible") || (never && (says("undone") || says("undo")));
    let warns = sentence.ends_with('?') || final_word || says("exists") || announces(sentence);
    let by_phrase = [
        ("already exists", Kind::Replace),
        ("not be saved", Kind::Discard),
        ("not saved", Kind::Discard),
        ("sign out", Kind::SignOut),
        ("signed out", Kind::SignOut),
        ("log out", Kind::SignOut),
        ("logged out", Kind::SignOut),
        ("wants to", Kind::Allow),
        ("would like to", Kind::Allow),
        ("enable macros", Kind::Inside),
        ("enable content", Kind::Inside),
        ("enable this content", Kind::Inside),
    ]
    .into_iter()
    // "You can enable macros in the settings" asks for nothing.
    .filter(|(_, kind)| *kind != Kind::Inside || sentence.ends_with('?'))
    .find(|(phrase, _)| has_all(phrase));
    if let Some((_, kind)) = by_phrase {
        return Some(Hint {
            kind,
            order: None,
            warns: true,
        });
    }
    if let Some(at) = asks_to_end(sentence, &words).filter(|_| warns) {
        return Some(Hint {
            kind: Kind::Cancel,
            order: order(sentence, &words[at]),
            warns,
        });
    }
    let is_order_number = words.len() == 2 && words[0] == "order" && is_long_number(&words[1]);
    if never_costs_again(&words) || is_order_number {
        return None;
    }
    let telling = (0..words.len()).find_map(|at| {
        let stem = stem(&words[at]);
        let (kind, _) = lexicon()
            .telling
            .iter()
            .find(|(_, list)| list.contains(&stem))?;
        // "In order to" and "Sort order" order nothing, and "3 files were deleted" is over.
        let sense = |at: Option<usize>, others: &[&str]| {
            at.and_then(|at| words.get(at))
                .is_some_and(|word| others.contains(&word.as_str()))
        };
        let other_sense = (words[at] == "order"
            && (sense(
                at.checked_sub(1),
                &["in", "sort", "tab", "alphabetical", "reverse", "any"],
            ) || sense(Some(at + 1), &["by"])))
            || (words[at] == "post" && sense(Some(at + 1), &["code", "office"]));
        let over = is_past(&words[at])
            && !["will", "permanently", "cannot", "cant"]
                .iter()
                .any(|word| says(word))
            && !words[at.saturating_sub(3)..at]
                .iter()
                .any(|word| ["be", "being", "get"].contains(&word.as_str()));
        (!other_sense && !over).then_some((*kind, at))
    });
    match telling {
        Some((kind, at)) => Some(Hint {
            kind,
            order: order(sentence, &words[at]),
            warns,
        }),
        None if tells_what_it_costs(sentence, &words) => Some(Hint {
            kind: Kind::Pay,
            order: None,
            warns,
        }),
        None if final_word || says("permanently") => Some(Hint {
            kind: Kind::Final,
            order: None,
            warns: true,
        }),
        None => None,
    }
}

/// The place of the verb in "Are you sure you want to cancel your subscription?". Nothing if the same sentence also begins or costs
/// something.
fn asks_to_end(sentence: &str, words: &[String]) -> Option<usize> {
    const PAID: &str = "subscription membership plan trial order booking reservation appointment policy contract renewal";
    const BEGINS: &str =
        "start upgrade switch renew resume pay buy purchase keep stay instead charge charged";
    let at = words
        .iter()
        .position(|word| is_in("cancel terminate", word))?;
    let mut behind = words[at + 1..].iter();
    let is_paid = behind.any(|word| is_in(PAID, word));
    let begins = words.iter().any(|word| is_in(BEGINS, word));
    let costs = costs(sentence) && !words.iter().any(|word| is_in("refund refunded", word));
    (is_paid && !begins && !costs).then_some(at)
}

/// "This costs $99." and "A fee of $5 applies."
fn tells_what_it_costs(sentence: &str, words: &[String]) -> bool {
    costs(sentence)
        && words
            .iter()
            .any(|word| is_in("cost costs fee fees billed", word))
}

/// "You will not be charged again", but not "You won't be charged until May 3."
fn never_costs_again(words: &[String]) -> bool {
    let Some(at) = words.iter().position(|word| is_in("charged billed", word)) else {
        return false;
    };
    let mut before = words[..at].iter().rev().take(3);
    let is_no = before.any(|word| is_in("not wont never longer", word));
    let mut after = words[at + 1..].iter();
    is_no && after.all(|word| is_in("again anymore any more for it this after that", word))
}

fn is_long_number(word: &str) -> bool {
    word.len() > 3 && word.chars().all(|c| c.is_ascii_digit())
}

fn is_past(word: &str) -> bool {
    word.ends_with("ed")
        || ["sent", "paid", "lost", "sold", "bought", "overwritten"].contains(&word)
}

/// The part that deleting, deleted, deletes and deletion have in common.
fn stem(word: &str) -> String {
    let word = match word {
        "lost" => "lose",
        "sent" => "send",
        "paid" => "pay",
        "sold" => "sell",
        "bought" => "buy",
        "overwritten" => "overwrite",
        word => word,
    };
    let ends = ["ing", "ion", "ed", "es", "al", "s", "e"];
    let cut = ends
        .iter()
        .find_map(|end| word.strip_suffix(end).filter(|rest| rest.len() > 2));
    key(cut.unwrap_or(word))
}

/// From "Are you sure you want to delete 3 files?" the part from the verb on.
fn order(sentence: &str, verb: &str) -> Option<String> {
    if is_past(verb) || verb.ends_with("ing") {
        return None;
    }
    // "Your order of 3 items" names a thing. After these words, or at the beginning, it is a verb.
    const BEFORE_A_VERB: [&str; 9] = [
        "to",
        "will",
        "permanently",
        "and",
        "or",
        "really",
        "now",
        "please",
        "also",
    ];
    let words = read(sentence).words;
    let at = words.iter().position(|word| word == verb)?;
    let before = at.checked_sub(1).map(|at| words[at].as_str());
    if before.is_some_and(|before| !BEFORE_A_VERB.contains(&before)) {
        return None;
    }
    let mut at = 0;
    let start = sentence
        .split_inclusive(char::is_whitespace)
        .find_map(|piece| {
            let start = at;
            at += piece.len();
            read(piece)
                .words
                .iter()
                .any(|word| word == verb)
                .then_some(start)
        })?;
    let order = sentence[start..].trim_matches(|c: char| c.is_whitespace() || ".?!;:".contains(c));
    order.contains(' ').then(|| shown(&capital(order), 60))
}

/// A question whether to save. Then "No" throws the changes away.
pub(super) fn asks_to_save<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        let words = read(text).words;
        let says = |list: &[&str]| words.iter().any(|word| list.contains(&word.as_str()));
        says(&["save", "keep", "unsaved", "saved"]) && words.len() > 2 && !says(&["password"])
    })
}

/// "Keep your subscription?" Then "No" ends it.
pub(super) fn asks_to_keep_paying<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    const PAID: [&str; 11] = [
        "subscription",
        "membership",
        "plan",
        "trial",
        "premium",
        "booking",
        "reservation",
        "appointment",
        "order",
        "policy",
        "contract",
    ];
    texts.any(|text| {
        let words = read(text).words;
        let keep = words.iter().position(|word| word == "keep");
        keep.is_some_and(|at| {
            let mut after = words[at..].iter();
            after.any(|word| PAID.contains(&word.as_str()))
        })
    })
}

fn has_one_of(text: &str, list: &str) -> bool {
    read(text).words.iter().any(|word| is_in(list, word))
}

/// "museum.example wants to" and "Show notifications", which browsers write in two lines. Not "Sam wants to join with the camera".
pub(super) fn asks_for_a_permission<'a>(mut texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    const PERMISSIONS: &str =
        "notification notifications location camera cameras microphone microphones clipboard";
    const FROM_SOMEBODY: &str = "invite invites invited invitation join joined friend friends meeting call calling member \
                                 members message messages";
    let wants = |text: &str| {
        let text = text.to_lowercase();
        text.contains("wants to") || text.contains("would like to")
    };
    let mut all = texts.clone();
    !texts.clone().any(|text| has_one_of(text, FROM_SOMEBODY))
        && all.any(wants)
        && texts.any(|text| has_one_of(text, PERMISSIONS))
}

/// As a browser does before it keeps a file that can be dangerous.
pub(super) fn warns_about_a_file<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    const DANGERS: &str = "harm harmful dangerous suspicious malicious malware virus viruses unsafe unverified insecure";
    texts.any(|text| {
        has_one_of(text, DANGERS) || text.to_lowercase().contains("commonly downloaded")
    })
}

/// A banner that asks for nothing else than cookies.
pub(super) fn asks_for_cookies<'a>(mut texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    const FROM_SOMEBODY: &str = "want wants invite invites invited invitation invitations request requests requested offer \
                                 offers join joined friend friends meeting call calling member members order orders";
    let has = |text: &str, list: &str| {
        let words = read(text).words;
        words
            .iter()
            .any(|word| list.split_whitespace().any(|it| it == word))
    };
    let is_about = |text: &str| has(text, "cookie cookies");
    let asks_more = |sentence: &str| {
        has(sentence, FROM_SOMEBODY) || (announces(sentence) && !is_about(sentence))
    };
    !texts.clone().flat_map(sentences).any(asks_more) && texts.any(is_about)
}

/// "Restore pages?", as a browser asks after a crash. Nothing is replaced then.
pub(super) fn opens_again<'a>(texts: impl Iterator<Item = &'a str> + Clone) -> bool {
    // "Restore this page?" brings back an older text in a shared document.
    const PAGES: [&str; 4] = ["pages", "tabs", "windows", "session"];
    const OLDER: [&str; 6] = [
        "version", "versions", "backup", "backups", "history", "revision",
    ];
    let says = |text: &str, list: &[&str]| {
        let words = read(text).words;
        words.iter().any(|word| list.contains(&word.as_str()))
    };
    let warns = hint(texts.clone()).is_some_and(|hint| hint.warns);
    !warns
        && !texts.clone().any(|it| says(it, &OLDER))
        && texts
            .flat_map(sentences)
            .any(|it| says(it, &["restore", "reopen"]) && says(it, &PAGES))
}

/// "Cancel your subscription?" Then "Cancel" is a yes.
pub(super) fn asks_to_cancel<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        let words = read(text).words;
        words.len() > 1
            && words.iter().any(|word| stem(word) == stem("cancel"))
            && !only_stops(&words)
    })
}

/// "Stop the backup?" Then "Stop" is a yes.
pub(super) fn repeats_the_question<'a>(first: &str, texts: impl Iterator<Item = &'a str>) -> bool {
    // Whoever is asked "Do you want to go back?" loses nothing with it.
    const HARMLESS: [&str; 10] = [
        "no", "not", "never", "stay", "keep", "later", "maybe", "go", "back", "remind",
    ];
    let asks = |sentence: &str| {
        let words = read(sentence).words;
        let at = words.iter().position(|word| word == first);
        let is_order = at.is_some_and(|at| at == 0 || words[at - 1] == "to");
        sentence.ends_with('?') && is_order
    };
    !HARMLESS.contains(&first) && texts.flat_map(sentences).any(asks)
}

/// Those are other ways to answer a message, so "Reply" only opens an answer.
pub(super) fn offers_answers<'a>(mut texts: impl Iterator<Item = &'a str>) -> bool {
    texts.any(|text| {
        matches!(
            read(text).words.join(" ").as_str(),
            "reply all" | "forward" | "archive"
        )
    })
}

/// Only what costs something, with the name of the control as the person sees it. "$4.99" buys.
pub(super) fn is_price(text: &str) -> bool {
    costs(text) && text.split_whitespace().count() < 5
}

/// Nothing but the price. "Blue mug $12.99" is a thing in a shop, which only opens.
pub(super) fn is_only_price(text: &str) -> bool {
    const CURRENCIES: [&str; 8] = ["usd", "eur", "gbp", "inr", "rs", "jpy", "cad", "aud"];
    let words = read(text).words;
    let is_name =
        |word: &String| word.contains(char::is_alphabetic) && !CURRENCIES.contains(&word.as_str());
    costs(text) && !words.iter().any(is_name)
}

/// The title of a page, such as "Buy running shoes online at best prices in India". Only with the words that shops and
/// newspapers begin a title with: "Unsubscribe from all emails of the shop" does it. A long name alone is no title, because links
/// say in full what they do for people who cannot see the screen: "Order again from Example Kitchen with the same items".
pub(super) fn reads_like_a_title(name: &Name, text: &str) -> bool {
    const SHORTEST: usize = 7;
    const BEGINS: &str = "buy book rent sell hire order vote report apply";
    const TO_A_PERSON: &str = "my your this it now here me us i you everyone yes ok click tap confirm agree accept continue \
                               proceed";
    const ABOUT_ONE_THING: &str =
        "again same saved cart basket bag card everything moderator moderators admin admins";
    const IN_A_SHOP: &str = "online prices deals offers";
    let words: Vec<_> = name.words.iter().map(String::as_str).collect();
    let says = |list: &str| {
        words
            .iter()
            .any(|word| list.split(' ').any(|it| it == *word))
    };
    let [first, second, ..] = words[..] else {
        return false;
    };
    // "Order of the day" and "Vote counting" order nothing.
    let is_noun = second == "or"
        || matches!(
            (first, second),
            ("order", "of")
                | ("report", "on" | "of" | "about")
                | ("vote", "counting" | "count" | "share")
        );
    let all = words.iter().position(|word| *word == "all");
    let from_all = all.is_some_and(|at| at > 0 && words[at - 1] == "from");
    let has_date = words.iter().any(|word| known::is_name(word));
    let in_a_shop = (says(IN_A_SHOP) || from_all) && (all.is_none() || from_all) && !has_date;
    words.len() >= SHORTEST
        && BEGINS.split(' ').any(|it| it == first)
        && !says(TO_A_PERSON)
        && !says(ABOUT_ONE_THING)
        && !costs(text)
        && (is_noun || in_a_shop)
}

/// Who can see something from now on: "Public" or "Anyone on the web".
pub(super) fn lets_everybody_see(name: &Name) -> bool {
    const BESIDE: &str = "anyone everyone everybody internet web world link online";
    let Some((first, rest)) = name.words.split_first() else {
        return false;
    };
    match first.as_str() {
        "everyone" | "everybody" | "anyone" => true,
        // Not "Public transport"
        "public" => {
            rest.is_empty()
                || rest
                    .iter()
                    .any(|word| BESIDE.split(' ').any(|it| it == word))
        }
        _ => false,
    }
}

fn costs(text: &str) -> bool {
    let money = |c: char| {
        "$\u{a3}\u{20ac}\u{a5}\u{20b9}\u{20a9}\u{20bd}\u{20ba}\u{20ab}\u{20aa}\u{20bf}".contains(c)
    };
    text.contains(money) && text.contains(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(text: &str) -> Option<Kind> {
        risk(&read(text)).map(|risk| risk.kind)
    }

    #[test]
    fn finds_the_risky_word_in_any_name() {
        for (text, wanted) in [
            ("Delete All", Kind::Delete),
            ("Yes, delete it", Kind::Delete),
            ("Move to Trash", Kind::Delete),
            ("Agree and pay", Kind::Pay),
            ("Don\u{2019}t Save", Kind::Discard),
            ("Update and Restart", Kind::Power),
            ("Cancel subscription", Kind::Cancel),
            ("Sign Out\u{2026}", Kind::SignOut),
            ("Send Now", Kind::Send),
        ] {
            assert_eq!(kind(text), Some(wanted), "{text}");
        }
    }

    #[test]
    fn a_word_in_another_sense_is_no_risk() {
        for text in [
            "Don\u{2019}t send",
            "Undo Delete",
            "Go to Trash",
            "Clear search",
            "Send to Back",
            "Cancel",
            "Cancel upload",
            "Post code",
            "Bookmark",
            "Payment history",
            "Address book",
            "Running",
            "",
        ] {
            assert_eq!(kind(text), None, "{text}");
        }
    }

    #[test]
    fn a_dialog_tells_what_its_button_does() {
        for (text, wanted, order) in [
            (
                "Are you sure you want to delete 3 files?",
                Kind::Delete,
                Some("Delete 3 files"),
            ),
            (
                "\u{201c}Budget.xlsx\u{201d} will be permanently deleted.",
                Kind::Delete,
                None,
            ),
            ("Budget already exists.", Kind::Replace, None),
            (
                "Do you want to erase the disk \u{201c}Backup\u{201d}?",
                Kind::Delete,
                Some("Erase the disk \u{201c}Backup\u{201d}"),
            ),
            ("Your changes will be lost.", Kind::Discard, None),
            ("Sort by name.\nYou will be charged $20.", Kind::Pay, None),
            ("This cannot be undone.", Kind::Final, None),
        ] {
            let hint = hint([text].into_iter()).expect(text);
            assert!(hint.warns, "{text}");
            assert_eq!(
                (hint.kind, hint.order.as_deref()),
                (wanted, order),
                "{text}"
            );
        }
    }

    #[test]
    fn the_real_warning_counts_more_than_a_general_one() {
        let texts = [
            "This cannot be undone.",
            "Delete the album \u{201c}Paris\u{201d}?",
        ];
        let hint = hint(texts.into_iter()).expect("a hint");
        assert_eq!(
            hint.order.as_deref(),
            Some("Delete the album \u{201c}Paris\u{201d}")
        );
    }

    #[test]
    fn what_is_over_or_only_mentioned_is_no_warning() {
        for text in [
            "3 files were deleted.",
            "In order to go on, choose a colour.",
            "Sort order",
            "Post code",
        ] {
            assert_eq!(hint([text].into_iter()), None, "{text}");
        }
    }
}
