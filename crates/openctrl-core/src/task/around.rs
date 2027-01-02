//! When all apps are asked which windows they have. That takes time, and most steps are only about the window in front.

use super::fake::*;
use super::stage::{Stage, stage};
use crate::action::Action;
use crate::ai::Step;
use crate::screen::{Role, Trouble, WindowId};

/// A window with a light and some fields, in front of another app.
fn screen() -> Vec<Pane> {
    let next = pane(3, "Notes", "Second", vec![field("Title", "")]);
    let things = vec![
        thing(Role::Switch, "Light", Effect::Switch),
        button("Broken", Effect::Nothing),
        button("Next", Effect::Open(Box::new(next))),
        field("Name", ""),
        field("Body", ""),
    ];
    let mail = pane(9, "Mail", "Inbox", vec![button("New", Effect::Nothing)]);
    vec![mail, pane(2, "Notes", "First", things)]
}

fn looked_around(stage: &Stage) -> u32 {
    stage.world.borrow().looked_around
}

fn opens_behind(world: &mut World) {
    let things = vec![text("Your parcel is on its way")];
    world.panes.insert(0, pane(8, "Shop", "A parcel", things));
}

#[test]
fn a_plan_for_one_window_does_not_ask_the_others_after_every_step() {
    let plan = says([
        press("Light"),
        fill("Name", "hall"),
        fill("Body", "blue"),
        press("Light"),
        fill("Name", "door"),
        done("Done."),
    ]);
    let mut long = stage(screen(), [plan]);
    long.play("change it");
    let mut short = stage(screen(), [says([press("Light"), done("Done.")])]);
    short.play("change it");
    assert_eq!(long.inputs().len(), 5);
    assert_eq!(looked_around(&long), looked_around(&short));
}

/// The list from the look before counts as long as nobody knows better, and it is no change that a look has left it out.
#[test]
fn a_step_without_effect_is_still_known_as_one() {
    let replies = [says([press("Broken")]), says([done("Done.")])];
    let mut stage = stage(screen(), replies);
    stage.play("press it");
    let told = stage.told_ai(1);
    assert!(told.contains("nothing changed on the screen"), "{told}");
}

/// Otherwise the AI would press it once more.
#[test]
fn a_window_that_opens_behind_the_front_one_is_a_change() {
    let replies = [says([press("Broken")]), says([done("Done.")])];
    let mut stage = stage(screen(), replies);
    stage.at(Moment::Settle, opens_behind);
    stage.play("press it");
    let told = stage.told_ai(1);
    assert!(!told.contains("nothing changed"), "{told}");
    assert!(told.contains("A parcel"), "{told}");
}

#[test]
fn the_ai_always_hears_which_windows_there_are_now() {
    let replies = [says([press("Light")]), says([done("Done.")])];
    let mut stage = stage(screen(), replies);
    stage.at(Moment::Settle, opens_behind);
    stage.play("switch it on");
    let told = stage.told_ai(1);
    assert!(told.contains("A parcel"), "{told}");
}

#[test]
fn after_a_step_into_another_window_all_of_them_are_known() {
    let count = |name: &'static str| {
        let mut stage = stage(screen(), [says([press(name), done("Done.")])]);
        stage.play("switch it on and go on");
        looked_around(&stage)
    };
    assert_eq!(count("Next"), count("Light") + 1);
}

/// Every try waits for the window to come to rest first.
#[test]
fn a_window_that_cannot_be_read_is_not_tried_twice_as_often() {
    let replies = [says([press("Light")]), says([done("Done.")])];
    let mut stage = stage(screen(), replies);
    stage.at(Moment::Settle, |world| {
        world.unreadable = Some(Trouble::NoAnswer);
    });
    stage.play("switch it on");
    let later = stage.requests() as u32 - 1;
    assert_eq!(
        looked_around(&stage),
        1 + 2 * later,
        "two tries before each"
    );
}

/// One look is enough then, because it is clear from the beginning.
#[test]
fn a_step_about_windows_brings_a_new_list() {
    let mut stage = stage(
        screen(),
        [says([
            step(Step::Do(Action::FocusWindow(WindowId(9)))),
            done("Done."),
        ])],
    );
    stage.play("go to the mail");
    assert_eq!(looked_around(&stage), 2);
    assert_eq!(stage.world.borrow().looks.len(), 2);
}
