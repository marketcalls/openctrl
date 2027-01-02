//! What can go wrong, and how the person still gets their presentation or hears where it is.

use super::*;
use crate::folder::Folder;
use crate::task::Budget;

const SIXTY: &str = "make a presentation with sixty slides about maps";

fn no_space() -> NotWritten {
    NotWritten::Trouble(Trouble::Failed("No space left on the device".into()))
}

/// The person presses Stop at any moment: nothing is written or opened after that, and they hear what is there.
#[test]
fn after_stop_nothing_more_is_written_or_opened() {
    let mut heard_of_it = 0;
    for moment in [
        Moment::Written,
        Moment::Look,
        Moment::Find,
        Moment::Act,
        Moment::Settle,
        Moment::Think,
    ] {
        for times in 0..8 {
            let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, ten < 3));
            let (mut stage, presents) = desk([
                says([makes("Tea", 2)]),
                says([order(change(None, vec![retitles(1, "Leaves")]))]),
                says([part(1), part(2)]),
                says([part(3), done("All of them are open.")]),
            ]);
            stage.after(times, moment, |world| world.signal.stop());
            let report = stage.play(SIXTY);
            let calls = presents.calls();
            if report.outcome != Outcome::Stopped {
                continue;
            }
            // `Presents` itself finds fault with everything that comes after Stop.
            let written = calls.iter().rposition(|it| it.starts_with("write"));
            let opened = calls.iter().rposition(|it| it.starts_with("open"));
            if written > opened {
                let found_out = report.so_far.found_out.unwrap_or_default();
                contains(&found_out, "is in Documents, with");
                heard_of_it += 1;
            }
        }
    }
    assert!(heard_of_it > 5, "{heard_of_it}");
}

#[test]
fn after_stop_in_the_middle_they_hear_how_many_slides_there_are() {
    let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, true));
    let (mut stage, presents) = desk([says([part(1), part(2), part(3)])]);
    stage.after(1, Moment::Written, |world| world.signal.stop());
    let report = stage.play(SIXTY);
    assert_eq!(report.outcome, Outcome::Stopped);
    assert_eq!(
        presents.calls(),
        ["write 10 into Maps", "write 20 into Maps"]
    );
    let found_out = "\u{201c}Maps\u{201d} is in Documents, with 20 slides.";
    assert_eq!(report.so_far.found_out.as_deref(), Some(found_out));
}

/// "Wait" and then "go on"
#[test]
fn after_a_pause_it_goes_on_where_it_was() {
    for moment in [Moment::Written, Moment::Look, Moment::Settle, Moment::Think] {
        for times in 0..4 {
            let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, ten < 3));
            let (mut stage, presents) =
                desk([says([part(1), part(2), part(3), done("They are open.")])]);
            stage.after(times, moment, |world| world.signal.pause());
            let report = stage.play(SIXTY);
            assert_eq!(says_done(&report), "They are open.", "{moment:?} {times}");
            let calls = [
                "write 10 into Maps",
                "write 20 into Maps",
                "write 30 into Maps",
                "open Maps in Slides",
            ];
            assert_eq!(presents.calls(), calls, "{moment:?} {times}");
        }
    }
}

#[test]
fn a_full_disk_is_told_and_what_was_written_stays() {
    let (mut stage, presents) = desk([
        says([order(portion("Maps", 1..=10, true))]),
        says([order(portion("Maps", 11..=20, false))]),
        says([done("The disk is full, so there are only ten.")]),
    ]);
    stage.at(Moment::Written, |_| {});
    let shelf = presents.clone();
    stage.ai.replies.borrow_mut()[1].steps.insert(
        0,
        Box::new(move |_| {
            shelf.not_written.borrow_mut().push_back(no_space());
            Step::Say("The next ten come now.".into())
        }),
    );
    let report = stage.play("make a presentation with twenty slides about maps");
    let told = stage.told_ai(2);
    contains(
        &told,
        "not done. The system says: \"No space left on the device\".",
    );
    contains(&told, "Nothing was written, and it still has 10 slides.");
    assert_eq!(presents.titles("Maps").len(), 10);
    // They get what there is.
    assert_eq!(presents.calls().last().unwrap(), "open Maps in Slides");
    contains(
        says_done(&report),
        "The disk is full, so there are only ten.",
    );

    let is_full = || says([done("The disk is full.")]);
    let (mut stage, presents) = desk([says([makes("Water", 8)]), is_full(), is_full()]);
    presents.not_written.borrow_mut().push_back(no_space());
    let report = stage.play(ORDERED);
    assert!(matches!(report.outcome, Outcome::Said(_)), "{report:?}");
    assert_eq!(presents.calls(), ["write nothing"]);
}

/// A change that cannot be written leaves the presentation open as it was.
#[test]
fn a_change_that_fails_brings_the_old_one_back() {
    let (mut stage, presents) = desk([
        says([makes("Water", 2), done("It is open.")]),
        says([order(change(None, vec![retitles(1, "Rain")]))]),
        says([done("It could not be changed.")]),
    ]);
    stage.play(ORDERED);
    presents.not_written.borrow_mut().push_back(no_space());
    stage.play("make the title on slide 1 shorter");
    assert_eq!(
        presents.calls()[2..],
        ["write nothing", "open Water in Slides"]
    );
    assert_eq!(presents.titles("Water"), ["Fact 1", "Fact 2"]);
    assert_eq!(front(&stage), "Water - Slides");
}

/// Long slides become several, and only who writes the file knows how many.
#[test]
fn more_slides_than_fit_are_not_written_and_the_others_stay() {
    let part = |ten: usize| order(portion("Maps", ten * 10 - 9..=ten * 10, true));
    let last = || order(portion("Maps", 11..=20, false));
    let (mut stage, presents) = desk([
        says([part(1)]),
        says([last()]),
        says([done("It has only ten slides, because more do not fit.")]),
    ]);
    let shelf = presents.clone();
    stage.ai.replies.borrow_mut()[1].steps.insert(
        0,
        Box::new(move |_| {
            let too_many = NotWritten::TooMany(203);
            shelf.not_written.borrow_mut().push_back(too_many);
            Step::Say("The next ones come now.".into())
        }),
    );
    stage.play("make a presentation about maps");
    let told = stage.told_ai(2);
    contains(
        &told,
        "so there would be 203, and at most 200 fit into one presentation.",
    );
    contains(
        &told,
        "Nothing was written, and it still has 10 slides. Write less on each, or send fewer.",
    );
    assert_eq!(
        presents.calls(),
        ["write 10 into Maps", "write nothing", "open Maps in Slides"]
    );
}

#[test]
fn something_that_cannot_be_written_is_told_as_it_is() {
    let (mut stage, presents) = desk([
        says([makes("Water", 2)]),
        says([makes("Water", 2), done("It is open.")]),
    ]);
    let why = "Slide 2 cannot be written. Leave the picture out.";
    presents
        .not_written
        .borrow_mut()
        .push_back(NotWritten::Refused(why.into()));
    stage.play(ORDERED);
    contains(&stage.told_ai(1), why);
    assert_eq!(presents.calls().last().unwrap(), "open Water in Slides");
}

#[test]
fn without_any_app_the_folder_opens_and_the_person_hears_it() {
    for end in ["Your presentation is open.", "It is saved."] {
        let (mut stage, presents) = desk([says([makes("Water", 8)]), says([done(end)])]);
        presents.apps.borrow_mut().clear();
        let report = stage.play(ORDERED);
        assert_eq!(
            presents.calls(),
            ["write 8 into Water", "show Water in its folder"]
        );
        // With the file selected, and not only the folder.
        assert_eq!(stage.inputs(), [""; 0]);
        let told = says_done(&report);
        contains(told, "No app on this computer shows presentations.");
        contains(told, "It is in Documents as \u{201c}Water\u{201d}.");
        assert!(!told.contains("is open"), "{told}");
        assert!(report.must_be_read);
        assert!(!report.so_far.did.contains(&"Opening Water".to_owned()));
        nobody_was_asked(&stage);
    }
}

/// The system can keep openctrl out of the documents, and then it goes into another folder. Whoever hears "Documents" looks for it in
/// vain.
#[test]
fn they_hear_in_which_folder_it_is() {
    for (folder, words) in [
        (Some(Folder::Documents), "in Documents"),
        (Some(Folder::Downloads), "in Downloads"),
        (Some(Folder::Home), "in the home folder"),
        (None, "in the folder where it was before"),
    ] {
        let (mut stage, presents) = desk([says([makes("Water", 8)]), says([done("It is saved.")])]);
        presents.apps.borrow_mut().clear();
        presents.folder.set(folder);
        let report = stage.play(ORDERED);
        contains(
            &stage.told_ai(1),
            &format!("done. It is saved {words} as \"Water\", with 8 slides."),
        );
        contains(
            &stage.told_ai(1),
            &format!("It is saved {words} as \"Water\". Tell the person that"),
        );
        contains(
            says_done(&report),
            &format!("It is {words} as \u{201c}Water\u{201d}."),
        );

        let (mut stage, presents) = desk([says([order(portion("Maps", 1..=10, true))])]);
        presents.folder.set(folder);
        stage.after(0, Moment::Written, |world| world.signal.stop());
        let report = stage.play(SIXTY);
        assert_eq!(
            report.so_far.found_out.unwrap(),
            format!("\u{201c}Maps\u{201d} is {words}, with 10 slides.")
        );
    }
}

/// The person keeps openctrl out of it, or the system does not open it.
#[test]
fn what_cannot_be_opened_is_not_called_open() {
    for is_closed in [true, false] {
        let (mut stage, presents) = desk([
            says([makes("Water", 8)]),
            says([done("The presentation is open.")]),
        ]);
        match is_closed {
            true => {
                let hidden = vec!["example.slides".into()];
                stage.world.borrow_mut().rules = Some(Rules {
                    hidden,
                    ..Rules::default()
                });
            }
            false => {
                let why = Trouble::Failed("The app is damaged".into());
                *presents.not_opened.borrow_mut() = Some(why);
            }
        }
        let report = stage.play(ORDERED);
        let told = stage.told_ai(1);
        let why = match is_closed {
            true => "openctrl stays out of the app that shows presentations.",
            false => "The system says: \"The app is damaged\".",
        };
        contains(&told, why);
        contains(
            &told,
            "It is saved in Documents as \"Water\". Tell the person that",
        );
        assert_eq!(
            says_done(&report),
            "The presentation could not be opened in Slides. It is in Documents as \u{201c}Water\u{201d}."
        );
        assert_eq!(presents.calls().len(), if is_closed { 1 } else { 2 });
        assert_eq!(front(&stage), "Shopping");
        nobody_was_asked(&stage);
    }
}

#[test]
fn an_app_that_is_still_starting_is_not_opened_twice() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8)]),
        says([done("The presentation opens in a moment.")]),
        says([done("The presentation opens in a moment.")]),
    ]);
    presents.starts_slowly.set(true);
    stage.play(ORDERED);
    contains(
        &stage.told_ai(1),
        "which is still starting. Do not open it again, look at the screen.",
    );
    assert_eq!(presents.calls().len(), 2);
}

#[test]
fn the_app_that_they_named_is_taken_if_it_is_there() {
    let with_app = |app: &str| {
        order(Order::Make(Portion {
            name: "Water".into(),
            slides: titled(1..=2),
            app: Some(app.into()),
            ..Portion::default()
        }))
    };
    let (mut stage, presents) = desk([
        says([with_app("Decks"), done("It is open.")]),
        // It comes back where it was.
        says([
            order(change(None, vec![retitles(1, "Rain")])),
            done("Changed."),
        ]),
    ]);
    presents
        .apps
        .borrow_mut()
        .push(slides_app("Decks", "example.decks"));
    stage.play("make a presentation about water in Decks");
    stage.play("make the title on slide 1 shorter");
    assert_eq!(presents.calls()[1], "open Water in Decks");
    assert_eq!(presents.calls()[3], "open Water in Decks");

    let (mut stage, presents) = desk([
        says([with_app("Decks"), step(Step::Look)]),
        says([done("It is open in Slides.")]),
    ]);
    stage.play("make a presentation about water in Decks");
    assert_eq!(presents.calls()[1], "open Water in Slides");
    contains(
        &stage.told_ai(1),
        "\"Decks\" is not here or shows no presentations. Tell the person which app it is.",
    );
}

/// The AI is gone, or the money for today is: whoever waited for it gets what there is.
#[test]
fn a_task_that_ends_early_shows_what_was_written() {
    let first = || order(portion("Maps", 1..=10, true));
    let (mut stage, presents) = desk([says([first()])]);
    let report = stage.play(SIXTY);
    assert!(
        matches!(report.outcome, Outcome::AiFailed(AiTrouble::Other(_))),
        "{report:?}"
    );
    assert_eq!(
        presents.calls(),
        ["write 10 into Maps", "open Maps in Slides"]
    );

    let (mut stage, presents) = desk([
        Says {
            dollars: Some(2.0),
            ..says([first()])
        },
        says([
            order(portion("Maps", 11..=20, false)),
            done("They are open."),
        ]),
    ]);
    stage.budget = Budget {
        per_command: 1.0,
        ..Budget::default()
    };
    let report = stage.play(SIXTY);
    assert_eq!(report.outcome, Outcome::TooExpensive);
    assert_eq!(presents.calls().len(), 2);
    // The person lets it go on, and it is still the same presentation.
    stage.budget.per_command = 9.0;
    let rest = report.rest.unwrap();
    let report = stage.with(|worker| worker.go_on(rest));
    assert_eq!(says_done(&report), "They are open.");
    assert_eq!(presents.titles("Maps").len(), 20);
    assert_eq!(
        presents.calls()[2..],
        ["write 20 into Maps", "open Maps in Slides"]
    );
}

/// Nobody can see the screen any more, so nobody knows whether it opened. But the file is there.
#[test]
fn a_task_that_cannot_open_it_any_more_says_where_it_is() {
    let first = || order(portion("Maps", 1..=10, true));
    let (mut stage, _) = desk([says([first()])]);
    stage.at(Moment::Written, |world| {
        world.unreadable = Some(Trouble::Failed("The screen is gone".into()));
    });
    let report = stage.play(SIXTY);
    assert!(!matches!(report.outcome, Outcome::Done(_)), "{report:?}");
    let found_out = report.so_far.found_out.unwrap_or_default();
    contains(
        &found_out,
        "\u{201c}Maps\u{201d} is in Documents, with 10 slides.",
    );
}

/// The bar says what happens, and shows no window of its own.
#[test]
fn the_person_sees_the_steps() {
    let (mut stage, _) = desk([says([makes("Water", 8), done("It is open.")])]);
    stage.play(ORDERED);
    let scenes = stage.scenes();
    for step in ["Writing 8 slides", "Opening Water"] {
        assert!(scenes.iter().any(|it| it == step), "{scenes:?}");
    }
    let only_works = |it: &Scene| matches!(it, Scene::Working(_));
    assert!(stage.person.scenes.iter().all(only_works));
}
