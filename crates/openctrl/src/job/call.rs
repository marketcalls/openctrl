//! What changes while another app uses the microphone.

use super::{Job, Tools};
use openctrl_core::action::Dial;
use openctrl_core::local::Local;
use openctrl_core::touch::{self, Touch};

impl Job {
    /// Whoever says "mute" while others hear them does not mean the loudspeaker.
    pub(super) fn about_a_call(&self, local: &Local, tools: &dyn Tools) -> Option<Touch> {
        let is_mute = matches!(local, Local::Adjust(Dial::SoundOff | Dial::SoundOn));
        is_mute.then(|| self.own_microphone(tools))?
    }

    pub(super) fn own_microphone(&self, tools: &dyn Tools) -> Option<Touch> {
        let wish = self.fresh.as_ref()?;
        let is_meant = |text: &str| touch::in_a_call(text, vec![]).is_some();
        let words = [wish.in_english(), &wish.words]
            .into_iter()
            .find(|it| is_meant(it))?;
        touch::in_a_call(words, tools.call()?)
    }
}
