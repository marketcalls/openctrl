//! From the first word until the recording is where it belongs, however it ends.

use super::desk::{Studio, ended, has_videos, notes, until, with_my_voice};
use super::*;
use openctrl_core::film::{End, Recording};
use openctrl_ui::{Pictures, Unfinished};
use std::fs;

#[test]
fn a_recording_is_in_the_library_as_soon_as_it_is_over() {
    if !has_videos() {
        return;
    }
    let mut studio = Studio::new("library");
    let film = studio.begin(&with_my_voice());
    let sign = studio.sign.try_recv().unwrap();
    assert!(Arc::ptr_eq(&sign, &film), "the sign has it at once");
    assert_eq!(film.record().what, What::App("Notes".into()));
    until("half a second", || {
        (film.state().length >= Millis(500)).then_some(())
    });
    assert!(film.became().is_none() && studio.cards().is_empty());
    film.stop();
    let Became::Kept { id, length, end } = ended(&*film) else {
        panic!("{:?}", film.became());
    };
    assert_eq!(end, End::Stopped);
    assert!(length >= Millis(400), "{length}");
    let card = studio.entry_of(&id);
    assert_eq!(card.kind, openctrl_core::album::Kind::Video);
    assert!((card.seconds - length.0 as f32 / 1_000.0).abs() < 0.1);
    assert!(!card.is_saved && !card.app.is_empty(), "{card:?}");
    assert!(studio.store.small(&id).is_some());
    // It is still the last one, and another one can begin.
    assert!(studio.films.running().unwrap().became().is_some());
    studio.begin(&notes()).stop();
}

/// Somebody says "openctrl, open my mail", and the window that is recorded closes. It takes a moment to understand them, and by then the
/// recording is in the library.
#[test]
fn a_command_right_before_the_end_is_cut_out_too() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("late-command");
    let films = [(); 2].map(|()| {
        let film = studio.begin(&with_my_voice());
        until("something is recorded", || {
            (film.state().length >= Millis(900)).then_some(())
        });
        let stopped = Instant::now();
        film.stop();
        let Became::Kept { id, .. } = ended(&*film) else {
            panic!("{:?}", film.became());
        };
        (film, id, stopped)
    });
    let lengths = |id: &Id| {
        let (entry, recording) = studio.store.video(id).unwrap();
        let cuts = recording.changes().unwrap().cuts(&recording.recorded);
        let all = Duration::from(recording.recorded.length);
        (
            entry.seconds,
            cuts.length().as_secs_f32(),
            all.as_secs_f32(),
        )
    };
    let is_cut = |id: &Id| {
        let (_, finished, all) = lengths(id);
        finished < all
    };
    let [(film, id, _), (_, changed_id, _)] = &films;
    let now = Instant::now();
    film.own_command(now, now + Duration::from_secs(1));
    assert!(!is_cut(id), "that was after the end");
    // The person has worked on this one already, and it stays as they left it.
    let changes = studio.store.video(changed_id).unwrap().1.changes().unwrap();
    let kept = studio
        .films
        .keep_changes(changed_id, &changes, &Steps::default());
    kept.unwrap();
    for (film, _, stopped) in films.iter().rev() {
        film.own_command(*stopped - Duration::from_millis(400), now);
    }
    until("the command is cut out", || is_cut(id).then_some(()));
    let (in_library, finished, _) = lengths(id);
    assert!((in_library - finished).abs() < 0.01, "{in_library}");
    assert!(!is_cut(changed_id));
}

#[test]
fn what_is_thrown_away_comes_back_whole() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("thrown-away");
    let film = studio.begin(&notes());
    until("something is recorded", || {
        (film.state().length >= Millis(400)).then_some(())
    });
    film.throw_away();
    let Became::ThrownAway(deletion) = ended(&*film) else {
        panic!("{:?}", film.became());
    };
    assert_eq!(deletion.told, "The video is deleted");
    assert!(studio.cards().is_empty());
    let back = studio.store.bring_back(deletion.number);
    assert_eq!(back.told.unwrap(), "The video is back");
    let id = &studio.cards()[0].id;
    studio.films.open(id).unwrap().into_files().close();
}

/// In the trash of the system, as soon as nobody can say "undo" any more.
#[test]
fn what_is_thrown_away_ends_in_the_trash() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("trash");
    let id = studio.video();
    studio.store.delete(&[id]).unwrap();
    let trash = studio.room.desk.place("Trash");
    let in_trash = || fs::read_dir(&trash).unwrap().count();
    assert_eq!(in_trash(), 0);
    studio.store.ends();
    assert_eq!(in_trash(), 1);
    // And also if openctrl had no time for it.
    let id = studio.video();
    studio.store.delete(&[id]).unwrap();
    let studio = studio.again();
    assert_eq!(studio.films.unfinished(), []);
    assert_eq!(in_trash(), 2);
}

#[test]
fn whatever_ends_it_it_is_kept() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("ends");
    let runs = || {
        let film = studio.begin(&notes());
        until("something is recorded", || {
            (film.state().length >= Millis(300)).then_some(())
        });
        film
    };
    let film = runs();
    studio.desk.keys.lock().unwrap().as_ref().unwrap().stop();
    assert!(matches!(ended(&*film), Became::Kept { .. }), "Esc twice");
    // openctrl ends, and waits until nothing is half done.
    let film = runs();
    studio.films.ends();
    assert!(matches!(ended(&*film), Became::Kept { .. }));
    assert_eq!(studio.cards().len(), 2);
    studio.films.ends();
}

/// Whoever explains something goes on then, and that is no command. Whoever ended it themselves speaks to openctrl.
#[test]
fn it_knows_whether_the_person_ended_it() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("unnoticed");
    let ends = |end: &dyn Fn(&dyn RunningFilm)| {
        let film = studio.begin(&with_my_voice());
        until("something is recorded", || {
            (film.state().length >= Millis(300)).then_some(())
        });
        assert_eq!(film.unnoticed(), None, "it still runs");
        end(&*film);
        ended(&*film);
        film.unnoticed().is_some()
    };
    assert!(!ends(&|film| film.stop()));
    assert!(!ends(&|film| film.throw_away()));
    // Its sign has gone, or a loudspeaker may have said "stop".
    let not_by_them = |film: &dyn RunningFilm| {
        film.set_unnoticed(Some(Instant::now()));
        film.stop();
    };
    assert!(ends(&not_by_them));
    assert!(ends(&|_| studio.desk.made_up.close_what_is_recorded()));
}

/// Otherwise the sign would promise something that does nothing.
#[test]
fn the_sign_speaks_of_the_keys_only_if_openctrl_sees_them() {
    if !has_videos() {
        return;
    }
    for has_no_keys in [false, true] {
        let studio = Studio::new(&format!("sees-keys-{has_no_keys}"));
        let has = &studio.desk.has_no_keys;
        has.store(has_no_keys, std::sync::atomic::Ordering::Relaxed);
        let film = studio.begin(&notes());
        until("something is recorded", || {
            (film.state().length >= Millis(300)).then_some(())
        });
        if !has_no_keys {
            until("it knows the keys", || {
                film.stops_with_escape().then_some(())
            });
        }
        assert_eq!(film.stops_with_escape(), !has_no_keys);
        film.stop();
        ended(&*film);
    }
}

#[test]
fn nothing_is_left_of_one_that_never_began() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("countdown");
    let record = Record {
        wait: std::time::Duration::from_secs(60),
        ..notes()
    };
    let film = studio.begin(&record);
    film.stop();
    assert_eq!(ended(&*film), Became::Nothing(None));
    assert!(studio.cards().is_empty());
    assert!(Recording::all(studio.store.recordings().all()).is_empty());
}

/// An app that the person hides now is out of the picture at once.
#[test]
fn a_recording_hears_of_new_rules() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("rules");
    let film = studio.begin(&notes());
    let rules = Rules {
        hidden: vec!["org.example.bank".into()],
        ..Rules::default()
    };
    film.set_rules(&rules);
    until("the recorder knows the new rules", || {
        let now = studio.desk.made_up.rules()?;
        (now.hidden == rules.hidden).then_some(())
    });
    film.stop();
    ended(&*film);
}

#[test]
fn a_recording_that_a_crash_left_behind_is_told_once() {
    if !has_videos() {
        return;
    }
    let studio = Studio::new("crash");
    let id = studio.video();
    let (_, mut recording) = studio.store.video(&id).unwrap();
    recording.recorded.end = None;
    recording.recorded.length = Millis(0);
    recording.write().unwrap();
    // The library never heard of it.
    fs::remove_dir_all(studio.room.folder.join("pictures")).unwrap();
    let studio = studio.again();
    let unfinished = studio.films.unfinished();
    let [Unfinished::Recording(id)] = &unfinished[..] else {
        panic!("{unfinished:?}");
    };
    assert!(studio.entry_of(id).seconds > 0.3);
    assert_eq!(studio.films.unfinished(), []);
    assert_eq!(studio.again().films.unfinished(), []);
}
