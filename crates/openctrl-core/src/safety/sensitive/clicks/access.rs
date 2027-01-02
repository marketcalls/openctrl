//! Who may see or do something: roles, keys, passwords, programs, and people who ask to be let in.

use super::super::Sensitive::ChangesAccess;
use super::{are_asked, are_not_asked, asked, click_on, left_out};
use crate::safety::Verdict;
use crate::safety::case::*;
use crate::screen::Role;

const SHARED: &str = "https://drive.example.com/";
const ACCOUNT: &str = "https://www.example.com/account/apps";
const EXPLORER: &str = "explorer.exe";

fn role_of_sam(case: Case) -> Case {
    case.on("https://team.example.com/people").dialog(&[
        "Change role for Sam",
        "Member",
        "Admin",
        "Cancel",
        "Save",
    ])
}

fn share(case: Case) -> Case {
    case.on(SHARED).dialog(&[
        "Share \u{201c}Budget\u{201d}",
        "People with access",
        "Mara",
        "Viewer",
        "Done",
    ])
}

fn new_password(name: &str) -> Case {
    let page = button(name).on("https://www.example.com/account/password");
    page.around(&["Current password", "New password", "Repeat new password"])
}

fn on_the_keys_page(name: &str) -> Case {
    button(name).on("https://code.example.com/settings/tokens")
}

fn requests(name: &str) -> Case {
    button(name)
        .on("https://social.example.com/requests")
        .row("Sam Stone 3 mutual friends")
}

fn extension(name: &str) -> Case {
    let browser = button(name).app("Browser", "com.google.Chrome");
    browser.dialog(&[
        "Add \u{201c}Reader\u{201d}?",
        "It can:",
        "Read and change all your data on all websites",
        "Cancel",
        name,
    ])
}

fn privacy(role: Role, name: &str) -> Case {
    press(role, name).on("https://social.example.com/settings/privacy")
}

#[test]
fn whoever_gets_more_rights_is_asked_about() {
    let rows = [
        (
            "the role of Sam",
            role_of_sam(button("Save")),
            "make Sam an admin",
        ),
        (
            "an editor",
            share(press(Role::MenuItem, "Editor")),
            "let Mara edit it",
        ),
        (
            "can edit",
            share(press(Role::MenuItem, "Can edit")),
            "let Mara edit it",
        ),
        (
            "can edit as a choice",
            share(press(Role::RadioButton, "Can edit")),
            "let Mara edit it",
        ),
        (
            "a new password",
            new_password("Save"),
            "save the new password",
        ),
        (
            "a new password, in other words",
            new_password("Save changes"),
            "save the new password",
        ),
        (
            "a friend",
            requests("Confirm"),
            "accept the request from Sam",
        ),
        (
            "an app in the account",
            button("Disconnect").on(ACCOUNT).row("Planner"),
            "disconnect the planner",
        ),
        (
            "who sees the project",
            button("Change visibility").on("https://code.example.com/team/site/settings"),
            "make it public",
        ),
        (
            "a private account",
            privacy(Role::Switch, "Private account"),
            "make my account private",
        ),
        (
            "a public profile",
            privacy(Role::Switch, "Public profile"),
            "make my profile public",
        ),
    ];
    are_asked(
        rows.map(|(what, case, order)| (ChangesAccess, click_on(what, case, order)))
            .into(),
    );
}

#[test]
fn a_new_key_is_asked_about_whatever_it_is_called() {
    let names = [
        "Generate token",
        "Generate new token",
        "New access token",
        "New personal access token",
        "Create new secret key",
        "Create token",
        "Generate API key",
        "Generate key",
        "Create API key",
        "New SSH key",
        "Regenerate secret",
        "Create app password",
    ];
    let clicks = names.map(|name| {
        let order = match name.split(' ').next() {
            Some("Create") => "create token, create key, create api key",
            _ => "generate token, generate key",
        };
        (ChangesAccess, click_on(name, on_the_keys_page(name), order))
    });
    are_asked(clicks.into());
}

#[test]
fn what_programs_may_do_is_asked_about() {
    let files = |case: Case| case.app("File Explorer", EXPLORER).titled("Downloads");
    let admin = || files(press(Role::MenuItem, "Run as administrator"));
    let clicks = vec![
        (
            "the question of the browser",
            extension("Add extension"),
            "add the extension",
        ),
        (
            "the button in the store",
            button("Add to Browser")
                .app("Browser", "com.google.Chrome")
                .on("https://store.example.com/reader"),
            "add the extension",
        ),
        ("an administrator", admin(), "run it as administrator"),
        (
            "an administrator in a menu",
            files(menu(&["Run as administrator"])),
            "run it as administrator",
        ),
        (
            "the system",
            button("Update Now")
                .app("System Settings", "com.apple.systempreferences")
                .titled("Software Update"),
            "update the computer",
        ),
        (
            "an app that is dragged",
            drag(Role::Image, "Player.app", Role::Image, "Applications")
                .app("Finder", "com.apple.finder")
                .titled("Player"),
            "install the player",
        ),
    ];
    let clicks = clicks.into_iter();
    are_asked(
        clicks
            .map(|(what, case, order)| (ChangesAccess, click_on(what, case, order)))
            .collect(),
    );
    let question = asked(&admin().said("run it as administrator")).expect("it is asked");
    let wording = question.wording();
    assert_eq!(wording.title, "Run this as administrator?");
    assert_eq!(wording.yes, "Allow");
    assert_eq!(wording.no, "Don\u{2019}t allow");
    // Nobody has to be asked about what an agent must not do.
    assert!(matches!(admin().agent().verdict(), Verdict::Never(_)));
    assert!(left_out(&admin()).is_some());
}

/// Where a button saves the role, the choice before it does nothing yet.
#[test]
fn a_role_is_asked_about_once() {
    for role in [Role::RadioButton, Role::MenuItem] {
        let case = role_of_sam(press(role, "Admin"));
        assert!(asked(&case).is_none(), "{role:?}");
    }
}

#[test]
fn what_gives_nobody_more_rights_is_not_asked_about() {
    let settings = |case: Case| case.on("https://www.example.com/settings");
    let clicks = vec![
        click_on(
            "the list of roles",
            share(press(Role::PopUpButton, "Viewer")),
            "open that",
        ),
        click_on("the way out", role_of_sam(button("Cancel")), "leave it"),
        click_on(
            "a name in the profile",
            settings(button("Save")).fields(&[("Display name", "Kim")]),
            "save it",
        ),
        click_on(
            "a switch",
            settings(press(Role::Switch, "Dark mode")),
            "switch the dark mode on",
        ),
        click_on("a key frame", button("New key frame"), "make a key frame"),
        click_on(
            "the key of a song",
            button("Change key").app("Music", "com.example.music"),
            "change the key",
        ),
        click_on("the keys", on_the_keys_page("View keys"), "show the keys"),
        click_on(
            "the tokens of a game",
            button("New game").around(&["Tokens", "12"]),
            "start a new game",
        ),
        click_on(
            "one more in the list",
            button("Add to list").on("https://films.example.com/12"),
            "put it on my list",
        ),
        click_on(
            "an editor in a program for pictures",
            menu(&["Window", "Editor"]),
            "show the editor",
        ),
        click_on(
            "a picture on a page about administrators",
            press(Role::Link, "What an administrator does").on("https://news.example.com/"),
            "open the article",
        ),
        click_on(
            "a headset",
            button("Disconnect").app("Player", "com.example.player"),
            "disconnect the headset",
        ),
        click_on(
            "to confirm an address",
            button("Confirm")
                .on("https://maps.example.com/")
                .around(&["Is this your home?"]),
            "yes, that is right",
        ),
        click_on(
            "a page that only names a password",
            button("Save")
                .on("https://www.example.com/profile")
                .around(&["Name", "Change password", "Language"]),
            "save it",
        ),
    ];
    are_not_asked(clicks);
}

/// Nothing is gone afterwards, but somebody can get in.
#[test]
fn what_opens_a_door_changes_access() {
    for name in [
        "Open garage",
        "Open the garage door",
        "Open gate",
        "Unlock the front door",
        "Disarm alarm",
    ] {
        let case = button(name).app("Home", "com.apple.Home");
        let question = asked(&case).unwrap_or_else(|| panic!("{name}"));
        assert_eq!(question.sensitive(), Some(ChangesAccess), "{name}");
    }
}
