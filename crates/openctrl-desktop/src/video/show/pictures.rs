//! Reads the pictures ahead, on a thread of its own.

use super::{Shared, TOO_LATE};
use crate::video::feed::{File, Reel};
use crate::video::{Cuts, Reader, Trouble};
use openctrl_core::film::frames;
use std::sync::Arc;

/// The pictures of one turn.
struct Run {
    turn: u64,
    cuts: Cuts,
    reel: Reel<File>,
}

pub(super) fn show_pictures(shared: &Arc<Shared>) -> Result<(), Trouble> {
    let mut file = File {
        reader: Reader::open(&shared.file)?,
        at_most: None,
    };
    let rate = file.reader.about().rate;
    let (mut turn, mut run) = (None, None);
    loop {
        // Another turn begins at the place where the player is. At the end there is nothing to do until somebody jumps.
        let found = shared.wait_for(|state| match turn == Some(state.turn) {
            true => (state.screen.has_room() && run.is_some()).then_some(None),
            false => {
                let place = state.player.time(shared.now());
                let cuts = state.player.cuts().clone();
                Some(Some((state.turn, state.at_most, cuts, place)))
            }
        });
        let Some(found) = found else {
            return Ok(());
        };
        if let Some((new, at_most, cuts, place)) = found {
            turn = Some(new);
            file.at_most = at_most;
            // At the end one sees the last picture.
            let place = frames(place).min(cuts.frames().saturating_sub(1));
            let reel = Reel::new(cuts.clone(), place);
            run = Some(Run {
                turn: new,
                cuts,
                reel,
            });
        }
        let Some(now) = run.as_mut() else {
            continue;
        };
        let next = now.reel.next(&file)?;
        let mut state = shared.lock();
        if now.turn != state.turn {
            continue;
        }
        let Some((seen, picture)) = next else {
            state.screen.end();
            run = None;
            continue;
        };
        let time = state.player.time(shared.now());
        let late = time.saturating_sub(seen);
        state.screen.add(seen, picture);
        if late > TOO_LATE && state.player.plays() {
            let skipped = (late + TOO_LATE / 2).as_secs_f32() * rate;
            state.screen.skip(skipped as u64);
            now.reel = Reel::new(now.cuts.clone(), frames(time + TOO_LATE / 2));
        }
    }
}
