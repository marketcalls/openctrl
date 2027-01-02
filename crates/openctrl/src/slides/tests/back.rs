//! "Undo that", and "do it again" after it.

use super::*;
use crate::slides::{Deed, Windows};
use openctrl_core::slides::Closed;
use openctrl_core::task::Outcome;

/// No window shows a presentation.
fn no_window(_: &Path) -> Result<Closed, Outcome> {
    Ok(Closed::NotOpen)
}

fn take_back(slides: &Arc<Slides>, deed: &Deed) -> Result<Vec<String>, Outcome> {
    slides.take_back(deed, &mut no_window, &Signal::default())
}

fn do_again(slides: &Arc<Slides>, deed: &Deed) -> Result<Vec<String>, Outcome> {
    slides.do_again(deed, &mut no_window, &Signal::default())
}

fn said(outcome: Result<Vec<String>, Outcome>) -> String {
    match outcome {
        Err(Outcome::Said(why)) => why,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_one_goes_into_the_trash_and_comes_back() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 2));
    let bytes = fs::read(&written.file).unwrap();
    let deed = command.did().unwrap();
    let told = take_back(&slides, &deed).unwrap();
    assert!(told[0].starts_with("“Water” is in the"), "{told:?}");
    assert!(computer.files("documents").is_empty() && command.kept().is_empty());
    assert_eq!(computer.files("trash"), ["Water.pptx"]);
    assert!(said(take_back(&slides, &deed)).contains("already"));

    assert_eq!(do_again(&slides, &deed).unwrap(), ["“Water” is back"]);
    assert_eq!(fs::read(&written.file).unwrap(), bytes);
    assert!(computer.files("trash").is_empty());
    let back = newest(&command);
    assert!(back.is_untouched && back.presentation == written.presentation);
    assert!(said(do_again(&slides, &deed)).contains("already"));

    // As often as they like.
    take_back(&slides, &deed).unwrap();
    assert!(computer.files("documents").is_empty());
}

/// Or the system keeps openctrl out of the trash.
#[test]
fn it_also_comes_back_from_a_trash_that_was_emptied() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 2));
    let deed = command.did().unwrap();
    take_back(&slides, &deed).unwrap();
    fs::remove_file(computer.0.root.join("trash/Water.pptx")).unwrap();
    do_again(&slides, &deed).unwrap();
    assert!(is_presentation(&written.file));
    assert!(newest(&command).presentation == written.presentation);
}

#[test]
fn a_change_goes_back_to_what_stood_there_and_again() {
    let computer = Computer::default();
    let slides = computer.slides();
    let first = write(&slides.begins(None), &about("Water", 1));
    let one = fs::read(&first.file).unwrap();
    let (_, command) = change(&slides, 2);
    let two = fs::read(&first.file).unwrap();
    let deed = command.did().unwrap();
    assert_eq!(
        take_back(&slides, &deed).unwrap(),
        ["“Water” is as it was before"]
    );
    assert_eq!(fs::read(&first.file).unwrap(), one);
    assert_eq!(newest(&command).presentation.slides.len(), 1);
    do_again(&slides, &deed).unwrap();
    assert_eq!(fs::read(&first.file).unwrap(), two);
    assert_eq!(newest(&command).presentation.slides.len(), 2);
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
    assert!(computer.files("trash").is_empty());
}

/// Also all portions of a long one, and several changes of the same one.
#[test]
fn all_that_one_command_did_is_one_deed() {
    let computer = Computer::default();
    let slides = computer.slides();
    let first = write(&slides.begins(None), &about("Water", 1));
    let one = fs::read(&first.file).unwrap();
    let command = slides.begins(None);
    let signal = Signal::default();
    for many in [2, 3] {
        let before = newest(&command);
        let changed = about("Water", many);
        command
            .write(&changed, Some(&before), false, &signal)
            .unwrap();
    }
    write(&command, &about("Air", 1));
    let told = take_back(&slides, &command.did().unwrap()).unwrap();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(fs::read(&first.file).unwrap(), one);
    assert_eq!(computer.files("trash"), ["Air.pptx"]);
}

/// A coding agent sends them in several calls.
#[test]
fn portions_from_several_calls_are_one_deed() {
    let computer = Computer::default();
    let slides = computer.slides();
    let signal = Signal::default();
    let first = slides.begins(None);
    first
        .write(&about("Water", 10), None, true, &signal)
        .unwrap();
    let begun = first.did().filter(Deed::still_grows);
    let second = slides.begins(begun);
    assert!(second.did().is_none(), "this call has written nothing yet");
    let before = newest(&second);
    let written = second.write(&about("Water", 20), Some(&before), false, &signal);
    assert!(!written.unwrap().is_beside);
    let deed = second.did().unwrap();
    assert!(!deed.still_grows());
    take_back(&slides, &deed).unwrap();
    assert!(computer.files("documents").is_empty());
}

#[test]
fn what_somebody_has_changed_since_stays() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 2));
    fs::write(&written.file, "an hour of work").unwrap();
    let why = said(take_back(&slides, &command.did().unwrap()));
    assert!(why.contains("Somebody has worked on “Water”"), "{why}");
    assert_eq!(fs::read(&written.file).unwrap(), b"an hour of work");
}

#[test]
fn a_file_that_is_not_there_any_more_is_told() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 2));
    fs::remove_file(&written.file).unwrap();
    let why = said(take_back(&slides, &command.did().unwrap()));
    assert!(why.contains("not where I saved it"), "{why}");
}

/// The app asks whether to save, and openctrl chose "Cancel".
#[test]
fn a_window_that_stays_keeps_its_file() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 2));
    let deed = command.did().unwrap();
    let mut stays = |_: &Path| Ok(Closed::Stays);
    let why = said(slides.take_back(&deed, &mut stays, &Signal::default()));
    assert!(why.contains("Somebody has worked on “Water”"), "{why}");
    assert!(is_presentation(&written.file));
    // Once it is closed, the same words work.
    take_back(&slides, &deed).unwrap();
}

/// Some apps do not ask.
#[test]
fn what_an_app_saves_while_its_window_closes_stays() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    write(&command, &about("Water", 2));
    let mut saves = |file: &Path| {
        fs::write(file, "an hour of work").unwrap();
        Ok(Closed::Gone)
    };
    let taken = slides.take_back(&command.did().unwrap(), &mut saves, &Signal::default());
    assert!(said(taken).contains("Somebody has worked on"));
    assert_eq!(computer.files("documents"), ["Water.pptx"]);
    assert_eq!(computer.opened(), ["Water in Slide Studio"]);
}

#[test]
fn whoever_saw_it_sees_it_again() {
    let computer = Computer::default();
    let slides = computer.slides();
    write(&slides.begins(None), &about("Water", 1));
    let (_, command) = change(&slides, 2);
    let deed = command.did().unwrap();
    let mut closes = |_: &Path| Ok(Closed::Gone);
    let signal = Signal::default();
    slides.take_back(&deed, &mut closes, &signal).unwrap();
    assert_eq!(computer.opened().len(), 1);
    slides.do_again(&deed, &mut closes, &signal).unwrap();
    assert_eq!(computer.opened().len(), 2);

    // And a new one only once it is back.
    let command = slides.begins(None);
    write(&command, &about("Air", 1));
    let deed = command.did().unwrap();
    slides.take_back(&deed, &mut closes, &signal).unwrap();
    assert_eq!(computer.opened().len(), 2);
    slides.do_again(&deed, &mut no_window, &signal).unwrap();
    assert_eq!(computer.opened().last().unwrap(), "Air in Slide Studio");
}

#[test]
fn a_trash_that_takes_nothing_is_told() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    let written = write(&command, &about("Water", 1));
    *computer.0.trash_is_shut.lock().unwrap() = true;
    let why = said(take_back(&slides, &command.did().unwrap()));
    assert!(why.contains("does not take it"), "{why}");
    assert!(is_presentation(&written.file) && command.kept().len() == 1);
}

#[test]
fn after_stop_nothing_is_taken_back() {
    let computer = Computer::default();
    let slides = computer.slides();
    write(&slides.begins(None), &about("Water", 1));
    let (_, command) = change(&slides, 2);
    let signal = Signal::default();
    signal.stop();
    let deed = command.did().unwrap();
    let stopped = slides.take_back(&deed, &mut no_window, &signal);
    assert_eq!(stopped, Err(Outcome::Stopped));
    assert_eq!(newest(&command).presentation.slides.len(), 2);
}

/// Right before the file goes, because closing the window can take seconds.
#[test]
fn whoever_says_stop_while_the_window_closes_keeps_the_file() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    write(&command, &about("Water", 1));
    let (_, second) = change(&slides, 2);
    for deed in [second.did().unwrap(), command.did().unwrap()] {
        let signal = Signal::default();
        let mut stops = |_: &Path| {
            signal.stop();
            Ok(Closed::Gone)
        };
        let before = newest(&command).presentation.slides.len();
        let stopped = slides.take_back(&deed, &mut stops, &signal);
        assert_eq!(stopped, Err(Outcome::Stopped));
        assert_eq!(newest(&command).presentation.slides.len(), before);
        assert!(computer.files("trash").is_empty());
        take_back(&slides, &deed).unwrap();
    }
    // And the same on the way back.
    let deed = command.did().unwrap();
    let signal = Signal::default();
    signal.stop();
    let stopped = slides.do_again(&deed, &mut no_window, &signal);
    assert_eq!(stopped, Err(Outcome::Stopped));
    assert!(computer.files("documents").is_empty());
}

/// A task goes on after "undo that" and writes the presentation once more.
#[test]
fn what_is_written_after_undo_that_can_be_taken_back_as_well() {
    let computer = Computer::default();
    let slides = computer.slides();
    let command = slides.begins(None);
    write(&command, &about("Water", 1));
    let deed = command.did().unwrap();
    take_back(&slides, &deed).unwrap();
    write(&command, &about("Water", 2));
    assert!(!deed.is_taken_back());
    assert!(take_back(&slides, &deed).unwrap()[0].starts_with("“Water” is in the"));
    assert!(computer.files("documents").is_empty());

    // Also if it was a change of one that stays.
    write(&slides.begins(None), &about("Tea", 1));
    let (_, command) = change(&slides, 2);
    let deed = command.did().unwrap();
    take_back(&slides, &deed).unwrap();
    let before = newest(&command);
    let more = command.write(&about("Tea", 3), Some(&before), false, &Signal::default());
    assert!(more.is_ok());
    take_back(&slides, &deed).unwrap();
    assert_eq!(newest(&command).presentation.slides.len(), 1);
}

/// The window was in front before, and it would come up in the middle of their sentence.
#[test]
fn it_does_not_come_up_again_under_their_keys() {
    struct Types;
    impl Windows for Types {
        fn close(&mut self, _: &Path) -> Result<Closed, Outcome> {
            Ok(Closed::Gone)
        }

        fn may_come_up(&mut self) -> bool {
            false
        }
    }
    let computer = Computer::default();
    let slides = computer.slides();
    write(&slides.begins(None), &about("Water", 1));
    let (_, command) = change(&slides, 2);
    let (deed, signal) = (command.did().unwrap(), Signal::default());
    let told = slides.take_back(&deed, &mut Types, &signal).unwrap();
    let left = "I left it closed, because you were typing";
    assert_eq!(told, [format!("“Water” is as it was before. {left}")]);
    let told = slides.do_again(&deed, &mut Types, &signal).unwrap();
    assert_eq!(told, [format!("“Water” is back. {left}")]);
    assert!(computer.opened().is_empty());
}
