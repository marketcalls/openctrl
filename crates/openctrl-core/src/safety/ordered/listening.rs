//! "What do they say in this clip?" Whoever says that wants openctrl to listen to it.

use super::{FORBIDS, Gap, Request, Within, is_in};

const LISTENS: &str = "listen listening hear hearing heard transcribe transcribing transcription transcript subtitle subtitles \
                       caption captions";
const PLAYED: &str = "clip clips video videos film films movie movies episode episodes song songs podcast podcasts lecture lectures \
                      recording recordings audio audiobook voice voicemail voicemails speech webinar interview trailer \
                      documentary tutorial lesson broadcast stream livestream radio music lyrics sermon soundtrack playing";
/// A video call is no video.
const CALLS: &str = "call calls chat chats meeting meetings conference";
const SAYS: &str = "say says said saying talk talks talked talking speak speaks spoke speaking explain explains explained \
                    explaining tells telling mention mentions mentioned discuss discusses discussed discussing describes \
                    described describing";
/// Not "I", and not "it", because a letter says something, too.
const SPEAKERS: &str = "he she they who being is are people person somebody someone everybody everyone man men woman women guy \
                        guys lady teacher speaker host guest presenter narrator expert singer";
const WRITTEN: &str = "mail mails email emails message messages letter letters article page site text texts chat document file \
                       post comment comments review reviews book report contract";
const NEAR: usize = 3;
/// "What do the people in the news say"
const FAR: usize = 6;

impl Request {
    /// Whether it is about something that is heard or played. No if it says not to listen.
    pub(in crate::safety) fn is_about_sound(&self) -> Option<bool> {
        let mut answer = None;
        for at in 0..self.words.len() {
            let is_quoted = self.words[at].within == Within::Quote;
            let listens = is_in(LISTENS, self.text(at));
            if is_quoted {
                continue;
            } else if self.is_kept_from_listening(at) {
                answer = Some(false);
            } else if listens && self.is_told(at) == Some(true) {
                answer = Some(true); // also if they did not want it before
            } else if answer.is_none() && (listens || self.is_played(at) || self.is_spoken(at)) {
                answer = Some(true);
            }
        }
        answer
    }

    fn is_played(&self, at: usize) -> bool {
        let is_talk = self.text(at) == "talk" && is_in("this that the his her", self.before(at));
        let is_clip = is_in(PLAYED, self.text(at)) && !is_in(CALLS, self.text(at + 1));
        is_clip || is_talk || self.asks_what_it_is_about(at)
    }

    /// "What is this about?", with nothing behind it that could be a mail.
    fn asks_what_it_is_about(&self, at: usize) -> bool {
        let is_last = self.words.len() == at + 1 || self.words[at].gap >= Gap::Stop;
        let it = match self.before(at) {
            "all" => at.saturating_sub(1),
            _ => at,
        };
        self.text(at) == "about" && is_last && is_in("it this that", self.before(it))
    }

    /// "What he says", but neither "say hi to Kim" nor "what does Kim say in her mail"
    fn is_spoken(&self, at: usize) -> bool {
        let is_written = || {
            let behind = at + 1..self.words.len().min(at + 1 + NEAR);
            let mut places = behind.filter(|&it| is_in("in on", self.text(it)));
            places.any(|it| {
                is_in("the his her their this that", self.text(it + 1))
                    && is_in(WRITTEN, self.text(it + 2))
            })
        };
        // Whoever stands next to it says it: "tell Kim I said hello".
        let speaks = || {
            let mut before = self
                .just_before(at, FAR)
                .take_while(|&it| !is_in("and then or but to", self.text(it)));
            let is_ours = |it: usize| is_in("i we you", self.text(it));
            let is_named = |it: usize| self.words[it].is_name && !self.before(it).is_empty();
            let who =
                before.find(|&it| is_ours(it) || is_in(SPEAKERS, self.text(it)) || is_named(it));
            who.is_some_and(|who| !is_ours(who))
        };
        is_in(SAYS, self.text(at)) && speaks() && !is_written()
    }

    /// "Don't listen", "without sound", "stop listening", but not "I don't hear him".
    fn is_kept_from_listening(&self, at: usize) -> bool {
        const MORE: &str = "sound audio play playing";
        if !is_in(LISTENS, self.text(at)) && !is_in(MORE, self.text(at)) {
            return false;
        }
        let mut before = self.just_before(at, NEAR);
        before.any(|it| {
            let is_no = is_in(FORBIDS, self.text(it)) || is_in("stop", self.text(it));
            let is_do = usize::from(self.before(it) == "do");
            is_no && !is_in("i we", self.before(it.saturating_sub(is_do)))
        })
    }

    /// The few words before this one, in the same part of the sentence.
    fn just_before(&self, at: usize, far: usize) -> impl Iterator<Item = usize> {
        let before = (at.saturating_sub(far)..at).rev();
        before.take_while(|&it| self.words[it].gap == Gap::None)
    }
}
