//! What listening needs while the bar is closed: for the name of openctrl, and for the few words of a recording.

use super::{chosen, lock};
use crate::models::{Models, language};
use crate::voice::player::OwnPlayer;
use crate::voice::{Besides, Microphone, Place, Recognizer, without_own_sound};
use futures::channel::mpsc::UnboundedSender;
use openctrl_core::settings::{Speech as Speaking, SpeechBy};
use openctrl_desktop::microphone::{self, Trouble};
use openctrl_desktop::session;
use openctrl_speech::{Heard, Installed, Language, Speech};
use openctrl_ui::{Aim, Aside, AtWork, Moment, RunningFilm};
use std::sync::{Arc, Mutex};

/// What recognizes the words, always on this computer.
pub struct Knows {
    model: Installed,
    language: &'static Language,
    /// The same as for everything that the person says, and not the small one that only waits for the name.
    pub is_usual: bool,
}

impl Knows {
    /// A recording hears its own words in the language of the person, if openctrl knows that here. With a service only the small model
    /// for the name does that, in English: nobody has opened the bar, so no service gets what they say to others.
    pub fn now(set: &Speaking, is_recording: bool, models: &Models) -> Option<Knows> {
        let is_own = is_recording && set.by == SpeechBy::ThisComputer;
        let own = language(set).filter(|_| is_own);
        let own = own.and_then(|language| {
            Some(Knows {
                model: models.ready_for(language)?,
                language,
                is_usual: true,
            })
        });
        own.or_else(|| {
            Some(Knows {
                model: models.ready_for_the_name()?,
                language: Language::english(),
                is_usual: false,
            })
        })
    }
}

/// The one that may be on all the time. Nothing if that is a headset only because there is no other: its music would sound bad all
/// day.
pub fn for_the_name<'a>(
    all: &'a [microphone::Microphone],
    wanted: Option<&str>,
) -> Option<&'a str> {
    let choice = microphone::choose(all, wanted)?;
    let is_good = choice.why != microphone::Why::OnlyHeadset;
    is_good.then_some(choice.microphone.id.as_str())
}

/// What waiting for the name needs. The words go nowhere from here.
pub struct Nearby<'a> {
    /// The one that the person has chosen.
    pub microphone: Option<String>,
    pub knows: Knows,
    pub speech: &'a Speech,
    pub expected: Vec<String>,
    /// The recording that hears the person as well.
    pub film: Option<Arc<dyn RunningFilm>>,
    pub show: &'a UnboundedSender<(Aim, Moment)>,
    pub player: OwnPlayer,
    pub at_work: Arc<Mutex<AtWork>>,
}

impl Place for Nearby<'_> {
    fn microphone(&mut self) -> Result<Box<dyn Microphone>, Trouble> {
        if self.film.is_some() {
            // It is on already for that, also a headset.
            let id = chosen(self.microphone.as_deref())?;
            return Ok(without_own_sound(microphone::record(&id)?));
        }
        let all = microphone::list()?;
        let id = for_the_name(&all, self.microphone.as_deref()).ok_or(Trouble::Gone)?;
        Ok(without_own_sound(microphone::record(id)?))
    }

    fn recognize_name(
        &mut self,
        tell: Box<dyn FnMut(Heard) + Send>,
    ) -> Option<Box<dyn Recognizer>> {
        let Knows {
            model, language, ..
        } = &self.knows;
        let recording = self.speech.listen(model, language, &self.expected, tell);
        Some(Box::new(recording))
    }

    fn is_private(&mut self) -> bool {
        // Whoever records only their voice may let the display go dark.
        let is_dark_or_calls = || session::is_dark() || microphone::others_record();
        session::is_locked() || self.film.is_none() && is_dark_or_calls()
    }

    fn in_a_call(&mut self) -> bool {
        microphone::others_record()
    }

    fn recording(&self) -> Option<Arc<dyn RunningFilm>> {
        self.film.clone()
    }

    fn at_work(&self) -> AtWork {
        AtWork {
            asks: None, // the bar takes the answer, and here nobody listens for it
            ..lock(&self.at_work).clone()
        }
    }

    fn tells(&mut self, aside: Aside) {
        let _ = self.show.unbounded_send((Aim::Bar, Moment::Aside(aside))); // the app is about to end
    }

    fn plays(&mut self) -> Option<Besides> {
        match microphone::computer_plays() {
            true => Some(Besides::Plays),
            false => self.player.is_heard().then_some(Besides::Own),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The music of a wireless headset gets much worse while its microphone is on. For a command that is short.
    #[test]
    fn nobody_waits_for_the_name_with_a_headset_that_nobody_chose() {
        let one = |id: &str, kind, is_default| microphone::Microphone {
            id: id.into(),
            name: id.into(),
            kind,
            is_default,
        };
        let headset = one("headset", microphone::Kind::Bluetooth, true);
        let desk = one("desk", microphone::Kind::Cable, false);
        let all = [headset.clone(), desk];
        assert_eq!(for_the_name(&all, None), Some("desk"));
        assert_eq!(for_the_name(&all, Some("headset")), Some("headset"));
        assert_eq!(for_the_name(&[headset], None), None);
        assert_eq!(for_the_name(&[], None), None);
    }
}
