//! The ways of taking a picture or a video that have a name. They are in the settings, and a change by voice can be undone.

use super::{Deed, Done, Last, NoPreset, Taking, Wanted, ends};
use crate::ending::{Problem, problem};
use crate::job::{Ended, Tools};
use openctrl_core::film::Record;
use openctrl_core::preset::{self, Presets, Said, Way};
use openctrl_core::taking::{Take, Then, What};
use openctrl_core::task::Outcome;
use openctrl_ui::AboutVideo;
use std::time::Duration;

/// Whether these words are for here. "Keep this as" can be about anything: a mail, a file, a setting. It is about a picture right
/// after one was taken, or if the name says so.
pub(super) fn is_meant(said: &Said, last: &Last) -> bool {
    match said {
        Said::Keep(name) => last.way().is_some() || preset::names_a_picture(name),
        _ => true,
    }
}

/// What to do for this one.
pub(super) fn wanted(way: &Way) -> Option<Wanted> {
    match Record::in_this_way(way) {
        Some(record) => Some(Wanted::Film(AboutVideo::Record(record))),
        None => taking(way).map(Wanted::Take),
    }
}

/// Nothing for a video.
fn taking(way: &Way) -> Option<Taking> {
    let what = match way.what {
        preset::What::Area | preset::What::Words => What::AreaByHand,
        preset::What::Window => What::Front,
        preset::What::Screen => What::Screen,
        preset::What::LongPage => What::LongPage,
        preset::What::VideoOfArea | preset::What::VideoOfWindow | preset::What::VideoOfScreen => {
            return None;
        }
    };
    let then = match way.then {
        _ if way.what == preset::What::Words => Then::Words,
        preset::Then::Edit | preset::Then::Keep => Then::Edit,
        preset::Then::Copy => Then::Copy,
        preset::Then::Save => Then::Save,
    };
    let take = Take {
        what,
        pointer: way.pointer,
        wait: Duration::from_secs(way.wait_seconds.into()),
        then,
    };
    Some(Taking {
        saved_as: way.saved_as,
        ..Taking::from(take)
    })
}

/// How to take one like it once more.
pub(super) fn way(taking: &Taking) -> Result<Way, NoPreset> {
    let Take {
        what,
        pointer,
        wait,
        then,
    } = &taking.take;
    let what = match (what, then) {
        (What::Area(_) | What::AreaByHand | What::LastArea, Then::Words) => preset::What::Words,
        (_, Then::Words) => return Err(NoPreset),
        (What::Area(_) | What::AreaByHand | What::LastArea, _) => preset::What::Area,
        (What::Front, _) => preset::What::Window,
        (What::Screen, _) => preset::What::Screen,
        (What::LongPage, _) => preset::What::LongPage,
        (What::App(_) | What::Display(_) | What::Control(_), _) => return Err(NoPreset),
    };
    Ok(Way {
        what,
        pointer: *pointer,
        wait_seconds: wait.as_secs().try_into().unwrap_or(u32::MAX),
        then: match then {
            Then::Edit | Then::Words => preset::Then::Edit,
            Then::Copy => preset::Then::Copy,
            Then::Save => preset::Then::Save,
        },
        saved_as: taking.saved_as,
        ..Way::default()
    })
}

/// `words` are those of the command, by which "undo that" finds it again.
pub(super) fn carry_out(
    said: &Said,
    words: &str,
    tools: &dyn Tools,
    last: &Last,
) -> Result<Ended, Problem> {
    let before = tools.presets();
    let mut presets = before.clone();
    let told = match said {
        Said::List => return Ok(ends(Outcome::Said(list(&presets)))),
        // Neither a picture nor a video gets here, because both begin at once.
        Said::Take(preset) => {
            let title = format!("I do not know how to take “{}”", preset.name);
            let text = "Take one as you want it, and then say “keep this as” and its name.";
            return Err(problem(&title, text, None));
        }
        Said::Keep(name) => keep(name, &mut presets, last),
        Said::Forget(preset) => {
            presets.forget(&preset.name);
            Ok(format!("“{}” is forgotten", preset.name))
        }
        Said::Rename(preset, name) => {
            let renamed = presets.rename(&preset.name, name);
            renamed.map(|()| format!("“{}” is called “{name}” now", preset.name))
        }
    };
    let text = match told {
        Ok(text) => text,
        Err(why) => return Ok(ends(Outcome::Said(why))),
    };
    tools.keep_presets(presets)?;
    last.did(words, Deed::Presets(before));
    Ok(Done {
        text,
        more: Vec::new(),
    }
    .ends(true))
}

/// The error is for the person, with what they can do.
fn keep(name: &str, presets: &mut Presets, last: &Last) -> Result<String, String> {
    let way = match last.way() {
        None => {
            return Err(
                "There is no picture and no video yet that I could take again.\nTake one first, and then say how you want to call it."
                    .into(),
            );
        }
        Some(Err(NoPreset)) => {
            return Err(
                "I can’t take this one again in the same way.\nIt works with the window in front, the whole screen, an area and a \
                 whole page."
                    .into(),
            );
        }
        Some(Ok(way)) => way,
    };
    let in_words = way.in_words();
    let (take, takes) = match way.what.is_video() {
        true => ("record", "records"),
        false => ("take", "takes"),
    };
    presets.keep(name, way)?;
    let kept = presets.find(name).map_or(name, |it| it.name.as_str());
    Ok(format!("Kept: “{take} my {kept}” {takes} {in_words}"))
}

fn list(presets: &Presets) -> String {
    if presets.all().is_empty() {
        return presets.unknown("");
    }
    let lines = presets.all().iter();
    let lines = lines.map(|it| format!("{}: {}", it.name, it.way.in_words()));
    let lines: Vec<_> = lines.collect();
    format!(
        "Say “take my”, and one of these names\n{}",
        lines.join("\n")
    )
}
