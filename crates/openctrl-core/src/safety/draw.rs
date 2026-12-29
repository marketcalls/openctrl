//! Drawing with the mouse, and clicks at a point that only a picture shows. The area may be a sheet, and just as well a map, a chart,
//! a game or a field for a signature.

use super::decision::{Decision, ask, never};
use super::judge::Judge;
use super::{Canvas, meaning, names, place_of};
use crate::screen::{Control, Role};

impl Judge<'_> {
    pub fn draw(&self, control: Option<&Control>) -> Decision {
        let Some(area) = control.filter(|area| area.free.is_some()) else {
            return never("openctrl only draws where there is nothing else.");
        };
        if self.is_to_be_signed(area) {
            let about = self.place("A drawn signature can count as much as one on paper.");
            return ask("Draw a signature?".into(), about, "Sign", true);
        }
        if self.told.canvas() == Some(Canvas::Drawing) {
            return Decision::Go;
        }
        // A line begins and ends like a click, so in a game it can press what is painted there.
        let there = self.told.written_there.as_deref();
        self.painted_button(there.unwrap_or_default()).and(|| {
            if self.agreed_here() || there.is_some() && self.told.canvas().is_some() {
                return Decision::Go;
            }
            let about = self.place("openctrl cannot tell what a drawing does there.");
            ask("Draw here?".into(), about, "Draw", false)
        })
    }

    /// On what the app paints itself, no list says what is there. Only the words that were recognized in the picture do.
    pub fn click_at(&self, control: Option<&Control>) -> Decision {
        if !is_painted(control) {
            return self.press(control);
        }
        if control.is_some_and(|area| self.is_to_be_signed(area)) {
            let about = self.place("A click can count as much as a signature on paper.");
            return ask("Click in this field?".into(), about, "Click", true);
        }
        let canvas = self.told.canvas();
        if canvas == Some(Canvas::Drawing) && control.is_some_and(|area| area.free.is_some()) {
            return Decision::Go;
        }
        let there = self.told.written_there.as_deref().unwrap_or_default();
        self.painted_button(there).and(|| {
            if canvas.is_some() || self.agreed_here() {
                return Decision::Go;
            }
            self.nameless("Click here?")
        })
    }

    /// As if these words were the name of a button. Only if there is something about them: most of what is painted is none.
    fn painted_button(&self, words: &str) -> Decision {
        let name = names::read(words);
        let warns = meaning::hint([words].into_iter()).is_some_and(|hint| hint.warns);
        if !warns && !name.foreign && !name.disguised && meaning::risk(&name).is_none() {
            return Decision::Go;
        }
        let button = Control {
            role: Role::Button,
            name: words.into(),
            enabled: true,
            ..Control::default()
        };
        // Nobody knows whether these are the words of a button, or what is said about it.
        self.press(Some(&button)).and(|| match warns {
            true => self.unknown(&button),
            false => Decision::Go,
        })
    }

    /// The person said yes here already, during this task.
    fn agreed_here(&self) -> bool {
        let place = place_of(&self.target.app, self.target.window.as_ref());
        place.is_some_and(|place| self.told.agreed_sites.contains(&place))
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

/// Whether nothing but a picture can say what is at this point.
pub(crate) fn is_painted(control: Option<&Control>) -> bool {
    control.is_none_or(|control| {
        let empty = |text: &str| text.trim().is_empty();
        let says_nothing = empty(&control.name) && control.row.as_deref().is_none_or(empty);
        let holds_more = matches!(control.role, Role::Image | Role::Group | Role::Other);
        control.free.is_some() || holds_more && says_nothing
    })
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
