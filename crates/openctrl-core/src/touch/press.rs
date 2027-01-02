//! Presses the keys that were called by their names or by what they do.

use super::asks::{ASKS, asks_about_it, asks_first, in_dialog};
use super::keys::{Stroke, Wanted};
use super::{
    Touched, Typed, front, has_copied, has_files, how_files_move, instead, is_about_files,
    is_writing, leave,
};
use crate::action::{Action, Keys};
use crate::local;
use crate::safety::Told;
use crate::safety::typing::{is_for_documents, is_for_sheets};
use crate::screen::Look;
use crate::task::{Hands, Outcome, System};

/// So many times, or what does the same here without them.
pub(super) fn said(
    (stroke, times): (&Stroke, u8),
    look: Look,
    told: &Told,
    system: Option<System>,
    hands: &mut Hands,
    last: &mut Option<Typed>,
) -> Touched {
    let told = &told.chosen();
    let stroke = stroke.here(has_tabs(&look));
    let instead = instead::of_keys(stroke, &look, told, hands);
    let pressed = instead.unwrap_or_else(|| keys(stroke, times, look, told, system, hands));
    match (&pressed, last.as_mut()) {
        (Touched::Nothing, _) => {}
        _ if stroke.keeps_the_caret() => {}
        (Touched::Over(Outcome::Done(_)), Some(last)) if stroke.begins_a_line() => {
            last.begins_a_line(times);
        }
        _ => leave(last),
    }
    pressed
}

pub(super) fn keys(
    stroke: &Stroke,
    times: u8,
    mut look: Look,
    told: &Told,
    system: Option<System>,
    hands: &mut Hands,
) -> Touched {
    let copies = stroke.copies().then(|| hands.desktop.copies()).flatten();
    for time in 0..times {
        if time > 0 {
            // The key before may have moved the focus.
            let now = match hands.desktop.look_at_front(false) {
                Ok(look) => look,
                Err(trouble) => return Touched::Over(local::stuck(trouble)),
            };
            if let Some(why) = front::came_between(&look, &now, stroke) {
                let text = format!("{why}\nI stopped after {time} of {times} times.");
                return Touched::Over(Outcome::Said(text));
            }
            look = now;
        }
        let Some(action) = key(stroke, system, &look) else {
            return Touched::Nothing;
        };
        if let Err(end) = local::step(&action, &look, told, hands) {
            return Touched::Over(end);
        }
    }
    if copies.is_some_and(|before| !has_copied(before, &mut *hands.desktop)) {
        hands.did = false;
        let why = match *stroke == Stroke::Wanted(Wanted::Cut) && is_about_files(&look) {
            true => how_files_move("cut"),
            false => "Nothing was copied.\nSelect something first.".into(),
        };
        return Touched::Over(Outcome::Said(why));
    }
    let asks = match stroke.may_be_asked_about() {
        true => asks_first(&look, hands),
        false => pastes_files(stroke, system, &look) && asks_about_it(&look, hands),
    };
    if asks {
        return Touched::Over(Outcome::Said(ASKS.into()));
    }
    Touched::Over(Outcome::Done(stroke.done(system)))
}

fn pastes_files(stroke: &Stroke, system: Option<System>, look: &Look) -> bool {
    let pastes = |keys: Keys| keys.main && keys.key == "v";
    has_files(look) && !is_writing(look) && stroke.keys(system).is_some_and(pastes)
}

/// Whether other pages or folders can stand beside the one that they see.
fn has_tabs(look: &Look) -> bool {
    let window = look.window.as_ref();
    window.is_some_and(|it| it.address.is_some()) || has_files(look)
}

fn key(stroke: &Stroke, system: Option<System>, look: &Look) -> Option<Action> {
    let is_browser = look.window.as_ref()?.address.is_some();
    // The files of a Mac have no field for an address, and into that of Windows openctrl never types.
    let goes_to_address = *stroke == Stroke::Wanted(Wanted::AddressField);
    let has_pages = is_browser || has_files(look) && !goes_to_address;
    if stroke.is_for_pages() && !has_pages {
        return None;
    }
    if stroke.zooms() && !zooms_by_keys(&look.front.id) {
        return None;
    }
    // The keys go to whatever has the focus. If nothing has it, any control stands for the window.
    let has_focus = look.controls.iter().find(|it| it.focused);
    let control = has_focus.or_else(|| look.controls.first())?;
    let mut keys = instead::keys_in(control, look, stroke, system)?;
    let arrow = match stroke {
        Stroke::Wanted(Wanted::Back | Wanted::PreviousPage) => Some("left"),
        Stroke::Wanted(Wanted::Forward) => Some("right"),
        _ => None,
    };
    // Many keyboards of a Mac have the brackets only with Option. In a text, the arrows would move the caret. Elsewhere than on
    // a Mac it is the arrow anyway.
    if let Some(arrow) = arrow.filter(|_| is_browser && !is_writing(look)) {
        keys.key = arrow.into();
    }
    // There, the shorter one closes only the tab.
    keys.shift |= is_browser && keys.main && *stroke == Stroke::Wanted(Wanted::CloseWindow);
    if stroke.is_only_delete() && has_focus.is_some() && is_about_files(look) && !in_dialog(look) {
        // The key alone does nothing to a file, and the person says yes to "Delete it?".
        keys = Keys {
            key: "backspace".into(),
            main: true,
            ..Keys::default()
        };
    }
    Some(Action::Key(control.id, keys))
}

/// In a document they can change the size of the letters, and in a sheet they delete cells.
fn zooms_by_keys(app: &str) -> bool {
    let is_plain = app.to_lowercase().contains("notepad");
    is_plain || !is_for_documents(app) && !is_for_sheets(app)
}
