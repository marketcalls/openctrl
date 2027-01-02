//! Orders of one press. Nothing is missing after it, and another look would only cost time.

use super::*;

fn b(name: &str) -> Thing {
    button(name, Effect::Nothing)
}

fn t(role: Role, name: &str) -> Thing {
    thing(role, name, Effect::Nothing)
}

fn app(title: &str, things: Vec<Thing>) -> Pane {
    pane(2, "App", title, things)
}

fn player(title: &str, name: &str) -> Pane {
    let more = [b("Next song"), b("Previous"), t(Role::Slider, "Volume")];
    app(title, [b(name)].into_iter().chain(more).collect())
}

#[test]
fn a_button_that_gets_another_name_opens_nothing() {
    let (silent, loud) = (
        || player("Player", "Play"),
        || player("Blue Evening", "Pause"),
    );
    assert_eq!(requests("pause the song", "Pause", loud(), silent()), 1);
    assert_eq!(requests("stop this song", "Pause", loud(), silent()), 1);
    assert_eq!(requests("resume the song", "Play", silent(), loud()), 1);
    assert_eq!(requests("put some music on", "Play", silent(), loud()), 1);
}

#[test]
fn a_press_that_is_the_order_itself_ends_it() {
    let clock = |names: &[&str]| app("Clock", names.iter().map(|it| b(it)).collect());
    for (request, name, before, now) in [
        (
            "start the stopwatch",
            "Start",
            clock(&["Start", "Reset"]),
            clock(&["Stop", "Lap"]),
        ),
        (
            "set a timer for five minutes",
            "Start",
            clock(&["Start"]),
            clock(&["Pause", "Cancel"]),
        ),
        (
            "answer the call",
            "Accept",
            clock(&["Accept", "Decline"]),
            clock(&["Mute", "End"]),
        ),
        (
            "please pick up",
            "Accept",
            clock(&["Accept", "Decline"]),
            clock(&["Mute", "End"]),
        ),
        (
            "record my voice",
            "Start recording",
            clock(&["Start recording"]),
            clock(&["Pause", "Stop"]),
        ),
        (
            "join the meeting",
            "Join now",
            clock(&["Join now", "Camera"]),
            clock(&["Leave", "Mute"]),
        ),
    ] {
        let mut later = now.clone();
        later.window.title = "00:01, 4 people".into();
        assert_eq!(requests(request, name, before.clone(), now), 1, "{request}");
        assert_eq!(
            requests(request, name, before, later),
            1,
            "{request}, and another title"
        );
    }
    // Here more is wanted than the press.
    let name = || app("Your name", vec![field("Your name", ""), b("Ask to join")]);
    let team = || app("Team", vec![b("Join now"), b("Camera")]);
    assert_eq!(requests("join the meeting", "Join now", team(), name()), 2);
    assert_eq!(
        requests("book a table", "Start", clock(&["Start"]), name()),
        2
    );
}

#[test]
fn what_is_sent_is_gone_and_the_list_comes_back() {
    let mail = |button: &str| {
        let things = vec![
            field("To", "Kim Stone"),
            t(Role::TextArea, "Message"),
            b(button),
        ];
        page_at("https://mail.example.org/new", "New message", things)
    };
    let list = || {
        let things = vec![
            b("Write"),
            t(Role::Link, "Sent"),
            t(Role::TextField, "Search"),
        ];
        page_at("https://mail.example.org/inbox", "Inbox", things)
    };
    for (request, name) in [
        ("send it", "Send"),
        ("send this mail", "Send"),
        ("send the mail to Kim, please", "Send"),
        ("post it", "Post"),
    ] {
        assert_eq!(requests(request, name, mail(name), list()), 1, "{request}");
    }
    let after = |things| {
        requests(
            "send it",
            "Send",
            mail("Send"),
            page_at("https://mail.example.org/1", "Mail", things),
        )
    };
    assert_eq!(after(vec![t(Role::RadioButton, "Card"), b("Pay")]), 2);
    assert_eq!(
        after(vec![
            t(Role::Text, "Your mail could not be sent"),
            b("Inbox")
        ]),
        2
    );
    assert_eq!(
        after(vec![
            t(Role::Text, "Send it without a subject?"),
            b("Yes, send")
        ]),
        2
    );
}

#[test]
fn a_chat_is_open_however_they_asked_for_it() {
    let chat = "Tom and Kim";
    let list = || {
        app(
            "Chats",
            vec![b(chat), t(Role::Link, "Settings"), b("Lunch")],
        )
    };
    let open = || app(chat, vec![field("Message", ""), b("Send")]);
    for request in [
        "open the chat with Tom",
        "open the chat with Tom and Kim",
        "open the chat with Tom and my sister",
        "open the chat with Tom. It is the second one.",
        "let me read the chat with Tom",
        "I want to look at the chat with Tom",
        "can I see the chat with Tom?",
        "pull the chat with Tom up",
        "Tom ka chat dikhao",
        "आखिरी चैट दिखाओ",
        "आखिरी चैट दिखा दो",
        "Tom chat-a kaattu",
        "டாம் சாட்டை காட்டு",
        "Tom ka chat dikhao na",
    ] {
        assert_eq!(requests(request, chat, list(), open()), 1, "{request}");
    }
    for request in [
        "open the chat with Tom and say hello",
        "open the chat with Tom and Kim and say hello",
        "open the chat with Tom. It has to be answered today.",
        "look whether Tom has written",
        "Tom ka chat mat dikhao",
    ] {
        assert_eq!(requests(request, chat, list(), open()), 2, "{request}");
    }
}
