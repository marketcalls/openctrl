//! "Keep this as my report picture", and everything else about the ways of taking a picture that have a name.

use super::without_editor::{done, says};
use super::*;
use openctrl_core::preset::{Then as Next, Way, What as Kind};

impl Desk {
    fn presets(&self) -> Vec<(String, Way)> {
        let presets = self.tools.0.presets.lock().unwrap();
        let all = presets.all().iter();
        all.map(|it| (it.name.clone(), it.way.clone())).collect()
    }

    fn has(&self, name: &str, way: Way) {
        let mut presets = self.tools.0.presets.lock().unwrap();
        presets.keep(name, way).unwrap();
    }
}

#[test]
fn the_last_picture_gives_its_way_a_name() {
    let mut desk = Desk::new();
    desk.says("take a picture of this window with the pointer in two seconds and save it");
    let (text, undo) = done(desk.says("keep this as my report picture"));
    assert!(
        text.contains("the window with the pointer after 2 seconds"),
        "{text}"
    );
    assert_eq!(undo.as_deref(), Some("Undo"));
    let way = Way {
        what: Kind::Window,
        pointer: true,
        wait_seconds: 2,
        then: Next::Save,
        ..Way::default()
    };
    assert_eq!(desk.presets(), [("report picture".into(), way)]);
    desk.took();
    desk.did();
    // And then it is taken like that.
    assert!(matches!(
        desk.says("take my report picture"),
        Scene::Done { .. }
    ));
    let take = Take {
        pointer: true,
        wait: Duration::from_secs(2),
        then: Then::Save,
        ..Take::of(What::Front)
    };
    assert_eq!(desk.took(), [take]);
    assert_eq!(desk.asked_the_ai(), 0);
}

/// The ones of the person come first, also if the sentence would mean something else without them.
#[test]
fn a_preset_is_taken_as_it_was_kept() {
    let mut desk = Desk::new();
    for (kind, what, then) in [
        (Kind::Window, What::Front, Then::Edit),
        (Kind::Screen, What::Screen, Then::Edit),
        (Kind::LongPage, What::LongPage, Then::Edit),
        (Kind::Area, What::AreaByHand, Then::Edit),
        (Kind::Words, What::AreaByHand, Then::Words),
    ] {
        let way = Way {
            what: kind,
            ..Way::default()
        };
        desk.has("my report picture", way);
        desk.says("take my report picture");
        let take = Take {
            then,
            ..Take::of(what)
        };
        assert_eq!(desk.took(), [take]);
    }
}

/// The area is drawn in a window, which does not know about the kind of file.
#[test]
fn a_drawn_area_is_saved_as_the_preset_says() {
    let mut desk = Desk::new();
    let way = Way {
        then: Next::Save,
        saved_as: Some(SavedAs::Jpeg),
        ..Way::default()
    };
    desk.has("my report picture", way.clone());
    desk.cannot(NotTaken::ByHand);
    let Scene::Studio(ForStudio::ChooseArea { take, more }) = desk.says("take my report picture")
    else {
        panic!("nobody can choose");
    };
    *desk.tools.0.not_taken.lock().unwrap() = None;
    let what = What::Area(taken().place);
    let take = Take { what, ..take };
    desk.asks(|engine, show| engine.take(&take, &more, show));
    desk.next();
    let did = desk.did();
    assert!(did[1].ends_with("Some(Jpeg)"), "{did:?}");
    // It is one of its kind again.
    desk.says("keep this as my weekly picture");
    assert_eq!(desk.presets()[1], ("weekly picture".into(), way));
    // Whatever area comes next has nothing to do with it.
    desk.asks(|engine, show| engine.take(&take, "", show));
    desk.next();
    assert!(desk.did()[1].ends_with("None"));
}

#[test]
fn a_preset_is_forgotten_renamed_and_told() {
    let mut desk = Desk::new();
    assert!(says(desk.says("what presets do I have")).contains("keep this as"));
    desk.has("my report picture", Way::default());
    let text = says(desk.says("what presets do I have"));
    assert!(text.contains("report picture: an area"), "{text}");

    let text = says(desk.says("forget my cabin picture"));
    assert!(text.contains("You have “report picture”"), "{text}");

    let (text, undo) = done(desk.says("rename my report picture to weekly picture"));
    assert!(text.contains("weekly picture") && undo.is_some(), "{text}");
    assert_eq!(desk.presets()[0].0, "weekly picture");

    let (text, undo) = done(desk.says("forget my weekly picture"));
    assert!(text.contains("weekly picture") && undo.is_some(), "{text}");
    assert!(desk.presets().is_empty());
    // It took some thought to make it, so it comes back.
    assert!(matches!(desk.says("undo that"), Scene::Done { .. }));
    assert_eq!(desk.presets()[0].0, "weekly picture");
    assert!(desk.took().is_empty());
    assert_eq!(desk.asked_the_ai(), 0);
}

#[test]
fn what_replaces_another_can_be_undone() {
    let mut desk = Desk::new();
    desk.has("my report picture", Way::default());
    desk.says("take a picture of the whole screen");
    let (text, _) = done(desk.says("keep this as my report picture"));
    assert!(text.contains("the whole screen"), "{text}");
    desk.presses(Action::Undo);
    assert_eq!(desk.presets(), [("report picture".into(), Way::default())]);
}

/// "Keep this" is said about many things.
#[test]
fn without_a_picture_keep_this_means_something_else() {
    let mut desk = Desk::new();
    desk.says("keep this as a draft");
    assert_eq!(desk.asked_the_ai(), 1);
    // Only a picture can be meant here.
    let text = says(desk.says("keep this as my report picture"));
    assert!(text.contains("Take one first"), "{text}");
    // After something else, "this" is not the picture any more.
    desk.says("take a picture of this window");
    desk.says("press new note");
    desk.says("keep this as a draft");
    assert_eq!(desk.asked_the_ai(), 2);
    assert!(desk.presets().is_empty());
}

#[test]
fn what_is_there_only_once_is_no_preset() {
    let mut desk = Desk::new();
    desk.says("take a picture of the save button");
    let text = says(desk.says("keep this as my report picture"));
    assert!(text.contains("the window in front"), "{text}");
    assert!(desk.presets().is_empty());
}

#[test]
fn videos_come_later() {
    let mut desk = Desk::new();
    let way = Way {
        what: Kind::VideoOfScreen,
        ..Way::default()
    };
    desk.has("lesson video", way);
    let text = says(desk.says("take my lesson video"));
    assert!(text.contains("videos"), "{text}");
    assert!(desk.took().is_empty());
}

#[test]
fn presets_that_cannot_be_kept_say_so() {
    let mut desk = Desk::new();
    desk.says("take a picture of this window");
    // It means something else already.
    let text = says(desk.says("keep this as my screenshot"));
    assert!(text.contains("Say another name"), "{text}");
    *desk.tools.0.unreadable.lock().unwrap() = true;
    let text = says(desk.says("keep this as my report picture"));
    assert!(text.contains("can’t change your presets"), "{text}");
}
