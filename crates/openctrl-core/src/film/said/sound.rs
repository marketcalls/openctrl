//! The two sounds of a video: my voice and the computer, each with its own loudness.
//!
//! "Mute" and "louder" alone are for the loudspeaker of the computer, as everywhere else. Somebody who means the video names a
//! sound, or the video.

use super::reading::{Now, on_or_off};
use crate::editor::Amount;
use crate::editor::said::amount::{number, percent, steps};
use crate::editor::said::phrase::Phrase;
use crate::film::{Order, Track};

const VOICE: &str = "my voice|the voice|voice|my microphone|the microphone|microphone|the mic|my mic|mic|my sound|my speech|\
    what i say|my talking|my own voice|the sound of my voice|the sound of the microphone|my words|the speech|my audio|my track|\
    the speaker";
const COMPUTER: &str = "the computer|computer|the sound of the computer|sound of the computer|the computers sound|computer sound|\
    the computer sound|the computer audio|computer audio|the system sound|system sound|the sounds of the computer|\
    the sound from the computer|the sound of my computer|the sound on the computer|my computer|the audio of the computer|\
    the computers audio|the sound that the computer makes|the computers voice|the computer sounds|the other sound";
/// Both of them. "It" would be too little: that can be the loudspeaker.
const BOTH: &str = "the sound of the video|the sound|sound|the audio|audio|all sound|all sounds|all the sound|all the sounds|\
    the whole sound|the sounds|sounds|both sounds|both tracks|the video|the sound in the video|any sound|any sounds|the recording|\
    the videos sound|the audio of the video|video sound|sound of the video";

pub(super) fn read(p: Phrase, _now: Now) -> Option<Vec<Order>> {
    nothing(p)
        .or_else(|| only(p))
        .or_else(|| muted(p))
        .or_else(|| louder(p))
}

/// "No sound at all", as the button is called.
fn nothing(mut p: Phrase) -> Option<Vec<Order>> {
    p.eat("no sound at all|no sound|without sound|without any sound|no sounds|no audio|without audio|mute everything|\
        mute all|mute all sounds|mute both|make it silent|make the video silent|completely silent|silent video|no sound whatsoever|\
        silence everything")
        .then_some(())?;
    p.skip("in the video|at all|please");
    p.over(vec![Order::Sound(None, false)])
}

fn track(p: &mut Phrase) -> Option<Option<Track>> {
    p.skip("the volume of|the loudness of|the level of|volume of");
    let track = p.one_of(&[
        (VOICE, Some(Track::Voice)),
        (COMPUTER, Some(Track::Computer)),
        (BOTH, None),
    ])?;
    p.skip("volume|level|loudness");
    Some(track)
}

/// "Only my voice".
fn only(mut p: Phrase) -> Option<Vec<Order>> {
    p.skip("keep|with|i want|play");
    let before = p.eat("only|just|nothing but");
    let wanted = track(&mut p)??;
    let behind = p.eat("only|alone|and nothing else|by itself");
    let other = match wanted {
        Track::Voice => Track::Computer,
        Track::Computer => Track::Voice,
    };
    (before || behind).then(|| {
        p.over(vec![
            Order::Sound(Some(wanted), true),
            Order::Sound(Some(other), false),
        ])
    })?
}

fn muted(mut p: Phrase) -> Option<Vec<Order>> {
    if let Some(is_on) = p.one_of(&[("mute|silence", false), ("unmute", true)]) {
        let track = track(&mut p)?;
        p.skip("again|completely|in the video|please");
        return p.over(vec![Order::Sound(track, is_on)]);
    }
    let mut found = None;
    let is_on = on_or_off(p, |p| {
        let begin = *p;
        found = track(p);
        let named = begin.until(p.at);
        // "Delete the video" and "turn off the computer" are about all of it.
        let is_whole = named.contains("video|recording|computer");
        found.is_some() && (!is_whole || named.contains("sound|sounds|audio"))
    })?;
    Some(vec![Order::Sound(found?, is_on)])
}

/// "My voice louder", "turn the computer down a little", "my voice to 80 percent".
fn louder(mut p: Phrase) -> Option<Vec<Order>> {
    let way = p.one_of(&[
        ("turn up|bring up|raise|increase|boost|amplify", Some(1.0)),
        ("turn down|bring down|lower|reduce|decrease", Some(-1.0)),
        ("make|turn|set|put|bring|i want|have|change|let", None),
    ]);
    if way.is_none()
        && let Some(order) = p.read(before_it)
    {
        return Some(vec![order]);
    }
    let track = track(&mut p)?;
    p.skip("is|should be|be");
    if let Some(Some(way)) = way {
        if let Some(amount) = p.read(exactly) {
            return p.over(vec![Order::Loudness(track, amount)]);
        }
        p.skip("by");
        let many = steps(&mut p).unwrap_or(1.0);
        return p.over(vec![Order::Loudness(track, Amount::Steps(many * way))]);
    }
    let amount = p.read(exactly).or_else(|| compared(&mut p))?;
    p.over(vec![Order::Loudness(track, amount)])
}

/// "A bit louder my voice", "less computer".
fn before_it(p: &mut Phrase) -> Option<Order> {
    let amount = compared(p).or_else(|| {
        let many = steps(p).unwrap_or(1.0);
        let way = p.one_of(&[("more", 1.0), ("less", -1.0)])?;
        p.skip("of");
        Some(Amount::Steps(many * way))
    })?;
    p.skip("for");
    let track = track(p)?;
    p.over(Order::Loudness(track, amount))
}

fn compared(p: &mut Phrase) -> Option<Amount> {
    p.read(|p| {
        let many = steps(p);
        let way = p.one_of(&[
            ("too loud|not quiet enough", -1.0),
            ("too quiet|too soft|too low|not loud enough", 1.0),
            ("louder|more loud|up|higher|stronger|loud", 1.0),
            ("quieter|softer|down|lower|less loud|more quiet|more quietly|weaker|quiet|soft|more silent|more softly", -1.0),
        ])?;
        let many = many.or_else(|| {
            p.skip("by");
            steps(p)
        });
        Some(Amount::Steps(many.unwrap_or(1.0) * way))
    })
}

/// In percent of how it was recorded.
fn exactly(p: &mut Phrase) -> Option<Amount> {
    if let Some(found) = p.one_of(&[
        ("twice as loud|double as loud|two times as loud", 200.0),
        ("three times as loud", 300.0),
        ("half as loud", 50.0),
        ("back to normal|to normal|normal|as it was|as it was recorded|as recorded|at normal volume|to full volume|at full volume|\
          full volume|as loud as it was", 100.0),
    ]) {
        return Some(Amount::To(found));
    }
    let has_to = p.eat("to|at|on");
    let found = percent(p).or_else(|| number(p).filter(|_| has_to))?;
    p.skip("loud|volume");
    (found >= 0.0).then_some(Amount::To(found))
}
