//! Goes through the rules for one action. Each rule looks for a reason to ask or to refuse, and the strictest one counts.

use super::called::is_front_page;
use super::decision::{Decision, ask, gives_away, harmless, needs, never};
use super::meaning::{self, Meaning};
use super::names::{self, shown};
use super::{Rules, Told};
use crate::action::{Action, Click, Dial};
use crate::address::Address;
use crate::answer::has_number;
use crate::screen::{Control, Role, Target};

pub(super) struct Judge<'a> {
    pub rules: &'a Rules,
    pub action: &'a Action,
    pub target: &'a Target,
    pub told: &'a Told,
}

impl Judge<'_> {
    pub fn decide(&self) -> Decision {
        self.app()
            .and(|| self.page())
            .and(|| self.charts())
            .and(|| self.commands())
            .and(|| self.aim())
            .and(|| match self.their_ai() {
                None => self.effect(),
                ai => needs(self.effect(), |needs| needs.prompts = ai),
            })
    }

    /// The name of a page says nothing about the button in its middle.
    fn aim(&self) -> Decision {
        let clicks = matches!(
            self.action,
            Action::Press(_)
                | Action::Also(_)
                | Action::DoubleClick(_)
                | Action::RightClick(_)
                | Action::Drag { .. }
        );
        let control = self.target.control.as_ref();
        match clicks && control.is_some_and(|it| it.frame) {
            true => never(
                "This is a whole window, page or bar. A click would hit whatever lies in its middle. Choose something in it.",
            ),
            false => Decision::Go,
        }
    }

    fn effect(&self) -> Decision {
        let control = self.target.control.as_ref();
        if self.writes_a_command() {
            return self.fill_in();
        }
        match self.action {
            Action::OpenApp(_)
            | Action::FocusWindow(_)
            | Action::Hover(_)
            | Action::ShowMenu(_)
            | Action::Arrange(..)
            | Action::Scroll { .. }
            | Action::WaitFor(..) => Decision::Go,
            Action::Adjust(dial) => self.adjust(*dial),
            Action::Photograph(name, _) => self.photograph(name),
            Action::CloseApp(_) => self.close(),
            Action::EndApp(_) => self.end(),
            Action::OpenUrl(address) => self.open(address),
            Action::Press(_) => self.press(control).and(|| self.overwrite(control)),
            Action::Also(_) => self.press(control),
            Action::ClickAt { how, .. } => {
                let opens = match how {
                    Click::Twice => self.opens(control),
                    // Stricter than for something in the list: what looks like a menu here can be anything.
                    Click::Once | Click::Right => Decision::Go,
                };
                opens.and(|| self.click_at(control))
            }
            Action::DragAt { .. } => self.drag_at(control),
            Action::DoubleClick(_) => self.opens(control).and(|| self.press(control)),
            Action::RightClick(_) if control.is_none() => self.nameless("Click here?"),
            Action::RightClick(_) => Decision::Go,
            Action::Menu(path) => {
                let named = control.filter(|control| !control.name.is_empty());
                self.menu(path)
                    .and(|| named.map_or(Decision::Go, |control| self.press(Some(control))))
                    .and(|| self.overwrite(control))
            }
            Action::Drag { .. } => self.drop(),
            Action::Draw(..) => self.draw(control),
            Action::ReadText(_) => match control {
                Some(control) if is_secret(control) => never("openctrl does not read passwords."),
                _ => Decision::Go,
            },
            Action::SetValue(_, text) => self.fill_in().and(|| self.set(control, text)),
            Action::Replace { old, new, .. } => {
                self.fill_in().and(|| self.replace(control, old, new))
            }
            Action::Select(..) => match control {
                Some(control) if is_secret(control) => never("openctrl does not read passwords."),
                Some(_) => Decision::Go,
                None => self.nameless("Select something here?"),
            },
            Action::Type(_, text) => self
                .fill_in()
                .and(|| self.type_into(control, Some(text)))
                .and(|| self.overwrite(control)),
            Action::Key(_, keys) => self.key(control, keys).and(|| self.overwrite(control)),
        }
    }

    fn photograph(&self, name: &str) -> Decision {
        if self.told.words.is_some() {
            return Decision::Go;
        }
        ask(
            format!("Save a picture of \u{201c}{}\u{201d}?", shown(name, 40)),
            "The program that asks for it could look at the file.".into(),
            "Save",
            false,
        )
    }

    /// The sound and the like can be heard and turned back at once. Dark mode is a setting, and a number can be loud right away.
    fn adjust(&self, dial: Dial) -> Decision {
        let for_a_program = match dial {
            _ if self.told.words.is_some() => None,
            Dial::Screenshot => Some((
                "Save a picture of your whole screen?",
                "The program that asks for it could look at the file.",
                "Save",
            )),
            Dial::OpenScreenshot => Some((
                "Open the last screenshot?",
                "The program that asks for it could see everything in it.",
                "Open",
            )),
            _ => None,
        };
        if let Some((title, why, yes)) = for_a_program {
            return ask(title.into(), why.into(), yes, false);
        }
        if let Dial::Volume(percent) = dial {
            return self.volume(percent);
        }
        let (mode, word) = match dial {
            Dial::DarkMode => ("dark mode", "dark"),
            Dial::LightMode => ("light mode", "light"),
            _ => return Decision::Go,
        };
        if !self.told.read_foreign_text || self.told.names(word) {
            return Decision::Go;
        }
        let about = "It changes how all your apps look.";
        ask(format!("Turn on {mode}?"), about.into(), "Turn on", false)
    }

    fn volume(&self, percent: u8) -> Decision {
        let is_said = || self.told.wants(|text| has_number(text, percent.into()));
        if percent == 0 || !self.told.read_foreign_text || is_said() {
            return Decision::Go;
        }
        ask(
            format!("Set the volume to {percent} percent?"),
            "It could be loud.".into(),
            "Set",
            false,
        )
    }

    pub fn open(&self, address: &Address) -> Decision {
        let host = address.host();
        let site = self.site(host);
        let named = self.told.names_site(host);
        let called = named || self.told.calls_site(host);
        let searches = self.told.looks_for_own_words(address);
        let url = address.as_str();
        let extra = url
            .split_once("://")
            .and_then(|(_, rest)| rest.split_once('/'));
        let extra = !searches
            && extra.is_some_and(|(_, extra)| {
                !extra.is_empty() && !is_front_page(extra) && !self.told.has_words(extra)
            });
        let hides_letters = host.split('.').any(|part| part.starts_with("xn--"));
        let agent = self.told.words.is_none();
        let agreed = self.told.agreed(host);
        let tells = || {
            let named = |part: &str| self.told.has_words(part);
            carries_data(url) || self.told.visited.tells(address, named)
        };
        if agreed && !self.told.fills_in_secret && (searches || !tells()) {
            return site;
        }
        if self.told.fills_in_secret && (!named || self.told.doubts()) {
            return site.and(|| self.fill_in_at(shown(host, 60), url));
        }
        if !agent && is_search(address) {
            return site;
        }
        site.and(|| {
            if agent
                || (self.told.read_foreign_text && (!called || extra))
                || (hides_letters && !named)
            {
                let asked = ask(
                    format!("Open {}?", shown(host, 60)),
                    // Whole, because at its end it can carry something along.
                    url.into(),
                    "Open",
                    false,
                );
                // If they say the name of a site, it opens at once. What comes after the name can tell somebody something.
                match () {
                    _ if hides_letters || tells() => gives_away(asked),
                    _ if extra => asked,
                    _ => harmless(asked),
                }
            } else {
                Decision::Go
            }
        })
    }

    // What is around

    pub fn in_english(&self) -> bool {
        let language = self
            .target
            .language
            .as_deref()
            .unwrap_or_default()
            .to_lowercase();
        language.split(['-', '_']).next() == Some("en")
            && !(self.asks_something() && self.is_in_other_letters())
    }

    /// A page can say that it is English and still ask in Hindi. Then nobody knows what its "OK" does. The names of the buttons
    /// say nothing about it, and neither does what somebody filled in.
    pub fn is_in_other_letters(&self) -> bool {
        let window = self.target.window.as_ref();
        if window.is_none_or(|window| window.address.is_none()) {
            return false;
        }
        let written = |text: &&String| {
            let mut fields = self.target.fields.iter();
            fields.any(|field| field.content == **text)
        };
        let is_text = |text: &&String| {
            matches!(
                meaning::of(&names::read(text)),
                Meaning::Unknown | Meaning::NotEnglish
            )
        };
        let around = self.target.around.iter();
        let texts = around.filter(|text| !written(text) && is_text(text));
        let words = texts.flat_map(|text| text.split_whitespace());
        let words = words.filter(|word| word.contains(char::is_alphabetic));
        let is_english = |word: &&str| word.chars().all(|c| c.is_ascii() || !c.is_alphabetic());
        let (english, others): (Vec<_>, Vec<_>) = words.partition(is_english);
        others.len() > english.len()
    }

    pub fn in_dialog(&self) -> bool {
        self.target
            .window
            .as_ref()
            .is_some_and(|window| window.dialog)
    }

    /// In a dialog, a form or a message window
    pub fn in_context(&self) -> bool {
        !self.target.around.is_empty() || self.in_dialog()
    }

    /// Something stands in a field beside it that a button could send. A text that only stays in a document does not count.
    pub fn is_written(&self) -> bool {
        self.is_written_if(|_| true)
    }

    /// The same for a field with one of these words in its name.
    pub fn is_written_into(&self, fields: &[&str]) -> bool {
        self.is_written_if(|name| says(name, fields))
    }

    fn is_written_if(&self, counts: impl Fn(&[String]) -> bool) -> bool {
        let mut fields = self.target.fields.iter();
        !self.writes_documents()
            && fields.any(|field| {
                let name = names::read(&field.name).words;
                !field.content.trim().is_empty() && !searches(&name) && counts(&name)
            })
    }

    /// There is a field for a text, and it is certain that nothing stands in it.
    pub fn has_nothing_to_send(&self) -> bool {
        let fields = self.target.fields.iter();
        let mut fields = fields
            .filter(|field| !searches(&names::read(&field.name).words))
            .peekable();
        self.target.complete
            && fields.peek().is_some()
            && fields.all(|field| field.content.trim().is_empty())
    }

    /// Without the name of the button itself, and without what somebody wrote into a field: that is no warning.
    pub fn texts_around(&self, control: &Control) -> Vec<&str> {
        let window = self
            .target
            .window
            .iter()
            .filter(|window| window.dialog)
            .map(|window| window.title.as_str());
        let texts = self.target.around.iter().map(String::as_str).chain(window);
        let written = |text: &str| {
            let mut fields = self.target.fields.iter();
            fields.any(|field| field.content == text && field.name != text)
        };
        texts
            .filter(|text| !text.trim().is_empty() && *text != control.name && !written(text))
            .collect()
    }
}

/// Only the search itself. Some of these sites also lead on to others.
fn is_search(address: &Address) -> bool {
    const SEARCHES: [(&str, &str); 9] = [
        ("google.com", "/search"),
        ("bing.com", "/search"),
        ("duckduckgo.com", "/"),
        ("ecosia.org", "/search"),
        ("search.brave.com", "/search"),
        ("startpage.com", "/do/search"),
        ("qwant.com", "/"),
        // Whoever wants to hear a song names no site. It learns the words and nobody else does, as with the others.
        ("youtube.com", "/results"),
        ("music.youtube.com", "/search"),
    ];
    let host = address.host();
    let host = host.strip_prefix("www.").unwrap_or(host);
    let url = address.as_str();
    let path = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split_once('/'));
    let path = path.and_then(|(_, rest)| rest.split(['?', '#']).next());
    SEARCHES
        .iter()
        .any(|(site, search)| *site == host && path == Some(&search[1..]))
}

/// Whether it could take something along that was read before. Even a site that the person agreed to must not get that.
fn carries_data(url: &str) -> bool {
    const LONGEST: usize = 200;
    url.contains(['?', '#']) || url.len() > LONGEST
}

/// A field whose text nobody else may see
pub(super) fn is_secret(control: &Control) -> bool {
    let words = names::read(&control.name).words;
    let field = matches!(control.role, Role::TextField | Role::TextArea | Role::Other);
    let secret = [
        "password",
        "passcode",
        "passphrase",
        "pin",
        "cvv",
        "cvc",
        "security code",
        "recovery key",
        "recovery phrase",
        "secret key",
        "private key",
        "one time code",
        "verification code",
    ];
    control.role == Role::PasswordField
        || (field && says(&words, &secret) && !is_postal_code(&control.name))
}

/// What the post in India calls its six digits: "Area PIN code". With any other word it may be the one of a card.
pub fn is_postal_code(name: &str) -> bool {
    const BESIDE: &str = "\
        area postal post delivery shipping billing zip address city town locality state enter please check valid required \
        optional or the a of for to residential permanent office home pickup destination digit digits";
    let words = names::read(name)
        .words
        .join(" ")
        .replace("pin code", "pincode");
    let is_beside = |word: &str| {
        let is_code = word.len() == 6 && word.bytes().all(|it| it.is_ascii_digit());
        is_code || word == "6" || BESIDE.split_whitespace().any(|it| it == word)
    };
    words.split(' ').any(|word| word == "pincode")
        && words
            .split(' ')
            .all(|word| word == "pincode" || is_beside(word))
}

/// What stands in such a field goes to nobody.
fn searches(name: &[String]) -> bool {
    says(name, &["search", "find", "filter", "document"])
}

/// Whether one of these phrases is in it.
pub(super) fn says(words: &[String], phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| {
        let begins = |at: usize| {
            let mut words = words[at..].iter();
            phrase
                .split(' ')
                .all(|word| words.next().is_some_and(|next| next == word))
        };
        (0..words.len()).any(begins)
    })
}
