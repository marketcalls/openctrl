//! Orders that have nothing to do with the picture, the video or the library in front. They go to the engine as they were said, and no AI
//! for the picture or for the video is asked about them first.

use super::*;
use openctrl_core::ForStudio;
use openctrl_core::album::{Id, read};
use openctrl_core::preset::{Way, What as OfWay};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Front {
    Picture,
    Video,
    Library,
}

fn with(front: Front, cx: &mut TestAppContext) -> Desk {
    // The bar of the one before would hear the words.
    for window in cx.windows() {
        let _ = cx.update_window(window, |_, window, _| window.remove_window());
    }
    let desk = Desk::new(cx);
    match front {
        Front::Picture => {
            desk.says("take a picture", cx);
            desk.engine_shows(picture(), cx);
        }
        Front::Video => {
            let video = ForStudio::Cut(Id::read("20270101-104200").unwrap());
            desk.studio.update(cx, |studio, cx| studio.opens(video, cx));
            cx.run_until_parked();
        }
        Front::Library => {
            for _ in 0..3 {
                desk.pictures.keep(&taken()).unwrap();
            }
            desk.says("show my pictures", cx);
            let find = read("show my pictures").unwrap();
            desk.engine_shows(Scene::Studio(ForStudio::Find(find)), cx);
        }
    }
    desk.engine.submitted.take();
    desk.pictures.did();
    desk
}

/// The engine hears each of them, and nobody else does anything.
fn all_go_to_the_engine(front: Front, all: &[&str], cx: &mut TestAppContext) {
    let desk = with(front, cx);
    for words in all {
        desk.hears(words, cx);
        assert_eq!(desk.engine.submitted.take(), [*words], "{front:?}");
        let asked = desk.engine.orders.take();
        assert!(asked.is_empty(), "{front:?}, {words}: {asked:?}");
        assert!(desk.engine.sent.take().is_empty(), "{front:?}, {words}");
        let videos = desk.engine.videos.take();
        assert!(videos.is_empty(), "{front:?}, {words}: {videos:?}");
        let did = desk.pictures.did();
        let has_changed = did.iter().any(|it| it.starts_with("add"));
        assert!(!has_changed, "{front:?}, {words}: {did:?}");
    }
}

/// They were written to the picture as words to find it by, and the person heard "Done".
#[gpui::test]
fn what_is_added_to_a_list_is_no_word_for_a_picture(cx: &mut TestAppContext) {
    const SAID: [&str; 6] = [
        "शॉपिंग लिस्ट में आलू, प्याज और टमाटर जोड़ दो",
        "इस महीने का खर्चा जोड़ के बताओ, दूध 1740, सब्जी 2450, राशन 5200",
        "कैलकुलेटर खोलो, 250 में 75 जोड़ो और फिर 5 से भाग दो",
        "कल 11 बजे client के साथ meeting है, calendar में add कर दो और 10 मिनट पहले remind करना",
        "என் resume-ல last job add பண்ணணும், அப்புறம் PDF-ஆ save பண்ணு",
        "ஷாப்பிங் லிஸ்ட்ல பால் சேர்",
    ];
    for front in [Front::Picture, Front::Video, Front::Library] {
        all_go_to_the_engine(front, &SAID, cx);
    }
}

#[gpui::test]
fn a_word_for_the_picture_is_still_added_to_it(cx: &mut TestAppContext) {
    let desk = with(Front::Picture, cx);
    for words in ["इसमें tax शब्द जोड़ो", "இதில் tax என்ற வார்த்தையை சேர்"]
    {
        desk.hears(words, cx);
        let did = desk.pictures.did();
        assert!(did.contains(&"add [\"tax\"]".into()), "{words}: {did:?}");
        assert!(desk.engine.submitted.take().is_empty(), "{words}");
    }
}

/// Whoever says this wants a new one. The one that is open would go to somebody, or an AI would be asked about it that cannot take any.
#[gpui::test]
fn a_new_picture_is_not_the_one_that_is_open(cx: &mut TestAppContext) {
    const SAID: [&str; 11] = [
        "take a picture of this window",
        "Take a picture of this window and put it on slide 2",
        "take a picture of this window and send it to Mara",
        "take a picture of this window and copy it",
        "take a picture of this window and save it",
        "take a picture of this window. Put a red arrow on Save",
        "take a screenshot and send it to Mara",
        "screenshot lo aur chat pe Mara ko bhej do",
        "screenshot lo aur Mara ko bhejo",
        "इस window की photo लो और मारा को भेजो",
        "Mara ku nethu edutha photos anuppu",
    ];
    for front in [Front::Picture, Front::Video] {
        all_go_to_the_engine(front, &SAID, cx);
    }
}

/// After the first picture the editor is in front, and that is where the guide says to say this.
#[gpui::test]
fn the_names_of_ways_to_take_one_are_known_everywhere(cx: &mut TestAppContext) {
    const SAID: [&str; 7] = [
        "keep this as my report picture",
        "keep this as my lecture sound",
        "remember this way as my weekly picture",
        "take my report picture",
        "show my presets",
        "rename my report picture to weekly picture",
        "forget my report picture",
    ];
    for front in [Front::Picture, Front::Video, Front::Library] {
        let desk = with(front, cx);
        let home = desk.studio.read_with(cx, |it, _| it.preferences.clone());
        home.update(cx, |home, cx| {
            let way = Way {
                what: OfWay::Window,
                ..Way::default()
            };
            let keep = |settings: &mut openctrl_core::settings::Settings| {
                settings.presets.keep("report picture", way).unwrap();
            };
            home.change(keep, cx);
        });
        for words in SAID {
            desk.hears(words, cx);
            assert_eq!(desk.engine.submitted.take(), [words], "{front:?}");
            assert!(desk.engine.orders.take().is_empty(), "{front:?}, {words}");
            assert!(desk.engine.videos.take().is_empty(), "{front:?}, {words}");
        }
    }
}

/// A look of a mark has a name, too, and that is for the editor.
#[gpui::test]
fn the_name_of_a_look_stays_in_the_editor(cx: &mut TestAppContext) {
    let desk = with(Front::Picture, cx);
    desk.hears("draw an arrow in the middle", cx);
    desk.hears("keep this as my soft style", cx);
    assert!(desk.engine.submitted.take().is_empty());
    assert!(desk.engine.orders.take().is_empty());
}

/// Nothing stands behind "in", and openctrl ended because it looked there.
#[gpui::test]
fn a_sentence_that_stops_early_ends_nothing(cx: &mut TestAppContext) {
    for front in [Front::Picture, Front::Video, Front::Library] {
        let desk = with(front, cx);
        for words in ["put the first one back in", "draw a red dot in"] {
            desk.hears(words, cx);
            desk.says(words, cx);
        }
    }
}
