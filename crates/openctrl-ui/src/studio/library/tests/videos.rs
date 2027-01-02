//! Videos in the library: each thing by voice and with the mouse, as with pictures.

use super::*;
use crate::engine::AboutVideo;
use crate::film::FilmWindow;
use crate::studio::SaveFilm;
use openctrl_core::film::Format;

fn how_to_book() -> Id {
    some()[2].id.clone()
}

/// What was asked for about videos since this was called last.
fn films(library: &Library) -> Vec<String> {
    std::mem::take(&mut *library.desk.films.did.lock().unwrap())
}

fn film_is_open(library: &Library) -> bool {
    let mut all = library.cx.windows().into_iter();
    all.any(|it| it.downcast::<FilmWindow>().is_some())
}

fn sent(library: &Library) -> Vec<AboutVideo> {
    library.desk.engine.videos.take()
}

/// From everywhere, and never in the editor for pictures.
#[gpui::test]
fn a_video_opens_in_the_window_for_cutting(cx: &mut TestAppContext) {
    let ways: [fn(&mut Library); 4] = [
        |library| library.hears("open number 3"),
        |library| library.double_click("card 2"),
        |library| {
            library.click("card 2");
            library.keys("enter");
        },
        |library| {
            asks(&library.desk, "open my last video", &mut library.cx);
        },
    ];
    for way in ways {
        let mut library = Library::new(cx);
        way(&mut library);
        assert_eq!(films(&library), [format!("open {}", how_to_book())]);
        assert!(film_is_open(&library));
        let mut all = library.cx.windows().into_iter();
        assert!(!all.any(|it| it.downcast::<PhotoWindow>().is_some()));
        for window in cx.windows() {
            let _ = window.update(cx, |_, window, _| window.remove_window());
        }
    }
}

#[gpui::test]
fn a_video_is_copied_saved_and_handed_on(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("copy number 3");
    assert_eq!(films(&library), ["copy"]);
    library.hears("save number 3 as a GIF");
    library.hears("save it as my lesson");
    library.hears("save it");
    assert_eq!(films(&library), ["save"; 3]);
    let how = |name: Option<&str>, format| {
        let name = name.map(str::to_owned);
        let how = SaveFilm {
            name,
            format,
            ..SaveFilm::default()
        };
        (how_to_book(), how)
    };
    assert_eq!(
        library.desk.films.saved.lock().unwrap()[..],
        [
            how(None, Format::Gif),
            how(Some("my lesson"), Format::Mp4),
            how(None, Format::Mp4)
        ]
    );
    library.hears("insert it");
    assert!(matches!(&sent(&library)[..], [AboutVideo::Insert(id)] if *id == how_to_book()));
    library.hears("send number 3 to Mara");
    let [AboutVideo::Send(wish, id)] = &sent(&library)[..] else {
        panic!("nobody gets it");
    };
    assert_eq!(
        (wish.words.as_str(), id),
        ("send it to Mara", &how_to_book())
    );
    assert!(library.did().is_empty(), "nothing went the way of pictures");
}

#[gpui::test]
fn what_only_pictures_can_is_said(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    for (words, why) in [
        ("print number 3", "cannot be printed"),
        ("save number 3 as a PDF", "“save it as a GIF”"),
        ("forget the original of number 3", "only with pictures"),
        ("save number 1 as a GIF", "Only a video"),
    ] {
        library.hears(words);
        assert!(library.line().contains(why), "{words}: {}", library.line());
    }
    assert!(films(&library).is_empty() && library.did().is_empty());
}

/// Each in its own way, and nothing is left out.
#[gpui::test]
fn pictures_and_videos_can_be_saved_together(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("save numbers 2 and 3");
    assert_eq!(films(&library), ["save"]);
    let saved = |it: &String| it.starts_with("save");
    assert_eq!(library.did().into_iter().filter(saved).count(), 1);
}

/// The whole recording goes into the trash, and its window before.
#[gpui::test]
fn a_video_is_deleted_and_comes_back(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("open number 3");
    library.hears("delete number 3");
    assert!(!film_is_open(&library));
    assert_eq!(library.desk.films.played.lock().closed, 2);
    assert_eq!(library.numbered().len(), 6);
    library.hears("undo");
    assert_eq!(library.numbered().len(), 7);
}

#[gpui::test]
fn the_menu_has_what_videos_can(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.right_click("card 2");
    library.click("Save as a GIF");
    assert_eq!(
        library.desk.films.saved.lock().unwrap()[0].1.format,
        Format::Gif
    );
    library.right_click("card 2");
    library.click("Insert");
    assert!(matches!(&sent(&library)[..], [AboutVideo::Insert(_)]));
    library.right_click("card 2");
    assert!(library.cx.debug_bounds("Print").is_none());
    library.keys("escape");
    library.right_click("card 0");
    assert!(library.cx.debug_bounds("Save as a GIF").is_none());
}

#[gpui::test]
fn videos_are_found_by_what_people_say(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    for words in ["only videos", "the video with the browser from yesterday"] {
        library.hears(words);
        assert_eq!(library.numbered()[0], "How to book", "{words}");
    }
    library.hears("only videos");
    assert_eq!(library.numbered().len(), 1);
}

/// What was done with it last is not written down yet.
#[gpui::test]
fn a_video_is_used_as_it_was_left(cx: &mut TestAppContext) {
    let mut library = Library::new(cx);
    library.hears("open number 3");
    library.desk.films.is_full.store(true, Ordering::Relaxed);
    library
        .desk
        .hears("cut from 12 to 18 seconds", &mut library.cx);
    films(&library);
    for words in ["copy number 3", "copy the words of number 3"] {
        library.hears_by_itself(words);
        assert!(library.line().contains("what you have hidden"), "{words}");
        library
            .desk
            .studio
            .update(&mut library.cx, |it, cx| it.says("", cx));
    }
    library.desk.films.is_full.store(false, Ordering::Relaxed);
    films(&library);
    library.hears_by_itself("copy number 3");
    assert_eq!(films(&library), ["keep 1 cuts", "copy"]);
}
