//! "Insert it" and "send it to Mara" about a video: the file is made first, and then it goes the way of pictures.

use crate::engine::taking::tests::Desk;
use crate::engine::taking::tests::sending::{desk, pastes};
use crate::engine::taking::tests::without_editor::{done, says};
use crate::films::tests::desk::until;
use crate::films::tests::file::Making;
use openctrl_core::ai::Step;
use openctrl_core::album::Id;
use openctrl_core::screen::ControlId;
use openctrl_core::{Action, ForStudio, Scene, action};
use openctrl_ui::{AboutVideo, Engine};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

const WISH: &str = "send it to Mara";

fn id() -> Id {
    Id::read("20270101-104200").unwrap()
}

fn sent() -> [Vec<Step>; 2] {
    [
        vec![pastes()],
        vec![Step::Done("Mara has the video.".into())],
    ]
}

impl Desk {
    /// The file that is made from now on. It is there at once if nobody says otherwise.
    fn makes(&self, making: Making) -> Arc<Making> {
        let making = Arc::new(making);
        *self.tools.0.films.making.lock().unwrap() = Some(making.clone());
        making
    }

    fn wants(&mut self, about: AboutVideo) {
        self.asks(|engine, show| engine.video(about, show));
    }

    fn inserts_video(&mut self) -> Scene {
        self.wants(AboutVideo::Insert(id()));
        self.next()
    }

    fn sends_video(&mut self) -> Scene {
        self.wants(AboutVideo::Send(WISH.into(), id()));
        self.next()
    }

    /// The person clicks into another window. Or one comes up by itself.
    fn goes_away(&self, by_hand: bool) {
        *self.tools.0.other_window.lock().unwrap() = Some(by_hand.then(Instant::now));
    }

    fn is_away(&self) -> bool {
        self.tools.0.other_window.lock().unwrap().is_some()
    }

    /// Lent, pasted and given back.
    fn counts(&self) -> [usize; 3] {
        self.tools.0.board.counts()
    }
}

#[test]
fn a_video_is_pasted_as_a_file_and_nothing_else_happens() {
    let mut desk = desk([]);
    let making = desk.makes(Making::done());
    assert_eq!(done(desk.inserts_video()).0, "Pasted into Notes");
    assert_eq!(desk.counts(), [1, 1, 1]);
    let board = &desk.tools.0.board;
    assert_eq!(board.file.lock().unwrap().as_ref(), Some(&making.file));
    assert_eq!(*making.of.lock().unwrap(), Some(id()));
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
    assert_eq!(desk.asked_the_ai(), 0);
}

/// It can take minutes, and the person sees how far it is.
#[test]
fn it_waits_for_the_file() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    desk.wants(AboutVideo::Insert(id()));
    desk.waits_for("Getting the video ready, 0 percent");
    *making.progress.lock().unwrap() = 0.4;
    desk.waits_for("Getting the video ready, 40 percent");
    assert_eq!(desk.counts(), [0, 0, 0]);
    making.ends();
    done(desk.next());
    assert_eq!(desk.counts(), [1, 1, 1]);
}

#[test]
fn stop_ends_the_file_too() {
    for about in [
        AboutVideo::Insert(id()),
        AboutVideo::Send(WISH.into(), id()),
    ] {
        let mut desk = desk(sent());
        let making = desk.makes(Making::begun());
        desk.wants(about);
        desk.waits_for("Getting the video ready, 0 percent");
        assert_eq!(done(desk.presses(Action::Stop)).0, "Stopped");
        assert!(making.is_stopped.load(Ordering::SeqCst));
        assert_eq!(desk.counts(), [0, 0, 0]);
        assert_eq!(desk.asked_the_ai(), 0);
    }
}

/// It takes minutes, and they go on with something else. Whoever works without their hands does not come back to say it again.
#[test]
fn it_goes_where_it_was_ordered_to_although_they_went_on_elsewhere() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    desk.wants(AboutVideo::Insert(id()));
    desk.waits_for("Getting the video ready, 0 percent");
    desk.goes_away(true);
    making.ends();
    assert_eq!(done(desk.next()).0, "Pasted into Notes");
    assert_eq!(desk.counts(), [1, 1, 1]);
    assert!(!desk.is_away());
}

/// Nobody takes it away from them, and a video in the chat with somebody else is a fault that nobody can take back.
#[test]
fn it_does_not_go_into_a_window_that_came_up_by_itself() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    desk.wants(AboutVideo::Insert(id()));
    desk.waits_for("Getting the video ready, 0 percent");
    desk.goes_away(false);
    making.ends();
    let text = says(desk.next());
    assert!(text.contains("“insert it”"), "{text}");
    assert_eq!(desk.counts(), [0, 0, 0]);
    assert!(desk.is_away());
    // The file is there, so now it goes there at once. The window for cutting knows which video it was.
    assert_eq!(
        desk.says("insert it"),
        Scene::Studio(ForStudio::InsertAgain)
    );
    done(desk.inserts_video());
    assert_eq!(desk.counts(), [1, 1, 1]);
}

#[test]
fn why_there_is_no_file_is_said() {
    for (about, title) in [
        (AboutVideo::Insert(id()), "I could not insert the video"),
        (
            AboutVideo::Send(WISH.into(), id()),
            "I could not send the video",
        ),
    ] {
        for making in [
            Making::refused("The disk is full."),
            Making::failed("The disk is full."),
        ] {
            let mut desk = desk(sent());
            desk.makes(making);
            desk.wants(about.clone());
            assert_eq!(says(desk.next()), format!("{title}\nThe disk is full."));
            assert_eq!(desk.counts(), [0, 0, 0]);
            assert_eq!(desk.asked_the_ai(), 0);
        }
    }
}

#[test]
fn the_ai_hears_that_a_video_lies_there_and_who_says_so() {
    let mut desk = desk(sent());
    let making = desk.makes(Making::done());
    assert_eq!(done(desk.sends_video()).0, "Mara has the video");
    assert_eq!(desk.counts(), [1, 1, 1]);
    let (told, said) = (&desk.tools.0.told, &desk.tools.0.said);
    let told = told.lock().unwrap();
    assert!(told[0].contains("finished video") && !told[0].contains("finished picture"));
    let name = making.file.file_stem().unwrap().to_string_lossy();
    assert!(
        !told[0].contains(&*name),
        "nobody needs to know what it is called"
    );
    let said = said.lock().unwrap();
    assert!(said.contains(WISH) && !said.contains("clipboard"));
}

/// openctrl writes only pictures into the file of a presentation. So the AI has to know that it pastes a video in the app, or the
/// newest picture would stand there instead.
#[test]
fn a_video_is_pasted_onto_a_slide() {
    let it_is_there = vec![Step::Done("It is on slide 2.".into())];
    let mut desk = desk([vec![pastes()], it_is_there]);
    desk.makes(Making::done());
    desk.wants(AboutVideo::Send("put it on slide 2".into(), id()));
    assert_eq!(done(desk.next()).0, "It is on slide 2");
    assert_eq!(desk.counts(), [1, 1, 1]);
    let told = desk.tools.0.told.lock().unwrap();
    assert!(told[0].contains("change_slides cannot take a video"));
    assert!(told[0].contains("\u{201c}newest\u{201d} is another one"));
}

/// The next video is another one, and it may be for somebody else.
#[test]
fn it_is_never_learned_and_never_sent_once_more_by_itself() {
    let mut desk = desk(sent());
    desk.makes(Making::done());
    desk.sends_video();
    assert!(desk.tools.0.memory.lock().unwrap().find(WISH).is_none());
    desk.says("try again");
    assert_eq!(desk.counts(), [1, 1, 1]);
}

/// The AI needs half a minute, and the person hides a price meanwhile. The file on the clipboard still shows it.
#[test]
fn a_video_from_before_a_change_is_not_sent() {
    let presses = Step::Do(action::Action::Press(ControlId(5)));
    // It goes on without the video, and Mara would get a message about nothing.
    let mut desk = desk([
        vec![pastes()],
        vec![presses],
        vec![Step::Done("Mara has the video.".into())],
    ]);
    let making = desk.makes(Making::done());
    let tools = desk.tools.clone();
    let thinks = tools.0.thinking.lock().unwrap();
    desk.wants(AboutVideo::Send(WISH.into(), id()));
    until("a question to the AI", || {
        (desk.asked_the_ai() > 0).then_some(())
    });
    making.is_outdated.store(true, Ordering::SeqCst);
    drop(thinks);
    let text = says(desk.next());
    assert!(text.contains("did not send the old one"), "{text}");
    assert!(text.contains("Say it again"), "{text}");
    assert_eq!(desk.counts(), [1, 0, 1]);
    assert_eq!(*desk.tools.0.pressed.lock().unwrap(), 0);
}

/// The window for cutting is still there while the file is made. Then nobody is taken out of theirs only to hear that.
#[test]
fn whoever_goes_on_cutting_stays_where_they_are() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    desk.wants(AboutVideo::Insert(id()));
    desk.waits_for("Getting the video ready, 0 percent");
    desk.goes_away(true);
    making.is_outdated.store(true, Ordering::SeqCst);
    making.ends();
    let text = says(desk.next());
    assert!(text.contains("You changed the video meanwhile"), "{text}");
    assert_eq!(desk.counts(), [0, 0, 0]);
    assert!(desk.is_away());
}

/// That takes minutes, and nobody waits for them to hear it.
#[test]
fn where_it_cannot_go_is_said_before_the_file_is_made() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    *desk.tools.0.has_no_place.lock().unwrap() = true;
    let text = says(desk.inserts_video());
    assert!(text.contains("no place for the video"), "{text}");
    assert_eq!(*making.of.lock().unwrap(), None, "nothing was begun");
}

/// They may have told openctrl to stay out of that app while the file was made.
#[test]
fn it_goes_by_the_rules_of_the_moment_in_which_it_is_pasted() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    desk.wants(AboutVideo::Insert(id()));
    desk.waits_for("Getting the video ready, 0 percent");
    *desk.tools.0.unreadable.lock().unwrap() = true;
    making.ends();
    assert!(says(desk.next()).starts_with("I can’t read your settings"));
    assert_eq!(desk.counts(), [0, 0, 0]);
}

/// Another window for cutting can be open beside the app.
#[test]
fn a_video_from_before_a_change_is_not_inserted() {
    let mut desk = desk([]);
    let making = desk.makes(Making::done());
    making.is_outdated.store(true, Ordering::SeqCst);
    let text = says(desk.inserts_video());
    assert!(text.contains("You changed the video meanwhile"), "{text}");
    assert_eq!(desk.tools.0.board.pasted.load(Ordering::SeqCst), 0);
}

#[test]
fn whoever_has_no_ai_waits_for_nothing() {
    let mut desk = desk([]);
    let making = desk.makes(Making::begun());
    *desk.tools.0.no_ai.lock().unwrap() = true;
    assert!(says(desk.sends_video()).starts_with("This needs an AI"));
    assert_eq!(*making.of.lock().unwrap(), None, "nothing was begun");
}

#[test]
fn without_the_stop_keys_nothing_is_made_and_nothing_pasted() {
    let mut desk = desk([]);
    let making = desk.makes(Making::done());
    *desk.tools.0.cannot_stop.lock().unwrap() = true;
    assert!(matches!(desk.inserts_video(), Scene::Problem { .. }));
    assert_eq!(*making.of.lock().unwrap(), None);
    assert_eq!(desk.counts(), [0, 0, 0]);
}
