//! The way out of openctrl, whoever wants it: the menu, an update or a new start. What the person did with their pictures is kept
//! first, and nobody is asked.
//!
//! The system can also end the app by itself, and GPUI then waits for no longer than 200 milliseconds. So the pictures are kept while
//! the person works, too, and only the last moments are left for here.

use crate::studio::Studio;
use futures::FutureExt;
use gpui::{App, AppContext, Context, Entity, Global, Task};
use std::time::Duration;

/// A large picture on a slow disk takes its time. Longer than that, something hangs.
const AT_MOST: Duration = Duration::from_secs(8);

struct Keeps(Entity<Studio>);

impl Global for Keeps {}

/// Once, at the start.
pub fn keep_before(studio: Entity<Studio>, cx: &mut App) {
    let ends = studio.clone();
    cx.on_app_quit(move |cx| ends.update(cx, |studio, cx| studio.ends(cx)))
        .detach();
    cx.set_global(Keeps(studio));
}

/// Before another openctrl begins, or both would write into the library at once.
pub fn keep(cx: &mut App) -> Task<()> {
    at_most(Studio::keeps, cx)
}

pub fn quit(cx: &mut App) {
    let kept = at_most(Studio::ends, cx);
    cx.spawn(async move |cx| {
        kept.await;
        cx.update(|cx| cx.quit());
    })
    .detach();
}

fn at_most(does: fn(&mut Studio, &mut Context<Studio>) -> Task<()>, cx: &mut App) -> Task<()> {
    let Some(studio) = cx.try_global::<Keeps>().map(|it| it.0.clone()) else {
        return Task::ready(()); // nobody can have opened a picture yet
    };
    let done = studio.update(cx, does);
    let too_long = cx.background_executor().timer(AT_MOST);
    cx.background_spawn(async move {
        futures::select_biased! {
            () = done.fuse() => {}
            () = too_long.fuse() => {}
        }
    })
}
