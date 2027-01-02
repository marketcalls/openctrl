//! For whom a sentence is while a recording has the voice of the person in it. Then what they say is for their video, and not a command:
//! only the few words for the recording itself count, and whatever begins with the name of openctrl.
//!
//! Without the voice, the same is asked only while the bar is closed. Then most of what they say is for somebody else, and even fewer
//! words count, see [`Recorded::ends`].
//!
//! What this part may rely on:
//!
//! - [`Body::recording`](super::Body::recording) is asked as soon as a sentence begins. Without a voice in the recording it gives nothing,
//!   and then everything is as always. One that ended by itself is still heard for a while, see [`after`].
//! - The recorder knows the time of each sound by the same clock, so it cuts out exactly what [`RunningFilm::said`] and
//!   [`RunningFilm::own_command`] tell it. Both times are counted from the samples of the microphone, see [`Spoken`]. That the words are
//!   recognized later, or that somebody has waited for an answer meanwhile, changes nothing.
//! - Without a key and with the bar closed, [`wake`](super::wake) listens for the same words, and recognizes them only on this computer.
//! - Beside sound from another program or a call less counts, see [`counts_beside`].
//! - What else openctrl does then is known, see [`AtWork`]. A task has to end, wait and go on with a word here as well.
//!
//! What the others rely on:
//!
//! - Nothing that was for the video gets to the bar or onto the screen, not even for a moment.
//! - Whatever is not surely for openctrl is for the video.

use super::after::{self, may_not_know};
use super::aside::{Besides, has_yes_and_number};
use openctrl_core::Wish;
use openctrl_core::answer::surely_answers;
use openctrl_core::film::{During, during, ends_and, ends_before, names_the_recording};
use openctrl_core::name::{Called, calls, without_name};
use openctrl_core::short::{Short, ends_the_work, is_enough, short};
use openctrl_core::spoken::plain_words;
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::{Aside, Asks, AtWork, Films, RunningFilm};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The first letters of a word are often too quiet to be taken for a voice, such as an "s" or an "h".
const FIRST_LETTERS: Duration = Duration::from_millis(100);
/// The last ones fade away.
const LAST_LETTERS: Duration = Duration::from_millis(150);

/// From when to when somebody spoke, counted from the samples of the microphone. When the words were recognized does not matter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spoken {
    pub began: Instant,
    pub ended: Instant,
}

impl Spoken {
    /// The voice began `ago` samples before the one that was heard at `until`. It has not ended yet.
    pub fn since(until: Instant, ago: usize) -> Spoken {
        let voice = earlier(until, ago);
        let began = voice.checked_sub(FIRST_LETTERS).unwrap_or(voice);
        Spoken {
            began,
            ended: began,
        }
    }

    /// Whether it began soon after the other one.
    pub fn follows(self, other: Spoken, within: Duration) -> bool {
        self.began.saturating_duration_since(other.ended) < within
    }

    /// Counted in the same way.
    pub fn ends(&mut self, until: Instant, ago: usize) {
        // Not later than now, because nobody knows what comes next.
        let ended = (earlier(until, ago) + LAST_LETTERS).min(until);
        self.ended = ended.max(self.began);
    }
}

fn earlier(until: Instant, samples: usize) -> Instant {
    let ago = Duration::from_secs_f64(samples as f64 / SAMPLES_A_SECOND as f64);
    until.checked_sub(ago).unwrap_or(until)
}

/// The words of one sentence.
#[derive(Clone, Copy, Debug, Default)]
pub struct Said<'a> {
    /// As they were said, also with the name of openctrl.
    pub words: &'a str,
    /// What they mean, if something has translated them.
    pub english: Option<&'a str>,
    /// It was for openctrl, and nobody has to find its name in these words: another model has heard it, or they said it just before.
    pub is_called: bool,
}

impl Said<'_> {
    fn is_for_openctrl(self) -> bool {
        let calls = |text| calls(text) == Some(Called::Surely);
        self.is_called || calls(self.words) || self.english.is_some_and(calls)
    }
}

/// A sentence while it runs. If the voice of the person is in it, it hears that as well.
pub struct Recorded {
    pub film: Arc<dyn RunningFilm>,
}

/// The recording with the voice of the person in it that runs, or the last one until the next begins.
pub fn last_with_my_voice(films: &dyn Films) -> Option<Arc<dyn RunningFilm>> {
    films.running().filter(|film| hears_them(&**film))
}

/// The microphone is on for it in any case.
pub fn hears_them(film: &dyn RunningFilm) -> bool {
    film.record().with.my_voice
}

/// The one that runs right now, with their voice or without it. Nothing once it is over.
pub fn that_runs(films: &dyn Films) -> Option<Arc<dyn RunningFilm>> {
    films.running().filter(runs)
}

pub fn runs(film: &Arc<dyn RunningFilm>) -> bool {
    film.became().is_none()
}

/// What goes on besides the recording when somebody has said something.
#[derive(Clone, Copy)]
pub struct Meanwhile<'a> {
    /// What else the microphone hears: then less counts.
    pub besides: Option<Besides>,
    pub at_work: &'a AtWork,
}

/// What is left to do after the recorder knows about a sentence.
#[derive(Debug, PartialEq)]
pub enum Left {
    Nothing,
    /// This is for the bar, such as "stop": that ends whatever else openctrl does as well.
    Tell(Aside),
    /// What they want from openctrl.
    Do(String),
}

impl Recorded {
    /// For a sentence that began then. `film` is the last one that heard the person, and it may be over by now.
    pub fn of(film: Option<Arc<dyn RunningFilm>>, began: Instant) -> Option<Recorded> {
        let film = film.filter(|film| runs(film) || may_not_know(&**film, began))?;
        Some(Recorded { film })
    }

    pub fn runs(&self) -> bool {
        runs(&self.film)
    }

    /// The whole sentence.
    pub fn ends(&self, said: Said, spoken: Spoken, now: Meanwhile) -> Left {
        if !self.runs() {
            return after::ends(&*self.film, said, spoken, now.at_work);
        }
        if !hears_them(&*self.film) {
            return self.ends_without_the_voice(said, now);
        }
        let Spoken { began, ended } = spoken;
        match whose(said, now) {
            For::Recording { what, also } => {
                if what == During::Stop && now.besides.is_some() && !said.is_for_openctrl() {
                    // A loudspeaker may have said it, and then nobody knows that it is over.
                    self.film.set_unnoticed(Some(ended));
                }
                self.film.said(what, began, ended);
                also.map_or(Left::Nothing, Left::Tell)
            }
            For::Task(end) => {
                self.film.own_command(began, ended);
                Left::Tell(Aside::NeverMind(end))
            }
            For::Openctrl(words) => {
                self.film.own_command(began, ended);
                Left::Do(words)
            }
            For::Video => Left::Nothing,
        }
    }

    /// Nothing has to be cut out of the video. They may talk to somebody else all the time, so a "stop" counts only if it names openctrl or
    /// the recording.
    fn ends_without_the_voice(&self, said: Said, now: Meanwhile) -> Left {
        let names_it = |words| names_the_recording(words) || ends_then(words, false).is_some();
        if !said.is_for_openctrl() && !names_it(said.words) {
            return Left::Nothing;
        }
        match whose(said, now) {
            For::Recording { what, also } => {
                match what {
                    During::Pause => self.film.pause(),
                    During::GoOn => self.film.go_on(),
                    During::Stop => self.film.stop(),
                    During::ThrowAway => self.film.throw_away(),
                    During::Mark => self.film.mark(),
                }
                also.map_or(Left::Nothing, Left::Tell)
            }
            For::Task(end) => Left::Tell(Aside::NeverMind(end)),
            For::Openctrl(words) => Left::Do(words),
            For::Video => Left::Nothing,
        }
    }

    /// They explain something for longer than anybody needs for a command.
    pub fn goes_on(&self, until: Instant) {
        if !self.runs() {
            self.film.set_unnoticed(Some(until));
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum For {
    Recording {
        what: During,
        /// They did not say what has to stop, to wait or to go on, so it is for everything else, too.
        also: Option<Aside>,
    },
    /// These words end it, and nobody means a recording with them.
    Task(Wish),
    /// What they want from it.
    Openctrl(String),
    Video,
}

pub(super) fn whose(said: Said, now: Meanwhile) -> For {
    let (words, besides) = (said.words, now.besides);
    let is_called = said.is_for_openctrl();
    let rest = match is_called {
        true => without_name(words),
        false => words,
    };
    if let Some(also) = ends_and_goes_on(rest, said, now) {
        let what = During::Stop;
        return For::Recording { what, also };
    }
    // The words themselves are certain, and a translation is asked only if nobody here knows them.
    let own = during(rest).map(|what| (what, rest));
    let found = own.or_else(|| in_translation(said, is_called));
    let is_end = matches!(found, Some((During::Stop, _)));
    if !is_end && answers(said, now) {
        return For::Openctrl(rest.trim().into());
    }
    match found {
        Some((what, text)) if besides.is_none_or(|it| counts_beside(what, is_called, it)) => {
            let also = also_for_the_rest(text, now);
            For::Recording { what, also }
        }
        // In a call they may say all of that to somebody else, and a film says many things.
        Some(_) => For::Video,
        None if now.at_work.task && ends_the_work(rest) => For::Task(Wish::spoken(rest, None)),
        None if is_called => For::Openctrl(rest.trim().into()),
        None => For::Video,
    }
}

/// "Stop recording and save it", "stop recording and open the calculator", and what the bar has to do then. Nothing if it is no such
/// sentence.
fn ends_and_goes_on(rest: &str, said: Said, now: Meanwhile) -> Option<Option<Aside>> {
    let is_called = said.is_for_openctrl();
    // "openctrl, stop and send it to Mara" can be about the task.
    let is_clear = !is_called || !now.at_work.task;
    let unnamed = || ends_and(rest).filter(|_| is_clear).map(|it| it.then);
    let own = ends_then(rest, is_called).or_else(unnamed);
    // As below, a translation has to name the end.
    let translated = said
        .english
        .and_then(|text| ends_then(without_name(text), is_called));
    let then = match own {
        Some(then) => Wish::spoken(then, translated),
        None => Wish::spoken(translated?, None),
    };
    Some(what_follows(then, is_called, now.besides))
}

/// What they want after the end of the recording, if they name it: something with the video or something else. What could be a part of
/// what they explain counts only with the name of openctrl.
fn ends_then(text: &str, is_called: bool) -> Option<&str> {
    let for_video = ends_and(text).filter(|it| it.is_named).map(|it| it.then);
    for_video.or_else(|| {
        let ends = ends_before(text).filter(|it| it.is_named)?;
        (ends.is_sure || is_called).then_some(ends.then)
    })
}

/// A loudspeaker may have said it. Then the recording is over and kept, but nothing happens with it without the name. In a call they may say
/// even that to somebody else.
fn what_follows(then: Wish, is_called: bool, besides: Option<Besides>) -> Option<Aside> {
    let counts = match besides {
        None => true,
        Some(Besides::Plays | Besides::Own) => is_called,
        Some(Besides::Call) => false,
    };
    counts.then_some(Aside::EndsAnd(then))
}

/// The same for a recording without the voice of the person, in words that name it.
pub fn ends_the_recording(words: &str, is_called: bool, besides: Besides) -> Option<Aside> {
    let then = Wish::spoken(ends_then(words, is_called)?, None);
    let then = what_follows(then, is_called, Some(besides));
    Some(then.unwrap_or(Aside::Recording(During::Stop)))
}

/// A task asks, and this is surely the answer. Who sees a question says it, and does not think of a name.
fn answers(said: Said, now: Meanwhile) -> bool {
    let Some(Asks { choices, by_voice }) = &now.at_work.asks else {
        return false;
    };
    let wish = || Wish::spoken(said.words, said.english);
    match now.besides {
        None => [Some(said.words), said.english]
            .into_iter()
            .flatten()
            .any(|text| surely_answers(text, choices, *by_voice)),
        // Only who sees the question knows its number.
        Some(Besides::Plays | Besides::Own) => has_yes_and_number(&wish()),
        Some(Besides::Call) => false,
    }
}

/// Words that say what to do and not what has to do it. "Stop" always counts, and the others only if there is somebody else whom they
/// can mean.
fn also_for_the_rest(words: &str, now: Meanwhile) -> Option<Aside> {
    let is_pause = || plain_words(words).iter().any(|word| word == "pause");
    match short(words)? {
        Short::Stop => Some(Aside::Stop),
        Short::Wait if now.besides == Some(Besides::Plays) && is_pause() => Some(Aside::Pause),
        Short::Wait if now.at_work.task => Some(Aside::Wait),
        Short::GoOn if now.at_work.task => Some(Aside::GoOn),
        _ => None,
    }
}

/// The same in English, and the text that says so. What somebody explains is translated as well, and then "enough" or "that's all" stands
/// there for many everyday words. So the end has to be named, and only who says the name of openctrl throws something away like this.
fn in_translation(said: Said<'_>, is_called: bool) -> Option<(During, &str)> {
    const ENDS: [&str; 7] = ["stop", "end", "finish", "cancel", "halt", "abort", "off"];
    let text = without_name(said.english?);
    let what = during(text)?;
    let counts = match what {
        During::Stop => {
            let words = plain_words(text);
            words.iter().any(|word| ENDS.contains(&word.as_str())) && !is_enough(said.words)
        }
        During::ThrowAway => is_called,
        During::Pause | During::GoOn | During::Mark => true,
    };
    counts.then_some((what, text))
}

/// Whether this counts although somebody else may have said it. What was recorded is kept after "stop", and a pause ends with one word.
/// But a film may not end a pause, however it says so: the microphone, the camera and the screen would record again without the person.
/// Nor may it throw anything away. Both need the name of openctrl.
fn counts_beside(what: During, is_called: bool, besides: Besides) -> bool {
    match (besides, what) {
        (_, During::Stop) => true,
        (Besides::Call, _) => false,
        (Besides::Plays | Besides::Own, During::Pause | During::Mark) => true,
        (Besides::Plays | Besides::Own, During::GoOn | During::ThrowAway) => is_called,
    }
}

/// "Stop recording", "pause the recording". One without the voice of the person hears these beside sound, too. "Stop the video" is about
/// the one that plays.
pub fn about_the_recording(words: &str, is_called: bool) -> Option<During> {
    let what = during(words).filter(|_| names_the_recording(words))?;
    counts_beside(what, is_called, Besides::Plays).then_some(what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::films::tests::{Recorder, Running};
    use openctrl_core::answer::ByVoice;
    use openctrl_core::film::{Record, What};
    use openctrl_core::{Choice, Weight};
    use openctrl_ui::Became;

    /// Nothing else can be heard, and nothing else goes on.
    fn alone() -> Meanwhile<'static> {
        static NOTHING: AtWork = AtWork {
            task: false,
            other: false,
            asks: None,
        };
        Meanwhile {
            besides: None,
            at_work: &NOTHING,
        }
    }

    fn for_whom(words: &str, is_called: bool, besides: Option<Besides>) -> For {
        beside_a_task(words, is_called, besides, false)
    }

    fn beside_a_task(words: &str, is_called: bool, besides: Option<Besides>, task: bool) -> For {
        let said = Said {
            words,
            english: None,
            is_called,
        };
        let at_work = AtWork {
            task,
            ..AtWork::default()
        };
        let now = Meanwhile {
            besides,
            at_work: &at_work,
        };
        whose(said, now)
    }

    /// The open bar hears everything as always then, and only the closed one has to know of it.
    #[test]
    fn a_recording_without_my_voice_is_known_only_to_the_closed_bar() {
        let films = Recorder::default();
        let hears = |film: Running| {
            *films.running.lock().unwrap() = Some(Arc::new(film));
            (
                last_with_my_voice(&films).is_some(),
                that_runs(&films).is_some(),
            )
        };
        assert_eq!(hears(Running::new(Record::of(What::Screen))), (false, true));
        assert_eq!(hears(Running::with_my_voice()), (true, true));
        let film = films.running.lock().unwrap().clone().unwrap();
        *film.became.lock().unwrap() = Some(Became::Nothing(None));
        assert!(that_runs(&films).is_none(), "it is over");
    }

    #[test]
    fn what_is_said_in_a_video_is_no_command() {
        for words in [
            "open the calculator",
            "and now we delete all of them",
            "never mind",
            "then you open control panel",
            "",
        ] {
            assert_eq!(for_whom(words, false, None), For::Video, "{words}");
        }
    }

    #[test]
    fn the_few_words_for_the_recording_count() {
        use During::{GoOn, Mark, Pause, Stop, ThrowAway};
        for (words, what) in [
            ("Pause.", Pause),
            ("Wait!", Pause),
            ("go on", GoOn),
            ("Stop.", Stop),
            ("remember this place", Mark),
            ("throw it away", ThrowAway),
            ("openctrl, stop", Stop),
        ] {
            let For::Recording { what: heard, .. } = for_whom(words, false, None) else {
                panic!("{words}");
            };
            assert_eq!(heard, what, "{words}");
        }
    }

    #[test]
    fn its_name_makes_it_a_command() {
        for words in [
            "openctrl, open the calculator",
            "Hey openctrl, open the calculator",
        ] {
            assert_eq!(
                for_whom(words, false, None),
                For::Openctrl("open the calculator".into()),
                "{words}"
            );
        }
        assert_eq!(
            for_whom("openctrl", false, None),
            For::Openctrl(String::new())
        );
        assert_eq!(for_whom("", true, None), For::Openctrl(String::new()));
        assert_eq!(
            for_whom("open the mail", true, None),
            For::Openctrl("open the mail".into())
        );
    }

    fn translated(words: &str, english: &str) -> For {
        let said = Said {
            words,
            english: Some(english),
            is_called: false,
        };
        whose(said, alone())
    }

    /// For some languages only the small words are known here, and the service for speech says what the rest means.
    #[test]
    fn the_few_words_count_in_their_translation_too() {
        use During::{Mark, Pause, Stop};
        for (words, english, what) in [
            ("రికార్డింగ్ ఆపండి", "Stop recording.", Stop),
            ("ఈ చోటు గుర్తుంచుకో", "Remember this place.", Mark),
            (
                "രെക്കോർഡിംഗ് താൽക്കാലികമായി നിർത്തുക",
                "Pause the recording.",
                Pause,
            ),
        ] {
            let heard = translated(words, english);
            assert!(
                matches!(heard, For::Recording { what: heard, .. } if heard == what),
                "{words}"
            );
        }
        for (words, english) in [
            ("ఇప్పుడు అన్నీ తొలగిద్దాం", "Now we delete all of them."),
            // A model that translates makes short sentences sound like orders, and this one takes the most away.
            ("దీన్ని పారేయండి", "Throw it away."),
            // "Enough" and "not needed" are everyday words in every language.
            ("చాలు", "Enough."),
            ("போதும்", "That's enough."),
            ("వద్దు", "No need, leave it."),
        ] {
            assert_eq!(translated(words, english), For::Video, "{words}");
        }
        let called = translated("ఓపెన్‌కంట్రోల్ దీన్ని పారేయండి", "openctrl, throw it away.");
        let throws = matches!(
            called,
            For::Recording {
                what: During::ThrowAway,
                ..
            }
        );
        assert!(throws, "{called:?}");
    }

    /// They belong to the task that runs beside the recording, which goes on.
    #[test]
    fn words_that_only_a_task_can_mean_reach_it_from_the_video() {
        for words in [
            "never mind",
            "Leave it.",
            "no no no",
            "No, don't!",
            "stop the task",
            "stop the agent",
            "stop making slides",
            "रहने दो",
            "मत करो",
            "लिखना बंद करो",
            "வேண்டாம்",
            "கதையை நிறுத்து",
        ] {
            let end = For::Task(Wish::spoken(words, None));
            assert!(beside_a_task(words, false, None, true) == end, "{words}");
            assert_eq!(for_whom(words, false, None), For::Video, "{words}");
        }
        // Nobody can know whom else they mean.
        for words in ["no", "thanks", "yes", "no, this one is wrong"] {
            assert_eq!(beside_a_task(words, false, None, true), For::Video);
        }
    }

    /// The voice stays in the video, and the task waits for an answer. Nobody knows that they have to begin with a name for that.
    #[test]
    fn a_question_takes_an_answer_from_the_video() {
        let choice = |label: &str| Choice {
            label: label.into(),
            weight: Weight::Quiet,
        };
        let at_work = AtWork {
            task: true,
            asks: Some(Asks {
                choices: vec![choice("Mara Berg"), choice("Mara Roth")],
                by_voice: ByVoice::Plainly,
            }),
            ..AtWork::default()
        };
        let hears = |words, besides| {
            let said = Said {
                words,
                ..Said::default()
            };
            let at_work = &at_work;
            whose(said, Meanwhile { besides, at_work })
        };
        for words in ["Mara Berg", "the second one"] {
            assert_eq!(hears(words, None), For::Openctrl(words.into()));
            // A film says names, too.
            assert_eq!(hears(words, Some(Besides::Plays)), For::Video);
            assert_eq!(for_whom(words, false, None), For::Video, "nobody asks");
        }
        for words in ["and here you choose Mara Berg", "ok", "that's right"] {
            assert_eq!(hears(words, None), For::Video, "{words}");
        }
        let yes = "yes 47";
        assert_eq!(hears(yes, Some(Besides::Plays)), For::Openctrl(yes.into()));
        assert_eq!(hears(yes, Some(Besides::Call)), For::Video);
        let stop = hears("stop", None);
        assert!(matches!(
            stop,
            For::Recording {
                also: Some(Aside::Stop),
                ..
            }
        ));
    }

    /// Whoever says no more than that means whatever goes on.
    #[test]
    fn a_short_word_is_for_the_task_as_well() {
        use Aside::{GoOn, Pause, Stop, Wait};
        let also = |words, besides, task| match beside_a_task(words, false, besides, task) {
            For::Recording { also, .. } => also,
            other => panic!("{words}: {other:?}"),
        };
        for (words, task) in [
            ("stop", Stop),
            ("pause", Wait),
            ("wait", Wait),
            ("hold on", Wait),
            ("go on", GoOn),
            ("जारी रखो", GoOn),
            ("தொடரு", GoOn),
        ] {
            assert!(also(words, None, true) == Some(task), "{words}");
        }
        for words in ["pause the recording", "go on recording", "stop recording"] {
            assert!(also(words, None, true).is_none(), "{words}");
        }
        assert!(also("pause", None, false).is_none(), "nothing else goes on");
        // As always, it is for the music, too.
        assert!(also("pause", Some(Besides::Plays), false) == Some(Pause));
        assert!(also("wait", Some(Besides::Plays), false).is_none());
    }

    /// One sentence ends it and says what happens with the video.
    #[test]
    fn what_they_want_with_the_video_goes_to_the_bar() {
        let also = |words, is_called, besides, task| match beside_a_task(
            words, is_called, besides, task,
        ) {
            For::Recording {
                what: During::Stop,
                also,
            } => also,
            other => panic!("{words}: {other:?}"),
        };
        for (words, then) in [
            ("stop recording and save it", "save it"),
            ("openctrl, stop recording and open it", "open it"),
            ("stop and send it to Mara", "send it to Mara"),
            ("रिकॉर्डिंग बंद करो और सेव करो", "सेव करो"),
            ("ரெக்கார்டிங்கை நிறுத்தி சேமி", "சேமி"),
        ] {
            let wanted = Some(Aside::EndsAnd(Wish::spoken(then, None)));
            assert!(also(words, false, None, false) == wanted, "{words}");
            assert!(also(words, false, None, true) == wanted, "{words}");
        }
        // A film may have said it. Then the recording is over, and nothing else happens.
        let (words, plays) = ("stop recording and send it to Mara", Some(Besides::Plays));
        assert!(also(words, false, plays, false).is_none());
        let wanted = Some(Aside::EndsAnd(Wish::spoken("send it to Mara", None)));
        assert!(also(words, true, plays, false) == wanted);
        assert!(also(words, true, Some(Besides::Call), false).is_none());
        let task = "stop and send it to Mara";
        let for_task = For::Openctrl(task.into());
        assert_eq!(beside_a_task(task, true, None, true), for_task);
        let explains = "stop recording and then you look at the list";
        assert_eq!(for_whom(explains, false, None), For::Video);
    }

    /// The same if it is for something else. What can be a part of what they explain counts only with the name.
    #[test]
    fn another_order_behind_the_end_goes_to_the_bar() {
        let (slides, writes) = (
            "stop recording and make a presentation about water",
            "stop recording and write to Sam that I am late",
        );
        let goes_on = |then| For::Recording {
            what: During::Stop,
            also: Some(Aside::EndsAnd(Wish::spoken(then, None))),
        };
        let found = goes_on("make a presentation about water");
        assert_eq!(for_whom(slides, false, None), found);
        assert_eq!(beside_a_task(slides, false, None, true), found);
        assert_eq!(for_whom(writes, false, None), For::Video);
        let found = goes_on("write to Sam that I am late");
        assert_eq!(for_whom(writes, true, None), found);
        // A film may have said it.
        let only_ends = For::Recording {
            what: During::Stop,
            also: None,
        };
        let plays = Some(Besides::Plays);
        assert_eq!(for_whom(slides, false, plays), only_ends);
    }

    /// Whoever wants everything to end says no more than that.
    #[test]
    fn stop_alone_is_for_everything() {
        let is_all = |words| {
            let found = for_whom(words, false, None);
            matches!(found, For::Recording { also, .. } if also == Some(Aside::Stop))
        };
        assert!(is_all("Stop.") && is_all("openctrl, stop"));
        assert!(!is_all("stop recording") && !is_all("that's all") && !is_all("pause"));
    }

    #[test]
    fn beside_a_film_or_a_call_only_what_does_no_harm_counts() {
        let counts =
            |words, besides| matches!(for_whom(words, false, Some(besides)), For::Recording { .. });
        for words in [
            "stop",
            "wait",
            "remember this place",
            "openctrl, go on",
            "openctrl, go on recording",
            "openctrl, throw it away",
        ] {
            assert!(counts(words, Besides::Plays), "{words}");
        }
        // A video about recording says these as well, and then the microphone and the screen would be recorded again.
        for words in [
            "go on",
            "go on recording",
            "resume recording",
            "throw it away",
            "delete the recording",
        ] {
            assert!(!counts(words, Besides::Plays), "{words}");
            assert!(!counts(words, Besides::Own), "{words}");
        }
        assert!(counts("stop", Besides::Call) && counts("stop recording", Besides::Call));
        for words in ["wait", "go on recording", "openctrl, throw it away"] {
            assert!(!counts(words, Besides::Call), "{words}");
        }
    }

    #[test]
    fn words_that_name_the_recording_mean_only_that() {
        let stop = about_the_recording("stop recording", false);
        assert_eq!(stop, Some(During::Stop));
        let pause = about_the_recording("Pause the recording.", false);
        assert_eq!(pause, Some(During::Pause));
        let go_on = about_the_recording("resume recording", true);
        assert_eq!(go_on, Some(During::GoOn), "they said the name");
        for words in [
            "stop",
            "pause",
            "go on",
            "resume recording",
            "delete the recording",
            "stop the video",
        ] {
            assert_eq!(about_the_recording(words, false), None, "{words}");
        }
    }

    #[test]
    fn the_recorder_hears_what_was_not_for_the_video() {
        let film = Arc::new(Running::with_my_voice());
        let sentence = Recorded { film: film.clone() };
        let until = Instant::now();
        let mut spoken = Spoken::since(until, 2 * SAMPLES_A_SECOND);
        spoken.ends(until, SAMPLES_A_SECOND);
        let ends = |words| {
            let said = Said {
                words,
                ..Said::default()
            };
            sentence.ends(said, spoken, alone())
        };
        assert_eq!(ends("and now we open the mail"), Left::Nothing);
        assert!(film.told().is_empty());
        assert_eq!(ends("pause"), Left::Nothing);
        assert_eq!(film.told(), ["Pause"]);
        assert_eq!(ends("stop"), Left::Tell(Aside::Stop));
        assert_eq!(film.told(), ["Stop"]);
        let wanted = Left::Do("open the mail".into());
        assert_eq!(ends("openctrl, open the mail"), wanted);
        assert_eq!(film.told(), ["openctrl was meant"]);
        // From a little before the voice to a little after it.
        let second = Duration::from_secs(1);
        let time = (
            until - 2 * second - FIRST_LETTERS,
            until - second + LAST_LETTERS,
        );
        assert_eq!(*film.times.lock().unwrap(), [time; 3]);
    }

    /// Beside sound somebody else may have said it, and then the person goes on explaining. Their own "stop" they know.
    #[test]
    fn a_stop_from_a_loudspeaker_goes_unnoticed() {
        let now = Instant::now();
        let spoken = Spoken {
            began: now,
            ended: now,
        };
        let is_unnoticed = |words, besides| {
            let film = Arc::new(Running::with_my_voice());
            let said = Said {
                words,
                ..Said::default()
            };
            let now = Meanwhile { besides, ..alone() };
            Recorded { film: film.clone() }.ends(said, spoken, now);
            assert_eq!(film.told(), ["Stop"]);
            *film.became.lock().unwrap() = Some(Became::Nothing(None));
            film.unnoticed().is_some()
        };
        assert!(is_unnoticed("stop", Some(Besides::Plays)));
        assert!(is_unnoticed("stop recording", Some(Besides::Call)));
        assert!(!is_unnoticed("openctrl, stop", Some(Besides::Plays)));
        assert!(!is_unnoticed("stop", None));
    }

    #[test]
    fn a_sentence_never_ends_before_it_began_or_in_the_future() {
        let until = Instant::now();
        let mut spoken = Spoken::since(until, 0);
        spoken.ends(until, 0);
        assert_eq!(spoken.ended, until);
        spoken.ends(until, 10 * SAMPLES_A_SECOND);
        assert_eq!(spoken.ended, spoken.began);
    }
}
