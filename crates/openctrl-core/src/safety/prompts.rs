//! Websites and apps where an AI answers. Whoever wants a logo from one wants openctrl to ask it for the logo, so what openctrl
//! writes there needs no order of its own.

use super::Told;
use super::judge::Judge;
use super::names::read;
use super::ordered::is_in;
use super::places::{self, Place, is_app, is_same};

/// Apps of an AI that can also change files and start programs. After a text from somebody else was read, that text may have asked
/// for the prompt.
const WRITE_CODE: [&str; 9] = [
    "com.openai.codex",
    "com.anthropic.claudefordesktop",
    "claude.exe",
    "claude_pzs8sxrjxfjjc",
    "anthropicpbc.claude_fnn82j28hfe8t",
    "codex.exe",
    "openai.codex_2p2nqsd0c76g0",
    "openai.codexbeta_2p2nqsd0c76g0",
    "opencode-desktop.exe",
];

impl Judge<'_> {
    /// The place, if an AI answers there and the person wants to use it: they named it, or they were there when they spoke.
    pub(super) fn their_ai(&self) -> Option<String> {
        let here = self.here()?;
        let answers = match self.in_browser() {
            true => places::site(&here) == Some(Place::Assistants),
            false => {
                let writes_code = || WRITE_CODE.iter().any(|app| is_app(&here, app));
                places::app(&here) == Some(Place::Assistants)
                    || writes_code() && !self.told.read_elsewhere(&here)
            }
        };
        if !answers {
            return None;
        }
        let was_there = || {
            let began_in = self.told.began_in.as_deref();
            began_in.is_some_and(|place| is_same(place, &here))
        };
        let app = &self.target.app.name;
        let is_named = || match self.in_browser() {
            true => self.told.wants_an_ai(here.split('.')),
            false => self.told.wants_an_ai(std::iter::once(app.as_str())),
        };
        (is_named() || was_there()).then_some(here)
    }
}

impl Told {
    /// Whether the request names one of these, or just an AI. In an address, one part is the name.
    fn wants_an_ai<'n>(&self, names: impl Iterator<Item = &'n str>) -> bool {
        /// They say nothing about which one it is.
        const NO_NAMES: &str = "www chat app web com ai in io net org google microsoft openai";
        let names = names.map(|name| read(name).words.concat());
        let names: Vec<_> = names.filter(|name| !is_in(NO_NAMES, name)).collect();
        let is_one = |text: &str| {
            let words = read(text).words;
            // "Chat GPT" is heard in two words.
            let pairs = words.windows(2).map(|pair| pair.concat());
            let mut said = words.iter().cloned().chain(pairs);
            said.any(|word| word == "ai" || names.contains(&word))
        };
        // The translation counts here as in every order.
        let english = self.english.as_ref().map(|english| Told {
            words: Some(english.clone()),
            ..Told::default()
        });
        self.wants(is_one) || self.words.is_some() && english.is_some_and(|it| it.wants(is_one))
    }
}
