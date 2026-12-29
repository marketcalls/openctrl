//! The menu bar of a Mac. It belongs to no window, so "click File" looks for it there if nothing in the window is called so. Then
//! its items can be named, too, and "show numbers" is about them.

use super::{How, Numbered, Touch, Touched, in_order, names, same, shown};
use crate::action::Action;
use crate::local;
use crate::safety::Told;
use crate::screen::{Control, Look, MenuItem};
use crate::spoken::plain_words;
use crate::task::{Hands, Outcome, System};

impl Touch {
    /// What this does while a menu of the menu bar is open. Nothing if it is about something else.
    pub(super) fn in_open_menu(
        &self,
        look: &Look,
        told: &Told,
        hands: &mut Hands,
    ) -> Option<Touched> {
        let items: Vec<Control> = look.menu.iter().map(|it| it.control.clone()).collect();
        if items.is_empty() {
            return None;
        }
        let found = match self {
            Touch::Named(name, How::Press)
            | Touch::Chosen {
                name, tick: None, ..
            } => names::called(name, &items),
            Touch::Numbered(before, How::Press) => same(before, &items).into_iter().collect(),
            Touch::ShowNumbers => {
                let can_be_chosen = items.iter().filter(|it| it.enabled && !it.name.is_empty());
                let numbered = Numbered::Controls(in_order(can_be_chosen.collect()));
                return Some(Touched::Which(numbered));
            }
            // Return would choose whatever is marked there, and nobody has judged that.
            Touch::Keys(stroke, _) if let Some(key) = stroke.named_key() => {
                if key != "escape" {
                    let why = "A menu is open.\nSay what you want in it, or press escape.";
                    return Some(Touched::Over(Outcome::Said(why.into())));
                }
                let closed = local::step(&Action::ShowMenu(vec![]), look, told, hands);
                return Some(over(closed, "Closed the menu".into()));
            }
            _ => return None,
        };
        let [control] = found[..] else {
            let which = || Touched::Which(Numbered::Controls(in_order(found.clone())));
            return (!found.is_empty()).then(which);
        };
        let item = look.menu.iter().find(|it| it.control.id == control.id)?;
        let is_chosen = match self {
            Touch::Named(name, _) | Touch::Chosen { name, .. } => names::is_whole(name, control),
            _ => true,
        };
        let chosen = is_chosen.then(|| told.chosen());
        Some(choose(item, look, chosen.as_ref().unwrap_or(told), hands))
    }

    /// Opens the menu of the menu bar that is called so. Nothing if there is none.
    pub(super) fn open_menu(
        &self,
        system: Option<System>,
        look: &Look,
        told: &Told,
        hands: &mut Hands,
    ) -> Option<Touched> {
        let (Touch::Named(name, How::Press), Some(System::Mac)) = (self, system) else {
            return None;
        };
        let name = without_kind(name);
        let action = Action::ShowMenu(vec![name.clone()]);
        // Most of what is said is about something else. Then the menu bar has nothing to say to it.
        hands.desktop.find(&action, look).ok()?;
        let opened = local::step(&action, look, told, hands);
        Some(over(opened, format!("Opened the menu {name}")))
    }
}

/// As a menu command, so that the same rules count as without an open menu. They have to know what is selected in the window, so
/// the menu closes first.
fn choose(item: &MenuItem, look: &Look, told: &Told, hands: &mut Hands) -> Touched {
    let name = shown(&item.control);
    if !item.control.enabled {
        let why = format!("\u{201c}{name}\u{201d} is switched off.");
        return Touched::Over(Outcome::Said(why));
    }
    if item.is_menu {
        let opened = local::step(&Action::ShowMenu(item.path.clone()), look, told, hands);
        return over(opened, format!("Opened the menu {name}"));
    }
    let look = match local::without_menu(look.clone(), told, hands) {
        Ok(look) => look,
        Err(end) => return Touched::Over(end),
    };
    let chosen = local::step(&Action::Menu(item.path.clone()), &look, told, hands);
    over(chosen, How::Press.done(&item.control))
}

fn over(result: Result<Option<String>, Outcome>, done: String) -> Touched {
    Touched::Over(result.map_or_else(|end| end, |_| Outcome::Done(done)))
}

/// "The file menu" is called "File".
fn without_kind(name: &str) -> String {
    let words = plain_words(name);
    let is_kind = |word: &str| word == "menu";
    match &words[..] {
        [name @ .., kind] if is_kind(kind) && !name.is_empty() => name.join(" "),
        [kind, name @ ..] if is_kind(kind) && !name.is_empty() => name.join(" "),
        _ => name.into(),
    }
}
