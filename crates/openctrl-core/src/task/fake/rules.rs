use crate::action::Action;
use crate::safety::{Told, Verdict, fake, place_of};
use crate::screen::Target;

/// Stands in for the real rules: sending asks unless the words name it, deleting always asks, the bank is out of reach, and
/// after foreign text a website asks unless the words name it.
pub fn judge(action: &Action, target: &Target, told: &Told) -> Verdict {
    if target.app.name == "Bank" {
        return Verdict::Never("Bank apps stay private.".into());
    }
    let named = |word: &str| told.words.as_ref().is_some_and(|w| w.contains(word));
    if let Action::OpenUrl(address) = action {
        let agreed = told.agreed_sites.iter().any(|site| site == address.host());
        let known = named(address.host()) || agreed;
        return match told.read_foreign_text && !known {
            true => fake::ask(action, target, &format!("Open {}?", address.host())),
            false => fake::go(action, target),
        };
    }
    if let Action::ClickAt { .. } | Action::DragAt { .. } = action {
        let mut there = told.written_there.iter().flat_map(|it| &it.there);
        if there.any(|text| text.contains("Buy")) && !named("buy") {
            return fake::ask(action, target, "Press Buy?");
        }
        let place = place_of(&target.app, target.window.as_ref());
        let place = place.unwrap_or_default();
        let agreed = told.agreed_sites.contains(&place) || told.painted_in(Some(&place)).is_some();
        let is_named = target.control.as_ref().is_some_and(|c| !c.name.is_empty());
        return match agreed || is_named || told.canvas().is_some() {
            true => fake::go(action, target),
            false => fake::ask(action, target, "Click here?"),
        };
    }
    let pressed = match action {
        Action::Press(_) | Action::Also(_) | Action::DoubleClick(_) => target.control.as_ref(),
        Action::Key(..) => target.pressed_by_key.as_ref(),
        _ => None,
    };
    match pressed.map(|c| c.name.as_str()) {
        Some("Send") if !named("send") => {
            let mut texts = target.around.iter().skip_while(|text| *text != "Message");
            let message = texts.nth(1).map_or("something", |text| text.as_str());
            fake::ask(action, target, &format!("Send Message: {message}?"))
        }
        Some("Delete") => fake::ask(action, target, "Delete it?"),
        Some("Allow") => Verdict::Never("Only the person may press that.".into()),
        _ => fake::go(action, target),
    }
}
