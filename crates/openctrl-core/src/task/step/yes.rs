//! What a yes of the person counts for: for exactly the step that they were asked about, and for which ones after it.

use super::*;

/// What the person agreed to with a yes to this step: to open the site, or to type, draw or click in a painted area there.
pub(super) fn site(action: &Action, target: &Target) -> Option<String> {
    match action {
        Action::OpenUrl(address) => Some(address.host().into()),
        Action::Type(..) | Action::SetValue(..) | Action::Replace { .. } | Action::Draw(..) => {
            place_of(&target.app, target.window.as_ref())
        }
        Action::ClickAt { .. } if is_painted(target.control.as_ref()) => {
            place_of(&target.app, target.window.as_ref())
        }
        Action::DragAt { .. } if is_painted(target.drop.as_ref()) => {
            place_of(&target.app, target.window.as_ref())
        }
        _ => None,
    }
}

/// The key that the person agreed to with a yes to this step, and where. It says nothing about any other key, so it is no `site`.
/// In a field a letter is only written, and elsewhere the same one may be a command.
pub(super) fn key_there(action: &Action, target: &Target) -> Option<(String, Keys)> {
    let role = target.control.as_ref()?.role;
    let writes = matches!(role, Role::TextField | Role::TextArea | Role::PasswordField);
    let Action::Key(_, keys) = action else {
        return None;
    };
    let place = place_of(&target.app, target.window.as_ref());
    Some((place.filter(|_| !writes)?, keys.clone()))
}

/// What must not happen twice by accident, and when it was read.
pub(super) fn counted(question: &Question) -> Option<(Deed, SystemTime)> {
    (question.counts()).then(|| (question.deed(), SystemTime::now()))
}

/// Whether the person said yes to exactly this. `passed` is the time since it was found for the question.
pub(super) fn same_question(
    yes: &(Question, Target),
    question: &Question,
    target: &Target,
    passed: Duration,
) -> bool {
    let (asked, seen) = yes;
    let texts = |q: &Question| (q.title.clone(), q.yes.clone(), q.danger);
    let place = |t: &Target| {
        let window = t.window.clone().unwrap_or_default();
        (t.app.clone(), window.id, window.address)
    };
    let title = |t: &Target| t.window.clone().unwrap_or_default().title;
    let controls =
        |t: &Target| [&t.control, &t.drop, &t.pressed_by_key].map(|c| c.as_ref().map(what));
    // Around a message, new ones may arrive. But if something is gone, it may be a message to somebody else by now.
    let dialog = target.window.as_ref().is_some_and(|w| w.dialog);
    let then: Vec<_> = seen.around.iter().map(String::as_str).collect();
    let now: Vec<_> = target.around.iter().map(String::as_str).collect();
    let all_the_same = say_the_same(&then, &now, dialog, passed);
    let lines = |q: &Question| q.about.lines().map(str::to_owned).collect::<Vec<_>>();
    let (asked_about, about) = (lines(asked), lines(question));
    let asked_about: Vec<_> = asked_about.iter().map(String::as_str).collect();
    let about: Vec<_> = about.iter().map(String::as_str).collect();
    // A long text is cut in the question, and a clock in it moves the cut. But what stands in a picture is in no other list.
    let is_in_picture = [&target.control, &target.drop].map(|it| is_painted(it.as_ref()));
    let is_told = all_the_same && !is_in_picture.contains(&true);
    let about = is_told || say_the_same(&asked_about, &about, dialog, passed);
    let around = all_the_same || (!dialog && still_say(&then, &now, passed));
    texts(asked) == texts(question)
        && about
        && place(seen) == place(target)
        && is_same_title(&title(seen), &title(target), passed)
        && controls(seen) == controls(target)
        && seen.menu_item == target.menu_item
        && seen.fields == target.fields
        && seen.inner_pages == target.inner_pages
        && seen.selected == target.selected
        && around
}

/// A control without what changes by itself: its number, its place and the focus.
fn what(control: &Control) -> Control {
    Control {
        id: Default::default(),
        place: Default::default(),
        focused: false,
        ..control.clone()
    }
}
