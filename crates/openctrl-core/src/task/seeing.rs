//! When the AI gets a picture, what it is told about it, and where its clicks land.

use super::fake::*;
use super::stage::{Stage, stage};
use super::*;
use crate::ai::Step;
use crate::drawing::Drawing;
use crate::privacy::MaskedPicture;
use crate::screen::{ControlId, Picture, Place, Role, Word};
use png::{BitDepth, ColorType, Decoder, Encoder};
use std::io::Cursor;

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

/// 200 by 240 pixels for 100 by 120 points, all of them white.
fn white() -> Picture {
    let mut png = Vec::new();
    let mut encoder = Encoder::new(&mut png, 200, 240);
    encoder.set_color(ColorType::Grayscale);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[255; 200 * 240]).unwrap();
    writer.finish().unwrap();
    Picture {
        png: png.into(),
        place: place(0.0, 0.0, 100.0, 120.0),
    }
}

fn is_black(picture: &MaskedPicture, x: usize, y: usize) -> bool {
    let mut reader = Decoder::new(Cursor::new(picture.png()))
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
fn seeing<const N: usize>(panes: Vec<Pane>, replies: [Says; N]) -> Stage {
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
    step(Step::Do(Action::ClickAt { x, y }))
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
        "what does this chart say",
        "cut the video after ten seconds",
    ] {
        let mut stage = seeing(sheet(), [says([press("One"), done("On.")])]);
        stage.play(words);
        assert_eq!(pictures(&stage), [true], "{words}");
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

/// Dragging a card begins and ends like a click. In a drawing the words are a part of it, so nobody has to read them.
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
    assert_eq!(over("draw a line"), [""; 0]);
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
    stage.play("sort the cards");
    assert_eq!(stage.person.questions, ["Click here?"]);
    assert_eq!(stage.inputs().len(), 2);
}
