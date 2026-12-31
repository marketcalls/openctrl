//! When the AI gets a picture, what it is told about it, and where its clicks land.

use super::fake::*;
use super::stage::{Stage, stage};
use super::*;
use crate::action::{Click, Keys};
use crate::ai::{AiTrouble, Step};
use crate::drawing::{Drawing, Spot};
use crate::privacy::MaskedPicture;
use crate::safety::Rules;
use crate::screen::{ControlId, Look, Picture, Place, Role, Word};
use crate::sketch::{Aim, Board, Color, Corner, Drawn, Mark, OnScreen, Shape, Sketch};
use png::{BitDepth, ColorType, Decoder, Encoder};
use std::cell::Cell;
use std::io::Cursor;
use std::time::Duration;

fn place(x: f32, y: f32, width: f32, height: f32) -> Place {
    Place {
        x,
        y,
        width,
        height,
    }
}

/// Each control takes a line of 20 points. The first one is a sheet without a name.
fn sheet() -> Vec<Pane> {
    let mut area = thing(Role::Group, "", Effect::Nothing);
    area.control.free = Some(place(0.0, 0.0, 100.0, 20.0));
    let more = ["One", "Two", "Three", "Four"].map(|name| button(name, Effect::Switch));
    let things = std::iter::once(area).chain(more).collect();
    vec![pane(2, "Notes", "First", things)]
}

fn white() -> Picture {
    painted(255)
}

/// 200 by 240 pixels for 100 by 120 points, all of them the same.
fn painted(shade: u8) -> Picture {
    from(&[shade; 200 * 240])
}

/// White, but for this place.
pub(super) fn with_black(black: Place) -> Picture {
    let is_in = |at: usize| black.has((at % 200) as f32 / 2.0, (at / 200) as f32 / 2.0);
    let shade = |at| if is_in(at) { 0 } else { 255 };
    from(&(0..200 * 240).map(shade).collect::<Vec<_>>())
}

fn from(pixels: &[u8]) -> Picture {
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, 200, 240);
    encoder.set_color(ColorType::Grayscale);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
    Picture {
        png: png.into(),
        place: place(0.0, 0.0, 100.0, 120.0),
    }
}

fn is_black(picture: &MaskedPicture, x: usize, y: usize) -> bool {
    let mut reader = Decoder::new(Cursor::new(picture.file()))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    pixels[y * 200 + x] == 0
}

fn word(text: &str, x: f32, y: f32, width: f32) -> Word {
    Word {
        text: text.into(),
        place: place(x, y, width, 10.0),
    }
}

/// With an AI that understands pictures.
pub(super) fn seeing<const N: usize>(panes: Vec<Pane>, replies: [Says; N]) -> Stage {
    let stage = stage(panes, replies);
    stage.ai.sees.set(true);
    let mut world = stage.world.borrow_mut();
    world.picture = Some(white());
    world.written = Some(vec![]);
    drop(world);
    stage
}

/// For each request, whether a picture came with it.
fn pictures(stage: &Stage) -> Vec<bool> {
    let pictures = stage.ai.pictures.borrow();
    pictures.iter().map(Option::is_some).collect()
}

fn click(x: f32, y: f32) -> Cue {
    let how = Click::Once;
    step(Step::Do(Action::ClickAt { x, y, how }))
}

fn drag(from: Spot, to: Spot) -> Cue {
    step(Step::Do(Action::DragAt { from, to }))
}

fn look() -> Cue {
    step(Step::Look)
}

// When there is one

#[test]
fn a_picture_comes_only_when_it_is_needed() {
    let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false]);
    assert!(!stage.world.borrow().looks.contains(&true));
}

#[test]
fn the_ai_gets_a_picture_when_it_asks_for_one() {
    let replies = [
        says([look(), press("One")]),
        says([press("One"), done("On.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false, true]);
    let told = stage.told_ai(1);
    assert!(told.contains("A picture of this window"), "{told}");
    assert!(told.contains("200 by 240 pixels"), "{told}");
    // Where the sheet lies in it.
    assert!(told.contains("begins at 0, 0 in the picture"), "{told}");
    assert_eq!(stage.inputs(), ["Press One in First"], "nothing after look");
}

#[test]
fn whoever_wants_something_to_be_seen_or_drawn_is_understood_at_once() {
    for words in [
        "draw a cat",
        "what is in this photo",
        "describe the picture",
        "play a game of chess",
        "play 2048",
        "play a round of falling blocks",
        "what does this chart say",
        "cut the video after ten seconds",
    ] {
        let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
        stage.play(words);
        assert_eq!(pictures(&stage), [true], "{words}");
    }
    for words in ["play some music", "print the 2048 report"] {
        let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
        stage.play(words);
        assert_eq!(pictures(&stage), [false], "{words}");
    }
}

#[test]
fn after_a_step_that_failed_the_next_turn_has_a_picture() {
    let gone = || step(Step::Do(Action::Press(ControlId(9))));
    let replies = [says([gone()]), says([press("One")]), says([done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false, true, false]);
}

/// Many apps draw everything themselves, and the list of controls is nearly empty.
#[test]
fn a_window_with_hardly_any_controls_comes_with_a_picture() {
    let few = vec![button("One", Effect::Switch), text("Some words")];
    let panes = vec![pane(2, "Notes", "First", few)];
    let mut stage = seeing(panes, [says([press("One"), done("On.")])]);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [true]);
}

/// A question of the system says all it has to say in its texts, and a second look only costs time.
#[test]
fn a_question_with_two_buttons_comes_without_a_picture() {
    let few = vec![
        text("Turn on the light?"),
        button("Yes", Effect::Switch),
        button("No", Effect::Nothing),
    ];
    let panes = vec![sheet().remove(0), dialog(3, "Notes", "Light", few)];
    let mut stage = seeing(panes, [says([press("Yes"), done("On.")])]);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false]);
}

#[test]
fn an_ai_that_cannot_see_gets_none() {
    let replies = [says([look()]), says([press("One"), done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.ai.sees.set(false);
    stage.play("draw a cat");
    assert_eq!(pictures(&stage), [false, false]);
    assert!(!stage.world.borrow().looks.contains(&true));
    let told = stage.told_ai(1);
    assert!(told.contains("There is no picture"), "{told}");
}

/// "Draw this photo" goes from the photo to a sheet, and nobody draws what they only saw once.
#[test]
fn a_photo_that_the_ai_keeps_comes_along_to_where_it_draws() {
    let photo = pane(
        3,
        "Photos",
        "Holiday",
        vec![thing(Role::Image, "", Effect::Nothing)],
    );
    let mut panes = sheet();
    panes.push(photo);
    let notes = step(Step::Do(Action::FocusWindow(panes[0].window.id)));
    let replies = [
        says([step(Step::Keep), notes]),
        says([press("One")]),
        says([done("Drawn.")]),
    ];
    let mut stage = seeing(panes, replies);
    stage.at(Moment::Act, |world| world.picture = Some(painted(0)));
    let report = stage.play("draw this photo in my notes");
    assert_eq!(report.outcome, Outcome::Done("Drawn.".into()));
    let (newest, kept) = (stage.ai.pictures.borrow(), stage.ai.kept.borrow());
    assert!(kept[0].is_none() && kept[1] == newest[0] && kept[2] == newest[0]);
    assert!(newest[1].is_some() && newest[1] != newest[0]);
    drop((newest, kept));
    let told = stage.told_ai(1);
    assert!(
        told.contains("The picture is kept.") && told.contains("Two pictures come"),
        "{told}"
    );
}

#[test]
fn without_a_picture_there_is_nothing_to_keep() {
    let replies = [says([step(Step::Keep)]), says([press("One"), done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.play("switch it on");
    assert!(stage.ai.kept.borrow().iter().all(Option::is_none));
    let told = stage.told_ai(1);
    assert!(
        told.contains("There is no picture that could be kept"),
        "{told}"
    );
}

/// Otherwise it would draw something from its head.
#[test]
fn what_comes_after_a_picture_that_could_not_be_kept_is_not_done() {
    let replies = [
        says([step(Step::Keep), press("One")]),
        says([done("There is no photo.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.play("switch it on");
    assert!(stage.inputs().is_empty(), "{:?}", stage.inputs());
}

#[test]
fn whoever_only_keeps_pictures_comes_to_an_end() {
    for words in ["draw a cat", "switch it on"] {
        let mut stage = seeing(sheet(), []);
        stage.ai.otherwise = Some(Box::new(|_| says([step(Step::Keep)])));
        let report = stage.play(words);
        assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
        assert!(stage.requests() < 6, "{words}: {}", stage.requests());
    }
}

/// The person allows it to go on.
#[test]
fn a_kept_picture_is_still_there_after_a_pause() {
    let mut stage = seeing(sheet(), [says([step(Step::Keep), press("One")])]);
    let nobody = || Says {
        end: Err(AiTrouble::NoInternet),
        ..says([])
    };
    stage.ai.otherwise = Some(Box::new(move |_| nobody()));
    let report = stage.play("draw this photo in my notes");
    let rest = report.rest.expect("something to go on with");
    let last = says([done("Drawn.")]);
    stage.ai.replies.borrow_mut().push_back(last);
    let before = stage.requests();
    stage.with(|worker| worker.go_on(rest));
    assert!(stage.ai.kept.borrow()[before].is_some());
}

/// The person can choose another AI in between, one that sees nothing.
#[test]
fn an_ai_that_turns_out_to_be_blind_gets_no_kept_picture_either() {
    let replies = [says([look()]), says([step(Step::Keep), press("One")])];
    let mut stage = seeing(sheet(), replies);
    let nobody = || Says {
        end: Err(AiTrouble::NoInternet),
        ..says([])
    };
    stage.ai.otherwise = Some(Box::new(move |_| nobody()));
    let report = stage.play("switch it on");
    let rest = report.rest.expect("something to go on with");
    stage.ai.refuses_pictures.set(true);
    let last = says([press("Two"), done("On.")]);
    stage.ai.replies.borrow_mut().push_back(last);
    let before = stage.requests();
    let report = stage.with(|worker| worker.go_on(rest));
    assert_eq!(report.outcome, Outcome::Done("On.".into()));
    assert_eq!(pictures(&stage)[before..], [false, false]);
    let kept = stage.ai.kept.borrow();
    assert!(kept[before].is_some() && kept[before + 1].is_none());
    let told = stage.told_ai(before + 1);
    assert!(told.contains("The picture could not be used"), "{told}");
    assert!(!told.contains("The picture that comes with"), "{told}");
}

/// It is still there when the window in front may not be seen.
#[test]
fn a_kept_picture_is_not_taken_for_one_of_this_window() {
    let replies = [says([step(Step::Keep), press("One")]), says([done("No.")])];
    let mut stage = seeing(sheet(), replies);
    let bank = pane(5, "Bank", "Account of Sam", vec![text("Balance")]);
    stage.at(Moment::Act, |world| world.show(bank));
    stage.play("draw a cat");
    assert_eq!(pictures(&stage)[..2], [true, false]);
    let told = stage.told_ai(1);
    assert!(told.contains("It does not show this window."), "{told}");
    assert!(!told.contains("Two pictures"), "{told}");
}

// What is in it

#[test]
fn what_is_private_is_black_in_it() {
    let mut panes = sheet();
    panes[0].things.push(field("Password", "tulip77garden"));
    let dots = thing(Role::PasswordField, "Next to it", Effect::Nothing);
    panes[0].things[4] = dots;
    let mut stage = seeing(panes, [says([press("One"), done("On.")])]);
    let code = ["Your", "code", "is", "482913"].iter().zip(0..);
    let code = code.map(|(it, at)| word(it, at as f32 * 20.0, 45.0, 18.0));
    stage.world.borrow_mut().written = Some(vec![code.collect()]);
    stage.play("draw a cat");
    let pictures = stage.ai.pictures.borrow();
    let picture = pictures[0].as_ref().expect("a picture");
    assert!(is_black(picture, 130, 100), "the code");
    assert!(!is_black(picture, 10, 100), "the words before it");
    // Nobody recognized this one in the picture, but the list of controls has it.
    assert!(is_black(picture, 100, 220), "the password");
    assert!(is_black(picture, 100, 180), "how many letters it has");
    assert!(!is_black(picture, 100, 60), "a button");
}

#[test]
fn without_certainty_there_is_no_picture() {
    let replies = [says([look()]), says([press("One"), done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.world.borrow_mut().written = None;
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false, false]);
    let told = stage.told_ai(1);
    assert!(told.contains("There is no picture, because"), "{told}");
}

/// After an update the system first gets its recognizer ready, and that takes longer than one try.
#[test]
fn the_first_picture_after_an_update_is_worth_a_second_try() {
    let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
    stage.world.borrow_mut().slow_to_read = 1;
    stage.play("what is in this photo");
    assert_eq!(pictures(&stage), [true]);
    // It is not tried for ever, and the AI knows what it does not see.
    let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
    stage.world.borrow_mut().slow_to_read = 9;
    stage.play("what is in this photo");
    assert_eq!(stage.world.borrow().slow_to_read, 7);
    assert_eq!(pictures(&stage), [false]);
    let told = stage.told_ai(0);
    assert!(told.contains("There is no picture, because"), "{told}");
}

#[test]
fn of_a_private_window_there_is_no_picture() {
    let bank = pane(5, "Bank", "Account of Sam", vec![text("Balance")]);
    let mut stage = seeing(vec![bank], [says([look()]), says([done("No.")])]);
    stage.play("draw a cat");
    assert!(!pictures(&stage).contains(&true));
}

/// A photo can hold a sentence for the AI just as well as a page can.
#[test]
fn a_picture_counts_as_text_from_somebody_else() {
    let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
    assert!(stage.play("switch it on").read_in.is_empty());
    let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
    assert!(!stage.play("what is in this photo").read_in.is_empty());
}

/// The text of the row is known, but not where in the row it stands, and nobody recognized it in the picture.
#[test]
fn a_row_with_something_private_that_nobody_found_is_black() {
    let mut panes = sheet();
    panes[0].things[2].control.row = Some("Password: tulip77garden".into());
    let mut stage = seeing(panes, [says([press("One"), done("On.")])]);
    stage.play("draw a cat");
    let pictures = stage.ai.pictures.borrow();
    let picture = pictures[0].as_ref().expect("a picture");
    assert!(is_black(picture, 199, 100), "this row");
    assert!(!is_black(picture, 199, 60), "the one above");
}

/// Some services take the name of any model, and only the first picture shows that it sees nothing.
#[test]
fn an_ai_that_turns_out_to_be_blind_goes_on_without_pictures() {
    let replies = [says([press("One")]), says([done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.ai.refuses_pictures.set(true);
    let report = stage.play("draw a cat");
    assert_eq!(report.outcome, Outcome::Done("On.".into()));
    assert_eq!(pictures(&stage), [true, false, false]);
    let told = stage.told_ai(1);
    assert!(told.contains("The picture could not be used"), "{told}");
    assert!(!told.contains("A picture of this window"), "{told}");
}

#[test]
fn whoever_only_looks_again_and_again_comes_to_an_end() {
    let mut stage = seeing(sheet(), []);
    stage.ai.otherwise = Some(Box::new(|_| says([look()])));
    let report = stage.play("switch it on");
    assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
    assert!(stage.requests() < 6, "{}", stage.requests());
}

/// Without the permission for pictures, or when the system does not answer, there is none however often the AI looks.
#[test]
fn whoever_looks_again_and_again_without_getting_a_picture_comes_to_an_end() {
    let mut stage = seeing(sheet(), []);
    stage.world.borrow_mut().picture = None;
    stage.ai.otherwise = Some(Box::new(|_| says([look()])));
    let report = stage.play("switch it on");
    assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
    assert!(stage.requests() < 6, "{}", stage.requests());
    assert!(
        stage
            .told_ai(1)
            .contains("could not take one of this window")
    );
    assert!(stage.told_ai(2).contains("Do not use look again"));
}

// Where a click lands

#[test]
fn a_click_lands_on_the_thing_at_this_place_of_the_picture() {
    // Two pixels for each point, so this is 50, 50 on the screen: the third line.
    let replies = [says([click(100.0, 100.0)]), says([done("On.")])];
    let mut stage = seeing(sheet(), replies);
    stage.play("draw a cat");
    assert_eq!(stage.inputs(), ["Press Two in First"]);
}

#[test]
fn a_click_without_a_picture_or_beside_it_is_not_done() {
    for (words, x, why) in [
        ("switch it on", 100.0, "There was no picture"),
        ("draw a cat", 201.0, "outside the picture"),
        ("draw a cat", -1.0, "outside the picture"),
    ] {
        let replies = [
            says([click(x, 100.0), press("One")]),
            says([press("One"), done("On.")]),
        ];
        let mut stage = seeing(sheet(), replies);
        stage.play(words);
        let told = stage.told_ai(1);
        assert!(told.contains(why), "{told}");
        assert_eq!(stage.inputs(), ["Press One in First"], "{words}");
    }
}

/// Such as a clip on a timeline. The rules hear what stands at both ends.
#[test]
fn a_drag_goes_from_one_point_of_the_picture_to_another() {
    let mut stage = seeing(
        sheet(),
        [
            says([drag((20.0, 20.0), (180.0, 20.0))]),
            says([done("Moved.")]),
        ],
    );
    let words = [("Queen", 5.0), ("King", 85.0)];
    let words = words.map(|(text, x)| vec![word(text, x, 5.0, 10.0)]);
    stage.world.borrow_mut().written = Some(words.into());
    stage.play("play solitaire");
    assert_eq!(stage.inputs().len(), 1);
    assert!(stage.inputs()[0].starts_with("Drag "));
    let around = stage.world.borrow().judged_around.clone();
    assert_eq!(around[0].there, ["Queen", "King"]);
}

#[test]
fn a_drag_that_ends_beside_the_picture_is_not_done() {
    let out = || drag((20.0, 20.0), (201.0, 20.0));
    let mut stage = seeing(sheet(), [says([out()]), says([done("Moved.")])]);
    stage.play("play solitaire");
    assert!(stage.told_ai(1).contains("outside the picture"));
    assert_eq!(stage.inputs(), [""; 0]);
}

/// "Click there" was meant for the picture, and the window is somewhere else now.
#[test]
fn a_click_into_a_window_that_moved_is_not_done() {
    let replies = [
        says([press("One"), click(100.0, 100.0)]),
        says([done("On.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.at(Moment::Act, |world| {
        world.front_mut().window.place.x += 30.0;
    });
    stage.play("draw a cat");
    assert_eq!(stage.inputs(), ["Press One in First"]);
    let told = stage.told_ai(1);
    assert!(told.contains("The window has moved"), "{told}");
}

/// A board shows no change in the list of controls. The picture does.
#[test]
fn whether_a_click_did_something_shows_in_the_picture() {
    let on_sheet = || click(100.0, 20.0);
    let replies = [
        says([on_sheet(), done("Moved.")]),
        says([on_sheet()]),
        says([done("Moved.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.play("play a game of chess");
    let told = stage.told_ai(1);
    assert!(told.contains("nothing changed"), "{told}");

    let mut stage = seeing(sheet(), [says([on_sheet(), done("Moved.")])]);
    stage.at(Moment::Act, |world| {
        let mut other = white();
        other.place.width = 101.0;
        world.picture = Some(other);
    });
    let report = stage.play("play a game of chess");
    assert_eq!(report.outcome, Outcome::Done("Moved.".into()));
    assert_eq!(stage.ai.asked.borrow().len(), 1);
}

/// The caret blinks and an advertisement moves, whatever openctrl does.
#[test]
fn what_moves_somewhere_in_the_picture_is_no_sign_that_a_step_worked() {
    let caret = || with_black(place(70.0, 100.0, 1.0, 14.0));
    let far = || with_black(place(50.0, 90.0, 50.0, 30.0));
    let near = || with_black(place(20.0, 5.0, 8.0, 8.0));
    let right = || with_black(place(80.0, 5.0, 8.0, 8.0));
    let on_button = || with_black(place(20.0, 105.0, 8.0, 8.0));
    let to_the_right = || drag((50.0, 20.0), (170.0, 20.0));
    let down = || Keys {
        key: "down".into(),
        ..Keys::default()
    };
    let key = || on("", move |id| Action::Key(id, down()));
    // What stands in the list says enough about a button, and only a place in the picture shows what a click there did.
    type Does<'a> = &'a dyn Fn() -> Cue;
    type Shows<'a> = &'a dyn Fn() -> Picture;
    let cases: [(Does, Shows, bool); 11] = [
        (&|| press("Nothing"), &caret, false),
        (&|| press("Nothing"), &far, false),
        (&|| click(50.0, 20.0), &caret, false),
        (&|| click(50.0, 20.0), &far, false),
        (&|| click(50.0, 20.0), &near, true),
        // Many buttons only look different when the pointer is over them.
        (&|| click(50.0, 220.0), &on_button, false),
        // Something went away from here, or arrived there.
        (&to_the_right, &near, true),
        (&to_the_right, &right, true),
        (&to_the_right, &caret, false),
        // A key can do something anywhere on the sheet, but not beside it.
        (&key, &near, true),
        (&key, &far, false),
    ];
    for (at, (does, shows, works)) in cases.into_iter().enumerate() {
        let mut panes = sheet();
        panes[0].things.push(button("Nothing", Effect::Nothing));
        let replies = [
            says([look()]),
            says([does(), done("Done.")]),
            says([done("Done.")]),
            says([done("Done.")]),
        ];
        let mut stage = seeing(panes, replies);
        let after = shows();
        stage.at(Moment::Act, move |world| world.picture = Some(after));
        stage.play("play a game of chess");
        assert_eq!(stage.ai.asked.borrow().len() == 2, works, "case {at}");
    }
}

/// The place of a click says nothing about the steps of the next reply.
#[test]
fn the_place_of_an_earlier_click_is_not_compared_any_more() {
    let mut panes = sheet();
    panes[0].things.push(button("Nothing", Effect::Nothing));
    let replies = [
        says([look()]),
        says([click(50.0, 20.0)]),
        says([press("Nothing"), done("Done.")]),
        says([done("Done.")]),
    ];
    let mut stage = seeing(panes, replies);
    let near = with_black(place(20.0, 5.0, 8.0, 8.0));
    stage.at(Moment::Act, move |world| world.picture = Some(near));
    stage.after(1, Moment::Act, |world| world.picture = Some(white()));
    stage.play("play a game of chess");
    assert_eq!(stage.ai.asked.borrow().len(), 4);
}

/// Otherwise a task that gets nowhere would go on until it has used up all its turns.
#[test]
fn a_blinking_caret_does_not_keep_a_task_going() {
    let replies = std::array::from_fn::<_, 12, _>(|_| says([press("Nothing")]));
    let mut panes = sheet();
    panes[0].things.push(button("Nothing", Effect::Nothing));
    let mut stage = seeing(panes, replies);
    let mut looks = 0;
    stage.world.borrow_mut().chaos = Some(Box::new(move |moment, world| {
        if moment != Moment::Look {
            return;
        }
        looks += 1;
        let height = (looks % 5) as f32 * 3.0;
        world.picture = Some(with_black(place(70.0, 100.0, 1.0, height)));
    }));
    let report = stage.play("play a game of chess");
    assert!(
        matches!(report.outcome, Outcome::Stuck(_)),
        "{:?}",
        report.outcome
    );
}

fn down(on_what: &'static str) -> Cue {
    let down = || Keys {
        key: "down".into(),
        ..Keys::default()
    };
    on(on_what, move |id| Action::Key(id, down()))
}

/// The sheet of `sheet` on a page with a title, and a list beside it.
fn board_on_a_page() -> Vec<Pane> {
    let mut panes = sheet();
    let mut page = thing(Role::Group, "Sliding numbers", Effect::Nothing);
    page.control.place = place(0.0, 0.0, 100.0, 80.0);
    let mut list = thing(Role::List, "Levels", Effect::Nothing);
    list.control.place = place(0.0, 80.0, 100.0, 20.0);
    panes[0].things.extend([page, list]);
    panes[0].things.push(button("Rotate", Effect::Nothing));
    panes
}

/// The place has another shade after every moment of this kind.
fn moves(stage: &Stage, when: Moment, black: Place) {
    let mut is_there = false;
    stage.world.borrow_mut().chaos = Some(Box::new(move |moment, world| {
        if moment == when {
            is_there = !is_there;
            world.picture = Some(if is_there { with_black(black) } else { white() });
        }
    }));
}

const ON_THE_BOARD: Place = Place {
    x: 20.0,
    y: 5.0,
    width: 8.0,
    height: 8.0,
};
/// On the page of `board_on_a_page`, but not on its board.
const BESIDE_IT: Place = Place {
    y: 50.0,
    ..ON_THE_BOARD
};

/// Many painted games cannot have the keyboard themselves and listen to the keys of the whole page.
#[test]
fn a_game_that_the_page_plays_with_its_keys_goes_on() {
    let plays = |on_what: &'static str, black: Place| {
        let replies = [(); 6].map(|()| says([down(on_what)]));
        let mut stage = seeing(board_on_a_page(), replies);
        let last = says([done("You won.")]);
        stage.ai.replies.borrow_mut().push_back(last);
        moves(&stage, Moment::Act, black);
        let outcome = stage.play("play the game in front").outcome;
        (outcome, stage.told_ai(1))
    };
    let (outcome, told) = plays("Sliding numbers", ON_THE_BOARD);
    assert_eq!(outcome, Outcome::Done("You won.".into()));
    assert!(told.contains("done.") && !told.contains("change"), "{told}");
    // Something else on the page that moves says nothing about the key.
    let (outcome, told) = plays("Sliding numbers", BESIDE_IT);
    assert!(matches!(outcome, Outcome::Stuck(_)), "{outcome:?}");
    assert!(told.contains("nothing changed on the screen"), "{told}");
    // And the board does not lie in this list.
    let (_, told) = plays("Levels", ON_THE_BOARD);
    assert!(
        told.contains("The list of controls shows no change"),
        "{told}"
    );
}

/// Nobody can know every game by its name. Without a picture in every turn, each second key would look as if it had done nothing.
#[test]
fn a_game_that_openctrl_does_not_know_goes_on_too() {
    let plays = |black: Place| {
        let replies = [(); 8].map(|()| says([down("Sliding numbers")]));
        let mut stage = seeing(board_on_a_page(), replies);
        let last = says([done("You won.")]);
        stage.ai.replies.borrow_mut().push_back(last);
        moves(&stage, Moment::Act, black);
        (stage.play("win this for me").outcome, pictures(&stage))
    };
    let (outcome, pictures) = plays(ON_THE_BOARD);
    assert_eq!(outcome, Outcome::Done("You won.".into()));
    // Only the first key is a step that nobody saw anything of.
    assert!(!pictures[0]);
    assert!(pictures[1..].iter().all(|it| *it), "{pictures:?}");
    let (outcome, _) = plays(BESIDE_IT);
    assert!(matches!(outcome, Outcome::Stuck(_)), "{outcome:?}");
}

/// Pictures cost money. Where the list shows what came of a step, the next turn needs none.
#[test]
fn a_step_that_the_list_shows_brings_no_picture() {
    let replies = [says([look()]), says([press("One")]), says([done("On.")])];
    let mut stage = seeing(board_on_a_page(), replies);
    moves(&stage, Moment::Act, ON_THE_BOARD);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false, true, false]);
}

/// What came of a line is in the picture and nowhere else, also for somebody who never spoke of a drawing.
#[test]
fn after_a_line_the_next_turn_has_a_picture() {
    let line = on("", |id| {
        Action::Draw(id, Drawing::read("M 20 5 L 60 5").unwrap())
    });
    let mut stage = seeing(sheet(), [says([line]), says([done("They are.")])]);
    stage.person.yes = [true].into();
    stage.play("connect the two");
    assert_eq!(stage.inputs().len(), 1);
    assert_eq!(pictures(&stage), [false, true]);
}

/// The photo has turned, and no name, value or place in the list says so. Whoever hears that nothing changed turns it once more.
#[test]
fn an_edit_that_only_the_picture_shows_is_not_called_nothing() {
    let edits = |black: Place| {
        let replies = [
            says([press("Rotate"), done("Turned.")]),
            says([done("Turned.")]),
        ];
        let mut stage = seeing(board_on_a_page(), replies);
        stage.at(Moment::Act, move |world| {
            world.picture = Some(with_black(black))
        });
        let outcome = stage.play("turn this photo").outcome;
        assert_eq!(stage.inputs().len(), 1);
        (outcome, stage.told_ai(1), pictures(&stage))
    };
    let (outcome, told, pictures) = edits(ON_THE_BOARD);
    let why = "The list of controls shows no change, but the picture does. Look at it before you do this again.";
    assert!(told.contains(why), "{told}");
    for wrong in ["nothing changed", "changed nothing", "not finished"] {
        assert!(!told.contains(wrong), "{wrong}: {told}");
    }
    // It has to look once, and the person hears nothing of a doubt that is none.
    assert_eq!(pictures, [true, true]);
    assert_eq!(outcome, Outcome::Done("Turned.".into()));
    // What moves beside the photo does not belong to it.
    let (outcome, told, _) = edits(BESIDE_IT);
    assert!(told.contains("nothing changed on the screen"), "{told}");
    assert!(told.contains("The last step changed nothing"), "{told}");
    let unsure = "Turned.\nopenctrl saw no change on the screen after the last step.";
    assert_eq!(outcome, Outcome::Said(unsure.into()));
}

/// It is told to look at the picture, so there has to be one, also if nobody spoke of a picture.
#[test]
fn whoever_is_to_look_at_the_picture_gets_it() {
    let replies = [
        says([look()]),
        says([press("Rotate")]),
        says([done("Turned.")]),
        says([done("Turned.")]),
    ];
    let mut stage = seeing(board_on_a_page(), replies);
    stage.at(Moment::Act, |world| {
        world.picture = Some(with_black(ON_THE_BOARD))
    });
    stage.play("turn it");
    assert_eq!(pictures(&stage)[..3], [false, true, true]);
}

/// An advertisement can be a picture without a name, too.
#[test]
fn a_small_picture_that_moves_is_no_sign_of_an_edit() {
    let mut panes = board_on_a_page();
    panes[0].things[2] = thing(Role::Image, "", Effect::Nothing);
    let mut stage = seeing(panes, [says([press("Rotate")]), says([done("Turned.")])]);
    stage.at(Moment::Act, |world| {
        world.picture = Some(with_black(BESIDE_IT))
    });
    stage.play("turn this photo");
    let told = stage.told_ai(1);
    assert!(told.contains("nothing changed on the screen"), "{told}");
}

/// Otherwise the third edit in a row would end the task with "Nothing changed on the screen any more".
#[test]
fn several_edits_that_only_the_picture_shows_do_not_look_like_a_standstill() {
    let edits = |black: Place| {
        let replies = [(); 6].map(|()| says([press("Rotate")]));
        let mut stage = seeing(board_on_a_page(), replies);
        let last = [says([done("Turned.")]), says([done("Turned.")])];
        stage.ai.replies.borrow_mut().extend(last);
        moves(&stage, Moment::Act, black);
        stage.play("turn this photo").outcome
    };
    assert_eq!(edits(ON_THE_BOARD), Outcome::Done("Turned.".into()));
    assert!(matches!(edits(BESIDE_IT), Outcome::Stuck(_)));
}

// The other side needs time

/// Nothing in the list says that it has moved, so only a new picture helps.
#[test]
fn whoever_waits_for_something_painted_is_told_to_look_again() {
    let replies = [says([look()]), says([done("Your turn.")])];
    let mut stage = seeing(board_on_a_page(), replies);
    stage.play("play a game of chess");
    let told = stage.told_ai(1);
    assert!(told.contains("use look again"), "{told}");
    assert!(
        told.contains("wait_for sees only the list of controls"),
        "{told}"
    );
    assert!(pictures(&stage)[1], "a new one");
}

#[test]
fn to_look_until_the_other_side_has_moved_is_no_standstill() {
    let looks = |black: Place| {
        let replies = [(); 6].map(|()| says([look()]));
        let mut stage = seeing(board_on_a_page(), replies);
        let last = says([done("Your turn.")]);
        stage.ai.replies.borrow_mut().push_back(last);
        moves(&stage, Moment::Think, black);
        stage.play("play a game of chess");
        stage.requests()
    };
    assert_eq!(looks(ON_THE_BOARD), 8, "done alone is asked back once");
    assert!(looks(BESIDE_IT) < 6);
}

/// One wait for each move of the other side is not the same as one endless wait.
#[test]
fn the_waits_of_a_long_game_do_not_add_up() {
    let plays = |own_move: fn() -> Cue, black: Place| {
        let mut stage = seeing(board_on_a_page(), []);
        let wait = || Action::WaitFor("Your turn".into(), Duration::from_secs(5));
        let rounds = Cell::new(0);
        stage.ai.otherwise = Some(Box::new(move |_| {
            rounds.set(rounds.get() + 1);
            match rounds.get() {
                ..=15 => says([own_move(), step(Step::Do(wait()))]),
                16 => says([own_move(), done("You won.")]),
                _ => says([done("You won.")]),
            }
        }));
        moves(&stage, Moment::Act, black);
        stage.play("play a game of chess").outcome
    };
    let won = Outcome::Done("You won.".into());
    assert_eq!(plays(|| click(50.0, 20.0), ON_THE_BOARD), won);
    assert_eq!(plays(|| press("One"), BESIDE_IT), won);
    // Such as "End turn" beside a painted table.
    assert_eq!(plays(|| press("Rotate"), ON_THE_BOARD), won);
    // These moves did nothing, so all of it is one wait.
    let stuck = plays(|| press("Rotate"), BESIDE_IT);
    assert!(matches!(stuck, Outcome::Stuck(_)), "{stuck:?}");
}

#[test]
fn after_a_click_in_the_picture_the_next_turn_has_a_new_one() {
    let replies = [
        says([look()]),
        says([click(100.0, 60.0)]),
        says([done("On.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.play("switch it on");
    assert_eq!(pictures(&stage), [false, true, true]);
}

/// The rules hear what stands at the point. A step before may have changed that, so then it is read once more.
#[test]
fn what_is_painted_under_a_click_is_told_to_the_rules() {
    let lines = |text: &str| {
        let words = text.split(' ').zip(0..);
        let words = words.map(|(it, at)| word(it, 10.0 + at as f32 * 25.0, 10.0, 20.0));
        Some(vec![
            words.collect::<Vec<_>>(),
            vec![word("Far", 10.0, 90.0, 20.0)],
        ])
    };
    // A button is higher than its words, and this is a little above them.
    let on_sheet = || click(60.0, 12.0);
    let replies = [says([on_sheet(), on_sheet(), press("One"), done("Moved.")])];
    let mut stage = seeing(sheet(), replies);
    stage.world.borrow_mut().written = lines("Your turn");
    stage.at(Moment::Act, move |world| {
        world.written = lines("Buy coins");
        let mut other = white();
        other.png = other.png.iter().copied().chain([0]).collect();
        world.picture = Some(other);
    });
    stage.play("play a game of chess");
    let world = stage.world.borrow();
    assert_eq!(world.judged_over, ["Your turn", "Buy coins"]);
}

/// "OK" alone says nothing, so the rules hear what stands above it. And buttons beside each other are several.
#[test]
fn the_rules_hear_what_stands_around_a_click_too() {
    let mut stage = seeing(sheet(), [says([click(100.0, 200.0), done("Pressed.")])]);
    let line = |words: &[(&str, f32)], y| {
        let words = words.iter().map(|&(it, x)| word(it, x, y, 10.0));
        words.collect::<Vec<_>>()
    };
    stage.world.borrow_mut().written = Some(vec![
        line(&[("Coins", 80.0), ("12", 91.0)], 0.0),
        line(&[("Buy", 40.0), ("coins?", 51.0)], 70.0),
        line(
            &[
                ("Back", 10.0),
                ("OK", 45.0),
                ("then", 56.0),
                ("Withdraw", 85.0),
            ],
            95.0,
        ),
    ]);
    stage.play("play a game of chess");
    let world = stage.world.borrow();
    let written = world.judged_around.last().unwrap();
    assert_eq!(written.there, ["OK then"]);
    assert_eq!(written.beside, ["Back", "Withdraw"]);
    assert_eq!(written.above, ["Coins 12", "Buy coins?"]);
    assert_eq!(written.elsewhere, [""; 0]);
}

/// A button can be much wider than its words, so the next text in the row may be its name. One that is far away is not.
#[test]
fn the_rules_hear_the_next_words_in_the_row_if_there_are_none_at_the_point() {
    let near = |x: f32, words: &[(&str, f32)]| {
        let mut stage = seeing(sheet(), [says([click(x * 2.0, 20.0), done("Pressed.")])]);
        let line = words.iter().map(|&(it, x)| {
            let mut word = word(it, x, 9.0, 4.0);
            word.place.height = 2.0;
            word
        });
        stage.world.borrow_mut().written = Some(vec![line.collect()]);
        stage.play("play a game of chess");
        let world = stage.world.borrow();
        world.judged_around.last().unwrap().near.clone()
    };
    let row = [("Buy", 10.0), ("Back", 40.0), ("Sell", 90.0)];
    assert_eq!(near(23.0, &row), ["Buy"]);
    assert_eq!(near(30.0, &row), ["Back"]);
    assert_eq!(near(12.0, &row), [""; 0], "it stands on another one");
    assert_eq!(near(67.0, &row), [""; 0], "too far away");
}

/// The list says where the button ends that stands beside the board, so what lies beyond its edge is no part of it.
#[test]
fn the_name_of_a_button_in_the_list_counts_only_on_the_button() {
    let near = |name: &'static str, role: Role, x: f32| {
        let mut panes = sheet();
        let mut beside = thing(role, name, Effect::Nothing);
        beside.control.place = place(40.0, 5.0, 30.0, 10.0);
        panes[0].things.push(beside);
        let mut stage = seeing(panes, [says([click(x * 2.0, 20.0), done("Moved.")])]);
        let mut word = word("Resign", 50.0, 9.0, 4.0);
        word.place.height = 2.0;
        stage.world.borrow_mut().written = Some(vec![vec![word]]);
        stage.play("play a game of chess");
        let world = stage.world.borrow();
        world.judged_around.last().unwrap().near.clone()
    };
    assert_eq!(near("Resign", Role::Button, 35.0), [""; 0]);
    // On its edge
    assert_eq!(near("Resign", Role::Button, 43.0), ["Resign"]);
    // A text may stand on something larger that the page paints.
    assert_eq!(near("Resign", Role::Text, 35.0), ["Resign"]);
}

/// The same at both ends of a line.
#[test]
fn a_line_that_ends_beside_a_button_in_the_list_does_not_end_on_it() {
    let near = |role: Role| {
        let mut panes = sheet();
        let mut beside = thing(role, "Resign", Effect::Nothing);
        beside.control.place = place(70.0, 0.0, 25.0, 10.0);
        panes[0].things.push(beside);
        let line = on("", |id| {
            Action::Draw(id, Drawing::read("M 20 5 L 60 5").unwrap())
        });
        let mut stage = seeing(panes, [says([line, done("Moved.")])]);
        stage.world.borrow_mut().written = Some(vec![vec![word("Resign", 72.0, 0.0, 20.0)]]);
        stage.play("play a game of chess");
        let world = stage.world.borrow();
        world.judged_around.last().unwrap().near.clone()
    };
    assert_eq!(near(Role::Button), [""; 0]);
    assert_eq!(near(Role::Text), ["Resign"]);
}

/// Dragging a card begins and ends like a click. In a drawing only a signature matters.
#[test]
fn what_is_painted_under_a_line_is_told_to_the_rules_in_a_game() {
    let line = || {
        on("", |id| {
            Action::Draw(id, Drawing::read("M 20 5 L 60 5").unwrap())
        })
    };
    let over = |words: &str| {
        let mut stage = seeing(sheet(), [says([line(), done("Moved.")])]);
        let word = |text, x| vec![word(text, x, 0.0, 10.0)];
        stage.world.borrow_mut().written = Some(vec![word("Queen", 15.0), word("Buy", 60.0)]);
        stage.play(words);
        let world = stage.world.borrow();
        world.judged_over.clone()
    };
    assert_eq!(over("play solitaire"), ["Queen\nBuy"]);
    assert_eq!(over("draw a line"), ["Queen\nBuy"]);
}

/// The first card that is moved uncovers something else.
#[test]
fn before_the_next_move_in_a_game_the_picture_is_read_again() {
    let line = || {
        on("", |id| {
            Action::Draw(id, Drawing::read("M 20 5 L 60 5").unwrap())
        })
    };
    let mut stage = seeing(sheet(), [says([line(), line(), done("Moved.")])]);
    let written = |text| Some(vec![vec![word(text, 15.0, 0.0, 10.0)]]);
    stage.world.borrow_mut().written = written("Queen");
    stage.at(Moment::Act, move |world| {
        world.written = written("Buy");
        let mut other = white();
        other.png = other.png.iter().copied().chain([0]).collect();
        world.picture = Some(other);
    });
    stage.play("play solitaire");
    assert_eq!(stage.world.borrow().judged_over, ["Queen", "Buy"]);
}

/// The request is a yes to the first one, as with every other button.
#[test]
fn what_costs_something_in_a_game_is_not_bought_twice_for_one_command() {
    let on_sheet = || click(60.0, 20.0);
    let replies = [says([on_sheet(), on_sheet(), done("Bought.")])];
    let mut stage = seeing(sheet(), replies);
    stage.world.borrow_mut().written = Some(vec![vec![word("Buy", 20.0, 5.0, 20.0)]]);
    stage.person.yes = [false].into();
    stage.play("play the game and buy a coin");
    assert_eq!(stage.person.questions, ["Press Buy?"]);
    assert_eq!(stage.inputs().len(), 1);
}

/// Whoever is asked at every move stops reading.
#[test]
fn a_yes_to_a_click_in_a_painted_area_holds_for_this_place() {
    let on_sheet = || click(60.0, 20.0);
    let replies = [
        says([look()]),
        says([on_sheet(), on_sheet(), done("Moved.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.person.yes = [true].into();
    let report = stage.play("sort the cards");
    assert_eq!(stage.person.questions, ["Click here?"]);
    assert_eq!(stage.inputs().len(), 2);
    assert_eq!(report.painted.len(), 1, "the next command goes on with it");
}

#[test]
fn a_yes_to_a_drag_in_a_painted_area_holds_for_this_place() {
    let on_sheet = |to| drag((60.0, 20.0), (to, 20.0));
    let replies = [
        says([look()]),
        says([on_sheet(90.0), on_sheet(120.0), done("Moved.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.person.yes = [true].into();
    let report = stage.play("sort the cards");
    assert_eq!(stage.person.questions, ["Click here?"]);
    assert_eq!(stage.inputs().len(), 2);
    assert_eq!(report.painted.len(), 1, "the next command goes on with it");
}

/// A click selects a box, and only the second kind opens its text. After a reply that broke off, it is no repetition.
#[test]
fn a_double_click_where_a_click_was_is_another_step() {
    let twice = || {
        step(Step::Do(Action::ClickAt {
            x: 50.0,
            y: 20.0,
            how: Click::Twice,
        }))
    };
    let replies = [
        says([look()]),
        breaks_off([click(50.0, 20.0)]),
        says([twice(), done("Open.")]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.play("draw a diagram of a shop");
    assert_eq!(stage.inputs().len(), 2);
}

/// While the person reads the question, the game goes on. Their yes was to the old price and to the old button.
#[test]
fn a_yes_ends_with_another_price_or_another_button_in_the_picture() {
    let shop = |price: &str| {
        let line = |text: &str, y| {
            let mut word = word(text, 45.0, y, 20.0);
            word.place.height = 6.0;
            vec![word]
        };
        Some(vec![line(price, 0.0), line("OK", 10.0)])
    };
    let elsewhere = with_black(place(0.0, 90.0, 40.0, 30.0));
    let button = with_black(place(40.0, 8.0, 30.0, 10.0));
    for (price, picture, bought) in [
        ("₹99", white(), 1),
        ("₹99", elsewhere.clone(), 1),
        ("₹4999", elsewhere, 0),
        ("₹99", button, 0),
    ] {
        let on_ok = click(100.0, 26.0);
        let mut stage = seeing(
            sheet(),
            [says([on_ok, done("Went on.")]), says([done("-")])],
        );
        let mut world = stage.world.borrow_mut();
        world.rules = Some(Rules::default());
        world.written = shop("₹99");
        drop(world);
        stage.person.yes = [true].into();
        let now = (picture.clone(), shop(price));
        stage.at(Moment::Question, move |world| {
            (world.picture, world.written) = (Some(now.0), now.1);
        });
        stage.play("play the game in front");
        assert_eq!(stage.person.questions, ["Press “OK”?"], "{price}");
        assert_eq!(stage.inputs().len(), bought, "{price}");
    }
}

/// What did not work begins nothing that the next command could go on with.
#[test]
fn a_click_that_did_not_work_is_no_beginning() {
    let replies = [says([look()]), says([click(60.0, 20.0)]), says([done("-")])];
    let mut stage = seeing(sheet(), replies);
    let covered = Trouble::Failed("Something else covers it.".into());
    stage.world.borrow_mut().reports = vec![covered];
    stage.person.yes = [true].into();
    assert_eq!(stage.play("sort the cards").painted, []);
}

// What openctrl draws over the screen

fn mark(shape: Shape<Aim>) -> Mark<Aim> {
    Mark {
        shape,
        color: Color::Green,
        words: String::new(),
    }
}

fn marks(marks: Vec<Mark<Aim>>) -> Step {
    Step::Show(Sketch { marks, board: None })
}

/// A frame around the first control with this name, or around one that is nowhere.
fn frame(name: &'static str) -> Cue {
    Box::new(move |look| {
        let control = look.controls.iter().find(|c| c.name == name);
        let id = control.map_or(ControlId(99), |c| c.id);
        marks(vec![mark(Shape::Frame(Aim::Control(id)))])
    })
}

fn frame_at(x: f32, y: f32, width: f32, height: f32) -> Cue {
    let at = Aim::Picture(place(x, y, width, height));
    step(marks(vec![mark(Shape::Frame(at))]))
}

/// It gives up.
fn no() -> Cue {
    step(Step::Say("No.".into()))
}

fn a_board() -> Board {
    Board {
        title: "How it works".into(),
        text: "First press One.".into(),
        ..Board::default()
    }
}

fn board() -> Cue {
    step(Step::Show(Sketch {
        marks: vec![],
        board: Some(a_board()),
    }))
}

/// What stood on the screen, one after the other.
fn on_screen(stage: &Stage) -> Vec<OnScreen> {
    let scenes = stage.person.scenes.iter();
    let sketches = scenes.filter_map(|scene| match scene {
        Scene::Sketch(it) => Some(it.clone()),
        _ => None,
    });
    sketches.collect()
}

/// The only thing that was drawn.
fn drawn(stage: &Stage) -> Drawn {
    match on_screen(stage).as_slice() {
        [OnScreen::Draw(drawn)] => (**drawn).clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_mark_stands_where_the_control_is_now() {
    let mut stage = seeing(sheet(), [says([frame("Two"), done("There.")])]);
    stage.ai.sees.set(false);
    // While the AI was thinking, something came in above it.
    stage.at(Moment::Think, |world| {
        let new = button("New", Effect::Nothing);
        world.front_mut().things.insert(1, new);
    });
    let report = stage.play("where do I switch it on");
    assert_eq!(report.outcome, Outcome::Done("There.".into()));
    let drawn = drawn(&stage);
    assert_eq!(
        drawn.sketch.marks[0].shape,
        Shape::Frame(stage.place("Two"))
    );
    assert_eq!(drawn.sketch.marks[0].color, Color::Green);
    let window = stage.world.borrow().panes[0].window.place;
    assert_eq!(drawn.window, Some(window));
    assert_eq!(drawn.things.len(), 5, "a board keeps away from them");
    assert_eq!(stage.inputs(), [""; 0], "it presses nothing");
    assert_eq!(stage.person.questions, [""; 0]);
}

/// A mark on something else would send the person there.
#[test]
fn a_mark_on_what_is_gone_is_not_drawn() {
    let nowhere = || {
        let replies = [says([frame("Six"), done("There.")]), says([no()])];
        seeing(sheet(), replies)
    };
    let went = || {
        let replies = [says([frame("Two"), done("There.")]), says([no()])];
        let stage = seeing(sheet(), replies);
        stage.at(Moment::Think, |world| {
            world
                .front_mut()
                .things
                .retain(|it| it.control.name != "Two");
        });
        stage
    };
    let scrolled_away = || {
        let replies = [says([frame("Two"), done("There.")]), says([no()])];
        let stage = seeing(sheet(), replies);
        stage.world.borrow_mut().panes[0].window.place = place(0.0, 0.0, 100.0, 120.0);
        stage.at(Moment::Think, |world| {
            world.front_mut().things[2].control.place = place(0.0, 500.0, 100.0, 20.0);
        });
        stage
    };
    for mut stage in [nowhere(), went(), scrolled_away()] {
        let report = stage.play("where do I switch it on");
        assert_eq!(report.outcome, Outcome::Said("No.".into()));
        assert_eq!(on_screen(&stage), []);
        let told = stage.told_ai(1);
        assert!(told.contains("nothing was drawn"), "{told}");
    }
}

/// An open menu can hang out of its window.
#[test]
fn a_mark_on_a_menu_can_stand_beside_the_window() {
    for in_menu in [true, false] {
        let steps = says([frame("Two"), done("There.")]);
        let mut stage = seeing(sheet(), [steps, says([no()])]);
        {
            let mut world = stage.world.borrow_mut();
            world.panes[0].window.place = place(0.0, 0.0, 100.0, 120.0);
            let two = &mut world.front_mut().things[2].control;
            assert_eq!(two.name, "Two");
            (two.place, two.in_menu) = (place(0.0, 500.0, 100.0, 20.0), in_menu);
        }
        stage.play("where do I switch it on");
        assert_eq!(on_screen(&stage).len(), usize::from(in_menu));
    }
}

#[test]
fn a_mark_in_the_picture_stands_at_the_same_place_on_the_screen() {
    let all = vec![
        mark(Shape::Circle(Aim::Picture(place(20.0, 40.0, 60.0, 80.0)))),
        mark(Shape::Arrow {
            from: Some((100.0, 100.0)),
            to: Aim::Picture(place(160.0, 60.0, 0.0, 0.0)),
        }),
        mark(Shape::Lines(vec![vec![(0.0, 0.0), (10.0, 20.0)]])),
        mark(Shape::Words((50.0, 30.0))),
    ];
    let mut stage = seeing(sheet(), [says([step(marks(all)), done("There.")])]);
    stage.play("what is in this picture");
    // Two pixels for each point.
    let shapes: Vec<_> = drawn(&stage)
        .sketch
        .marks
        .into_iter()
        .map(|it| it.shape)
        .collect();
    let to = place(80.0, 30.0, 0.0, 0.0);
    assert_eq!(
        shapes,
        [
            Shape::Circle(place(10.0, 20.0, 30.0, 40.0)),
            Shape::Arrow {
                from: Some((50.0, 50.0)),
                to
            },
            Shape::Lines(vec![vec![(0.0, 0.0), (5.0, 10.0)]]),
            Shape::Words((25.0, 15.0)),
        ]
    );
}

#[test]
fn a_mark_without_a_picture_or_beside_it_is_not_drawn() {
    let inside = || frame_at(20.0, 20.0, 40.0, 40.0);
    let blind = "no picture for you";
    for (words, sees, mark, why) in [
        ("switch it on", true, inside(), "There was no picture"),
        ("draw a cat", false, inside(), blind),
        (
            "draw a cat",
            true,
            frame_at(180.0, 20.0, 40.0, 40.0),
            "outside the picture",
        ),
        (
            "draw a cat",
            true,
            frame_at(20.0, -1.0, 40.0, 40.0),
            "outside the picture",
        ),
    ] {
        let mut stage = seeing(sheet(), [says([mark, press("One")]), says([no()])]);
        stage.ai.sees.set(sees);
        stage.play(words);
        let told = stage.told_ai(1);
        assert!(told.contains(why), "{told}");
        assert_eq!(on_screen(&stage), []);
        assert_eq!(stage.inputs(), [""; 0], "what comes after it counts on it");
    }
}

/// The person scrolled while the AI was thinking, or a film goes on.
#[test]
fn a_mark_in_a_picture_that_is_old_is_not_drawn() {
    let under = place(12.0, 12.0, 10.0, 10.0);
    let beside = place(70.0, 90.0, 10.0, 10.0);
    for (black, is_drawn) in [(under, false), (beside, true)] {
        let replies = [
            says([frame_at(20.0, 20.0, 40.0, 40.0), done("There.")]),
            says([no()]),
        ];
        let mut stage = seeing(sheet(), replies);
        stage.at(Moment::Think, move |world| {
            world.picture = Some(with_black(black));
        });
        stage.play("what is in this picture");
        assert_eq!(on_screen(&stage).len(), usize::from(is_drawn), "{black:?}");
        if !is_drawn {
            let told = stage.told_ai(1);
            assert!(told.contains("looks different"), "{told}");
            assert_eq!(pictures(&stage), [true, true], "with a new one");
        }
    }
    let replies = [
        says([frame_at(20.0, 20.0, 40.0, 40.0), done("There.")]),
        says([no()]),
    ];
    let mut stage = seeing(sheet(), replies);
    stage.at(Moment::Think, |world| {
        world.front_mut().window.place.x += 30.0;
    });
    stage.play("what is in this picture");
    assert_eq!(on_screen(&stage), []);
    let told = stage.told_ai(1);
    assert!(told.contains("The window has moved"), "{told}");
}

/// They read it on their own screen, as they read an answer in the bar.
#[test]
fn the_person_reads_in_a_sketch_what_was_hidden_from_the_ai() {
    let mail = vec![text("Your code is 482 913"), button("Two", Effect::Nothing)];
    let hidden = "It is HIDDEN_CODE";
    let draws = Box::new(move |look: &Look| {
        let two = look.controls.iter().find(|c| c.name == "Two").unwrap().id;
        let words = |shape| Mark {
            words: hidden.into(),
            ..mark(shape)
        };
        Step::Show(Sketch {
            marks: vec![words(Shape::Frame(Aim::Control(two)))],
            board: Some(Board {
                title: hidden.into(),
                text: hidden.into(),
                marks: vec![Mark {
                    shape: Shape::Words((1.0, 1.0)),
                    color: Color::Pink,
                    words: hidden.into(),
                }],
                corner: Some(Corner::TopLeft),
            }),
        })
    });
    let panes = vec![pane(2, "Mail", "Codes", mail)];
    let mut stage = stage(panes, [says([draws, done("There.")])]);
    stage.play("show me the code");
    let Sketch { marks, board } = drawn(&stage).sketch;
    let board = board.unwrap();
    let texts = [
        &marks[0].words,
        &board.title,
        &board.text,
        &board.marks[0].words,
    ];
    for shown in texts {
        assert!(shown.contains("482 913"), "{shown}");
    }
    assert_eq!(board.corner, Some(Corner::TopLeft));
}

#[test]
fn a_sketch_leaves_with_stop_and_its_marks_with_the_next_step() {
    let both = |look: &Look| {
        let one = look.controls.iter().find(|c| c.name == "One").unwrap().id;
        Step::Show(Sketch {
            marks: vec![mark(Shape::Frame(Aim::Control(one)))],
            board: Some(a_board()),
        })
    };
    let read = || on("One", Action::ReadText);
    let wait = Action::WaitFor("Two".into(), Duration::from_secs(1));
    let steps = says([
        Box::new(both),
        read(),
        step(Step::Do(wait)),
        press("One"),
        press("Two"),
        done("On."),
    ]);
    let mut stage = seeing(sheet(), [steps]);
    stage.play("show me and switch it on");
    let now = on_screen(&stage);
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!(now[1], OnScreen::WithoutMarks);
    // It was only told after the first press began, because reading and waiting change nothing.
    assert_eq!(stage.inputs().len(), 2);
    let scenes = &stage.person.scenes;
    let left = Scene::Sketch(OnScreen::WithoutMarks);
    let count = |scenes: &[Scene], word: &str| {
        let now = |scene: &&Scene| matches!(scene, Scene::Working(it) if it.now().contains(word));
        scenes.iter().filter(now).count()
    };
    let left = scenes.iter().position(|scene| *scene == left).unwrap();
    let (before, after) = scenes.split_at(left);
    assert!(count(before, "Wait") > 0, "{scenes:?}");
    assert_eq!((count(before, "Press"), count(after, "Press")), (0, 2));

    let steps = says([board(), press("One"), press("Two"), done("On.")]);
    let mut stage = seeing(sheet(), [steps]);
    stage.at(Moment::Settle, |world| world.signal.stop());
    let report = stage.play("explain it and switch it on");
    assert_eq!(report.outcome, Outcome::Stopped);
    let now = on_screen(&stage);
    assert_eq!(
        now[1..],
        [OnScreen::Nothing],
        "a board has no marks to lose"
    );

    let mut stage = seeing(sheet(), [says([press("One"), press("Two")])]);
    stage.at(Moment::Settle, |world| world.signal.stop());
    stage.play("switch it on");
    assert_eq!(on_screen(&stage), [], "nothing was there");
}

#[test]
fn an_answer_with_a_sketch_ends_the_task_in_one_reply() {
    let say = || step(Step::Say("Press the second one.".into()));
    for steps in [says([frame("Two"), say()]), says([say(), frame("Two")])] {
        let mut stage = seeing(sheet(), [steps]);
        let report = stage.play("where do I switch it on");
        let said = Outcome::Said("Press the second one.".into());
        assert_eq!((report.outcome, report.turns), (said, 1));
        assert_eq!(on_screen(&stage).len(), 1);
    }
}

#[test]
fn whoever_only_draws_hears_that_it_is_there_and_comes_to_an_end() {
    let mut stage = seeing(sheet(), [says([board()]), says([done("There.")])]);
    let report = stage.play("explain it");
    assert_eq!(report.outcome, Outcome::Done("There.".into()));
    let told = stage.told_ai(1);
    assert!(told.contains("The person sees what you drew"), "{told}");
    let mut stage = seeing(sheet(), []);
    stage.ai.otherwise = Some(Box::new(|_| says([board()])));
    let report = stage.play("explain it");
    assert!(matches!(report.outcome, Outcome::Stuck(_)), "{report:?}");
    assert!(stage.requests() < 6, "{}", stage.requests());
}

/// Otherwise the AI reads the same chart again and again, and hears nothing that helps.
#[test]
fn reading_what_has_no_text_says_so_and_what_else_there_is() {
    let chart = |name: &str| {
        let things = vec![
            thing(Role::Image, name, Effect::Nothing),
            field("Price", ""),
            text("Riverside Index"),
        ];
        vec![pane(2, "Browser", "Prices", things)]
    };
    let id = |at: usize| move |look: &Look| Step::Do(Action::ReadText(look.controls[at].id));
    let reads = |at: usize| says([Box::new(id(at)) as Cue]);
    for name in ["Chart", ""] {
        let mut stage = seeing(chart(name), [reads(0), says([done("Seen.")])]);
        stage.play("what does the chart say?");
        let told = stage.told_ai(1);
        assert!(told.contains("it has no text. Use look"), "{told}");
        assert!(!told.contains("This is the text"), "{told}");

        // Whoever cannot see pictures is not sent to one.
        let mut stage = stage::stage(chart(name), [reads(0), says([done("Seen.")])]);
        stage.play("what does the chart say?");
        let told = stage.told_ai(1);
        assert!(told.contains("it has no text. If the app"), "{told}");
        assert!(!told.contains("Use look"), "{told}");
    }
    let mut stage = seeing(chart("Chart"), [reads(1), reads(2), says([done("Seen.")])]);
    stage.play("what is in the field?");
    let told = [stage.told_ai(1), stage.told_ai(2)];
    assert!(
        told[0].contains("\"Reading Price\": done. It is empty."),
        "{}",
        told[0]
    );
    assert!(
        told[1].contains("This is the text:\n| Riverside Index"),
        "{}",
        told[1]
    );
}
