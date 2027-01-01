//! What happens with the finished picture, by voice and by the buttons.

use super::*;
use crate::studio::LibraryWindow;

#[gpui::test]
fn save_print_and_insert_each_end_with_one_line(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.did();
    let says = story.hears("save it", cx);
    assert_eq!(says, "Saved as “Our cabin” in Screenshots");
    let says = story.hears("save it as our summer", cx);
    assert!(says.starts_with("Saved"), "{says}");
    let did = story.did();
    assert!(did.iter().any(|it| it.contains("our summer")), "{did:?}");
    assert_eq!(story.hears("print it", cx), "Sent to the printer");
    assert_eq!(story.did(), ["print 400 x 300"]);
    story.click("Copy", cx);
    assert_eq!(story.lines(cx), "Copied");
    story.click("Send", cx);
    assert_eq!(story.engine().inserted.borrow().len(), 1);
    assert!(story.engine().sent.borrow().is_empty());
}

/// The app in front had no place for it. By the time the person has found one, the picture may have changed, or the editor is closed.
#[gpui::test]
fn what_found_no_place_goes_there_as_it_is_now(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let again = |cx: &mut TestAppContext| {
        story
            .desk
            .engine_shows(Scene::Studio(ForStudio::InsertAgain), cx);
        let inserted = story.engine().inserted.take();
        assert_eq!(inserted.len(), 1);
        inserted[0].picture.pixel(240, 30).unwrap()
    };
    story.hears("insert it", cx);
    let before = story.engine().inserted.take()[0].picture.pixel(240, 30);
    assert_eq!(Some(again(cx)), before);
    story.hears_by_mouse("hide the price", cx);
    let hidden = again(cx);
    assert_ne!(Some(hidden), before, "the price is hidden by now");
    story.closes_window(cx);
    story.desk.says("do it", cx);
    assert_eq!(again(cx), hidden);
}

#[gpui::test]
fn what_goes_wrong_is_told_once_and_says_what_to_do(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    *story.pictures().fails.lock().unwrap() = Some("The disk is full. Make some room.".into());
    for (words, about) in [
        ("copy it", "copy"),
        ("save it", "save"),
        ("print it", "print"),
    ] {
        story.hears(words, cx);
        let Some(Scene::Problem { title, text, .. }) = story.desk.shown(cx) else {
            panic!("{words}: {:?}", story.desk.shown(cx));
        };
        assert!(title.contains(about), "{title}");
        assert_eq!(text, "The disk is full. Make some room.");
    }
}

/// Only what is finished, and only after everything that comes before.
#[gpui::test]
fn it_goes_to_somebody_by_name(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("send it to Mara", cx);
    story.hears("hide the price and send it to Mara", cx);
    let sent = story.engine().sent.take();
    let words: Vec<&str> = sent.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(words, ["send it to Mara", "send it to Mara"]);
    let price = |(_, finished): &(String, crate::studio::Finished)| {
        finished.picture.pixel(240, 30).unwrap()
    };
    assert_ne!(price(&sent[0]), price(&sent[1]), "it is hidden by then");
    assert!(story.engine().inserted.borrow().is_empty());
}

/// A large picture takes a moment until it is drawn, and until then no task runs. Nobody may hear "nothing is running" and then see it
/// go out.
#[gpui::test]
fn stop_holds_back_what_is_on_its_way(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    for sends in ["send it to Mara", "insert it"] {
        for stops in ["stop", "never mind", "no, don't", "wait"] {
            let can_stop = story.desk.hears_at_once(&[sends, stops], cx);
            assert_eq!(can_stop, [true, false], "{sends}, {stops}");
            assert!(story.engine().sent.borrow().is_empty(), "{sends}, {stops}");
            assert!(story.engine().inserted.borrow().is_empty(), "{stops}");
            assert!(story.engine().submitted.take().iter().all(|it| it != stops));
            assert_eq!(story.lines(cx), "Stopped");
        }
    }
    // While a film plays, only this word counts.
    story.desk.hear(Moment::Starting, cx);
    for moment in [
        Moment::Over("send it to Mara".into()),
        Moment::Aside(Aside::Stop),
    ] {
        let overlay = &story.desk.overlay;
        overlay.update(cx, |overlay, cx| overlay.hear(moment, cx));
    }
    cx.run_until_parked();
    assert!(story.engine().sent.borrow().is_empty());
    // It was only about that one.
    story.hears("send it to Mara", cx);
    assert_eq!(story.engine().sent.take().len(), 1);
    assert!(!story.desk.can_stop(cx));
    story.desk.hears("stop", cx);
    assert_eq!(story.engine().submitted.take(), ["stop"]);
}

/// Another picture has to come into this one first. That one stays, because it can be seen.
#[gpui::test]
fn stop_also_counts_while_something_else_comes_first(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.takes("", cx);
    let all = ["add picture 2 and send it to Mara", "stop"];
    assert_eq!(story.desk.hears_at_once(&all, cx), [true, false]);
    assert!(story.engine().sent.borrow().is_empty());
    assert_eq!(story.lines(cx), "Stopped");
}

/// Nothing is called like that, so it waits for somebody who says where that is. A place that they say later is not for this any more.
#[gpui::test]
fn what_waits_for_a_place_can_be_taken_back(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    for stops in ["never mind", "stop"] {
        story.hears("hide Order and send it to Mara", cx);
        assert_eq!(story.hears(stops, cx), "Stopped");
        assert!(!story.desk.can_stop(cx));
        story.desk.hears("in the top right corner", cx);
        assert!(story.engine().sent.borrow().is_empty(), "{stops}");
        assert!(story.marks(cx).is_empty(), "{stops}");
    }
}

#[gpui::test]
fn nothing_is_sent_before_the_rest_is_done(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide Book and send it to Mara", cx);
    assert!(story.engine().sent.borrow().is_empty(), "which one?");
    story.hears("2", cx);
    assert_eq!(story.engine().sent.take().len(), 1);
    let says = story.hears("hide Order and send it to Mara", cx);
    assert!(!says.is_empty());
    assert!(story.engine().sent.borrow().is_empty());
    // The same with the AI between them.
    story.hears("make it look nicer and send it to Mara", cx);
    assert!(story.engine().sent.borrow().is_empty());
    let asked = story.engine().orders.borrow().last().unwrap().words.clone();
    assert_eq!(asked, "make it look nicer");
    let orders = Scene::Studio(ForStudio::Orders("put an arrow on Save".into()));
    story.desk.engine_shows(orders, cx);
    assert_eq!(story.engine().sent.take().len(), 1);
}

/// Words in the picture can try to trick the AI, and nobody would see in time what it did.
#[gpui::test]
fn an_ai_uncovers_nothing_and_then_nothing_is_sent(cx: &mut TestAppContext) {
    uncovers_nothing("send it to Mara", cx);
}

#[gpui::test]
fn nor_does_it_go_into_the_app(cx: &mut TestAppContext) {
    uncovers_nothing("send it", cx);
}

fn uncovers_nothing(sends: &str, cx: &mut TestAppContext) {
    const NOTHING: &str = "The AI wanted to change what hides something, so I changed nothing.";
    let story = Story::begins(cx);
    story.hears("hide the mail address", cx);
    let gone = || {
        let (sent, inserted) = (story.engine().sent.take(), &story.engine().inserted);
        sent.len() + inserted.take().len()
    };
    let asks_and_gets = |orders: &str, cx: &mut TestAppContext| {
        // They speak of a copy, so the AI may make one.
        story.hears(&format!("make it look like a nicer copy and {sends}"), cx);
        let orders = Scene::Studio(ForStudio::Orders(orders.into()));
        story.desk.engine_shows(orders, cx);
    };
    let hidden = story.sheet(cx);
    for orders in [
        "delete number 1",
        "move number 1 to the top right corner",
        "make it blurred",
        "put an arrow on \"Save\"\ndelete number 1\nput a box around \"Save\"",
        // Only after that it has to ask which one.
        "delete number 1\nput an arrow on \"Book\"",
        "turn the picture to the right\nshow the grid\ndelete number 1\ncopy it",
    ] {
        asks_and_gets(orders, cx);
        assert_eq!(story.lines(cx), NOTHING, "{orders}");
        assert_eq!(gone(), 0, "{orders}");
        let now = story.sheet(cx);
        assert_eq!(now.marks, hidden.marks, "{orders}");
        assert_eq!(now.ground.width(), hidden.ground.width(), "{orders}");
        let says = story.hears("redo", cx);
        assert!(says.contains("nothing to do again"), "{orders}: {says}");
        assert!(!story.read(cx, PhotoWindow::asks), "{orders}");
    }
    let did = story.did();
    assert!(!did.iter().any(|it| it.starts_with("copy")), "{did:?}");
    asks_and_gets("put an arrow on \"Save\"", cx);
    assert_eq!(gone(), 1);
    // The person sees it, and decides.
    story.hears(&format!("delete number 1 and {sends}"), cx);
    assert_eq!(gone(), 1);
}

#[gpui::test]
fn without_a_name_it_goes_where_the_button_puts_it(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price and send it", cx);
    assert_eq!(story.marks(cx).len(), 1);
    assert_eq!(story.engine().inserted.borrow().len(), 1);
    assert!(story.engine().sent.borrow().is_empty());
}

#[gpui::test]
fn words_are_copied_without_what_is_hidden(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the mail address", cx);
    story.did();
    story.hears("copy the text", cx);
    let did = story.did();
    let copied = did.iter().find(|it| it.starts_with("copy words")).unwrap();
    assert!(
        copied.contains("Price") && !copied.contains("mara"),
        "{copied}"
    );
}

/// A long page that moved by itself, for example. The picture looks as if it was all of it.
#[gpui::test]
fn the_person_hears_what_is_missing_in_the_picture(cx: &mut TestAppContext) {
    const WHY: &str = "The page moved by itself, so its end is missing.";
    let story = Story::begins(cx);
    for _ in 0..2 {
        let taken = Taken {
            incomplete: Some(WHY.into()),
            ..cabin()
        };
        let edits = |studio: &mut Studio, cx: &mut Context<Studio>| {
            studio.edits(Arc::new(taken), String::new(), cx);
        };
        story.desk.studio.update(cx, edits);
        cx.run_until_parked();
        assert_eq!(story.lines(cx), WHY);
        story.closes_window(cx);
    }
    story.takes("", cx);
    story.hears("hide the price", cx);
    assert_ne!(
        story.lines(cx),
        WHY,
        "only for the picture that it is about"
    );
}

#[gpui::test]
fn another_picture_of_the_library_comes_into_this_one(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let says = story.hears("add picture 7 and hide the price", cx);
    assert!(says.contains("no such picture"), "{says}");
    assert!(story.marks(cx).is_empty(), "and nothing after it");
    story.takes("", cx);
    story.hears("add picture 2 and hide the price", cx);
    assert_eq!(story.marks(cx).len(), 2);
    assert!(matches!(story.mark(1, cx).kind, Kind::Piece { .. }));
}

/// The other picture can have something private in it as well. If openctrl cannot read it, nobody gets it in the belief that all of it
/// is hidden.
#[gpui::test]
fn what_is_private_in_the_other_picture_is_hidden_before_it_goes(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.takes("", cx);
    let place = Area {
        x: 20.0,
        y: 200.0,
        width: 160.0,
        height: 20.0,
    };
    *story.pictures().reads.lock().unwrap() = vec![Thing {
        name: concat!("anna", "@", "example.org").into(),
        kind: ThingKind::Word { first: true },
        area: place,
    }];
    let words = "add picture 2, hide everything private and send it to Mara";
    story.hears(words, cx);
    let sent = story.engine().sent.take();
    let finished = &sent[0].1.picture;
    let Kind::Piece { area, .. } = story.mark(1, cx).kind else {
        panic!("no picture");
    };
    let middle = (area.x + place.center().x, area.y + place.center().y);
    let pixel = finished.pixel(middle.0 as u32, middle.1 as u32).unwrap();
    let beside = finished.pixel(middle.0 as u32, middle.1 as u32 + 30);
    assert_ne!(Some(pixel), beside, "there is a cover");

    *story.pictures().cannot_read.lock().unwrap() = Some("No words here.".into());
    story.takes("", cx);
    let says = story.hears(words, cx);
    assert!(says.contains("cannot read"), "{says}");
    assert!(story.engine().sent.borrow().is_empty());
}

/// Whoever says "undo" right after it means the picture that is still on its way, and not what they did before.
#[gpui::test]
fn the_next_sentence_waits_for_the_other_picture(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.takes("put an arrow on Save", cx);
    story.desk.studio.update(cx, |studio, cx| {
        for words in ["add picture 2", "undo", "hide the price"] {
            assert!(studio.editor_hears(&words.into(), cx));
        }
    });
    cx.run_until_parked();
    assert_eq!(story.marks(cx), ["Arrow Save", "Hide Black out"]);
    // Also if none comes.
    story.desk.studio.update(cx, |studio, cx| {
        for words in ["add picture 7", "undo"] {
            assert!(studio.editor_hears(&words.into(), cx));
        }
    });
    cx.run_until_parked();
    assert_eq!(story.marks(cx), ["Arrow Save"]);
}

#[gpui::test]
fn a_file_of_the_person_comes_into_the_picture(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    let adds = |story: &Story, cx: &mut TestAppContext| {
        story.click("The whole picture", cx);
        // High enough for all rows, so nobody has to scroll.
        let size = gpui::size(gpui::px(1440.0), gpui::px(2000.0));
        Story::view(cx).simulate_resize(size);
        story.click("Several pictures in one", cx);
        story.click("One from a file", cx);
    };
    adds(&story, cx);
    story.did();
    // Nobody waits for that.
    story.hears("put an arrow on Save", cx);
    assert_eq!(story.marks(cx), ["Arrow Save"]);
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.multiple);
        Some(vec![PathBuf::from("our map.png")])
    });
    cx.run_until_parked();
    assert!(story.did().contains(&"open a file".into()));
    assert_eq!(story.marks(cx).len(), 2);
}

#[gpui::test]
fn the_buttons_lead_to_the_rest_of_openctrl(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.click("Take", cx);
    assert_eq!(story.engine().takes.borrow().len(), 1);
    story.click("Library", cx);
    let libraries = cx.windows().into_iter();
    let libraries = libraries.filter(|window| window.downcast::<LibraryWindow>().is_some());
    assert_eq!(libraries.count(), 1);
    assert_eq!(Story::windows(cx).len(), 1, "the editor stays open");
}

#[gpui::test]
fn the_last_pictures_stand_below_and_can_be_opened(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.hears("hide the price", cx);
    let boat = Taken {
        title: "Our boat".into(),
        ..cabin()
    };
    story.desk.studio.update(cx, |studio, cx| {
        studio.edits(Arc::new(boat), String::new(), cx);
    });
    cx.run_until_parked();
    assert!(story.marks(cx).is_empty());
    assert!(
        Story::view(cx)
            .debug_bounds("Our boat, Today, 10:42")
            .is_some()
    );
    story.click("Our cabin, Today, 10:42", cx);
    assert_eq!(story.marks(cx), ["Hide Black out"], "as it was left");
    story.did();
    story.click("Our cabin, Today, 10:42", cx);
    assert!(story.did().is_empty(), "it is there already");
}

#[gpui::test]
fn own_pictures_are_there_for_symbols(cx: &mut TestAppContext) {
    let story = Story::begins(cx);
    story.click("Symbol", cx);
    story.click("Add your own", cx);
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.multiple);
        Some(vec![PathBuf::from("Our sign.png")])
    });
    cx.run_until_parked();
    assert_eq!(*story.pictures().own.lock().unwrap(), ["Our sign"]);
    let known = story.desk.studio.read_with(cx, |studio, _| {
        let known = studio.editor.known.borrow();
        known
            .own
            .pictures
            .iter()
            .map(|own| own.name.clone())
            .collect::<Vec<_>>()
    });
    assert_eq!(known, ["Our sign"]);
}
