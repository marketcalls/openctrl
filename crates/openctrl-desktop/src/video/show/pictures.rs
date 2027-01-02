//! Reads the pictures of one file ahead, on a thread of its own.

use super::{Shared, State, TOO_LATE, View};
use crate::video::feed::{File, Reel, soon};
use crate::video::{Cuts, Reader, Trouble};
use openctrl_core::film::{frames, time};
use std::sync::Arc;
use std::time::Duration;

/// If it takes longer than this to find the picture after a jump, another one is shown first that is near and quickly found.
pub(super) const SLOW: Duration = Duration::from_millis(80);
/// Somebody who drags along the timeline jumps again and again. Before such a slow search they have to stand still for so long.
const STILL: Duration = Duration::from_millis(60);

/// What has to be read after a jump or another change.
struct Begin {
    turn: u64,
    at_most: Option<(u32, u32)>,
    cuts: Cuts,
    /// In samples of what one sees.
    place: u64,
    /// When the person jumped, if that is why, and if the last search was slow.
    slow: Option<Duration>,
}

/// The pictures of one turn.
struct Run {
    turn: u64,
    cuts: Cuts,
    reel: Reel<File>,
    /// When the search for the first one began.
    began: Option<Duration>,
}

impl Begin {
    fn of(state: &State, view: &View, now: Duration) -> Begin {
        let cuts = state.player.cuts().clone();
        let place = place_of(&cuts, soon(state.player.time(now)));
        Begin {
            turn: view.turn,
            at_most: view.at_most,
            cuts,
            place,
            slow: view.jumped.filter(|_| view.took > SLOW),
        }
    }
}

/// In samples of what one sees. At the end one sees the last picture.
fn place_of(cuts: &Cuts, seen: Duration) -> u64 {
    frames(seen).min(cuts.frames().saturating_sub(1))
}

/// Where it goes on after a picture that came too late. Nothing if it was in time.
fn goes_on_at(cuts: &Cuts, seen: Duration, now: Duration) -> Option<u64> {
    let is_late = now.saturating_sub(seen) > TOO_LATE;
    is_late.then(|| place_of(cuts, now + TOO_LATE / 2))
}

pub(super) fn show_pictures(shared: &Arc<Shared>, view: usize) -> Result<(), Trouble> {
    let path = shared.lock().views[view].path.clone();
    let mut file = File {
        reader: Reader::open(&path)?,
        at_most: None,
    };
    let rate = file.reader.about().rate;
    let (mut turn, mut run) = (None, None);
    loop {
        let found = shared.wait_for(|state| {
            let view = &state.views[view];
            if !view.is_on {
                return None;
            }
            match turn == Some(view.turn) {
                // At the end there is nothing to do until somebody jumps.
                true => (view.screen.has_room() && run.is_some()).then_some(None),
                false => Some(Some(Begin::of(state, view, shared.now()))),
            }
        });
        let Some(found) = found else {
            return Ok(());
        };
        if let Some(begin) = found {
            (turn, run) = (Some(begin.turn), None);
            file.at_most = begin.at_most;
            if begin.slow.is_some() && !show_rough(shared, view, &file, &begin) {
                continue; // somebody jumped again
            }
            run = Some(Run {
                turn: begin.turn,
                reel: Reel::new(begin.cuts.clone(), begin.place),
                cuts: begin.cuts,
                began: Some(shared.now()),
            });
        }
        let Some(now) = run.as_mut() else {
            continue;
        };
        let next = now.reel.next(&file)?;
        let mut state = shared.lock();
        let time = state.player.time(shared.now());
        let plays = state.player.plays();
        let view = &mut state.views[view];
        if let Some(began) = now.began.take() {
            view.took = shared.now().saturating_sub(began);
        }
        if now.turn != view.turn {
            continue;
        }
        let Some((seen, picture)) = next else {
            view.screen.end();
            run = None;
            continue;
        };
        view.screen.add(seen, picture);
        if plays && let Some(place) = goes_on_at(&now.cuts, seen, time) {
            let skipped = place.saturating_sub(frames(seen));
            let skipped = openctrl_core::film::time(skipped).as_secs_f32() * rate;
            view.screen.skip(skipped as u64);
            now.reel = Reel::new(now.cuts.clone(), place);
        }
    }
}

/// Shows a picture near the wanted one, and waits until the person stands still. Says whether they still want this one.
fn show_rough(shared: &Arc<Shared>, view: usize, file: &File, begin: &Begin) -> bool {
    let wanted = begin.cuts.in_file(time(begin.place));
    let about = file.reader.about();
    let (width, height) = begin.at_most.unwrap_or((about.width, about.height));
    // If there is none, the right one comes in any case.
    if let Ok(picture) = file.reader.small_picture(wanted, width, height) {
        let time = picture.time;
        // Nobody wants to see again what they have cut out.
        let is_there = begin.cuts.in_file(begin.cuts.seen_at(time)).abs_diff(time);
        let mut state = shared.lock();
        let view = &mut state.views[view];
        if view.turn == begin.turn && is_there < Duration::from_millis(1) {
            view.screen.add_rough(picture);
        }
    }
    let until = begin.slow.unwrap_or_default() + STILL;
    shared.is_still(until, |state| state.views[view].turn == begin.turn)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// That one stays on the screen, so whoever is late may leave out everything but it.
    #[test]
    fn who_is_late_still_shows_the_last_picture() {
        let second = Duration::from_secs(1);
        let cuts = Cuts::new(second * 3, &[second..second * 2]);
        let at = |now: f32| goes_on_at(&cuts, second / 4, second.mul_f32(now));
        assert_eq!(at(0.7), None, "that is not late");
        assert_eq!(at(1.0), Some(frames(second * 5 / 4)));
        for now in [1.8, 1.95, 2.0] {
            let place = at(now).unwrap();
            assert!(cuts.in_file(time(place)) < second * 3, "{now}");
            assert_eq!(place, cuts.frames() - 1, "{now}");
        }
    }
}
