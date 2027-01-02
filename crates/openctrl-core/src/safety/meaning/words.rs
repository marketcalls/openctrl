//! The words on buttons that the rules know, sorted by what such a button does.

use super::Kind;

/// `^` counts only where an order can begin, `=` only as the whole name, everything else anywhere in the name.
pub(super) const WORDS: &[(Kind, &str)] = &[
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
         ^push origin, force push, ^merge pull, and merge, and push, confirm merge, create pull request, commit changes, \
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
pub(super) const HARMLESS_ANYWAY: &str = "\
     before sending, save post, save this post, save the post, saved posts, start a post, start a new post, write a post, \
     create a post, clear search, submit search, clear filter, clear filters, clear all filters, clear selection, clear formatting, \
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
pub(super) const THINGS: [&str; 2] = ["order", "purchase"];
pub(super) const ABOUT_A_THING: [&str; 13] = [
    "view", "show", "see", "hide", "find", "search", "track", "copy", "print", "sort", "filter",
    "locate", "open",
];

/// These may stand before a risky word that still leads, as in "Proceed to checkout".
pub(super) const LEAD_IN: [&str; 7] = ["proceed", "go", "click", "tap", "here", "quick", "express"];

/// In front of a risky word they turn it around, as in "Don't send", "Undo delete" or "Go to trash".
pub(super) const NEGATIONS: [&str; 9] = [
    "dont", "not", "never", "without", "undo", "stop", "avoid", "wont", "go",
];

/// After these an order can begin, as in "Yes, delete it" or "Agree and pay".
pub(super) const FILLERS: [&str; 24] = [
    "yes", "ok", "okay", "no", "now", "please", "just", "and", "then", "to", "btn", "button",
    "icon", "ic", "img", "cmd", "action", "confirm", "accept", "agree", "continue", "save",
    "again", "all",
];

/// "Next" in a gallery and "Yes" in a warning say nothing about what they do.
pub(super) const GOES: [&str; 14] = [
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
pub(super) const AGREES: [&str; 9] = [
    "yes", "y", "yep", "continue", "proceed", "confirm", "accept", "agree", "sure",
];
pub(super) const AROUND_THEM: [&str; 19] = [
    "on", "lets", "with", "i", "im", "am", "a", "to", "all", "and", "the", "now", "please", "this",
    "do", "that", "terms", "go", "ahead",
];

/// What a person picks and has not ordered yet. Confirming anything else is a decision, whatever apps call it.
pub(super) const PICKED: [&str; 17] = [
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

pub(super) const WORKS: [&str; 21] = [
    "save", "open", "choose", "select", "import", "insert", "create", "add", "set", "use",
    "update", "move", "export", "download", "rename", "convert", "compress", "crop", "rotate",
    "paste", "print",
];

pub(super) const REFUSES: &str = "\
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
pub(super) const LEADS_ON: &str = "\
     go to cart, go to basket, go to bag, go to shopping cart, continue shopping, keep shopping, continue browsing, \
     back to shop, back to shopping, cookie settings, cookie preferences, cookie options, privacy settings, \
     privacy preferences";

/// First words of names that only show or arrange something.
pub(super) const HARMLESS: [&str; 62] = [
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
pub(super) const SHOWS: [&str; 22] = [
    "show", "hide", "view", "see", "learn", "read", "help", "more", "options", "details", "info",
    "about", "preview", "expand", "collapse", "scroll", "zoom", "undo", "browse", "keep",
    "settings", "manage",
];
