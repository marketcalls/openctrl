use super::*;
use crate::editor::{Amount, At, Corner, Side, Spot};
use crate::film::{CameraForm, CameraSize, Format, Grow, Size, Speed, Track, Use};

const VOICE: Option<Track> = Some(Track::Voice);
const COMPUTER: Option<Track> = Some(Track::Computer);

fn save(format: Format, size: Size) -> Order {
    Order::Use(Use::Save(format, size))
}

#[test]
fn a_part_is_cut_out() {
    for text in [
        "cut out from 0:12 to 0:18",
        "Cut out from twelve seconds to eighteen seconds.",
        "Cut from 0:12 to 0:18, please.",
        "can you cut out everything from 12 to 18",
        "cut from 0:12 to 0:18 out",
        "remove from twelve to eighteen seconds",
        "delete 0:12 to 0:18",
        "take out 0:12-0:18",
        "cut out between 12 and 18 seconds",
        "cut out the part from 0:12 to 0:18",
        "cut that part out from 0:12 to 0:18",
        "cat out from 0:12 to 0:18",
    ] {
        says(text, &[Order::CutOut(from_to(12, 18))]);
    }
    let between = |from, to| [Order::CutOut(Stretch::Between(from, to))];
    all(&[
        (
            "cut out from here to the second marker",
            &between(Moment::Here, Moment::Mark(2)),
        ),
        (
            "cut out from the first to the second marker",
            &between(Moment::Mark(1), Moment::Mark(2)),
        ),
        (
            "cut out everything between the two markers",
            &between(Moment::Mark(1), Moment::Mark(2)),
        ),
        (
            "cut out the next five seconds",
            &between(Moment::Here, Moment::By(5_000)),
        ),
        (
            "cut out five seconds from here",
            &between(Moment::Here, Moment::By(5_000)),
        ),
        (
            "cut out from one twenty to one thirty five",
            &between(at(80), at(95)),
        ),
        ("cut it out", &[Order::CutOut(Stretch::Chosen)]),
        ("cut out", &[Order::CutOut(Stretch::Chosen)]),
        ("cut this part out", &[Order::CutOut(Stretch::Chosen)]),
        ("delete this part", &[Order::CutOut(Stretch::Chosen)]),
    ]);
}

#[test]
fn the_start_and_the_end_are_cut_off() {
    let after = |seconds: u64| Moment::AfterStart(Millis::of_seconds(seconds));
    let before = |seconds: u64| Moment::BeforeEnd(Millis::of_seconds(seconds));
    all(&[
        ("cut off the start", &[Order::TrimStart(Moment::Here)]),
        ("trim the beginning", &[Order::TrimStart(Moment::Here)]),
        ("cut the end off", &[Order::TrimEnd(Moment::Here)]),
        (
            "cut off everything after one minute twenty",
            &[Order::TrimEnd(at(80))],
        ),
        ("cut off everything after 1:20", &[Order::TrimEnd(at(80))]),
        (
            "remove everything after this",
            &[Order::TrimEnd(Moment::Here)],
        ),
        (
            "cut off everything before 0:12",
            &[Order::TrimStart(at(12))],
        ),
        (
            "cut off everything up to the first marker",
            &[Order::TrimStart(Moment::Mark(1))],
        ),
        (
            "cut off the first five seconds",
            &[Order::TrimStart(after(5))],
        ),
        (
            "cut out the last ten seconds",
            &[Order::TrimEnd(before(10))],
        ),
        ("cut five seconds off the end", &[Order::TrimEnd(before(5))]),
        (
            "cut off half a minute at the start",
            &[Order::TrimStart(after(30))],
        ),
        (
            "cut off the start up to here",
            &[Order::TrimStart(Moment::Here)],
        ),
        ("cut off the end from 0:40", &[Order::TrimEnd(at(40))]),
        (
            "start at the second marker",
            &[Order::TrimStart(Moment::Mark(2))],
        ),
        ("let it start at 0:05", &[Order::TrimStart(at(5))]),
        (
            "the video should start here",
            &[Order::TrimStart(Moment::Here)],
        ),
        ("trim the end by five seconds", &[Order::TrimEnd(before(5))]),
        ("end at 1:20", &[Order::TrimEnd(at(80))]),
        ("the video ends here", &[Order::TrimEnd(Moment::Here)]),
        ("make it 30 seconds long", &[Order::TrimEnd(after(30))]),
        ("trim it to half a minute", &[Order::TrimEnd(after(30))]),
        ("cut it to 30 seconds", &[Order::TrimEnd(after(30))]),
        (
            "only the first 30 seconds",
            &[Order::KeepOnly(Stretch::Between(START, after(30)))],
        ),
        (
            "keep only from 0:12 to 0:18",
            &[Order::KeepOnly(from_to(12, 18))],
        ),
        ("only keep this part", &[Order::KeepOnly(Stretch::Chosen)]),
        (
            "cut out everything except from 0:12 to 0:18",
            &[Order::KeepOnly(from_to(12, 18))],
        ),
    ]);
}

#[test]
fn what_was_cut_out_comes_back() {
    let back = |back| [Order::BringBack(back)];
    all(&[
        ("bring it back", &back(Back::Last)),
        ("Bring that back, please.", &back(Back::Last)),
        ("put it back in", &back(Back::Last)),
        ("bring back what I cut out", &back(Back::Last)),
        ("undo the cut", &back(Back::Last)),
        ("bring back number 3", &back(Back::Number(3))),
        ("bring number three back", &back(Back::Number(3))),
        ("Bring back cut 12, please.", &back(Back::Number(12))),
        ("bring back cut number 2", &back(Back::Number(2))),
        ("bring back the second cut", &back(Back::Number(2))),
        ("put the first one back in", &back(Back::Number(1))),
        ("bring everything back", &back(Back::Everything)),
        ("bring back all the cuts", &back(Back::Everything)),
        (
            "bring back from 0:12 to 0:18",
            &back(Back::Part(from_to(12, 18))),
        ),
        (
            "bring back everything from 0:12 to 0:18",
            &back(Back::Part(from_to(12, 18))),
        ),
        ("bring the start back", &back(Back::Start)),
        ("bring back the end", &back(Back::End)),
        ("bring my commands back", &back(Back::OwnCommands)),
        ("bring back my commands", &back(Back::OwnCommands)),
        (
            "bring back what I said to openctrl",
            &back(Back::OwnCommands),
        ),
        ("keep my commands", &back(Back::OwnCommands)),
        ("cut my commands out again", &[Order::CutOwnCommands]),
        ("without my commands", &[Order::CutOwnCommands]),
        ("undo", &[Order::Undo(1)]),
        ("undo that", &[Order::Undo(1)]),
        ("undo the last three things", &[Order::Undo(3)]),
        ("redo", &[Order::Redo(1)]),
        ("start over", &[Order::Original]),
        ("back to the original", &[Order::Original]),
        ("on do", &[Order::Undo(1)]),
    ]);
}

/// Only then. "Bring it back" stays what it is, because that is about what was cut out.
#[test]
fn what_was_taken_back_comes_again() {
    let taken_back = Seen {
        can_redo: true,
        ..seen()
    };
    for text in ["do it again", "दोबारा करो", "திரும்ப பண்ணு"]
    {
        let expected = Said::Orders(vec![Order::Redo(1)]);
        assert_eq!(understand(text, &taken_back), expected, "{text}");
        assert_ne!(understand(text, &seen()), expected, "{text}");
    }
    let (words, now) = ("bring it back", understand("bring it back", &seen()));
    assert!(matches!(now, Said::Orders(_)));
    assert_eq!(understand(words, &taken_back), now);
}

#[test]
fn each_sound_has_its_own_loudness() {
    let louder = |track, steps| [Order::Loudness(track, Amount::Steps(steps))];
    let to = |track, percent| [Order::Loudness(track, Amount::To(percent))];
    all(&[
        ("my voice louder", &louder(VOICE, 1.0)),
        ("make my voice a bit louder", &louder(VOICE, 0.5)),
        ("turn my voice up", &louder(VOICE, 1.0)),
        ("turn up my voice a lot", &louder(VOICE, 2.0)),
        ("my voice much louder", &louder(VOICE, 2.0)),
        ("my choice louder", &louder(VOICE, 1.0)),
        ("my voice is too quiet", &louder(VOICE, 1.0)),
        ("the computer is much too loud", &louder(COMPUTER, -2.0)),
        ("the computer quieter", &louder(COMPUTER, -1.0)),
        (
            "turn the sound of the computer down a little",
            &louder(COMPUTER, -0.5),
        ),
        ("lower the computer sound", &louder(COMPUTER, -1.0)),
        ("less computer", &louder(COMPUTER, -1.0)),
        ("make the video louder", &louder(None, 1.0)),
        ("my voice to 80 percent", &to(VOICE, 80.0)),
        ("set the computer to 40%", &to(COMPUTER, 40.0)),
        ("my voice twice as loud", &to(VOICE, 200.0)),
        ("my voice back to normal", &to(VOICE, 100.0)),
    ]);
    let sound = |track, is_on| Order::Sound(track, is_on);
    all(&[
        ("mute the computer", &[sound(COMPUTER, false)]),
        ("mute my voice", &[sound(VOICE, false)]),
        ("unmute my voice", &[sound(VOICE, true)]),
        ("turn off my voice", &[sound(VOICE, false)]),
        (
            "turn the sound of the computer off",
            &[sound(COMPUTER, false)],
        ),
        ("without my voice", &[sound(VOICE, false)]),
        ("my voice back on", &[sound(VOICE, true)]),
        ("no sound at all", &[sound(None, false)]),
        ("No sound at all, please", &[sound(None, false)]),
        ("mute the video", &[sound(None, false)]),
        ("turn the sound of the video on", &[sound(None, true)]),
        (
            "only my voice",
            &[sound(VOICE, true), sound(COMPUTER, false)],
        ),
        (
            "just the computer",
            &[sound(COMPUTER, true), sound(VOICE, false)],
        ),
    ]);
}

#[test]
fn the_camera_and_the_pointer() {
    let size = |grow| Order::CameraSize(grow);
    all(&[
        (
            "the camera smaller, bottom left",
            &[size(Grow::Smaller), Order::CameraIn(Corner::BottomLeft)],
        ),
        ("the camera smaller", &[size(Grow::Smaller)]),
        ("make the camera a bit bigger", &[size(Grow::Bigger)]),
        ("make my face big", &[size(Grow::To(CameraSize::Big))]),
        (
            "the camera medium size",
            &[size(Grow::To(CameraSize::Medium))],
        ),
        (
            "put the camera in the top right corner",
            &[Order::CameraIn(Corner::TopRight)],
        ),
        (
            "move the camera to the bottom right",
            &[Order::CameraIn(Corner::BottomRight)],
        ),
        (
            "move the camera to the left",
            &[Order::CameraTo(Side::Left)],
        ),
        ("the camera up", &[Order::CameraTo(Side::Above)]),
        (
            "make the camera round",
            &[Order::CameraForm(CameraForm::Round)],
        ),
        (
            "the camera with round corners",
            &[Order::CameraForm(CameraForm::Box)],
        ),
        (
            "a small round camera",
            &[
                size(Grow::To(CameraSize::Small)),
                Order::CameraForm(CameraForm::Round),
            ],
        ),
        (
            "make the camera smaller and put it in the bottom left corner",
            &[size(Grow::Smaller), Order::CameraIn(Corner::BottomLeft)],
        ),
        ("without the camera", &[Order::Camera(false)]),
        ("hide my face", &[Order::Camera(false)]),
        ("turn the camera off", &[Order::Camera(false)]),
        ("camera off", &[Order::Camera(false)]),
        ("with the camera", &[Order::Camera(true)]),
        ("show the camera again", &[Order::Camera(true)]),
        ("bring the camera back", &[Order::Camera(true)]),
        ("hide the camera again", &[Order::Camera(false)]),
        ("without the pointer", &[Order::Pointer(false)]),
        ("hide the mouse pointer", &[Order::Pointer(false)]),
        ("remove the clicks", &[Order::Pointer(false)]),
        ("show the pointer and the clicks", &[Order::Pointer(true)]),
    ]);
}

#[test]
fn something_is_hidden_for_a_time() {
    let named = |name: &str| At::Named(name.into());
    let hide = |at, during| [Order::Hide(at, during)];
    let whole = Stretch::Everything;
    all(&[
        (
            "hide the top right corner from 0:05 to 0:20",
            &hide(At::Spot(Spot::TopRight), from_to(5, 20)),
        ),
        (
            "from 0:05 to 0:20 hide the top right corner",
            &hide(At::Spot(Spot::TopRight), from_to(5, 20)),
        ),
        (
            "hide the top right corner",
            &hide(At::Spot(Spot::TopRight), whole),
        ),
        (
            "black out the bottom left for the first ten seconds",
            &hide(
                At::Spot(Spot::BottomLeft),
                Stretch::Between(START, Moment::AfterStart(Millis(10_000))),
            ),
        ),
        ("hide the mail address", &hide(At::Private, whole)),
        (
            "hide the mail address from here on",
            &hide(At::Private, Stretch::Between(Moment::Here, END)),
        ),
        ("blur everything private", &hide(At::Private, whole)),
        (
            "hide the price after 0:20",
            &hide(named("price"), Stretch::Between(at(20), END)),
        ),
        (
            "hide \"Invoice 7\" until 0:20",
            &hide(named("Invoice 7"), Stretch::Between(START, at(20))),
        ),
        (
            "hide the price for five seconds",
            &hide(
                named("price"),
                Stretch::Between(Moment::Here, Moment::By(5_000)),
            ),
        ),
        (
            "hide the price in this part",
            &hide(named("price"), Stretch::Chosen),
        ),
        (
            "hide everything from 0:05 to 0:20",
            &hide(At::Everything, from_to(5, 20)),
        ),
        ("show it again", &[Order::ShowAgain(None)]),
        ("remove the black box", &[Order::ShowAgain(None)]),
        ("remove the second black box", &[Order::ShowAgain(Some(2))]),
        ("take box 1 away", &[Order::ShowAgain(Some(1))]),
        ("show everything again", &[Order::ShowAgain(None)]),
    ]);
}

#[test]
fn playing_and_finding_a_place() {
    all(&[
        ("play", &[Order::Play]),
        ("Play it.", &[Order::Play]),
        ("continue", &[Order::Play]),
        ("pause", &[Order::Pause]),
        ("stop", &[Order::Pause]),
        ("stop here", &[Order::Pause]),
        ("go to 0:30", &[Order::GoTo(at(30))]),
        ("go to thirty seconds", &[Order::GoTo(at(30))]),
        ("go to the 30 second mark", &[Order::GoTo(at(30))]),
        ("jump to the second marker", &[Order::GoTo(Moment::Mark(2))]),
        ("go to the last marker", &[Order::GoTo(Moment::Mark(2))]),
        ("go to the next marker", &[Order::GoTo(Moment::NextMark)]),
        ("next marker", &[Order::GoTo(Moment::NextMark)]),
        ("previous marker", &[Order::GoTo(Moment::MarkBefore)]),
        ("marker 2", &[Order::GoTo(Moment::Mark(2))]),
        ("0:30", &[Order::GoTo(at(30))]),
        ("go to the end", &[Order::GoTo(END)]),
        ("back to the start", &[Order::GoTo(START)]),
        ("back five seconds", &[Order::GoTo(Moment::By(-5_000))]),
        ("go back ten seconds", &[Order::GoTo(Moment::By(-10_000))]),
        ("five seconds back", &[Order::GoTo(Moment::By(-5_000))]),
        ("go back a little", &[Order::GoTo(Moment::By(-5_000))]),
        ("a little further", &[Order::GoTo(Moment::By(5_000))]),
        ("a bit back", &[Order::GoTo(Moment::By(-5_000))]),
        ("one picture back", &[Order::GoTo(Moment::By(-34))]),
        ("one picture further", &[Order::GoTo(Moment::By(34))]),
        ("go one frame back", &[Order::GoTo(Moment::By(-34))]),
        ("back one picture", &[Order::GoTo(Moment::By(-34))]),
        ("next frame", &[Order::GoTo(Moment::By(34))]),
        ("the previous frame", &[Order::GoTo(Moment::By(-34))]),
        ("skip ten seconds", &[Order::GoTo(Moment::By(10_000))]),
        ("forward ten seconds", &[Order::GoTo(Moment::By(10_000))]),
        ("play from the start", &[Order::GoTo(START), Order::Play]),
        ("play from 0:30", &[Order::GoTo(at(30)), Order::Play]),
        ("play again", &[Order::GoTo(START), Order::Play]),
        ("play from 0:12 to 0:18", &[Order::Listen(from_to(12, 18))]),
        (
            "play the last ten seconds",
            &[Order::Listen(Stretch::Between(
                Moment::BeforeEnd(Millis(10_000)),
                END,
            ))],
        ),
        ("listen first", &[Order::Listen(Stretch::Chosen)]),
        ("faster", &[Order::Speed(Speed::Faster)]),
        ("play it slower", &[Order::Speed(Speed::Slower)]),
        ("at double speed", &[Order::Speed(Speed::Times(2.0))]),
        ("normal speed", &[Order::Speed(Speed::Times(1.0))]),
        (
            "play it at 1.5 times speed",
            &[Order::Speed(Speed::Times(1.5))],
        ),
        ("from 0:12 to 0:18", &[Order::Choose(at(12), at(18))]),
        (
            "choose the first five seconds",
            &[Order::Choose(START, Moment::AfterStart(Millis(5_000)))],
        ),
        ("select everything", &[Order::Choose(START, END)]),
    ]);
}

/// Whatever Esc, the wheel and the keys can do here. Nobody has to reach for them.
#[test]
fn the_choice_and_the_timeline_need_no_hand() {
    for words in [
        "choose nothing",
        "Select nothing.",
        "deselect",
        "deselect it",
        "let go",
    ] {
        says(words, &[Order::LetGo]);
    }
    let zoom = |words: &str, steps| says(words, &[Order::Zoom(steps)]);
    zoom("zoom in", Some(1.0));
    zoom("zoom in two steps", Some(2.0));
    zoom("zoom in on the timeline", Some(1.0));
    zoom("closer", Some(1.0));
    zoom("Zoom out.", Some(-1.0));
    zoom("zoom out a little", Some(-0.5));
    zoom("zoom out completely", None);
    zoom("show the whole timeline", None);
    zoom("show all of it", None); // what the button says
    for (words, steps) in [
        ("ज़ूम इन करो", 1.0),
        ("zoom in karo", 1.0),
        ("ஜூம் இன் பண்ணு", 1.0),
        ("ज़ूम आउट करो", -1.0),
        ("ஜூம் அவுட் பண்ணு", -1.0),
    ] {
        zoom(words, Some(steps));
    }
}

#[test]
fn what_happens_with_the_finished_video() {
    let (mp4, gif) = (Format::Mp4, Format::Gif);
    let named = |name: &str, format, size| [Order::Use(Use::SaveAs(name.into(), format, size))];
    all(&[
        ("save it", &[save(mp4, Size::Usual)]),
        ("save", &[save(mp4, Size::Usual)]),
        ("save the video", &[save(mp4, Size::Usual)]),
        ("save it as a GIF", &[save(gif, Size::Usual)]),
        ("save as gif", &[save(gif, Size::Usual)]),
        ("save it as a moving GIF.", &[save(gif, Size::Usual)]),
        ("make a gif of it", &[save(gif, Size::Usual)]),
        ("turn it into a gif", &[save(gif, Size::Usual)]),
        ("save it as an mp4", &[save(mp4, Size::Usual)]),
        ("save it at half size", &[save(mp4, Size::Percent(50))]),
        (
            "save it as a gif at half size",
            &[save(gif, Size::Percent(50))],
        ),
        ("save it in 720p", &[save(mp4, Size::Within(1280, 720))]),
        ("save a small gif", &[save(gif, Size::SMALL_GIF)]),
        ("save it as a small gif", &[save(gif, Size::SMALL_GIF)]),
        ("save it smaller as a gif", &[save(gif, Size::SMALL_GIF)]),
        ("save a medium gif", &[save(gif, Size::MEDIUM_GIF)]),
        (
            "save it as a medium size gif",
            &[save(gif, Size::MEDIUM_GIF)],
        ),
        ("save a normal gif", &[save(gif, Size::Usual)]),
        (
            "save it as a gif in full resolution",
            &[save(gif, Size::AS_RECORDED)],
        ),
        ("save a small video", &[save(mp4, Size::Percent(50))]),
        ("save it at full size", &[save(mp4, Size::Percent(100))]),
        (
            "save it as lesson one",
            &named("lesson one", mp4, Size::Usual),
        ),
        (
            "save it as Lesson One as a gif",
            &named("Lesson One", gif, Size::Usual),
        ),
        (
            "save it as Lesson One as a small gif",
            &named("Lesson One", gif, Size::SMALL_GIF),
        ),
        (
            "save it as how to cut and glue.mp4",
            &named("how to cut and glue", mp4, Size::Usual),
        ),
        ("copy it", &[Order::Use(Use::Copy)]),
        ("copy the video", &[Order::Use(Use::Copy)]),
        ("insert it", &[Order::Use(Use::Insert)]),
        ("send", &[Order::Use(Use::Insert)]),
        ("close", &[Order::Use(Use::Close)]),
        ("this moment as a picture", &[Order::Picture(Moment::Here)]),
        (
            "save this moment as a picture",
            &[Order::Picture(Moment::Here)],
        ),
        ("save this frame", &[Order::Picture(Moment::Here)]),
        ("save this moment", &[Order::Picture(Moment::Here)]),
        ("frame", &[Order::Picture(Moment::Here)]),
        ("take a picture", &[Order::Picture(Moment::Here)]),
        ("save it as a picture", &[Order::Picture(Moment::Here)]),
        ("a picture of 0:30", &[Order::Picture(at(30))]),
        ("save 0:30 as a picture", &[Order::Picture(at(30))]),
    ]);
}

/// As a model for speech writes them, and as people correct themselves.
#[test]
fn sentences_as_they_arrive() {
    all(&[
        (
            "Cut out from 0.12 to 0.18.",
            &[Order::CutOut(from_to(12, 18))],
        ),
        ("Cut out from 12 2 18.", &[Order::CutOut(from_to(12, 18))]),
        (
            "cut out from 0:12 \u{2013} 0:18",
            &[Order::CutOut(from_to(12, 18))],
        ),
        (
            "Okay, cut out from twelve to eighteen.",
            &[Order::CutOut(from_to(12, 18))],
        ),
        (
            "Could you please cut off the start?",
            &[Order::TrimStart(Moment::Here)],
        ),
        (
            "Save it as a GIF, thank you.",
            &[save(Format::Gif, Size::Usual)],
        ),
        ("Save it as a gift.", &[save(Format::Gif, Size::Usual)]),
        (
            "My voice, louder.",
            &[Order::Loudness(VOICE, Amount::Steps(1.0))],
        ),
        (
            "Hide the top right corner, from 0:05 to 0:20.",
            &[Order::Hide(At::Spot(Spot::TopRight), from_to(5, 20))],
        ),
        (
            "The camera smaller. Bottom left.",
            &[
                Order::CameraSize(Grow::Smaller),
                Order::CameraIn(Corner::BottomLeft),
            ],
        ),
        (
            "Cut out the first 5 seconds and the last 5 seconds.",
            &[
                Order::TrimStart(Moment::AfterStart(Millis(5_000))),
                Order::TrimEnd(Moment::BeforeEnd(Millis(5_000))),
            ],
        ),
        (
            "cut out from 0:02 to 0:04 and from 0:12 to 0:18",
            &[Order::CutOut(from_to(2, 4)), Order::CutOut(from_to(12, 18))],
        ),
        (
            "go to 0:30 and cut off the end",
            &[Order::GoTo(at(30)), Order::TrimEnd(Moment::Here)],
        ),
        (
            "play it from the beginning",
            &[Order::GoTo(START), Order::Play],
        ),
        ("export it as an mp4", &[save(Format::Mp4, Size::Usual)]),
    ]);
}

#[test]
fn several_orders_in_one_sentence() {
    all(&[
        (
            "Cut out from 0:12 to 0:18 and mute the computer.",
            &[
                Order::CutOut(from_to(12, 18)),
                Order::Sound(COMPUTER, false),
            ],
        ),
        (
            "cut off the first five seconds, make my voice louder and save it as a gif",
            &[
                Order::TrimStart(Moment::AfterStart(Millis(5_000))),
                Order::Loudness(VOICE, Amount::Steps(1.0)),
                save(Format::Gif, Size::Usual),
            ],
        ),
        (
            "save it as lesson one and close it",
            &[
                Order::Use(Use::SaveAs("lesson one".into(), Format::Mp4, Size::Usual)),
                Order::Use(Use::Close),
            ],
        ),
        (
            "go to 0:30. Cut off the end. Play from the start.",
            &[
                Order::GoTo(at(30)),
                Order::TrimEnd(Moment::Here),
                Order::GoTo(START),
                Order::Play,
            ],
        ),
        (
            "hide the price from 0:05 to 0:20, then save it",
            &[
                Order::Hide(At::Named("price".into()), from_to(5, 20)),
                save(Format::Mp4, Size::Usual),
            ],
        ),
        (
            "without the camera and without my voice",
            &[Order::Camera(false), Order::Sound(VOICE, false)],
        ),
    ]);
}

/// Then it is for the video that is open, although another app is in front of it.
#[test]
fn a_length_of_time_is_only_in_a_video() {
    let cuts = |text: &str| is_only_for_a_video(text, &Seen::default());
    for text in [
        "cut the first ten seconds",
        "remove the last minute",
        "trim it to 30 seconds",
        "cut off everything after one minute",
        "cut the first ten seconds and save it as a gif",
        "पहले दस सेकंड काटो",
        "முதல் பத்து நொடி வெட்டு",
    ] {
        assert!(cuts(text), "{text}");
    }
    for text in [
        "delete from here to the end",
        "delete everything after 10:30",
        "remove everything after 5",
        "delete the last 5",
        "delete the first one",
        "delete the second one",
        "delete everything after the second",
        "cut the first line",
        "cut this out",
        "cut everything before this",
        "go back ten seconds",
        "play the last ten seconds",
        "undo that",
    ] {
        assert!(!cuts(text), "{text}");
    }
}
