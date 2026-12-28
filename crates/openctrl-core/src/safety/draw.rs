//! Drawing with the mouse. The area may be a sheet, and just as well a map, a chart, a game or a field for a signature.

use super::decision::{Decision, ask, never};
use super::judge::Judge;
use super::{names, place_of};
use crate::screen::Control;

impl Judge<'_> {
    pub fn draw(&self, control: Option<&Control>) -> Decision {
        let Some(area) = control.filter(|area| area.free.is_some()) else {
            return never("openctrl only draws where there is nothing else.");
        };
        if self.is_to_be_signed(area) {
            let about = self.place("A drawn signature can count as much as one on paper.");
            return ask("Draw a signature?".into(), about, "Sign", true);
        }
        let place = place_of(&self.target.app, self.target.window.as_ref());
        let agreed = place.is_some_and(|place| self.told.agreed_sites.contains(&place));
        if agreed || self.told.wants_drawing() {
            return Decision::Go;
        }
        let about = self.place("openctrl cannot tell what a drawing does there.");
        ask("Draw here?".into(), about, "Draw", false)
    }

    /// Whether anything around this area is about a signature.
    fn is_to_be_signed(&self, area: &Control) -> bool {
        let window = self.target.window.as_ref().map(|window| &window.title);
        let texts = std::iter::once(&area.name)
            .chain(&area.row)
            .chain(window)
            .chain(&self.target.around);
        texts.into_iter().any(|text| is_about_signing(text))
    }
}

/// "Sign here" and "Your initials", but not "Sign in".
fn is_about_signing(text: &str) -> bool {
    const ALWAYS: [&str; 6] = [
        "signature",
        "signatures",
        "initials",
        "autograph",
        "signing",
        "countersign",
    ];
    const ACCOUNT: [&str; 6] = ["in", "up", "out", "on", "off", "into"];
    let words = names::read(text).words;
    let signs = words.iter().enumerate().any(|(at, word)| {
        let next = words.get(at + 1).map_or("", String::as_str);
        word == "sign" && !ACCOUNT.contains(&next)
    });
    signs || words.iter().any(|word| ALWAYS.contains(&word.as_str()))
}
