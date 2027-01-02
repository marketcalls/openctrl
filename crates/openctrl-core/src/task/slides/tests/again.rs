//! Nothing is made twice, and nothing that somebody else did is lost.

use super::*;

#[test]
fn the_same_portion_is_not_written_twice() {
    let first = || order(portion("Maps", 1..=10, true));
    let (mut stage, presents) = desk([
        breaks_off([first()]),
        says([
            first(),
            order(portion("Maps", 11..=12, false)),
            done("It is open."),
        ]),
    ]);
    let report = stage.play("make a presentation about maps");
    assert_eq!(says_done(&report), "It is open.");
    assert_eq!(
        presents.calls(),
        [
            "write 10 into Maps",
            "write 12 into Maps",
            "open Maps in Slides"
        ]
    );
}

#[test]
fn a_change_is_made_once_if_the_reply_broke_off_after_it() {
    let change = || order(change(None, vec![adds(2, "What it costs")]));
    let (mut stage, presents) = desk([
        says([makes("Water", 2), done("It is open.")]),
        breaks_off([change()]),
        says([change(), done("It is there.")]),
    ]);
    stage.play(ORDERED);
    stage.play("add a slide about costs");
    assert_eq!(
        presents.titles("Water"),
        ["Fact 1", "Fact 2", "What it costs"]
    );
}

/// But whoever wants the same once more gets it.
#[test]
fn the_same_change_can_be_meant_twice() {
    let removes = || order(change(None, vec![Change::Remove { slide: 1 }]));
    let (mut stage, presents) = desk([
        says([makes("Water", 4), done("It is open.")]),
        says([removes()]),
        says([removes(), done("They are gone.")]),
    ]);
    stage.play(ORDERED);
    stage.play("delete the first slide, and then the first slide once more");
    assert_eq!(presents.titles("Water"), ["Fact 3", "Fact 4"]);
}

#[test]
fn a_second_one_with_the_same_name_in_one_task_is_a_change() {
    let (mut stage, presents) = desk([
        says([makes("Water", 3), makes("Water", 4)]),
        says([done("It is open.")]),
    ]);
    stage.play(ORDERED);
    contains(
        &stage.told_ai(1),
        "Change it with change_slides. For another one, take another name.",
    );
    assert_eq!(presents.calls().len(), 2);
}

/// Another task cannot know what was still to come.
#[test]
fn an_unfinished_one_is_not_begun_anew() {
    let (mut stage, presents) = desk([
        says([
            order(portion("Maps", 1..=10, true)),
            done("The first ten are there."),
        ]),
        // It insists, for whatever reason.
        says([done("The first ten are there.")]),
        says([order(portion("Maps", 11..=20, false))]),
        says([
            order(change(None, vec![adds(10, "Fact 11")])),
            done("It goes on."),
        ]),
    ]);
    stage.play("make a presentation with twenty slides about maps");
    assert_eq!(
        presents.calls(),
        ["write 10 into Maps", "open Maps in Slides"]
    );
    stage.play("go on with the presentation about maps");
    let told = stage.told_ai(3);
    contains(
        &told,
        "There is an unfinished one with this name, with 10 slides.",
    );
    contains(&told, "add_after 10");
    assert_eq!(presents.titles("Maps").len(), 11);
}

#[test]
fn what_somebody_changed_by_hand_stays_and_the_new_one_comes_beside_it() {
    for closes in [Closes::AtOnce, Closes::AfterAQuestion, Closes::Never] {
        let (mut stage, presents) = desk([
            says([makes("Water", 2), done("It is open.")]),
            says([
                order(change(None, vec![retitles(1, "Rain")])),
                step(Step::Look),
            ]),
            says([done("Your own version is still there.")]),
        ]);
        stage.play(ORDERED);
        stage.world.borrow_mut().closes = Some(closes);
        if closes == Closes::AtOnce {
            presents.is_changed("Water");
        }
        stage.play("make the title on slide 1 of the presentation shorter");
        assert_eq!(presents.titles("Water"), ["Fact 1", "Fact 2"], "{closes:?}");
        assert_eq!(presents.titles("Water (2)"), ["Rain", "Fact 2"]);
        let told = stage.told_ai(2);
        contains(&told, "It is saved in Documents as \"Water (2)\"");
        contains(
            &told,
            "Somebody has worked on the old file, so it stays as it is",
        );
        assert_eq!(front(&stage), "Water (2) - Slides");
        nobody_was_asked(&stage);
    }
}

#[test]
fn whoever_wants_the_old_one_kept_gets_a_second_file() {
    for words in [
        "make the title on slide 1 of the presentation shorter and don't save over the old one",
        "make the title on slide 1 shorter without saving it over the old one",
        "make the title on slide 1 shorter, but don't overwrite the old presentation",
        "keep the old presentation and make the title on slide 1 shorter",
        "make the title on slide 1 shorter and save it under a new name",
        "make the title on slide 1 shorter and save it as a new file",
        "make a copy of the presentation and make the title on slide 1 shorter in the copy",
        "make a second version of the presentation with a shorter title on slide 1",
        "make the title on slide 1 shorter but leave the original as it is",
        "make the title on slide 1 shorter, don't change the original",
        "make the title on slide 1 shorter and don't touch the old file",
        "स्लाइड 1 का शीर्षक छोटा करो, पुरानी फाइल वैसी ही रहने दो",
        "स्लाइड 1 का शीर्षक छोटा करो पर पुरानी वाली मत बदलो",
        "ஸ்லைடு 1 தலைப்பை சின்னதாக்கு, பழைய ஃபைல் அப்படியே இருக்கட்டும்",
    ] {
        let (mut stage, presents) = desk([
            says([makes("Water", 2), done("It is open.")]),
            says([
                order(change(None, vec![retitles(1, "Rain")])),
                order(change(None, vec![retitles(2, "Wells")])),
                step(Step::Look),
            ]),
            says([done("The old one is still there.")]),
        ]);
        stage.play(ORDERED);
        stage.play(words);
        assert_eq!(presents.titles("Water"), ["Fact 1", "Fact 2"], "{words}");
        // What this task has written itself is not the old one.
        assert_eq!(presents.titles("Water (2)"), ["Rain", "Wells"], "{words}");
        contains(
            &stage.told_ai(2),
            "The old one stays as it is, because the person wants that",
        );
        nobody_was_asked(&stage);
    }
}

/// No list of words is complete, so the AI can say it as well, and give the new one a name.
#[test]
fn the_ai_can_leave_the_old_one_as_it_is() {
    let shorter = |slide| {
        order(Order::Change(Changes {
            all: vec![retitles(slide, "Rain")],
            save_as: Some("Water for children".into()),
            ..Changes::default()
        }))
    };
    let (mut stage, presents) = desk([
        says([makes("Water", 2), done("It is open.")]),
        says([shorter(1), shorter(2), step(Step::Look)]),
        says([done("The old one is still there.")]),
    ]);
    stage.play(ORDERED);
    stage.play("make one for children out of the presentation as well");
    assert_eq!(presents.titles("Water"), ["Fact 1", "Fact 2"]);
    // The second change is for the new one, and does not begin a third.
    assert_eq!(presents.titles("Water for children"), ["Rain", "Rain"]);
    contains(
        &stage.told_ai(2),
        "It is saved in Documents as \"Water for children\", with 2 slides. The old one stays as it is",
    );
    assert_eq!(front(&stage), "Water for children - Slides");
}

/// And everybody else gets one file, and not one more for each change.
#[test]
fn a_change_goes_into_the_same_file() {
    for words in [
        "make the title on slide 1 shorter",
        "make the old title on slide 1 shorter",
        "make a new title for slide 1",
        "make slide 1 like the original",
        "पुरानी प्रेजेंटेशन की स्लाइड 1 का शीर्षक छोटा करो",
    ] {
        let (mut stage, presents) = desk([
            says([makes("Water", 2), done("It is open.")]),
            says([
                order(change(None, vec![retitles(1, "Rain")])),
                done("It is shorter."),
            ]),
        ]);
        stage.play(ORDERED);
        stage.play(words);
        assert_eq!(presents.titles("Water"), ["Rain", "Fact 2"], "{words}");
    }
}

#[test]
fn a_change_that_changes_nothing_writes_nothing() {
    let (mut stage, presents) = desk([
        says([makes("Water", 2), done("It is open.")]),
        says([
            order(change(None, vec![retitles(1, "Fact 1")])),
            done("It says that already."),
        ]),
    ]);
    stage.play(ORDERED);
    let report = stage.play("change the title on slide 1 to Fact 1");
    assert_eq!(says_done(&report), "It says that already.");
    assert_eq!(presents.calls().len(), 2);
}

#[test]
fn a_change_that_cannot_be_made_says_why() {
    let (mut stage, presents) = desk([
        says([makes("Water", 8), done("It is open.")]),
        says([order(change(None, vec![retitles(12, "Rain")]))]),
        says([order(change(Some("Tea"), vec![retitles(1, "Rain")]))]),
        says([done("There are only eight.")]),
    ]);
    stage.play(ORDERED);
    stage.play("make the title on slide 12 shorter");
    contains(
        &stage.told_ai(2),
        "not done. Slide 12 does not exist, there are 8.",
    );
    contains(&stage.told_ai(3), "the newest first: \"Water\".");
    assert_eq!(presents.calls().len(), 2);

    let (mut stage, _) = desk([
        says([order(change(None, vec![retitles(1, "Rain")]))]),
        says([done("There is none.")]),
    ]);
    stage.play("make the title on slide 1 shorter");
    contains(
        &stage.told_ai(1),
        "openctrl has made no presentation that is still there.",
    );
}
