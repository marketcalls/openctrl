//! What is made of a video, and that nothing that is hidden gets out with it.

use super::desk::{Studio, has_videos, made, until};
use super::*;
use crate::pictures::tests::desk::is_near;
use openctrl_core::editor::Area;
use openctrl_core::film::{Format, Part};
use openctrl_core::private_file::rename;
use openctrl_picture::Pixmap;
use openctrl_ui::{Made, Pictures, Saving};
use std::fs;
use std::path::Path;

const MP4: SaveFilm = SaveFilm {
    name: None,
    format: Format::Mp4,
    size: openctrl_core::film::Size::Usual,
};
const BLACK: [u8; 3] = [0, 0, 0];

fn done(saving: Result<Arc<dyn Saving>, String>) -> String {
    match made(&*saving.unwrap_or_else(|why| panic!("{why}"))) {
        Made::Done(Ok(told)) => told,
        other => panic!("{other:?}"),
    }
}

fn changes_of(studio: &Studio, id: &Id) -> Changes {
    studio.store.video(id).unwrap().1.changes().unwrap()
}

/// As the window for cutting does it after each step.
fn change(studio: &Studio, id: &Id, change: impl FnOnce(&mut Changes)) {
    let mut changes = changes_of(studio, id);
    change(&mut changes);
    let steps = Steps::default();
    studio.films.keep_changes(id, &changes, &steps).unwrap();
}

/// All of the picture, from the beginning to the end.
fn hide_all(changes: &mut Changes) {
    let all = Area {
        x: 0.0,
        y: 0.0,
        width: 10_000.0,
        height: 10_000.0,
    };
    changes.hide(all, Part::between(Millis(0), Millis(600_000)));
}

/// The color in the middle.
fn middle(picture: &Pixmap) -> [u8; 3] {
    let pixel = picture.pixel(picture.width() / 2, picture.height() / 2);
    let pixel = pixel.unwrap();
    [pixel.red(), pixel.green(), pixel.blue()]
}

fn is_black(file: &Path) -> bool {
    is_near(middle(&desk::picture_of(file)), BLACK)
}

#[test]
fn a_saved_video_is_copied_as_long_as_it_looks_the_same() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("save");
    let id = studio.video();
    let told = done(studio.films.save(&id, &MP4));
    let [file] = &studio.files(0)[..] else {
        panic!("{:?}", studio.files(0));
    };
    assert!(
        file.ends_with(".mp4") && told.contains("Saved as"),
        "{told}"
    );
    let card = studio.entry_of(&id);
    assert!(card.is_saved && file.starts_with(&card.name), "{card:?}");
    let saved = studio.desk.places[0].join(file);
    assert!(!is_black(&saved));
    let copied = || studio.desk.copied.lock().unwrap().last().unwrap().clone();
    assert_eq!(done(studio.films.copy(&id)), "Copied");
    assert_eq!(copied(), saved, "nobody needs another one");

    change(&studio, &id, hide_all);
    assert_eq!(done(studio.films.copy(&id)), "Copied");
    let copy = copied();
    assert_ne!(copy, saved);
    assert!(is_black(&copy));
    done(studio.films.copy(&id));
    assert_eq!(copied(), copy, "it is there already");
    change(&studio, &id, |changes| changes.hidden = Default::default());
    assert!(!copy.exists());

    // The person keeps both files, and the library knows the new one.
    done(studio.films.save(&id, &MP4));
    assert_eq!(studio.files(0).len(), 2);
    done(studio.films.copy(&id));
    assert!(copied().starts_with(&studio.desk.places[0]) && copied() != saved);
}

#[test]
fn what_is_hidden_is_in_no_picture_and_no_words() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("hidden");
    studio
        .room
        .desk
        .on_a_ground
        .lock()
        .unwrap()
        .push(("Code 4711", whole(), [0, 200, 0]));
    let id = studio.video();
    let at = Millis(200);
    let (entry, recording) = studio.store.video(&id).unwrap();
    assert!(!recording.recorded.title.is_empty());
    assert_eq!(entry.title, recording.recorded.title);
    let before = changes_of(&studio, &id);
    let words = |changes: &Changes| studio.films.read(&id, changes, at).unwrap().len();
    assert_eq!(words(&before), 1);
    assert!(!is_near(middle(&studio.store.small(&id).unwrap()), BLACK));

    change(&studio, &id, hide_all);
    assert_eq!(words(&changes_of(&studio, &id)), 0);
    assert!(is_near(middle(&studio.store.small(&id).unwrap()), BLACK));
    let studio = studio.again();
    assert!(is_near(middle(&studio.store.small(&id).unwrap()), BLACK));
    assert_eq!(studio.store.video(&id).unwrap().0.title, "");
    let picture = studio.films.as_picture(&id, at).unwrap();
    let card = studio.entry_of(&picture);
    assert_eq!(card.kind, openctrl_core::album::Kind::Picture);
    assert_eq!(card.name, studio.entry_of(&id).app);
    let sheet = studio.store.open(&picture).unwrap();
    assert!(is_near(middle(&sheet.ground), BLACK) && sheet.things.is_empty());
    let kept = studio.room.kept();
    let secret = recording.recorded.title.as_bytes();
    let has_it = |bytes: &[u8]| bytes.windows(secret.len()).any(|it| it == secret);
    let who = kept.iter().filter(|it| has_it(&it.1)).map(|it| &it.0);
    let who: Vec<_> = who.collect();
    assert!(
        who.iter().all(|it| it.ends_with("recording.json")),
        "{who:?}"
    );
}

/// In points of the made-up picture.
fn whole() -> openctrl_core::screen::Place {
    openctrl_core::screen::Place {
        x: 0.0,
        y: 0.0,
        width: 20.0,
        height: 20.0,
    }
}

#[test]
fn a_file_goes_to_the_next_place_if_the_first_does_not_take_it() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("places");
    let id = studio.video();
    let gone = &studio.desk.places[0];
    fs::remove_dir(gone).unwrap();
    let how = SaveFilm {
        name: Some("Our cabin".into()),
        ..MP4
    };
    let told = done(studio.films.save(&id, &how));
    assert!(told.contains("folder for videos did not take it"), "{told}");
    assert_eq!(studio.files(1), ["Our cabin.mp4"]);
    fs::remove_dir_all(&studio.desk.places[1]).unwrap();
    let saving = studio.films.save(&id, &how).unwrap();
    let Made::Done(Err(why)) = made(&*saving) else {
        panic!("there is no place for it");
    };
    assert!(why.ends_with(['.', '”']), "{why}");
}

#[test]
fn nothing_is_left_of_a_file_that_nobody_wants_any_more() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("stop");
    let id = studio.video();
    let saving = studio.films.save(&id, &MP4).unwrap();
    saving.stop();
    match made(&*saving) {
        Made::Stopped => assert!(studio.files(0).is_empty()),
        // It was finished before.
        other => assert!(matches!(other, Made::Done(Ok(_))), "{other:?}"),
    }
    let all = studio.room.everything();
    assert!(!all.iter().any(|it| it.0.ends_with(".part")));
}

#[test]
fn a_video_is_deleted_with_all_that_belongs_to_it() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("delete");
    let id = studio.video();
    done(studio.films.save(&id, &MP4));
    let before = (studio.cards(), studio.files(0));
    let recording = studio.store.video(&id).unwrap().1;
    let picture = crate::pictures::tests::desk::taken();
    let picture = studio.store.keep(&picture).unwrap();
    let deletion = studio.store.delete(&[id.clone(), picture]).unwrap();
    assert_eq!(deletion.told, "2 pictures and videos are deleted");
    assert!(studio.cards().is_empty() && studio.files(0).is_empty());
    assert!(!recording.folder().exists() && studio.store.small(&id).is_none());
    assert!(studio.films.open(&id).is_err() && studio.films.copy(&id).is_err());
    let back = studio.store.bring_back(deletion.number);
    assert_eq!(back.told.unwrap(), "2 pictures and videos are back");
    assert!(studio.cards().contains(&before.0[0]));
    assert_eq!(studio.files(0), before.1);
    assert!(studio.store.small(&id).is_some());
    studio.films.open(&id).unwrap().into_files().close();
}

/// The engine lends the clipboard to it by itself, and gives back what the person had there.
#[test]
fn a_file_for_an_app_is_no_copy_on_the_clipboard() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("for-an-app");
    let id = studio.video();
    let for_an_app = || {
        let making = studio.films.for_an_app(&id).unwrap();
        done(Ok(making.clone()));
        making.file().unwrap()
    };
    let copied = || std::mem::take(&mut *studio.desk.copied.lock().unwrap());
    let file = for_an_app();
    assert!(!is_black(&file) && copied().is_empty());
    assert_eq!(for_an_app(), file, "it is there already");
    done(studio.films.copy(&id));
    assert_eq!(
        copied()[..],
        *std::slice::from_ref(&file),
        "“copy it” means the same one"
    );
    change(&studio, &id, hide_all);
    assert!(!file.exists());
    let file = for_an_app();
    assert!(is_black(&file));

    done(studio.films.save(&id, &MP4));
    let saved = for_an_app();
    assert!(saved.starts_with(&studio.desk.places[0]), "{saved:?}");
    assert!(copied().is_empty());
}

/// Whichever comes first. The other one is said while it is being made, or just after that.
#[test]
fn what_is_made_for_an_app_can_be_copied_as_well() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("for-both");
    let id = studio.video();
    for is_first in [true, false] {
        let app = is_first.then(|| studio.films.for_an_app(&id).unwrap());
        done(studio.films.copy(&id));
        let app = app.unwrap_or_else(|| studio.films.for_an_app(&id).unwrap());
        done(Ok(app.clone()));
        let copied = std::mem::take(&mut *studio.desk.copied.lock().unwrap());
        assert_eq!(copied, [app.file().unwrap()]);
        change(&studio, &id, |it| it.hidden = Default::default());
    }
}

/// It says how long it may be. Then only the file of the person is left, and that is enough to show and to copy it.
#[test]
fn a_recording_goes_a_month_after_its_video_was_saved() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("month");
    let (saved, never_saved) = (studio.video(), studio.video());
    done(studio.films.save(&saved, &MP4));
    let folder = studio.store.video(&saved).unwrap().1;
    let small = middle(&studio.store.small(&saved).unwrap());
    *studio.room.desk.now.lock().unwrap() = [2027, 1, 20, 9, 0, 0];
    studio.store.rests();
    assert!(folder.folder().exists());
    *studio.room.desk.now.lock().unwrap() = [2027, 3, 1, 9, 0, 0];
    studio
        .films
        .open(&never_saved)
        .unwrap()
        .into_files()
        .close();
    studio.store.rests();
    assert!(!folder.folder().exists());
    studio
        .films
        .open(&never_saved)
        .unwrap()
        .into_files()
        .close();
    let why = studio.films.open(&saved).err().unwrap();
    assert!(why.contains("you had saved it"), "{why}");
    done(studio.films.copy(&saved));
    assert_eq!(studio.desk.copied.lock().unwrap().len(), 1);
    assert!(is_near(middle(&studio.store.small(&saved).unwrap()), small));
    let studio = studio.again();
    assert!(is_near(middle(&studio.store.small(&saved).unwrap()), small));
}

/// Then the recording is the only one that shows the video, and nobody can bring it back.
#[test]
fn a_recording_stays_if_its_saved_file_is_not_there_any_more() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("deleted-file");
    let on_day = |day| *studio.room.desk.now.lock().unwrap() = [2027, 3, day, 9, 0, 0];
    let videos = studio.desk.places[0].clone();
    let saves = || {
        let id = studio.video();
        done(studio.films.save(&id, &MP4));
        let file = studio.store.file_as_it_looks(&id).unwrap();
        (id, file)
    };
    let [
        (deleted, mp4),
        (renamed, old_name),
        (in_time, goes_now),
        (away, _),
    ] = std::array::from_fn(|_| saves());
    fs::remove_file(mp4).unwrap();
    let new_name = videos.join("How to book.mp4");
    rename(&old_name, &new_name).unwrap();
    let is_there = |id: &Id| studio.store.video(id).is_ok();

    // The disk with the videos is not connected.
    let elsewhere = studio.room.desk.place("Elsewhere");
    rename(&videos, &elsewhere).unwrap();
    on_day(1);
    studio.store.rests();
    for id in [&deleted, &renamed, &in_time, &away] {
        assert!(is_there(id));
    }
    rename(&elsewhere, &videos).unwrap();

    // One of them goes while openctrl makes the small picture that is to stay.
    let goes_now = Mutex::new(Some(goes_now));
    *studio.room.desk.after_a_look.lock().unwrap() = Some(Box::new(move |saved| {
        let mut file = goes_now.lock().unwrap();
        if file.as_deref() == Some(&*saved.file) {
            fs::remove_file(file.take().unwrap()).unwrap();
        }
    }));
    on_day(2);
    studio.store.rests();
    assert!(is_there(&deleted) && is_there(&in_time));
    studio.films.open(&deleted).unwrap().into_files().close();
    assert!(!is_there(&renamed) && !is_there(&away));
    done(studio.films.copy(&renamed));
    let copied = studio.desk.copied.lock().unwrap();
    assert_eq!(copied.last(), Some(&new_name));
}

#[test]
fn lost_changes_are_told_before_anything_is_shown() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("lost");
    let id = studio.video();
    change(&studio, &id, hide_all);
    let recording = studio.store.video(&id).unwrap().1;
    fs::write(recording.folder().join("changes.json"), b"{").unwrap();
    let studio = studio.again();
    let why = studio.films.open(&id).err().unwrap();
    assert!(why.contains("hidden") && why.contains("once more"), "{why}");
    assert!(studio.films.copy(&id).is_err() && studio.films.save(&id, &MP4).is_err());
    assert!(studio.store.small(&id).is_none());
    let cut = studio.films.open(&id).unwrap();
    assert!(cut.changes.hidden.is_empty());
    cut.into_files().close();
    done(studio.films.copy(&id));
}

#[test]
fn a_gif_does_not_stand_for_the_whole_video() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("gif");
    let id = studio.video();
    let gif = SaveFilm {
        format: Format::Gif,
        ..MP4
    };
    let large = studio.films.how_large(&id, &gif).unwrap();
    assert!(large.ends_with("MB"), "{large}");
    done(studio.films.save(&id, &gif));
    assert!(studio.files(0)[0].ends_with(".gif"));
    assert!(studio.store.file_as_it_looks(&id).is_none());
    done(studio.films.save(&id, &MP4));
    let mp4 = studio.store.file_as_it_looks(&id).unwrap();
    done(studio.films.save(&id, &gif));
    assert_eq!(studio.store.file_as_it_looks(&id), Some(mp4));
}

/// The timeline and the player show what the window gets, and nothing of it stays open.
#[test]
fn the_window_gets_everything_that_it_shows() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("window");
    let id = studio.video();
    let mut cut = studio.films.open(&id).unwrap();
    assert_eq!(cut.recorded.app, studio.entry_of(&id).app);
    let strip = until("the timeline", || {
        let now = cut.strip.now();
        now.is_complete.then_some(now)
    });
    assert!(Arc::ptr_eq(&strip, &cut.strip.now()), "nothing is new");
    assert!(cut.strip.picture(0, &cut.changes).is_some());
    let frame = until("a picture", || cut.player.picture());
    assert_eq!(
        frame.pixels.len(),
        (frame.width * frame.height * 4) as usize
    );
    assert!(!cut.player.plays() && cut.player.trouble().is_none());
    cut.into_files().close();
    studio.store.delete(&[id]).unwrap();
}

/// The engine holds the file while the AI thinks, and asks once more before the key that pastes it.
#[test]
fn a_file_for_an_app_knows_that_the_video_was_changed() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("changed-since");
    let id = studio.video();
    let file = || {
        let saving = studio.films.for_an_app(&id).unwrap();
        assert!(matches!(made(&*saving), Made::Done(Ok(_))));
        saving
    };
    let of_recording = file();
    assert!(!of_recording.is_outdated());
    change(&studio, &id, hide_all);
    assert!(of_recording.is_outdated());

    done(studio.films.save(&id, &MP4));
    let saved = file();
    assert!(saved.file().unwrap().starts_with(&studio.desk.places[0]));
    assert!(!saved.is_outdated());
    let before = changes_of(&studio, &id);
    change(&studio, &id, |changes| changes.hidden = Default::default());
    assert!(saved.is_outdated());
    change(&studio, &id, |changes| *changes = before);
    assert!(!saved.is_outdated(), "they took the change back");
    studio.store.delete(&[id.clone()]).unwrap();
    assert!(saved.is_outdated(), "it is not there any more");
}

#[test]
fn a_change_ends_the_copy_that_is_from_before() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("outdated");
    let id = studio.video();
    let copy = studio.films.copy(&id).unwrap();
    change(&studio, &id, hide_all);
    let told = made(&*copy);
    let was_finished = matches!(&told, Made::Done(Ok(_)));
    assert!(was_finished || matches!(&told, Made::Done(Err(why)) if why.contains("copy it")));
    let copied = std::mem::take(&mut *studio.desk.copied.lock().unwrap());
    assert!(copied.iter().all(|it| !it.exists()), "it shows too much");
    done(studio.films.copy(&id));
    let copied = studio.desk.copied.lock().unwrap();
    assert!(is_black(&copied[0]));
}
