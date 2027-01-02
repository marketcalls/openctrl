//! Beside each new way to say something stands a sentence that looks alike and is for the AI.

use super::*;
use crate::command::understand;
use crate::touch::Edit;

/// The same as these words, which were known before.
pub(crate) fn mean(known: &str, all: &str) {
    let usual = understand(known, &[]);
    assert_ne!(usual, Meaning::Unknown, "{known}");
    are(&usual, all);
}

pub(crate) fn are(meaning: &Meaning, all: &str) {
    let others = all.split('|').map(str::trim);
    let others = others.map(|said| (said, understand(said, &[])));
    let others: Vec<_> = others.filter(|(_, meant)| meant != meaning).collect();
    assert!(others.is_empty(), "no {meaning:?}: {others:#?}");
}

/// Nothing that openctrl does alone. What is typed or chosen by its name is not done by these words either.
pub(crate) fn are_for_the_ai(all: &str) {
    are(&Meaning::Unknown, all);
}

#[test]
fn a_pattern_fits_only_all_of_the_words() {
    for (words, is_it) in [
        ("zoom in", true),
        ("zoom closer", true),
        ("zoom in on page", true),
        ("zoom in on this page", true),
        ("zoom", false),
        ("zoom on page", false),
        ("zoom in on page two", false),
        ("zoom in on photo", false),
        ("", false),
    ] {
        let words: Vec<_> = words.split_whitespace().collect();
        let fits = |pattern| super::fits(pattern, &words);
        assert_eq!(
            fits("zoom in|closer [on] [this] [page]")
                && !fits("zoom in [on] this")
                && !fits("zoom in on"),
            is_it,
            "{words:?}"
        );
    }
    assert!(super::fits("", &[]) && super::fits("[a]", &[]) && !super::fits("a", &[]));
}

#[test]
fn a_page_gets_larger_and_smaller_in_everyday_words() {
    mean(
        "zoom in",
        "zoom in a bit|Zoom in a little bit.|zoom in little bit|zoom in more|zoom in again|zoom in, zoom in|\
         can you zoom in a bit please|zoom in closer|zoom in on this page|make the page a bit bigger|make this page larger|\
         zoom in a bit na|The text is too small, make it bigger.|make the text a bit bigger, I can't read it|\
         it's too small, zoom in|I can't read this, make the letters bigger",
    );
    mean(
        "zoom out",
        "zoom out a bit|zoom out a little|zoom out again|zoom out further|make the page smaller|\
         it's too big, zoom out|the text is too large, make it smaller",
    );
    mean(
        "normal size",
        "make the page the normal size|make the page normal again|zoom back to normal|back to normal size|\
         go back to normal size|reset the zoom level|zoom to 100 percent|set the zoom back to 100%|normal size again",
    );
    are_for_the_ai(
        "zoom in a bit on the roof in the photo|zoom in on this|zoom in on the map|zoom in on page two|zoom in to 150 percent|\
         zoom in and take a picture|zoom lens in a bit|make the page shorter|make the page bigger than the others|\
         make the text bigger|make it bigger|make the picture bigger, it's too small|too small|the text is too small|\
         make the page margins normal again|make this normal size again|zoom to 100 percent of the picture|\
         the sound is too low, make it bigger|make the letters larger, I can't see them",
    );
}

#[test]
fn a_page_moves_and_ends_in_everyday_words() {
    mean(
        "scroll down",
        "scroll down further|scroll further down|scroll the page down|\
         go down a little|go down a bit|move down a bit more|scroll down, scroll down|move the page down",
    );
    mean(
        "scroll up",
        "scroll up a tiny bit|scroll up further|go up a little|move up a bit|scroll the page up a bit",
    );
    mean(
        "go to the top",
        "scroll back to the top|take me back to the top of the page|go all the way up to the top",
    );
    mean(
        "go to the bottom",
        "scroll all the way down to the bottom|go down to the end of this page",
    );
    mean(
        "go back",
        "go back a page|take me back to the previous page",
    );
    mean(
        "reload",
        "load this page again|refresh the page once more|reload the page again",
    );
    are_for_the_ai(
        "go down|move down|go down a floor|go down a little in the list|scroll down a little in the left list|\
         scroll down to the prices|scroll down and read it to me|move the page down in the order|go up a level|\
         go up a bit with the price|go back to the last page|go back to the previous page of the report|\
         go back to the beginning of the story|load the page with the prices again",
    );
}

#[test]
fn close_this_is_the_page_or_the_window_and_nothing_else() {
    are(
        &keys(Wanted::CloseThis),
        "close this|Close this.|close this, please|can you close this|please close this now|close this na",
    );
    mean("close tab", "close this page|close this website");
    mean(
        "reopen tab",
        "open that tab again|reopen that tab, I closed it by mistake|I closed it by accident, open that tab again|\
         bring back that tab|bring that tab back|reopen the last closed tab|restore the closed tab|\
         open the tab I just closed again|I didn't mean to close it, reopen the tab",
    );
    mean(
        "new tab",
        "open another tab|open one more tab|open up a new tab",
    );
    are_for_the_ai(
        "close this deal with a kind mail|tell Sam to close this|close this account|close this chat|close this file|close|\
         close it|close them|close this one|close this and open the calculator|close this, it's too loud|\
         don't close this|open that tab|open that tab again and read it to me|open the last tab|open another tab with the weather|\
         I closed it by mistake|bring back that mail|close this page in the book",
    );
}

#[test]
fn a_video_fills_the_screen_with_the_button_of_its_player() {
    are(
        &keys(Wanted::FullScreenVideo),
        "make the video full screen|make this video full screen|play the video in full screen|video full screen|\
         show me the film on the full screen|put the video on full screen|full screen the video|watch this movie in fullscreen|\
         no, make the video full screen",
    );
    are_for_the_ai(
        "make the second video full screen|make the video full screen and louder|make the video bigger|full video|\
         put the video of the full screen app here|is the video in full screen|make the picture full screen|\
         play the video about full screen apps",
    );
}

#[test]
fn a_window_gets_large_and_small_in_everyday_words() {
    mean(
        "minimize this window",
        "window minimize|this window minimise|minimize this app|minimize the window yaar",
    );
    mean(
        "maximize this window",
        "window maximize|make this window as big as possible|make the window fill the whole screen",
    );
    mean(
        "full screen",
        "go back to full screen|back into full screen mode",
    );
    are_for_the_ai(
        "minimize the risk|minimize the cost of this app|minimize all windows|make this window bigger|make the window smaller|\
         maximize the profit|back to full screen on the other display|make the window fill the left side",
    );
}

#[test]
fn the_sound_follows_everyday_words() {
    mean(
        "louder",
        "louder louder|louder, louder, louder!|louder, I can't hear anything|\
         I can't hear it, turn it up|a bit more volume|more sound|volume a bit more|bring the volume up|\
         take up the sound a little|make the sound higher|increase the sound a little bit|louder yaar",
    );
    mean(
        "quieter",
        "quieter, it's too loud|less volume|a little less volume|bring the volume down a bit|make the music softer|\
         reduce the sound slightly|the music is too loud, turn it down|volume lower|quieter quieter",
    );
    mean(
        "mute",
        "mute everything|mute the sound completely|put the sound on mute|mute the whole computer|silence the laptop|\
         mute, I'm in a meeting|mute the sound, a call is coming|my phone is ringing, mute the sound",
    );
    mean(
        "unmute",
        "on mute it, I can't hear it|turn off mute|take the mute off|sound back on|\
         turn the sound back on|unmute everything|I can't hear anything, unmute",
    );
    mean(
        "volume 100 percent",
        "full volume|volume full|set the volume to the maximum|turn the volume all the way up",
    );
    mean(
        "volume 50 percent",
        "half volume|volume half|set the volume to half|put the volume at half",
    );
    are_for_the_ai(
        "on mute it|on mute|put it on mute|the sound is too loud|I can't hear anything|I can't hear you|more|less|volume|\
         the next one louder|louder than the other video|play it louder in the kitchen|less volume in the left ear|\
         more sound effects|sound a bit more formal|mute everything except the music|mute this chat|mute Sam, I can't hear you|\
         quieter, I can't hear anything|louder, it's too loud|louder, a call is coming|write louder|half the volume of the box|\
         full volume of the book|volume 3 of the book|silence the critics",
    );
}

/// Nobody knows here how loud it is now. At 20, the half of it is 10, and 50 would be much louder.
#[test]
fn half_the_volume_is_half_of_what_it_is_now() {
    are_for_the_ai(
        "half the volume|turn the volume down half|turn the volume down to half|turn down the volume to half|volume down to half|\
         half the sound|turn the volume up to half|half of the volume",
    );
}

/// One key pauses and plays. With nothing playing, music would begin while the phone rings.
#[test]
fn a_pause_for_a_call_never_begins_to_play() {
    are(
        &plays(Playing::Stops),
        "the phone is ringing, pause|it is too loud, pause|pause, I got a call|pause, please, a call is coming|\
         somebody is calling me, pause the music|call aa raha hai, pause karo|call varudhu, pause pannu",
    );
    are_for_the_ai("the phone is ringing, play|it is too loud, play|play, I'm in a meeting");
    mean("pause", "can you pause|pause please");
}

#[test]
fn a_number_can_be_corrected_in_the_same_breath() {
    mean(
        "volume 35 percent",
        "volume 20, no, 35|volume 20 no 35|volume 20, sorry, 35|set the volume to 20, sorry, I mean 35|volume 20 percent, no wait, 35 percent|\
         volume to 50, no, make it 35",
    );
    mean(
        "brightness 60 percent",
        "brightness 40, no sorry 60|set the brightness to 40 percent, rather 60",
    );
    are_for_the_ai(
        "volume 20, no sorry|volume 20 no|volume 20 and brightness 35|volume 20 - 35|volume 20 no sorry 350|\
         volume 20, no sorry, page 35|page 20, no sorry 35|volume 20, sorry Sam, 35 people came|volume -20, no sorry 35",
    );
}

#[test]
fn the_light_follows_everyday_words() {
    mean(
        "light mode",
        "switch back to light mode|go back to light mode|change back to the light mode|back to light mode|light mode again|\
         use light mode|turn light mode back on|bring back light mode|put the computer in light mode",
    );
    mean(
        "dark mode",
        "switch back to dark mode|go back to dark mode again|dark mode again|use dark mode|turn dark mode back on|\
         it's too bright, turn on dark mode",
    );
    mean(
        "brighter",
        "raise the brightness little bit|more brightness|a bit more brightness|screen brighter|bring the brightness up|\
         brighter, I can't see anything|it's too dark, make it brighter",
    );
    mean(
        "darker",
        "less brightness|bring the brightness down|the screen is too bright, make it darker|screen dimmer",
    );
    mean(
        "brightness 100 percent",
        "full brightness|brightness full|set the brightness to maximum|screen brightness to max",
    );
    mean(
        "brightness 50 percent",
        "brightness to half|half brightness",
    );
    // At 20, the half of it is 10, and 50 would blind them.
    are_for_the_ai(
        "half the brightness|turn the brightness down half|turn the brightness down to half|brightness down to half",
    );
    are_for_the_ai(
        "switch back to light mode in the editor|how do I switch back to light mode|which apps have a light mode|dark mode or light mode|\
         use the light mode icon|go back to light|more brightness in the photo|make the room brighter|it's too dark|\
         brightness of the sun|full brightness in the kitchen|turn the lights back on",
    );
}

#[test]
fn what_plays_goes_on_and_stops_in_everyday_words() {
    are(
        &plays(Playing::GoesOn),
        "continue playing|Continue playing.|continue the song|resume the video|resume playing the music|unpause the music|\
         continue with the film|start playing again|let the music play on|go on playing",
    );
    are(
        &plays(Playing::Stops),
        "stop the song|stop the music|Stop the music, please.|pause the video|pause this film|stop playing|stop playing the music|\
         turn off the music|turn the music off|music off|stop the music, a call is coming|stop the video yaar",
    );
    mean(
        "next song",
        "go to the next song|skip to the next track|put on the next song|change to the next song",
    );
    mean(
        "previous song",
        "play the previous song na|go to the previous song|go back to the last song|play the previous song again|go back one song|\
         back to the previous song",
    );
    are_for_the_ai(
        "continue playing chess|continue|continue the song with a second verse|resume|resume the download|resume the meeting|\
         continue the video call|stop the car|stop the music and call Sam|stop the music in the kitchen|don't stop the music|\
         stop the video recording|turn off the video|turn the music on|stop the song at the chorus|the music|last song|\
         go to the last song of the album|go to the next song of Kim|change the song|play the next one|play that one again|\
         go back a song in the list and delete it|next song by the same singer",
    );
}

#[test]
fn something_is_printed_or_shown_in_everyday_words() {
    mean(
        "print this",
        "take a print of this|take one print of this page|print this out|print out this document|print one copy|print a copy of this page",
    );
    mean(
        "open the last screenshot",
        "show the screenshot I just took|open the screenshot I just made",
    );
    mean(
        "take a screenshot of this window",
        "take a screen short of this window|take a screen shot of this window|grab a screen shoot of this window",
    );
    mean(
        "take a screenshot",
        "take a screen short|take one screen short|take a screen short please",
    );
    are_for_the_ai(
        "print two copies|print one copy for Sam|take a print of this on blue paper|print out the second page|\
         make the screen short|a screen short of time|take a short break|open the screenshot Sam took|show the screenshot I took to Sam",
    );
}

/// Somebody can write or tell all of these words, too.
#[test]
fn words_for_somebody_else_are_none_for_openctrl() {
    for said in [
        "type zoom in a bit",
        "write continue playing",
        "type close this",
    ] {
        let meant = understand(said, &[]);
        let is_text = matches!(
            meant,
            Meaning::Unknown | Meaning::Touch(Touch::Type(..) | Touch::Edit(Edit::Replace { .. }))
        );
        assert!(is_text, "{said}: {meant:?}");
    }
    are_for_the_ai(
        "tell Sam to zoom in a bit|ask Kim to stop the music|remind me to close this|search for continue playing|\
         send louder louder to Sam|what does close this mean|why is the volume full",
    );
}

/// A list that stands below another one with the same words would never count.
#[test]
fn each_pattern_means_what_stands_beside_it() {
    for (meaning, pattern) in english::patterns() {
        let first = |part: &str| {
            let part = part.trim_matches(['[', ']']);
            part.split('|').next().unwrap_or_default().to_owned()
        };
        // Once with everything that can be missing, and once without it.
        for is_full in [true, false] {
            let parts = pattern.split(' ');
            let words = parts.filter(|part| is_full || !part.starts_with('['));
            let words: Vec<_> = words.map(first).collect();
            let words: Vec<_> = words.iter().map(String::as_str).collect();
            assert!(super::fits(pattern, &words), "{pattern}");
            let found: Vec<_> = english::patterns()
                .filter(|(_, other)| super::fits(other, &words))
                .map(|(meaning, _)| meaning)
                .collect();
            assert!(
                found.iter().all(|it| it == &meaning),
                "{words:?}: {found:?}"
            );
        }
    }
}
