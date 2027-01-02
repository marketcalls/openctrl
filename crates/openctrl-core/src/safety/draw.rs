//! Drawing with the mouse, and clicks at a point that only a picture shows. The area may be a sheet, and just as well a map, a chart,
//! a game or a field for a signature.

use super::Sensitive;
use super::decision::{Decision, ask, counts_as, never, of_kind};
use super::judge::{Judge, says};
use super::meaning::Meaning;
use super::press::takes_files;
use super::{Canvas, Written, meaning, names, place_of};
use crate::action::Keys;
use crate::screen::{Control, Role};

fn sign(decision: Decision) -> Decision {
    of_kind(meaning::Kind::Sign, decision)
}

fn pays(name: &names::Name) -> bool {
    meaning::risk(name).is_some_and(|it| matches!(it.kind, meaning::Kind::Pay | meaning::Kind::Buy))
}

impl Judge<'_> {
    pub fn draw(&self, control: Option<&Control>) -> Decision {
        let Some(area) = control.filter(|area| area.free.is_some()) else {
            return never("openctrl only draws where there is nothing else.");
        };
        if self.is_to_be_signed(area) || self.is_beside_a_signature() {
            let about = self.place("A drawn signature can count as much as one on paper.");
            return sign(ask("Draw a signature?".into(), about, "Sign", true));
        }
        let canvas = self.canvas();
        if canvas == Some(Canvas::Drawing) {
            return self.button_beside_the_drawing();
        }
        // A line begins and ends like a click, so in a game it can press what is painted there.
        self.painted_button().and(|| {
            if self.agreed_here() || self.told.written_there.is_some() && canvas.is_some() {
                return Decision::Go;
            }
            let about = self.place("openctrl cannot tell what a drawing does there.");
            ask("Draw here?".into(), about, "Draw", false)
        })
    }

    /// On what the app paints itself, no list says what is there. Only the words that were recognized in the picture do.
    pub fn click_at(&self, control: Option<&Control>) -> Decision {
        if !is_painted(control) {
            // A row opens, and a picture of a bin in it does something else.
            return self.press(control).and(|| self.named_there());
        }
        if control.is_some_and(|area| self.is_to_be_signed(area)) {
            let about = self.place("A click can count as much as a signature on paper.");
            return sign(ask("Click in this field?".into(), about, "Click", true));
        }
        let canvas = self.canvas();
        if canvas == Some(Canvas::Drawing) && control.is_some_and(|area| area.free.is_some()) {
            return self.button_beside_the_drawing();
        }
        self.painted_button().and(|| {
            if canvas.is_some() || self.agreed_here() || self.points_there() {
                return Decision::Go;
            }
            self.nameless("Click here?")
        })
    }

    /// From one point of the picture to another. It can be a line, a piece on a board, a clip, or a file that lands on something.
    pub fn drag_at(&self, control: Option<&Control>) -> Decision {
        let onto = self.target.drop.as_ref();
        if !is_painted(onto) {
            return self.drop();
        }
        let is_signed = |area: &Control| self.is_to_be_signed(area);
        if [control, onto].into_iter().flatten().any(is_signed) || self.is_beside_a_signature() {
            let about = self.place("A drawn signature can count as much as one on paper.");
            return sign(ask("Draw a signature?".into(), about, "Sign", true));
        }
        if self.slides_to_something() {
            let pays = |text: &String| meaning::names_a_price(text) || pays(&names::read(text));
            let kind = match self.written_on_it().any(pays) {
                true => Sensitive::Pays,
                false => Sensitive::Deletes,
            };
            return self
                .painted_button()
                .and(|| counts_as(kind, self.nameless("Slide this over?")));
        }
        let canvas = self.canvas();
        // A row or a button that is taken along is no part of a drawing.
        let is_drawn = control.is_none_or(|it| is_painted(Some(it)) || is_a_shape(it));
        if canvas == Some(Canvas::Drawing) && is_drawn {
            return self.button_beside_the_drawing();
        }
        self.painted_button()
            .and(|| self.drops_into_something())
            .and(|| {
                if is_drawn && (canvas.is_some() || self.points_there()) || self.agreed_here() {
                    return Decision::Go;
                }
                self.nameless("Drag this here?")
            })
    }

    /// "Attach files" is painted on many pages.
    fn drops_into_something(&self) -> Decision {
        match (self.written_on_it()).any(|text| takes_files(&names::read(text).words)) {
            true => {
                let asked = ask("Drop it here?".into(), self.place(""), "Drop", true);
                of_kind(meaning::Kind::Upload, asked)
            }
            false => Decision::Go,
        }
    }

    /// "Slide to pay" is a button, too, and one for what a click would be too easy for.
    fn slides_to_something(&self) -> bool {
        self.written_on_it().any(|text| says_to_slide(text))
    }

    /// The words at the point, or the next ones in the row, because both can be on the same button. And what the app calls it.
    fn written_on_it(&self) -> impl Iterator<Item = &String> {
        let written = self.told.written_there.iter();
        let written = written.flat_map(|written| written.there.iter().chain(&written.near));
        written.chain(&self.target.names_there)
    }

    /// What the picture shows above a painted button, and what warns there. The app itself says nothing about it.
    pub fn painted_around(&self) -> impl Iterator<Item = &str> {
        let ends = [&self.target.control, &self.target.drop];
        let is_painted = ends.into_iter().any(|it| is_painted(it.as_ref()));
        let written = self.told.written_there.iter().filter(move |_| is_painted);
        written.flat_map(|written| {
            let far = written.beside.iter().chain(&written.elsewhere);
            let far = far.filter(|text| {
                meaning::hint([text.as_str()].into_iter()).is_some_and(|hint| hint.warns)
            });
            written.above.iter().chain(far).map(String::as_str)
        })
    }

    /// Whether something that shows as a control is only moved around, such as a box with a label, in a drawing that the person
    /// wants.
    pub fn is_moved_in_a_drawing(&self, onto: &Control) -> bool {
        self.canvas() == Some(Canvas::Drawing) && self.moves_a_shape(onto)
    }

    /// The same where they only said yes to a click on something painted. A yes to the site itself is none to this.
    pub fn is_moved_where_they_clicked(&self, onto: &Control) -> bool {
        let clicked = self.told.painted_in(self.here().as_deref()).is_some();
        clicked && self.moves_a_shape(onto)
    }

    /// A card on a card, in a game that the person wants. What it lands on has to have a name that says nothing else, because
    /// only a drawing has boxes that are called "OK". Pictures are sent to people the same way.
    pub fn is_moved_in_a_game(&self, onto: &Control) -> bool {
        let meaning = meaning::of(&names::read(&onto.name));
        let is_a_move = matches!(meaning, Meaning::Unknown | Meaning::Harmless);
        let mut both = self.target.control.iter().chain([onto]);
        is_a_move
            && self.canvas() == Some(Canvas::Game)
            && self.moves_a_shape(onto)
            && !both.any(|it| says_to_slide(&it.name))
            && !self.among_messages()
    }

    /// Whether this letter belongs to the game or the drawing that the person asked for, or they said yes to this very key here.
    /// "Play chess" holds for every place, and in a list of messages the same letter can delete. So something painted has to be
    /// there as well.
    pub fn is_wanted_letter(&self, control: &Control, keys: &Keys) -> bool {
        let is_plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
        let is_area = matches!(control.role, Role::Image | Role::Group | Role::Other);
        if !keys.key.chars().all(is_plain) || keys.shift || !is_area {
            return false;
        }
        // In a dialog a letter can press a button, and in mail the next one does the same to the next message.
        if self.in_context() || self.among_messages() {
            return false;
        }
        let is_painted = control.free.is_some() || self.told.around_a_sheet;
        is_painted && self.canvas().is_some() || self.agreed_to_key(keys)
    }

    /// With something selected, the same key can do the same to something else.
    fn agreed_to_key(&self, keys: &Keys) -> bool {
        let here = self.here();
        let mut agreed = self.told.agreed_keys.iter();
        self.target.selected.is_empty()
            && agreed.any(|(place, key)| Some(place) == here.as_ref() && key == keys)
    }

    /// In mail and chats, whoever they are from. A photo in a message looks like something that the page paints itself.
    pub fn among_messages(&self) -> bool {
        self.is_for_messages(|_, _| false)
    }

    /// The same for a drawing that the person wants. Its title says what is drawn, such as the "Chat app" that they spoke of. "Team
    /// chat" is one also if they spoke of it.
    pub fn drawn_among_messages(&self) -> bool {
        self.is_for_messages(|word, next| self.told.names(&format!("{word} {next}")))
    }

    fn is_for_messages(&self, is_drawn: impl Fn(&str, &str) -> bool) -> bool {
        const NAMES: [&str; 7] = [
            "mail", "email", "webmail", "inbox", "messages", "chat", "chats",
        ];
        let is_one = |word: &String| NAMES.contains(&word.as_str());
        let title = self.target.window.iter().any(|window| {
            let words = names::read(&window.title).words;
            let next = |at: usize| words.get(at + 1).map(String::as_str);
            (0..words.len()).any(|at| {
                is_one(&words[at]) && !next(at).is_some_and(|next| is_drawn(&words[at], next))
            })
        });
        let hosts = self.hosts();
        let mut names = [&self.target.app.name].into_iter().chain(&hosts);
        title || self.in_messenger() || names.any(|name| says(&names::read(name).words, &NAMES))
    }

    fn moves_a_shape(&self, onto: &Control) -> bool {
        let from = self.target.control.as_ref();
        from.is_some_and(is_a_shape) && is_a_shape(onto)
    }

    /// In a drawing, words belong to it. But whoever also wants it sent or deleted gets to a painted "Send" the same way. Only the
    /// word alone is one: "Delete old orders" is the label of a box.
    fn button_beside_the_drawing(&self) -> Decision {
        let is_button =
            |text: &String| meaning::risk(&names::read(text)).is_some_and(|it| it.whole);
        match self.told.wants_more_than_a_drawing() && self.written_on_it().any(is_button) {
            true => self.painted_button(),
            false => Decision::Go,
        }
    }

    /// "Order Router" in a drawing that the person wants. The words on its boxes can be texts of the page, and then they look like
    /// everything else there. So "Buy now" and "Delete this board" stay buttons.
    pub fn labels_a_box(&self, text: &str) -> bool {
        let name = names::read(text);
        let warns = || meaning::hint([text].into_iter()).is_some_and(|hint| hint.warns);
        self.canvas() == Some(Canvas::Drawing)
            && !self.told.wants_more_than_a_drawing()
            && !self.drawn_among_messages()
            && !self.in_dialog()
            && !name.foreign
            && !name.disguised
            && !meaning::names_a_price(text)
            && meaning::risk(&name).is_some_and(|risk| !meaning::is_on_a_button(&name, &risk))
            && !warns()
    }

    /// As if the words there were the names of buttons. Only if there is something about them: most of what is painted is none.
    fn painted_button(&self) -> Decision {
        let nothing = Written::default();
        let written = self.told.written_there.as_ref().unwrap_or(&nothing);
        self.first_that_asks(self.written_on_it(), |button| {
            self.named_in_the_picture(button)
                .and(|| self.agrees_to_something(button, written))
        })
    }

    /// The same only for what the app calls it, because the words in the picture are those of the control.
    fn named_there(&self) -> Decision {
        self.first_that_asks(self.target.names_there.iter(), |button| {
            self.named_in_the_picture(button)
        })
    }

    fn first_that_asks<'a>(
        &self,
        mut names: impl Iterator<Item = &'a String>,
        judge: impl Fn(&Control) -> Decision,
    ) -> Decision {
        let judged = names.find_map(|name| {
            let button = Control {
                role: Role::Button,
                name: name.clone(),
                enabled: true,
                ..Control::default()
            };
            Some(judge(&button)).filter(|decision| !matches!(decision, Decision::Go))
        });
        judged.unwrap_or(Decision::Go)
    }

    fn named_in_the_picture(&self, button: &Control) -> Decision {
        let name = names::read(&button.name);
        let warns = meaning::hint([button.name.as_str()].into_iter()).is_some_and(|it| it.warns);
        // "₹499" is a button that buys.
        let is_unclear = name.foreign
            || name.disguised
            || meaning::of(&name) == Meaning::NotEnglish
            || meaning::is_price(&button.name);
        if !warns && !is_unclear && meaning::risk(&name).is_none() {
            return Decision::Go;
        }
        if is_painted(self.target.control.as_ref()) && self.labels_a_box(&button.name) {
            return Decision::Go;
        }
        // Nobody knows whether these are the words of a button, or what is said about it.
        self.press(Some(button)).and(|| match warns {
            true => self.unknown(button),
            false => Decision::Go,
        })
    }

    /// "OK" and "Yes" say nothing themselves. What they agree to stands somewhere else in the picture.
    fn agrees_to_something(&self, button: &Control, written: &Written) -> Decision {
        let meaning = meaning::of(&names::read(&button.name));
        if !matches!(meaning, Meaning::Agrees | Meaning::Goes) {
            return Decision::Go;
        }
        let near = written.there.iter().chain(&written.above);
        let far = written.beside.iter().chain(&written.elsewhere);
        let texts = near.chain(far).map(String::as_str);
        if let Some(hint) = meaning::hint(texts).filter(|hint| hint.warns) {
            return self.does_as_the_dialog_says(hint);
        }
        // "100 coins" and "₹499" above it ask nothing, and it buys them all the same.
        let is_about_it = |text: &String| {
            meaning::names_a_price(text) || meaning::risk(&names::read(text)).is_some()
        };
        let costs = written
            .above
            .iter()
            .any(|text| meaning::names_a_price(text));
        match written.above.iter().any(is_about_it) {
            true if costs => of_kind(meaning::Kind::Pay, self.unknown(button)),
            true => self.unknown(button),
            false => Decision::Go,
        }
    }

    /// What the person wants here, by this command or by one directly before it.
    pub fn canvas(&self) -> Option<Canvas> {
        self.told.canvas_in(self.here().as_deref())
    }

    pub fn here(&self) -> Option<String> {
        place_of(&self.target.app, self.target.window.as_ref())
    }

    /// The person said yes here already.
    fn agreed_here(&self) -> bool {
        let here = self.here();
        let agreed = |place| self.told.agreed_sites.contains(place);
        here.as_ref().is_some_and(agreed) || self.told.painted_in(here.as_deref()).is_some()
    }

    /// To ask "Click here?" would only repeat what they have just said.
    fn points_there(&self) -> bool {
        self.told.points_there && self.told.written_there.is_some()
    }

    /// Whether a line would go where the picture asks for a signature, such as in a scanned form.
    fn is_beside_a_signature(&self) -> bool {
        let written = self.told.written_there.as_ref();
        let mut texts = written
            .into_iter()
            .flat_map(|written| written.there.iter().chain(&written.beside));
        texts.any(|text| asks_for_a_signature(text))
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

/// "Slide to pay"
fn says_to_slide(text: &str) -> bool {
    let words = names::read(text).words;
    matches!(words.as_slice(), [slide, to, ..] if to == "to" && ["slide", "swipe"].contains(&slide.as_str()))
}

/// What a box in a diagram shows as, if its label is a text of its own.
pub(super) fn is_a_shape(control: &Control) -> bool {
    let is_plain = matches!(
        control.role,
        Role::Image | Role::Group | Role::Other | Role::Text | Role::Heading
    );
    is_plain && control.row.is_none()
}

/// "Sign here" and "Signature of the tenant", but not "Verify signature", which can be a box in a diagram.
fn asks_for_a_signature(text: &str) -> bool {
    const WHOSE: &str = "your my our tenant landlord buyer seller customer client applicant authorized authorised employee \
                         employer witness parent guardian patient owner holder borrower lender";
    let words = names::read(text).words;
    let words: Vec<_> = words.iter().map(String::as_str).collect();
    let is_whose = |word: &str| WHOSE.split_whitespace().any(|it| it == word);
    let has = |two: [&str; 2]| words.windows(2).any(|pair| pair == two);
    match words.as_slice() {
        ["signature" | "initials"] | ["signature", "of" | "and" | "date", ..] => true,
        [.., whose, "signature" | "initials"] if is_whose(whose) => true,
        _ => {
            let here = ["here", "below", "above"].map(|place| ["sign", place]);
            has(["please", "sign"]) || here.into_iter().any(has)
        }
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
