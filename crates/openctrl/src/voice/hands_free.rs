//! Listens without a key being held, sentence by sentence, for as long as the person wants. Only for the bar.

use super::aside::{Around, Besides, LONGEST};
use super::filming::{self, Left, Meanwhile, Recorded, Said, Spoken};
use super::{
    Body, Change, Heard, Listening, Lost, MOST, Moment, Recognizer, STEP, kept, lost, no_sound,
    rescued, rests, tells_with_the_name,
};
use openctrl_core::Wish;
use openctrl_core::early::pause_after;
use openctrl_core::name::{after_name, calls, without_name};
use openctrl_core::sentence::{Part, Sentences};
use openctrl_desktop::microphone::{Event, Trouble};
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::{Aside, NotDone, Open, Spoke};
use std::any::Any;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::{Duration, Instant};

/// As long as nobody has said a word that was understood.
const PAUSE: Duration = Duration::from_millis(900);
/// So many in a row, and the next one would be lost as well.
const MOST_LOST: u32 = 3;
/// Samples. What still plays after that is a film, also if it was quiet in between.
const SHORT_SOUND: usize = 2 * SAMPLES_A_SECOND;
/// Samples without a word, until it asks whether anybody is still there.
const QUIET: usize = 60 * SAMPLES_A_SECOND;
/// The same after somebody has said its name, or something that sounds like it. Whoever meant it goes on at once.
const QUIET_AFTER_CALL: usize = 10 * SAMPLES_A_SECOND;
/// Samples after a call in which nothing was at work. From then on each pause ends it, however much is said: that may be a
/// television.
const LONG_AFTER_CALL: usize = 120 * SAMPLES_A_SECOND;
const PAUSE_AFTER_CALL: usize = SAMPLES_A_SECOND / 2;
/// Samples without a word that counts, until the display may go dark and the computer lock itself. Whoever has left does not want
/// to find it open, and music can play for hours.
const LEFT: usize = 5 * QUIET;
/// From its name to the command, if somebody says them as two sentences.
const FOLLOWS: Duration = Duration::from_secs(6);
/// Windows gives the same answer while it asks whether a program may change the computer.
const LOCKED: &str = if cfg!(target_os = "windows") {
    "Windows is locked or asks you something."
} else {
    "The computer is locked."
};
/// Whoever has something at work thinks that a word is enough to end it.
const NOBODY_HEARS: &str = "Until then I can’t hear “stop”. To stop me, press Esc twice.";
const TOO_LONG: &str = "Two minutes are the most for one time.";

/// What has ended the listening.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ended {
    /// The person did, or it takes them to change something.
    ForGood,
    /// The lock, or a fault after a while.
    ForNow,
    /// The microphone that was on is not there any more.
    Unplugged,
}

/// From opening the bar until it is closed. `changes` tells when nobody wants to be heard any more. Whoever presses the keys may
/// be about to hold them, and that needs the microphone for itself, so nothing is turned on before `wait` is over.
pub fn listen_on<B: Body>(
    body: &mut B,
    changes: &Receiver<Change>,
    wait: Duration,
    show: &mut dyn FnMut(Moment),
) -> Ended {
    let why = match changes.recv_timeout(wait) {
        Err(RecvTimeoutError::Timeout) => attend(body, changes, show).unwrap_or_default(),
        _ => String::new(),
    };
    let ended = if body.was_called() {
        // The name begins it anew, and whoever comes back to the computer has not said it.
        Ended::ForGood
    } else if why == LOCKED {
        Ended::ForNow
    } else if body.had_microphone() && Some(&why) == reason(no_sound(&Trouble::Gone)).as_ref() {
        Ended::Unplugged
    } else {
        Ended::ForGood
    };
    let pauses = ended != Ended::ForGood;
    show(Moment::Closed { why, pauses });
    ended
}

/// Why it ended, if the person has to know that.
#[expect(
    clippy::too_many_lines,
    reason = "to be split, see docs/plans/code-quality.md"
)]
fn attend<B: Body>(
    body: &mut B,
    changes: &Receiver<Change>,
    show: &mut dyn FnMut(Moment),
) -> Option<String> {
    if body.is_locked() {
        return Some(LOCKED.into());
    }
    if let Some(problem) = body.problem() {
        return in_one_line(problem);
    }
    let mut microphone = match body.microphone() {
        Ok(microphone) => microphone,
        Err(trouble) => return reason(no_sound(&trouble)),
    };
    let mut has_name = microphone.begins_with_name();
    let mut beside_player = microphone.begins_beside_player();
    let mut awake = Awake::new(body);
    let mut sentences = Sentences::default();
    let mut now = Now::Nothing;
    let mut open = Open::default();
    let mut shown = None;
    let (mut quiet, mut since_call) = (0, 0);
    // When the last sound was heard, and not when it got here.
    let mut until = Instant::now();
    let mut around = Around::default();
    let mut lost_in_a_row = 0;
    let mut lost_beside = 0;
    let mut called = None;
    loop {
        if is_over(changes) {
            return None;
        }
        if body.is_locked() {
            now.drop_words(show);
            return Some(LOCKED.into());
        }
        let samples = match microphone.next(STEP) {
            Some(Event::Sound {
                samples,
                level,
                until: heard,
            }) => {
                until = heard;
                open.muted &= !microphone.hears();
                open.level = if sentences.speaks() { level } else { 0.0 };
                samples
            }
            Some(Event::OnlySilence) => {
                open.muted = true;
                Vec::new()
            }
            Some(Event::Ended(trouble)) => {
                now.ends_unplugged(show);
                return reason(no_sound(&trouble));
            }
            None => {
                let passed = STEP.as_millis() as usize * SAMPLES_A_SECOND / 1000;
                quiet += passed;
                since_call += passed;
                awake.passes(passed);
                Vec::new()
            }
        };
        quiet += samples.len();
        since_call += samples.len();
        awake.passes(samples.len());
        around.hear(&samples);
        let parts = sentences.hear(&samples, now.pause());
        // The pause is longer than the time between two looks, so there is always one after the last word.
        let begins = parts.iter().any(|part| matches!(part, Part::Begins { .. }));
        if begins || around.is_due(sentences.speaks()) {
            around.look(body, &mut open);
            if let Some(besides) = around.besides
                && !now.goes_on_beside(besides)
                && now.is_beside(besides, body, show)
            {
                shown = None;
            }
        }
        if let Now::Sentence(sentence) = &mut now
            && sentence.is_recorded_by_now(body, show)
        {
            shown = None;
        }
        let was_called = body.was_called();
        // Nobody can be heard, so nobody was silent.
        if around.besides.is_some() && !was_called {
            quiet = 0;
        }
        if body.works() {
            since_call = 0;
        }
        for part in parts {
            match (part, &mut now) {
                (Part::Begins { sound, ago }, Now::Nothing)
                    if let Some(besides) = around.besides
                        && (besides != Besides::Own || records(body)) =>
                {
                    (has_name, beside_player) = (false, false);
                    now = Now::Beside(sound, besides, Spoken::since(until, ago));
                }
                (Part::Begins { sound, ago }, Now::Nothing) => {
                    let spoken = Spoken::since(until, ago);
                    let first = First {
                        has_name: std::mem::take(&mut has_name),
                        follows_name: called
                            .take()
                            .is_some_and(|name| spoken.follows(name, FOLLOWS)),
                        beside_player: std::mem::take(&mut beside_player)
                            || around.besides == Some(Besides::Own),
                    };
                    match Sentence::begin(body, first, spoken) {
                        Ok(mut sentence) => {
                            sentence.makes_silent(show);
                            sentence.recognizer.hear(&sound);
                            sentence.began_in_silence = around.was_silent();
                            now = Now::Sentence(Box::new(sentence));
                        }
                        Err(why) => return ended_by(why, body.works()),
                    }
                }
                (Part::GoesOn(sound), Now::Sentence(sentence)) => {
                    sentence.recognizer.hear(&sound);
                    sentence.length += sound.len();
                }
                (Part::GoesOn(sound), Now::Beside(heard, ..)) => heard.extend(sound),
                (Part::Ends { ago }, Now::Beside(sound, besides, spoken)) => {
                    spoken.ends(until, ago);
                    if *besides != Besides::Call || body.works() || records(body) {
                        let beside = (*besides, *spoken);
                        let caught = Sentence::beside(sound, beside, body, changes, show)?;
                        match came_of(caught, &mut lost_beside, &mut open) {
                            Ok(counts) => awake.hears_a_word_if(counts, body),
                            Err(why) => return ended_by(why, body.works()),
                        }
                    }
                    now = Now::Nothing;
                }
                (Part::Ends { ago }, Now::Sentence(sentence))
                    if let Some(besides) = sentence.besides =>
                {
                    sentence.spoken.ends(until, ago);
                    let caught = sentence.end_beside(besides, body, changes, show)?;
                    match came_of(caught, &mut lost_beside, &mut open) {
                        Ok(counts) => awake.hears_a_word_if(counts, body),
                        Err(why) => return ended_by(why, body.works()),
                    }
                    now = Now::Nothing;
                }
                (Part::Ends { ago }, Now::Sentence(sentence)) => {
                    sentence.spoken.ends(until, ago);
                    match sentence.end(changes)? {
                        Caught::Lost(why) => {
                            lost_in_a_row += 1;
                            open.lost = !sentence.rescues_words(why, show);
                            if !may_go_on(why, lost_in_a_row, body.works()) {
                                return ended_by(why, body.works());
                            }
                        }
                        caught => {
                            let has_words = matches!(caught, Caught::Words);
                            awake.hears_a_word_if(has_words, body);
                            if has_words {
                                quiet = 0;
                            }
                            called = sentence.is_only_the_name().then_some(sentence.spoken);
                            sentence.is_over(body, show);
                            (open.lost, lost_in_a_row) = (false, 0);
                        }
                    }
                    now = Now::Nothing;
                    shown = None;
                }
                (Part::Ends { .. }, _) => now = Now::Nothing,
                _ => {}
            }
        }
        now.forget_what_is_long();
        let is_too_long = matches!(&now, Now::Sentence(sentence) if sentence.length > MOST);
        if let Now::Sentence(sentence) = &mut now {
            sentence.now.level = open.level;
            if sentences.quiet_for().is_zero() {
                sentence.finished = None;
            }
            let without_news = sentence.length - sentence.new_since;
            sentence.now.rests =
                rests(sentences.quiet_for(), without_news) && sentence.finished != Some(false);
            match sentence.catch_up() {
                Caught::Nothing => {}
                Caught::Words => {
                    quiet = 0;
                    awake.hears_a_word_if(sentence.besides.is_none(), body);
                }
                Caught::Lost(why) if sentence.besides.is_some() => {
                    if let Err(why) = came_of(Caught::Lost(why), &mut lost_beside, &mut open) {
                        return ended_by(why, body.works());
                    }
                    now = Now::Ignored;
                }
                Caught::Lost(why) => {
                    lost_in_a_row += 1;
                    open.lost = !sentence.rescues_words(why, show);
                    if !may_go_on(why, lost_in_a_row, body.works()) {
                        return ended_by(why, body.works());
                    }
                    now = Now::Ignored; // the rest of it
                }
            }
        }
        if is_too_long {
            if now.is_too_long(until, &mut sentences, show) {
                return Some(TOO_LONG.into());
            }
        } else if let Now::Sentence(sentence) = &mut now {
            sentence.show(show);
        }
        let has_words = matches!(&now, Now::Sentence(sentence) if sentence.shown.is_some());
        if !has_words && (microphone.hears() || open.muted) && shown != Some(open) {
            show(Moment::Open(open));
            shown = Some(open);
        }
        let most = match was_called {
            true if since_call >= LONG_AFTER_CALL => PAUSE_AFTER_CALL,
            true => QUIET_AFTER_CALL,
            false => QUIET,
        };
        if quiet >= most && !matches!(now, Now::Sentence(_)) {
            quiet = 0;
            show(Moment::Quiet);
        }
    }
}

/// Whether a recording hears the person right now.
fn records(body: &impl Body) -> bool {
    body.recording().is_some_and(|film| filming::runs(&film))
}

/// Whether the next sentence has a chance. While something runs, the person must be able to stop it with a word.
fn may_go_on(why: Lost, in_a_row: u32, works: bool) -> bool {
    may_pass(why) && (in_a_row < MOST_LOST || works)
}

fn may_pass(why: Lost) -> bool {
    matches!(why, Lost::Offline | Lost::NoAnswer | Lost::Crashed)
}

fn ended_by(why: Lost, works: bool) -> Option<String> {
    let why = reason(lost(why)).unwrap_or_default();
    Some(match works {
        true => format!("{why} {NOBODY_HEARS}"),
        false => why,
    })
}

/// Whether it counts what somebody said beside sound. What got lost was most likely the film, but if that goes on, "stop" would
/// get lost as well. Why it has to end, if nothing can change that.
fn came_of(caught: Caught, in_a_row: &mut u32, open: &mut Open) -> Result<bool, Lost> {
    let is_lost = match caught {
        Caught::Lost(why) if !may_pass(why) => return Err(why),
        Caught::Lost(_) => true,
        Caught::Nothing | Caught::Words => false,
    };
    *in_a_row = if is_lost { *in_a_row + 1 } else { 0 };
    open.lost = *in_a_row >= MOST_LOST;
    Ok(matches!(caught, Caught::Words))
}

/// Keeps the display on, but only as long as somebody seems to be there.
struct Awake {
    held: Option<Box<dyn Any>>,
    /// Samples since the last word that counted.
    since: usize,
}

impl Awake {
    fn new(body: &mut impl Body) -> Awake {
        Awake {
            held: Some(body.stay_awake()),
            since: 0,
        }
    }

    fn passes(&mut self, samples: usize) {
        self.since += samples;
        if self.since >= LEFT {
            self.held = None;
        }
    }

    fn hears_a_word_if(&mut self, counts: bool, body: &mut impl Body) {
        if counts {
            self.since = 0;
            self.held.get_or_insert_with(|| body.stay_awake());
        }
    }
}

enum Now {
    /// Nobody speaks.
    Nothing,
    Sentence(Box<Sentence>),
    /// Someone speaks, but it may be a film or meant for somebody else. It is recognized only if it turns out to be short.
    Beside(Vec<f32>, Besides, Spoken),
    /// Too long for that, or nobody could recognize how it began.
    Ignored,
}

impl Now {
    fn pause(&self) -> Duration {
        match self {
            Now::Sentence(sentence) if sentence.has_words() => {
                pause_after(&sentence.now.words, sentence.finished)
            }
            _ => PAUSE,
        }
    }

    /// Whether this may only be a short sound, such as that of a new message, and the person goes on speaking.
    fn goes_on_beside(&mut self, besides: Besides) -> bool {
        match self {
            // The microphone leaves out what the player says, and what began beside it is no command anyway.
            Now::Sentence(sentence) if besides == Besides::Own || sentence.beside_player => {
                besides != Besides::Call
            }
            Now::Sentence(sentence) if besides == Besides::Plays && sentence.besides.is_none() => {
                // What plays from the first word on is most likely what is heard.
                sentence.began_in_silence &= sentence.length >= SAMPLES_A_SECOND;
                let first = *sentence.first_sound.get_or_insert(sentence.length);
                sentence.began_in_silence && sentence.length - first < SHORT_SOUND
            }
            _ => false,
        }
    }

    /// A film or a call has begun, or goes on. Whether words were on the screen that are gone now.
    fn is_beside(
        &mut self,
        besides: Besides,
        body: &mut impl Body,
        show: &mut dyn FnMut(Moment),
    ) -> bool {
        let had_words = self.drop_words(show);
        match self {
            Now::Beside(_, before, _) => *before = before.with(besides),
            Now::Sentence(sentence) => {
                sentence.besides = Some(sentence.besides.map_or(besides, |it| it.with(besides)));
                if besides == Besides::Call {
                    sentence.beside_player = false; // they turned to somebody else, and no video may disturb that
                    // A service must not get what is said in a call, or only for a task, see `beside`.
                    if !body.at_work().task {
                        *self = Now::Ignored;
                    }
                }
            }
            _ => {}
        }
        had_words
    }

    /// Whoever saw words waits for the end of them. Whether there were any.
    fn drop_words(&mut self, show: &mut dyn FnMut(Moment)) -> bool {
        let Now::Sentence(sentence) = self else {
            return false;
        };
        let had_words = sentence.shown.take().is_some();
        if had_words {
            show(Moment::Over(Wish::default()));
        }
        had_words
    }

    /// The sentence has become longer than anybody needs for a command. Whether that ends the listening.
    fn is_too_long(
        &mut self,
        until: Instant,
        sentences: &mut Sentences,
        show: &mut dyn FnMut(Moment),
    ) -> bool {
        let Now::Sentence(sentence) = self else {
            return false;
        };
        if sentence.recorded.is_some() || sentence.beside_player {
            if let Some(recorded) = &sentence.recorded {
                recorded.goes_on(until);
            }
            sentence.is_nothing_for_player(show);
            *self = Now::Ignored; // they explain something in their video, or talk to somebody, and go on with that
        } else if !sentence.has_words() {
            // It is only loud here, and the next sentence begins anew.
            sentences.end();
            *self = Now::Nothing;
        } else {
            let words = std::mem::take(&mut sentence.now.words);
            show(kept(words, TOO_LONG));
            return true;
        }
        false
    }

    /// The microphone is gone. What they had said for the bar until then is not lost.
    fn ends_unplugged(self, show: &mut dyn FnMut(Moment)) {
        if let Now::Sentence(sentence) = self
            && sentence.is_for_the_bar()
            && !sentence.now.words.is_empty()
        {
            let why = "The microphone was disconnected while you spoke.";
            show(kept(sentence.now.words, why));
        }
    }

    fn forget_what_is_long(&mut self) {
        let length = match self {
            Now::Beside(sound, ..) => sound.len(),
            Now::Sentence(sentence) if sentence.besides.is_some() => sentence.length,
            _ => 0,
        };
        if length > LONGEST {
            *self = Now::Ignored;
        }
    }
}

struct Sentence {
    recognizer: Box<dyn Recognizer>,
    heard: Receiver<Heard>,
    now: Listening,
    english: Option<String>,
    translated_from: Option<String>,
    /// Nothing before the first word. A running task stops for words, but not for a door.
    shown: Option<Listening>,
    length: usize,
    /// The length it had when the last new word came.
    new_since: usize,
    /// What the voice sounded like in this pause.
    finished: Option<bool>,
    /// Nothing had played for a while, nor in the first moment.
    began_in_silence: bool,
    /// The length it had when something was first found to play.
    first_sound: Option<usize>,
    /// Since it began, a film or a call has begun too.
    besides: Option<Besides>,
    /// openctrl's own player played when it began. That became silent, and hears what was said.
    beside_player: bool,
    /// Another model has heard the name in it, so the words are only those behind that.
    has_name: bool,
    /// The name was the sentence before, so all of this is for openctrl.
    follows_name: bool,
    /// All that was recognized, also with the name.
    said: String,
    spoken: Spoken,
    /// The voice is in a recording, so nobody sees these words before it is clear for whom they are.
    recorded: Option<Recorded>,
}

enum Caught {
    Nothing,
    Words,
    Lost(Lost),
}

type Tell = Box<dyn FnMut(Heard) + Send>;

/// What is known of a sentence before its first word.
#[derive(Clone, Copy, Default)]
struct First {
    /// Another model has heard the name of openctrl in it.
    has_name: bool,
    /// They have just said the name, and nothing else.
    follows_name: bool,
    beside_player: bool,
}

impl Sentence {
    fn begin(body: &mut impl Body, first: First, spoken: Spoken) -> Result<Sentence, Lost> {
        Sentence::begin_with(body, first, spoken, |body, tell| body.recognize(tell))
    }

    fn begin_with<B: Body>(
        body: &mut B,
        First {
            has_name,
            follows_name,
            beside_player,
        }: First,
        spoken: Spoken,
        recognize: impl FnOnce(&mut B, Tell) -> Option<Box<dyn Recognizer>>,
    ) -> Result<Sentence, Lost> {
        let (tell, heard) = channel();
        let recorded = Recorded::of(body.recording(), spoken.began);
        let recognizer = recognize(body, tells_with_the_name(body.usual_sites(), tell));
        Ok(Sentence {
            recognizer: recognizer.ok_or(Lost::CannotLoad)?,
            heard,
            now: Listening {
                began: Some(spoken.began),
                ..Listening::default()
            },
            english: None,
            translated_from: None,
            shown: None,
            length: 0,
            new_since: 0,
            finished: None,
            began_in_silence: false,
            first_sound: None,
            besides: None,
            beside_player,
            has_name,
            follows_name,
            said: String::new(),
            spoken,
            recorded,
        })
    }

    /// Whoever explains something does not wait until the recorder is there, and the whole sentence is for their video. Whether words were on
    /// the screen that are gone now.
    fn is_recorded_by_now(&mut self, body: &impl Body, show: &mut dyn FnMut(Moment)) -> bool {
        if self.recorded.is_some() {
            return false;
        }
        let film = body.recording().filter(filming::runs);
        self.recorded = film.map(|film| Recorded { film });
        let had_words = self.recorded.is_some() && self.shown.take().is_some();
        if had_words {
            show(Moment::Over(Wish::default()));
        }
        had_words
    }

    /// Nobody else can be meant, neither somebody in a call nor whoever watches the video later, and no video can have said it.
    fn is_for_the_bar(&self) -> bool {
        self.besides.is_none() && self.recorded.is_none() && !self.beside_player
    }

    fn makes_silent(&self, show: &mut dyn FnMut(Moment)) {
        if self.beside_player {
            show(Moment::Aside(Aside::Speaks(self.spoken.began)));
        }
    }

    /// It is over for the player, which hears of each of them once. So the video goes on if it was nothing.
    fn is_for_player(&mut self, wish: Wish, by_name: bool, show: &mut dyn FnMut(Moment)) {
        if std::mem::take(&mut self.beside_player) {
            show(Moment::Aside(Aside::Spoke(Spoke {
                since: self.spoken.began,
                wish,
                by_name,
            })));
        }
    }

    fn is_nothing_for_player(&mut self, show: &mut dyn FnMut(Moment)) {
        self.is_for_player(Wish::default(), false, show);
    }

    /// One that was over before anybody recognized it. Words only if they count, and nothing if the person closed the bar
    /// meanwhile.
    ///
    /// A recording can last for an hour, and all that somebody says in a call meanwhile is nothing for a service. So that is recognized
    /// here, and a task has its "stop" in the same way as always.
    fn beside<B: Body>(
        sound: &[f32],
        (besides, spoken): (Besides, Spoken),
        body: &mut B,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        let stays_here = besides == Besides::Call && !body.at_work().task;
        let recognize = |body: &mut B, tell| match stays_here {
            true => body.recognize_here(tell),
            false => body.recognize(tell),
        };
        let sentence = Sentence::begin_with(body, First::default(), spoken, recognize);
        let mut sentence = match sentence {
            Ok(sentence) => sentence,
            Err(why) => return Some(Caught::Lost(why)),
        };
        sentence.recognizer.hear(sound);
        sentence.end_beside(besides, body, changes, show)
    }

    fn end_beside(
        &mut self,
        besides: Besides,
        body: &impl Body,
        changes: &Receiver<Change>,
        show: &mut dyn FnMut(Moment),
    ) -> Option<Caught> {
        if let Caught::Lost(why) = self.end(changes)? {
            return Some(Caught::Lost(why));
        }
        let mut not_done = None;
        // One that is over hears nothing any more, and then these words count as always.
        if let Some(recorded) = self.recorded.take_if(|it| it.runs()) {
            let now = Meanwhile {
                besides: Some(besides),
                at_work: &body.at_work(),
            };
            match recorded.ends(self.for_recording(), self.spoken, now) {
                Left::Nothing => return Some(Caught::Nothing),
                Left::Tell(aside) => {
                    show(Moment::Aside(aside));
                    return Some(Caught::Words);
                }
                Left::Do(words) => {
                    let why = match besides {
                        Besides::Plays => Some(NotDone::BesideSound),
                        Besides::Call => Some(NotDone::InACall),
                        Besides::Own => None, // the window with the player does it
                    };
                    not_done = why.filter(|_| !words.is_empty()).map(Aside::NotDone);
                    self.now.words = words;
                    self.beside_player = besides == Besides::Own;
                }
            }
        }
        if self.beside_player {
            self.is_for_player(self.wish(), true, show);
            return Some(Caught::Words);
        }
        let counts = besides.counts(&self.wish(), self.is_called());
        Some(match counts.or(not_done) {
            Some(aside) => {
                show(Moment::Aside(aside));
                Caught::Words
            }
            None => Caught::Nothing,
        })
    }

    /// Takes the words that were recognized meanwhile.
    fn catch_up(&mut self) -> Caught {
        let mut caught = Caught::Nothing;
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::Ready => {}
                Heard::Pause { finished } => self.finished = Some(finished),
                Heard::English(text) => self.english = Some(text),
                Heard::Translated(language) => self.translated_from = Some(language),
                Heard::SoFar(words) | Heard::Final(words) => {
                    self.is_told(words);
                    caught = Caught::Words;
                }
                Heard::Lost(why) => return Caught::Lost(why),
            }
        }
        caught
    }

    /// All of it so far. The bar gets it without the name of openctrl.
    fn is_told(&mut self, said: String) {
        let words = match self.has_name {
            // If the name is not found any more, nothing of it counts, or a piece of the name would become part of the order.
            true => after_name(&said).unwrap_or_default(),
            false => without_name(&said),
        };
        if self.now.words != words {
            self.new_since = self.length;
            self.now.words = words.into();
        }
        self.said = said;
    }

    /// Whether they said the name of openctrl before it. To be asked as soon as all words are there, because "open control" can still
    /// become a panel.
    fn is_called(&self) -> bool {
        self.follows_name
            || match self.has_name {
                true => after_name(&self.said).is_some(),
                false => calls(&self.said).is_some(),
            }
    }

    /// "Openctrl", and then they wait for a moment.
    fn is_only_the_name(&self) -> bool {
        self.is_called() && !self.follows_name && !self.has_words()
    }

    fn for_recording(&self) -> Said<'_> {
        let is_called = self.is_called();
        Said {
            words: if is_called {
                &self.now.words
            } else {
                &self.said
            },
            english: self.english.as_deref(),
            is_called,
        }
    }

    fn show(&mut self, show: &mut dyn FnMut(Moment)) {
        if !self.is_for_the_bar() {
            return;
        }
        if !self.now.words.trim().is_empty() && self.shown.as_ref() != Some(&self.now) {
            show(Moment::Listening(self.now.clone()));
            self.shown = Some(self.now.clone());
        }
    }

    /// Nothing if the person closed the bar meanwhile. The recognizer has its own limits, so an answer always comes.
    fn end(&mut self, changes: &Receiver<Change>) -> Option<Caught> {
        self.recognizer.finish();
        loop {
            if is_over(changes) {
                return None;
            }
            match self.heard.recv_timeout(STEP) {
                Ok(Heard::Final(words)) => {
                    self.is_told(words);
                    let is_empty = !self.has_words() && self.shown.is_none();
                    return Some(if is_empty {
                        Caught::Nothing
                    } else {
                        Caught::Words
                    });
                }
                Ok(Heard::SoFar(words)) => self.is_told(words),
                Ok(Heard::English(text)) => self.english = Some(text),
                Ok(Heard::Translated(language)) => self.translated_from = Some(language),
                Ok(Heard::Ready | Heard::Pause { .. }) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Heard::Lost(why)) => return Some(Caught::Lost(why)),
                Err(RecvTimeoutError::Disconnected) => return Some(Caught::Lost(Lost::Crashed)),
            }
        }
    }

    fn is_over(&mut self, body: &impl Body, show: &mut dyn FnMut(Moment)) {
        if let Some(recorded) = self.recorded.take() {
            let now = Meanwhile {
                besides: None,
                at_work: &body.at_work(),
            };
            match recorded.ends(self.for_recording(), self.spoken, now) {
                Left::Nothing => return self.is_nothing_for_player(show),
                Left::Tell(aside) => {
                    show(Moment::Aside(aside));
                    return self.is_nothing_for_player(show);
                }
                Left::Do(words) => self.now.words = words,
            }
        }
        if self.beside_player {
            return self.is_for_player(self.wish(), self.is_called(), show);
        }
        let wish = self.wish();
        self.now.words.clone_from(&wish.words);
        self.now.rests = false; // nothing is to begin early any more
        self.show(show);
        if self.shown.is_some() {
            show(Moment::Over(wish));
        }
    }

    /// The person does not have to say them again. Whether there were any for the bar.
    fn rescues_words(&mut self, why: Lost, show: &mut dyn FnMut(Moment)) -> bool {
        let has_words = self.has_words() && self.is_for_the_bar();
        self.is_nothing_for_player(show);
        if has_words {
            show(rescued(self.now.words.clone(), why));
        }
        has_words
    }

    fn wish(&self) -> Wish {
        let english = self.english.as_deref().and_then(|it| match self.has_name {
            true => after_name(it), // the words alone are understood as well
            false => Some(without_name(it)),
        });
        let wish = Wish::spoken(&self.now.words, english);
        wish.translated_from(self.translated_from.clone())
    }

    fn has_words(&self) -> bool {
        !self.now.words.trim().is_empty()
    }
}

fn is_over(changes: &Receiver<Change>) -> bool {
    matches!(
        changes.try_recv(),
        Ok(Change::Cancel(_) | Change::End(_)) | Err(TryRecvError::Disconnected)
    )
}

/// What is missing before anything begins. Its words alone do not say what they are about, such as "Allow it".
fn in_one_line(problem: Moment) -> Option<String> {
    let Moment::Problem { title, text, .. } = problem else {
        return None;
    };
    let end = if title.ends_with('?') { "" } else { "." };
    Some(format!("{title}{end} {text}"))
}

fn reason(problem: Moment) -> Option<String> {
    match problem {
        Moment::Problem { text, .. } => Some(text),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Next, World, asked, over, so_far};
    use super::*;
    use crate::films::tests::Running;
    use openctrl_core::answer::ByVoice;
    use openctrl_core::film::{Record, What};
    use openctrl_core::hold::Cancel;
    use openctrl_core::{Choice, Weight};
    use openctrl_speech::{Heard, Lost};
    use openctrl_ui::{Asks, Open, RunningFilm};
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    const STOP: Next = Next::Key(Change::Cancel(Cancel::OtherKey));

    /// So many tenths of a second.
    fn room(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Room)
    }

    fn voice(tenths: usize) -> impl Iterator<Item = Next> {
        (0..tenths).map(|_| Next::Sound)
    }

    /// A sentence of half a second with the pause behind it.
    fn sentence(words: &str) -> impl Iterator<Item = Next> {
        voice(5).chain([so_far(words)]).chain(room(13))
    }

    fn world(next: impl IntoIterator<Item = Next>) -> World {
        let mut world = World::new(next);
        world.piece = 1600;
        world
    }

    /// Without the level, which changes all the time.
    fn run(world: World) -> (Vec<Moment>, Vec<String>) {
        let (shown, did) = world.run_hands_free();
        let mut told: Vec<Moment> = Vec::new();
        for mut moment in shown {
            match &mut moment {
                Moment::Open(now) => now.level = 0.0,
                Moment::Listening(now) => (now.level, now.began) = (0.0, None),
                _ => {}
            }
            if told.last() != Some(&moment) || moment == Moment::Quiet {
                told.push(moment);
            }
        }
        (told, did)
    }

    fn open() -> Moment {
        Moment::Open(Open::default())
    }

    fn plays() -> Moment {
        Moment::Open(Open {
            plays: true,
            ..Open::default()
        })
    }

    fn taken() -> Moment {
        Moment::Open(Open {
            taken: true,
            ..Open::default()
        })
    }

    fn closed(why: &str) -> Moment {
        Moment::Closed {
            why: why.into(),
            pauses: false,
        }
    }

    fn pauses(why: &str) -> Moment {
        Moment::Closed {
            why: why.into(),
            pauses: true,
        }
    }

    /// What was said while the computer plays, or during a call.
    fn asides(shown: &[Moment]) -> Vec<&Aside> {
        let asides = shown.iter().filter_map(|moment| match moment {
            Moment::Aside(aside) => Some(aside),
            _ => None,
        });
        asides.collect()
    }

    /// What is shown, and what the recorder heard.
    fn filmed(words: &'static str, has_name: bool) -> (Vec<Moment>, Vec<String>) {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let mut world = world(room(5).chain(sentence(words)).chain([STOP]));
        world.final_words = words;
        world.begins_with_name = has_name;
        world.recording = Some(film.clone());
        let (shown, _) = run(world);
        (shown, film.told())
    }

    #[test]
    fn what_is_said_in_a_video_is_never_shown_and_no_command() {
        for words in ["now we delete all of them", "open the calculator"] {
            let (shown, told) = filmed(words, false);
            let words = |it: &&Moment| matches!(it, Moment::Listening(_) | Moment::Over(_));
            assert_eq!(shown.iter().find(words), None);
            assert!(told.is_empty(), "{told:?}");
        }
    }

    #[test]
    fn the_recording_hears_its_own_words() {
        for (words, heard) in [
            ("wait", "Pause"),
            ("go on", "GoOn"),
            ("remember this place", "Mark"),
            ("stop recording", "Stop"),
        ] {
            let (shown, told) = filmed(words, false);
            assert!(commands(&shown).is_empty() && asides(&shown).is_empty());
            assert_eq!(told, [heard]);
        }
    }

    /// If a service listens, it says what the words mean.
    #[test]
    fn the_recording_hears_what_was_translated() {
        for begins in [None, Some(Next::Plays(true))] {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let words = "రికార్డింగ్ ఆపండి";
            let next = begins.into_iter().chain(room(25)).chain(sentence(words));
            let mut world = world(next.chain([STOP]));
            (world.final_words, world.final_english) = (words, Some("Stop recording."));
            world.recording = Some(film.clone());
            let (shown, _) = run(world);
            assert!(commands(&shown).is_empty());
            assert_eq!(film.told(), ["Stop"]);
        }
    }

    /// The bar ends what runs besides, if anything does.
    #[test]
    fn stop_alone_reaches_the_bar_as_well() {
        let (shown, told) = filmed("stop", false);
        assert_eq!(told, ["Stop"]);
        assert!(asides(&shown) == [&Aside::Stop] && commands(&shown).is_empty());
    }

    #[test]
    fn a_command_with_the_name_is_carried_out_and_not_in_the_video() {
        // Another model may have heard the name, and it wakes openctrl.
        for has_name in [false, true] {
            let (shown, told) = filmed("openctrl, open the calculator", has_name);
            assert_eq!(commands(&shown), ["open the calculator"]);
            assert_eq!(told, ["openctrl was meant"]);
        }
    }

    /// What becomes of two sentences, the first of which is only the name. `quiet` tenths of a second lie between them. The bar was open, or
    /// it opens because of the name.
    fn after_the_name(quiet: usize, has_name: bool) -> (Vec<String>, Vec<String>) {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let words = Rc::new(Cell::new("openctrl"));
        let next_words = words.clone();
        let next = room(5)
            .chain(sentence("openctrl"))
            .chain([Next::Does(Box::new(move || {
                next_words.set("open the calculator")
            }))]);
        let next = next
            .chain(room(quiet))
            .chain(sentence("open the calculator"));
        let mut world = world(next.chain([STOP]));
        world.says = Some(words);
        world.begins_with_name = has_name;
        world.recording = Some(film.clone());
        let (shown, _) = run(world);
        let commands = commands(&shown).into_iter().map(String::from);
        (commands.collect(), film.told())
    }

    /// Most people say its name, and wait for a moment.
    #[test]
    fn what_follows_the_name_is_for_openctrl_too() {
        let meant = "openctrl was meant";
        for has_name in [false, true] {
            let (commands, told) = after_the_name(10, has_name);
            assert_eq!(commands, ["open the calculator"]);
            assert_eq!(told, [meant, meant], "both are cut out");
            let (commands, told) = after_the_name(100, has_name);
            assert!(commands.is_empty(), "by then they explain something");
            assert_eq!(told, [meant]);
        }
    }

    /// They began to speak a moment before the recorder was there.
    #[test]
    fn whoever_begins_too_early_has_their_sentence_in_the_video() {
        let says = |words: &'static str| {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let (later, begins) = (Rc::default(), film.clone());
            let mut world = world([]);
            world.begins_later = Rc::clone(&later);
            let begins = move || *later.borrow_mut() = Some(begins as Arc<dyn RunningFilm>);
            let next = room(5).chain(voice(3)).chain([so_far(words)]);
            let next = next.chain(voice(1)).chain([Next::Does(Box::new(begins))]);
            let next = next.chain(voice(3)).chain(room(13)).chain([STOP]);
            *world.next.borrow_mut() = next.collect();
            world.final_words = words;
            let (shown, _) = run(world);
            let commands = commands(&shown).into_iter().map(String::from);
            (commands.collect::<Vec<_>>(), film.told())
        };
        let (commands, told) = says("so today we delete all of them");
        assert_eq!(commands, [""], "the words on the screen go away");
        assert!(told.is_empty());
        let (commands, told) = says("openctrl, open the calculator");
        assert_eq!(commands, ["", "open the calculator"]);
        assert_eq!(told, ["openctrl was meant"]);
        assert_eq!(says("stop").1, ["Stop"]);
    }

    /// Whoever explains something in a video may not pause for minutes.
    #[test]
    fn a_long_sentence_in_a_video_does_not_end_the_listening() {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let long = MOST / 1600 + 50;
        let next = room(5).chain(voice(5)).chain([so_far("and this here")]);
        let next = next.chain(voice(long)).chain(room(20));
        let mut world = world(next.chain(sentence("stop recording")).chain([STOP]));
        world.recording = Some(film.clone());
        world.final_words = "stop recording";
        let (shown, _) = run(world);
        assert!(commands(&shown).is_empty(), "{shown:?}");
        assert_eq!(film.told(), ["Stop"]);
    }

    /// What is shown after a recording has ended by itself, if nobody speaks for so many tenths of a second and then says this. The
    /// recording was heard until the end of the sentence before.
    fn after_it_ended(words: &'static str, quiet: usize) -> Vec<Moment> {
        let film = Arc::new(Running::new(Record::of(What::Screen)));
        let (ends, at) = (film.clone(), Instant::now());
        let ends = move || {
            ends.told();
            ends.ends_by_itself(at + Duration::from_secs(2));
        };
        let first = room(5).chain(sentence(words));
        let next = first.chain([Next::Does(Box::new(ends))]);
        let next = next.chain(room(quiet)).chain(sentence(words));
        let mut world = world(next.chain([STOP]));
        world.goes_on = at;
        world.final_words = words;
        world.recording = Some(film.clone());
        let (shown, _) = run(world);
        assert!(film.told().is_empty(), "nothing records any more");
        shown
    }

    /// Nobody has told them yet, and so they go on explaining. Nothing of that may be deleted for them.
    #[test]
    fn after_a_recording_that_ended_by_itself_the_next_sentence_is_no_command() {
        let is_over = Aside::NotDone(NotDone::RecordingIsOver);
        for words in ["now we delete all of them", "open the calculator"] {
            let shown = after_it_ended(words, 10);
            let words = |it: &&Moment| matches!(it, Moment::Listening(_) | Moment::Over(_));
            assert_eq!(shown.iter().find(words), None);
            assert!(asides(&shown) == [&is_over], "{shown:?}");
        }
    }

    #[test]
    fn whoever_knows_that_it_is_over_is_understood_as_always() {
        for (words, quiet, wanted) in [
            ("open it", 10, "open it"),
            ("openctrl, open the mail", 10, "open the mail"),
            ("open the mail", 250, "open the mail"),
        ] {
            let shown = after_it_ended(words, quiet);
            assert_eq!(commands(&shown).last(), Some(&wanted), "{shown:?}");
        }
    }

    /// The bar has to know when they began, and not when the first word was recognized.
    #[test]
    fn a_sentence_begins_with_its_first_sound() {
        let world = world(room(5).chain(sentence("cut here")).chain([STOP]));
        let begin = world.goes_on + Duration::from_millis(400); // with the first letters, before the voice is loud
        let (shown, _) = world.run_hands_free();
        let mut began: Vec<_> = shown
            .iter()
            .filter_map(|moment| match moment {
                Moment::Listening(now) => now.began,
                _ => None,
            })
            .collect();
        began.dedup();
        assert_eq!(began.len(), 1, "one sentence has one beginning");
        assert!(is_close(began[0], begin), "{:?}", began[0] - begin);
    }

    fn is_close(one: Instant, other: Instant) -> bool {
        let apart = one.max(other) - one.min(other);
        apart < Duration::from_millis(50)
    }

    /// Everything else stays in the video, so a sentence is cut out by the time at which it was heard. The words may come much later, as
    /// here, where all sound has waited for a minute.
    #[test]
    fn the_recorder_hears_exactly_when_a_sentence_was_said() {
        for besides in [None, Some(Next::Plays(true))] {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let beside = besides.into_iter().chain(room(25));
            let next = beside.chain(sentence("openctrl, turn it down"));
            let mut world = world(next.chain(room(10)).chain([STOP]));
            world.goes_on -= Duration::from_secs(60);
            world.final_words = "openctrl, turn it down";
            world.recording = Some(film.clone());
            let begin = world.goes_on + Duration::from_millis(2_500);
            run(world);
            assert_eq!(film.told(), ["openctrl was meant"]);
            let (from, to) = film.times.lock().unwrap()[0];
            assert!(is_close(from, begin - Duration::from_millis(100)));
            assert!(is_close(to, begin + Duration::from_millis(650)));
        }
    }

    /// Nobody begins with a name when they answer a question, or say "never mind".
    #[test]
    fn a_task_beside_a_recording_hears_what_can_only_be_for_it() {
        let hears = |words: &'static str| {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let next = room(25).chain(sentence(words)).chain(room(20));
            let mut world = world(next.chain([STOP]));
            world.final_words = words;
            world.recording = Some(film.clone());
            (world.works, world.other_works) = (true, true);
            let choice = |label: &str| Choice {
                label: label.into(),
                weight: Weight::Quiet,
            };
            world.asks = Some(Asks {
                choices: vec![choice("Mara Berg"), choice("Mara Roth")],
                by_voice: ByVoice::Plainly,
            });
            let (shown, _) = run(world);
            let asides: Vec<_> = asides(&shown).into_iter().cloned().collect();
            (commands(&shown).len(), asides, film.told())
        };
        let (answers, asides, told) = hears("the second one");
        assert!(answers == 1 && asides.is_empty());
        assert_eq!(told, ["openctrl was meant"], "it is cut out of the video");
        let (commands, asides, told) = hears("never mind");
        let end = Wish::spoken("never mind", None);
        assert!(commands == 0 && asides == [Aside::NeverMind(end)]);
        assert_eq!(told, ["openctrl was meant"], "and the recording goes on");
        let (commands, asides, told) = hears("and now the third one");
        assert!(commands == 0 && asides.is_empty() && told.is_empty());
    }

    /// The music may have said it, or they said it to somebody in the call. Whoever meant it has to read why nothing comes.
    #[test]
    fn a_command_beside_sound_that_is_not_done_says_why() {
        for why in [NotDone::BesideSound, NotDone::InACall] {
            for (words, wanted) in [
                ("openctrl, open the calculator", vec![Aside::NotDone(why)]),
                ("openctrl", vec![]),
                ("and now the calculator", vec![]),
            ] {
                let film = Arc::new(Running::new(Record::of(What::Screen)));
                let begins = match why {
                    NotDone::InACall => Next::Call(true),
                    _ => Next::Plays(true),
                };
                let next = [begins].into_iter().chain(room(25)).chain(sentence(words));
                let mut world = world(next.chain(room(10)).chain([STOP]));
                world.final_words = words;
                world.recording = Some(film.clone());
                let (shown, _) = run(world);
                let told: Vec<_> = asides(&shown).into_iter().cloned().collect();
                assert!(told == wanted, "{words}: {told:?}");
                assert!(commands(&shown).is_empty());
            }
        }
    }

    /// A film may say all of that. "Stop" has to work, and throws nothing away.
    #[test]
    fn beside_sound_less_counts_for_a_recording() {
        let beside = |begins, words: &'static str| {
            let film = Arc::new(Running::new(Record::of(What::Screen)));
            let next = [begins].into_iter().chain(room(25)).chain(sentence(words));
            let mut world = world(next.chain(room(10)).chain([STOP]));
            world.final_words = words;
            world.recording = Some(film.clone());
            world.other_works = true;
            let (shown, did) = run(world);
            assert!(commands(&shown).is_empty(), "{shown:?}");
            let only_here = count(&did, "only here") > 0;
            (film.told(), asides(&shown).len(), only_here)
        };
        let plays = |words| beside(Next::Plays(true), words);
        assert_eq!(plays("wait"), (vec!["Pause".into()], 0, false));
        assert_eq!(plays("stop"), (vec!["Stop".into()], 1, false));
        for words in ["go on", "throw it away", "louder"] {
            assert_eq!(plays(words), (vec![], 0, false), "{words}");
        }
        let called = (vec!["openctrl was meant".into()], 1, false);
        assert_eq!(plays("openctrl, turn up the volume"), called);
        // And no service gets what is said in a call.
        let call = |words| beside(Next::Call(true), words);
        assert_eq!(call("stop"), (vec!["Stop".into()], 1, true));
        assert_eq!(call("wait"), (vec![], 0, true));
    }

    fn quiets(shown: &[Moment]) -> usize {
        shown.iter().filter(|it| **it == Moment::Quiet).count()
    }

    fn commands(shown: &[Moment]) -> Vec<&str> {
        let words = shown.iter().filter_map(|moment| match moment {
            Moment::Over(wish) => Some(wish.words.as_str()),
            _ => None,
        });
        words.collect()
    }

    fn count(did: &[String], what: &str) -> usize {
        did.iter().filter(|it| it.starts_with(what)).count()
    }

    /// How many tenths of a second it has to be quiet after these words.
    fn ends_after(words: &str) -> usize {
        let is_over = |quiet: usize| {
            let next = room(5).chain(voice(5)).chain([so_far(words)]);
            let next = next.chain(room(quiet)).chain(voice(1)).chain([STOP]);
            let (shown, _) = run(world(next));
            !commands(&shown).is_empty()
        };
        (1..30).find(|quiet| is_over(*quiet)).unwrap()
    }

    #[test]
    fn what_can_do_no_harm_begins_sooner() {
        let whole = ends_after("scroll down");
        let long = ends_after("find a painting app in the browser");
        let careful = ends_after("send the report to Kim");
        let unfinished = ends_after("find a painting app and");
        assert!(whole <= 6, "{whole}");
        assert!((6..=8).contains(&long), "{long}");
        assert!((9..=11).contains(&careful), "{careful}");
        assert!(unfinished >= 20, "{unfinished}");
    }

    /// How many tenths of a second it has to be quiet after these words, if the voice sounds like that after three of them.
    fn ends_after_sounding(words: &str, finished: bool) -> usize {
        let after = |pause| {
            let sounds = Next::Hears(Heard::Pause { finished });
            let next = voice(5).chain([so_far(words)]).chain(room(3));
            let next = next.chain([sounds]).chain(room(pause - 3));
            let (_, did) = run(world(next.chain([STOP])));
            count(&did, "finish") > 0
        };
        (4..30).find(|pause| after(*pause)).unwrap()
    }

    #[test]
    fn the_voice_says_whether_a_pause_is_the_end() {
        let words = "open the calculator";
        let over = ends_after_sounding(words, true);
        let thinks = ends_after_sounding(words, false);
        assert!((6..=8).contains(&over), "{over}");
        assert!((15..=17).contains(&thinks), "{thinks}");
        let sends = ends_after_sounding("send the report to Kim", true);
        assert!((9..=11).contains(&sends), "{sends}");
    }

    #[test]
    fn what_one_pause_sounded_like_does_not_count_for_the_next_one() {
        for finished in [true, false] {
            let ends = |pause| {
                let next = voice(5)
                    .chain([so_far("open the calculator")])
                    .chain(room(3))
                    .chain([Next::Hears(Heard::Pause { finished })])
                    .chain(voice(5))
                    .chain(room(pause))
                    .chain([STOP]);
                count(&run(world(next)).1, "finish")
            };
            assert_eq!((ends(8), ends(12)), (0, 1), "{finished}");
        }
    }

    /// It would be thrown away, and costs money.
    #[test]
    fn nothing_begins_early_while_somebody_thinks() {
        let next = room(5)
            .chain(voice(5))
            .chain([so_far("find a painting app")])
            .chain([Next::Room, Next::Hears(Heard::Pause { finished: false })])
            .chain(room(10))
            .chain([STOP]);
        let (shown, _) = run(world(next));
        let rests = |it: &Moment| matches!(it, Moment::Listening(now) if now.rests);
        assert!(!shown.iter().any(rests));
    }

    /// In such a moment the AI can begin to think.
    #[test]
    fn a_short_rest_is_told_until_the_person_goes_on() {
        let next = room(5)
            .chain(voice(5))
            .chain([so_far("find a painting app")])
            .chain(room(5))
            .chain(voice(3))
            .chain([so_far("find a painting app in the browser")])
            .chain(voice(2))
            .chain(room(13))
            .chain([STOP]);
        let (shown, _) = run(world(next));
        let rests = shown.iter().filter_map(|moment| match moment {
            Moment::Listening(now) => Some((now.words.as_str(), now.rests)),
            _ => None,
        });
        assert_eq!(
            rests.collect::<Vec<_>>(),
            [
                ("find a painting app", false),
                ("find a painting app", true),
                ("find a painting app", false),
                ("find a painting app in the browser", false),
                ("find a painting app in the browser", true),
                ("see you at five", false),
            ]
        );
    }

    #[test]
    fn a_pause_ends_a_sentence_and_the_next_one_can_begin() {
        let next = room(5)
            .chain(sentence("see you"))
            .chain(sentence("see you"));
        let (shown, did) = run(world(next.chain([STOP])));
        assert_eq!(commands(&shown), ["see you at five"; 2]);
        assert_eq!(
            (shown.first(), shown.last()),
            (Some(&open()), Some(&closed("")))
        );
        let after = shown.iter().position(|it| *it == asked("see you at five"));
        assert_eq!(shown[after.unwrap() + 1], open(), "it says that it goes on");
        assert!(
            shown
                .iter()
                .any(|it| matches!(it, Moment::Listening(now) if now.words == "see you"))
        );
        assert_eq!(
            (count(&did, "microphone on"), count(&did, "finish")),
            (1, 2)
        );
        assert_eq!(did.last().unwrap(), "microphone off");
        assert_eq!(count(&did, "field") + count(&did, "write"), 0);
    }

    #[test]
    fn each_sentence_brings_its_meaning_in_english_along() {
        let mut world = world(sentence("மேப்பை").chain(sentence("மேப்பை")).chain([STOP]));
        world.final_words = "Map திற.";
        world.final_english = Some("Open the map.");
        let (shown, _) = run(world);
        let wish = Moment::Over(Wish::spoken("Map திற.", Some("Open the map.")));
        assert_eq!(shown.iter().filter(|it| **it == wish).count(), 2);
    }

    #[test]
    fn a_sentence_of_which_only_a_translation_is_left_says_so() {
        let mut world = world(sentence("likho").chain([STOP]));
        world.final_words = "Write to Sam.";
        world.translated_from = Some("Hindi");
        let (shown, _) = run(world);
        let wish = Wish::spoken("Write to Sam.", None).translated_from(Some("Hindi".into()));
        assert!(shown.contains(&Moment::Over(wish)), "{shown:?}");
    }

    #[test]
    fn a_site_that_the_person_says_often_is_understood() {
        let mut world = world(sentence("visit open cattle").chain([STOP]));
        world.sites = vec!["openkettle.in".into()];
        world.final_words = "Visit Open Cattle.";
        let (shown, _) = run(world);
        let wish = Wish::spoken("Visit openkettle.in.", None);
        assert!(shown.contains(&Moment::Over(wish)), "{shown:?}");
    }

    /// Whoever says it out of habit means what comes after it. The name alone means nothing here, because the bar is open already.
    #[test]
    fn its_name_is_not_a_part_of_what_it_is_told() {
        let mut world = world(sentence("hey open control stop").chain([STOP]));
        world.final_words = "Hey open control, stop.";
        let (shown, _) = run(world);
        assert!(shown.contains(&asked("stop.")), "{shown:?}");
        let words = shown.iter().filter_map(|it| match it {
            Moment::Listening(now) => Some(now.words.as_str()),
            _ => None,
        });
        assert!(words.clone().count() > 0);
        assert!(words.clone().all(|it| !it.contains("control")), "{shown:?}");
        let mut world = self::world(sentence("hey open control").chain([STOP]));
        world.final_words = "Hey open control.";
        assert_eq!(run(world).0, [open(), closed("")]);
    }

    #[test]
    fn in_silence_nothing_is_recognized() {
        let (shown, did) = run(world(room(300).chain([STOP])));
        assert_eq!(did, ["microphone on", "microphone off"]);
        assert_eq!(shown, [open(), closed("")]);
    }

    /// A door, or a cough. A running task must not stop for it.
    #[test]
    fn noise_without_words_is_not_mentioned() {
        let mut world = world(voice(5).chain(room(13)).chain([STOP]));
        world.final_words = "";
        let (shown, did) = run(world);
        assert_eq!(count(&did, "finish"), 1);
        assert_eq!(shown, [open(), closed("")]);
    }

    /// The bar decides with the first words whom they are for.
    #[test]
    fn one_short_word_is_shown_before_it_counts() {
        let mut world = world(voice(3).chain(room(13)).chain([STOP]));
        world.final_words = "stop";
        let (shown, _) = run(world);
        let at = shown.iter().position(|it| *it == asked("stop")).unwrap();
        let before = &shown[at - 1];
        assert!(
            matches!(before, Moment::Listening(now) if now.words == "stop"),
            "{before:?}"
        );
    }

    #[test]
    fn someone_who_takes_a_breath_after_and_is_not_cut_off() {
        let words = "open the calculator and";
        for (pause, ends) in [(15, 0), (24, 1)] {
            let next = voice(5).chain([so_far(words)]).chain(room(pause));
            let (_, did) = run(world(next.chain([STOP])));
            assert_eq!(count(&did, "finish"), ends, "{pause}");
        }
    }

    /// It would do what a video says.
    #[test]
    fn nothing_counts_while_the_computer_plays_something() {
        let begin = || [Next::Plays(true)].into_iter();
        let words = || [so_far("see you")].into_iter();
        let before = begin().chain(sentence("see you")).collect::<Vec<_>>();
        let meanwhile = voice(5)
            .chain(words())
            .chain(begin())
            .chain(voice(20))
            .chain(room(13));
        let at_the_end = voice(3).chain(words()).chain(begin()).chain(room(13));
        for next in [before, meanwhile.collect(), at_the_end.collect()] {
            let quiet = [Next::Plays(false)].into_iter().chain(room(5));
            let (shown, _) = run(world(next.into_iter().chain(quiet).chain([STOP])));
            assert!(
                commands(&shown).iter().all(|words| words.is_empty()),
                "{shown:?}"
            );
            assert!(shown.contains(&plays()), "nobody would know why: {shown:?}");
            assert_eq!(shown[shown.len() - 2], open());
            // Whatever has shown words has to end them, or a task would wait for ever.
            let is_words = |it: &Moment| matches!(it, Moment::Listening(_));
            if let Some(last) = shown.iter().rposition(is_words) {
                assert!(shown[last..].contains(&over("")), "{shown:?}");
            }
        }
        let next = begin()
            .chain(sentence("see you"))
            .chain([Next::Plays(false)]);
        let next = next.chain(room(5)).chain(sentence("see you")).chain([STOP]);
        assert_eq!(commands(&run(world(next)).0), ["see you at five"]);
    }

    /// Another model may write the name in another way, and "K open control" is no order.
    #[test]
    fn of_the_sentence_with_the_name_only_what_follows_it_counts() {
        let called = |words: &'static str| {
            let mut world = world(sentence(words).chain(sentence(words)).chain([STOP]));
            (world.was_called, world.begins_with_name) = (true, true);
            world.final_words = words;
            run(world).0
        };
        let shown = called("K open control open the browser");
        let whole = "K open control open the browser";
        assert_eq!(commands(&shown), ["open the browser", whole], "only once");
        // Without the name nobody knows where the order begins.
        let shown = called("Hey open patrol delete it");
        assert_eq!(commands(&shown), ["Hey open patrol delete it"]);
        let shown = called("Hey open control");
        assert_eq!(commands(&shown).len(), 0, "{shown:?}");
    }

    /// The AI gets both, and the English ones count more for some rules.
    #[test]
    fn the_translation_counts_only_without_the_name() {
        let english = |english: &'static str| {
            let mut world = world(sentence("ஹே ஓபன் கண்ட்ரோல் பிரவுசர் திற").chain([STOP]));
            (world.was_called, world.begins_with_name) = (true, true);
            world.final_words = "ஹே ஓபன் கண்ட்ரோல் பிரவுசர் திற";
            world.final_english = Some(english);
            let (shown, _) = run(world);
            let wishes = shown.iter().filter_map(|moment| match moment {
                Moment::Over(wish) => Some((wish.words.clone(), wish.english.clone())),
                _ => None,
            });
            wishes.collect::<Vec<_>>()
        };
        let words = "பிரவுசர் திற".to_string();
        let both = (words.clone(), Some("open the browser".into()));
        assert_eq!(english("Hey open control, open the browser"), [both]);
        assert_eq!(english("Hey open patrol, open it"), [(words, None)]);
    }

    /// Or the next command would be thrown away, because there is no name in it.
    #[test]
    fn if_sound_covers_the_sentence_with_the_name_the_next_one_counts() {
        let covered = [Next::Plays(true)].into_iter().chain(sentence("a song"));
        let quiet = [Next::Plays(false)].into_iter().chain(room(30));
        let next = covered.chain(quiet).chain(sentence("open the attic"));
        let mut world = world(next.chain([STOP]));
        (world.was_called, world.begins_with_name) = (true, true);
        world.final_words = "open the attic";
        assert_eq!(commands(&run(world).0), ["open the attic"]);
    }

    /// The person who was meant goes on at once. Everybody else only talks nearby.
    #[test]
    fn after_a_call_it_asks_sooner_whether_anybody_is_there() {
        let after = |was_called, begin: Option<Next>| {
            let next = begin.into_iter().chain(room(650)).chain([STOP]);
            let mut world = world(next);
            world.was_called = was_called;
            quiets(&run(world).0)
        };
        assert_eq!((after(false, None), after(true, None)), (1, 6));
        let plays = || Some(Next::Plays(true));
        assert_eq!((after(false, plays()), after(true, plays())), (0, 6));
    }

    /// A television in the room would keep it awake for ever, and each sentence would be an order.
    #[test]
    fn after_a_call_talk_does_not_keep_it_awake() {
        let talk = |was_called, works, minutes: usize| {
            let next = (0..minutes * 60 / 2).flat_map(|_| sentence("see you").chain(room(2)));
            let mut world = world(next.chain([STOP]));
            (world.was_called, world.works) = (was_called, works);
            quiets(&run(world).0)
        };
        assert_eq!(talk(true, false, 1), 0);
        assert!(talk(true, false, 3) > 10, "it asks after each sentence");
        assert_eq!(talk(true, true, 3), 0, "the person may want to stop it");
        assert_eq!(talk(false, false, 3), 0);
    }

    /// Whoever comes back to the computer has not called it.
    #[test]
    fn after_a_call_the_lock_ends_it_for_good() {
        for was_called in [true, false] {
            let mut world = world(room(5).chain([Next::Locked]).chain(room(5)));
            world.was_called = was_called;
            let expected = match was_called {
                true => (Ended::ForGood, false),
                false => (Ended::ForNow, true),
            };
            assert_eq!(world.ends_hands_free(), expected);
        }
    }

    /// A message comes in while the person speaks. Without this, all of the sentence would be gone.
    #[test]
    fn a_short_sound_does_not_take_a_sentence_away() {
        let words = || [so_far("see you")].into_iter();
        let plays = |on| [Next::Plays(on)].into_iter();
        let begin = || room(60).chain(voice(12)).chain(words());
        let ping = begin()
            .chain(plays(true))
            .chain(voice(8))
            .chain(plays(false));
        let ping = ping.chain(voice(30)).chain(room(13));
        let at_the_end = begin()
            .chain(plays(true))
            .chain(room(13))
            .chain(plays(false));
        for next in [ping.collect::<Vec<_>>(), at_the_end.collect()] {
            let (shown, _) = run(world(next.into_iter().chain([STOP])));
            assert_eq!(commands(&shown), ["see you at five"], "{shown:?}");
        }
        // A film goes on, and says something of its own.
        let film = begin().chain(plays(true)).chain(voice(20)).chain(room(13));
        // Its quiet moments look as if nothing plays.
        let moments = (0..8).flat_map(|it| [Next::Plays(it % 2 == 0)].into_iter().chain(voice(5)));
        let film_with_pauses = begin().chain(moments).chain(room(13));
        // It played a moment ago.
        let still_the_film = plays(true)
            .chain(room(30))
            .chain(plays(false))
            .chain(room(20));
        let still_the_film = still_the_film.chain(voice(12)).chain(words());
        let still_the_film = still_the_film.chain(plays(true)).chain(room(13));
        // A quiet moment of it was looked at first.
        let only_the_film = room(60).chain(voice(5)).chain(words());
        let only_the_film = only_the_film.chain(plays(true)).chain(room(13));
        // Who gets a call speaks to somebody else.
        let call = begin().chain([Next::Call(true)]).chain(room(13));
        for (what, next) in [
            ("film", film.collect::<Vec<_>>()),
            ("film with pauses", film_with_pauses.collect()),
            ("still the film", still_the_film.collect()),
            ("only the film", only_the_film.collect()),
            ("call", call.collect()),
        ] {
            let (shown, _) = run(world(next.into_iter().chain([STOP])));
            let counted = commands(&shown);
            assert!(counted.iter().all(|it| it.is_empty()), "{what}: {shown:?}");
        }
    }

    /// They say it to the others, and those may be silent for long.
    #[test]
    fn what_someone_says_in_a_call_is_no_command() {
        let call = |on| [Next::Call(on)].into_iter();
        let before = call(true).chain(sentence("send the")).collect::<Vec<_>>();
        let meanwhile = voice(5).chain([so_far("send the")]).chain(call(true));
        let meanwhile = meanwhile.chain(voice(20)).chain(room(13)).collect();
        for next in [before, meanwhile] {
            let mut world = world(next.into_iter().chain([STOP]));
            world.final_words = "send the report to Sam";
            world.works = true;
            let (shown, _) = run(world);
            assert!(commands(&shown).iter().all(|it| it.is_empty()), "{shown:?}");
            assert!(asides(&shown).is_empty());
            assert!(shown.contains(&taken()), "nobody would know why: {shown:?}");
            assert_eq!(shown[shown.len() - 2], taken(), "it is not over");
        }
        let next = call(true).chain(sentence("see you")).chain(call(false));
        let next = next.chain(room(10)).chain(sentence("see you"));
        let (shown, _) = run(world(next.chain([STOP])));
        assert_eq!(commands(&shown), ["see you at five"], "after the call");
        assert!(shown.contains(&open()));
    }

    /// Nobody needs the words of a call, and a service would get them.
    #[test]
    fn in_a_call_only_a_stop_counts_and_only_if_there_is_something_to_stop() {
        for (words, works, counts) in [
            ("Stop.", true, true),
            ("Wait.", true, false),
            ("Louder.", true, false),
            ("Yes, 47.", true, false),
            ("Stop.", false, false),
        ] {
            let mut world = world(
                [Next::Call(true)]
                    .into_iter()
                    .chain(sentence(""))
                    .chain([STOP]),
            );
            (world.final_words, world.works) = (words, works);
            let (shown, did) = run(world);
            assert_eq!(asides(&shown).len(), usize::from(counts), "{words}");
            assert_eq!(count(&did, "hear"), usize::from(works), "{words}");
        }
    }

    /// The rest of it may still be for the others.
    #[test]
    fn what_began_in_a_call_is_not_for_the_film_after_it() {
        for heard_before in [0, 5] {
            let next = voice(heard_before)
                .chain([Next::Call(true)])
                .chain(voice(6));
            let next = next.chain([Next::Call(false), Next::Plays(true)]);
            let mut world = world(next.chain(voice(6)).chain(room(13)).chain([STOP]));
            (world.final_words, world.works) = ("louder", true);
            let (shown, _) = run(world);
            assert!(asides(&shown).is_empty(), "{shown:?}");
        }
    }

    /// Nobody has to be heard first to learn that it does not listen.
    #[test]
    fn the_bar_says_soon_that_another_app_uses_the_microphone() {
        let next = room(10).chain([Next::Call(true)]).chain(room(30));
        let next = next.chain([Next::Call(false)]).chain(room(10));
        let (shown, did) = run(world(next.chain([STOP])));
        assert_eq!(shown, [open(), taken(), open(), closed("")]);
        assert_eq!(did, ["microphone on", "microphone off"]);
    }

    #[test]
    fn a_few_words_count_while_the_computer_plays_something() {
        let plays = || [Next::Plays(true)].into_iter();
        let from_the_start = plays().chain(voice(5)).chain(room(13));
        // On some systems a quiet moment of a film looks as if nothing plays.
        let later = voice(3).chain(plays()).chain(voice(4)).chain(room(13));
        for next in [from_the_start.collect::<Vec<_>>(), later.collect()] {
            let mut world = world(next.into_iter().chain([STOP]));
            world.final_words = "stop";
            let (shown, did) = run(world);
            assert_eq!(asides(&shown).len(), 1, "{shown:?}");
            assert!(*asides(&shown)[0] == Aside::Stop);
            assert!(commands(&shown).is_empty());
            assert_eq!(count(&did, "finish"), 1);
        }
        let mut world = world(plays().chain(sentence("")).chain([STOP]));
        world.final_words = "yes 47";
        let (shown, _) = run(world);
        assert!(matches!(asides(&shown)[..], [Aside::Yes(_)]), "{shown:?}");
    }

    /// A film may say it as well, in a longer sentence.
    #[test]
    fn a_long_sentence_of_a_film_is_not_even_recognized() {
        let next = [Next::Plays(true)].into_iter().chain(voice(60));
        let mut film = world(next.chain(room(13)).chain([STOP]));
        film.final_words = "stop";
        let (shown, did) = run(film);
        assert!(asides(&shown).is_empty());
        assert_eq!(did, ["microphone on", "microphone off"]);
        // One that began before the film gets no more of it.
        let next = voice(3).chain([Next::Plays(true)]).chain(voice(200));
        let mut film = world(next.chain(room(13)).chain([STOP]));
        film.final_words = "stop";
        let (shown, did) = run(film);
        assert!(asides(&shown).is_empty());
        assert!(count(&did, "hear") < 50, "{}", count(&did, "hear"));
        assert_eq!(count(&did, "finish"), 0);
    }

    /// What a film says is nothing to keep.
    #[test]
    fn what_got_lost_while_the_computer_plays_is_not_mentioned() {
        let next = voice(5).chain([so_far("the president"), Next::Plays(true)]);
        let next = next
            .chain(voice(6))
            .chain([Next::Hears(Heard::Lost(Lost::Offline))]);
        let (shown, _) = run(world(next.chain(room(13)).chain([STOP])));
        assert!(
            !shown.iter().any(|it| matches!(it, Moment::Kept { .. })),
            "{shown:?}"
        );
        assert_eq!(shown[shown.len() - 2], plays(), "{shown:?}");
    }

    /// Only a hand brings it back, and nobody could be heard in that time.
    #[test]
    fn sound_and_calls_are_no_silence() {
        let begin = |next| [next].into_iter();
        for next in [Next::Plays(true), Next::Call(true)] {
            let (shown, _) = run(world(begin(next).chain(voice(700)).chain([STOP])));
            assert_eq!(quiets(&shown), 0);
        }
        // Headphones keep it from the microphone.
        for (next, end) in [
            (Next::Plays(true), Next::Plays(false)),
            (Next::Call(true), Next::Call(false)),
        ] {
            let next = begin(next).chain(room(1500)).chain([end]).chain(room(580));
            let (shown, _) = run(world(next.chain([STOP])));
            assert_eq!(quiets(&shown), 0);
        }
        let next = begin(Next::Plays(true))
            .chain(room(700))
            .chain([Next::Plays(false)]);
        let (shown, _) = run(world(next.chain(room(640)).chain([STOP])));
        assert_eq!(quiets(&shown), 1, "the minute begins after it");
    }

    /// Music goes on for hours, and each question costs time.
    #[test]
    fn a_song_starts_no_recognizer() {
        let next = room(3)
            .chain([Next::Plays(true)])
            .chain(voice(300))
            .chain([STOP]);
        let (shown, did) = run(world(next));
        assert_eq!(did, ["microphone on", "microphone off"]);
        assert_eq!(shown, [open(), plays(), closed("")]);
    }

    #[test]
    fn after_a_minute_without_a_word_it_asks_whether_to_go_on() {
        let quiet = |shown: &[Moment]| shown.iter().filter(|it| **it == Moment::Quiet).count();
        assert_eq!(quiet(&run(world(room(590).chain([STOP]))).0), 0);
        assert_eq!(quiet(&run(world(room(610).chain([STOP]))).0), 1);
        assert_eq!(quiet(&run(world(room(1210).chain([STOP]))).0), 2);
        let next = room(500).chain(sentence("see you")).chain(room(500));
        assert_eq!(quiet(&run(world(next.chain([STOP]))).0), 0);
    }

    /// Short words often come only at the end of the sentence.
    #[test]
    fn the_minute_begins_after_the_last_word_and_never_ends_while_someone_speaks() {
        let quiet = |shown: &[Moment]| shown.iter().filter(|it| **it == Moment::Quiet).count();
        let mut short = world(room(550).chain(voice(3)).chain(room(113)).chain([STOP]));
        short.final_words = "stop";
        assert_eq!(quiet(&run(short).0), 0);
        let mut noise = world(room(550).chain(voice(3)).chain(room(113)).chain([STOP]));
        noise.final_words = "";
        assert_eq!(quiet(&run(noise).0), 1, "a door is no word");
        let speaks = room(590).chain(voice(20)).chain([STOP]);
        assert_eq!(quiet(&run(world(speaks)).0), 0);
    }

    /// "Please say that again" has to be true.
    #[test]
    fn after_a_sentence_that_got_lost_on_the_way_it_goes_on_listening() {
        // A connection that breaks in the middle and a helper that ends are both a crash, and the next sentence begins anew.
        for why in [Lost::Offline, Lost::NoAnswer, Lost::Crashed] {
            let lost = voice(5)
                .chain([so_far("see you"), Next::Hears(Heard::Lost(why))])
                .chain(room(13));
            let (shown, did) = run(world(lost.chain(sentence("see you")).chain([STOP])));
            let kept = |it: &&Moment| matches!(it, Moment::Kept { words, .. } if words.starts_with("see you"));
            assert_eq!(shown.iter().filter(kept).count(), 1, "{shown:?}");
            assert_eq!(commands(&shown), ["see you at five"]);
            assert_eq!(count(&did, "microphone on"), 1);
        }
    }

    /// A door that slams while the service cannot be reached must not pause a task.
    #[test]
    fn a_noise_that_got_lost_is_only_mentioned() {
        let lost = || {
            let sound = voice(5).chain([Next::Hears(Heard::Lost(Lost::Offline))]);
            sound.chain(room(13))
        };
        let (shown, _) = run(world(lost().chain([STOP])));
        assert_eq!(shown, [open(), unheard(), closed("")]);
        let (shown, _) = run(world(lost().chain(sentence("see you")).chain([STOP])));
        assert_eq!(shown[shown.len() - 2], open(), "it is over: {shown:?}");
        // It does not go away by itself.
        let (shown, _) = run(world(lost().chain(lost()).chain(lost())));
        let why = "I can’t reach Sarvam. Please check your internet connection.";
        assert_eq!(shown, [open(), unheard(), closed(why)]);
    }

    /// Something loud, and what comes of it.
    fn noise() -> impl Iterator<Item = Next> {
        voice(5).chain(room(13))
    }

    /// How it ends for somebody who thinks that they can stop it with a word.
    fn at_work(next: impl IntoIterator<Item = Next>, works: bool) -> Vec<Moment> {
        let mut world = world(next.into_iter().chain([STOP]));
        world.works = works;
        run(world).0
    }

    /// The bar shows one line, and "Allow it" alone does not say what.
    #[test]
    fn what_is_missing_first_is_told_with_its_title() {
        for (title, whole) in [
            ("May I hear you?", "May I hear you? Allow it."),
            ("I can’t hear you", "I can’t hear you. Allow it."),
        ] {
            let mut world = world([]);
            world.problem = Some(super::super::problem(title, "Allow it.", None));
            assert_eq!(run(world).0, [closed(whole)]);
        }
    }

    /// Or nobody could say "stop" any more, because the microphone was off for good.
    #[test]
    fn while_a_task_runs_only_what_nothing_can_change_ends_it() {
        let lost = |why, times: usize| {
            let noises = (0..times).flat_map(|_| noise());
            [Next::Loses(Some(why))].into_iter().chain(noises)
        };
        for why in [Lost::Offline, Lost::NoAnswer, Lost::Crashed] {
            let shown = at_work(lost(why, 5), true);
            assert_eq!(shown, [open(), unheard(), closed("")]);
        }
        for why in [Lost::CannotLoad, Lost::KeyRefused, Lost::NoCredit] {
            let ends = |works| match at_work(lost(why, 1), works).pop() {
                Some(Moment::Closed { why, .. }) => why,
                shown => panic!("{shown:?}"),
            };
            assert_eq!(ends(true), format!("{} {NOBODY_HEARS}", ends(false)));
        }
    }

    /// The bar says that it hears "stop" beside the sound, and that has to be true.
    #[test]
    fn beside_sound_a_service_that_hears_nothing_is_told() {
        for begins in [|| Next::Plays(true), || Next::Call(true)] {
            let lost = |why, times: usize| {
                let noises = (0..times).flat_map(|_| noise());
                [begins(), Next::Loses(Some(why))].into_iter().chain(noises)
            };
            for why in [Lost::CannotLoad, Lost::KeyRefused, Lost::NoCredit] {
                let shown = at_work(lost(why, 1), true);
                assert!(
                    matches!(shown.last(), Some(Moment::Closed { why, pauses: false }) if why.ends_with(NOBODY_HEARS)),
                    "{shown:?}"
                );
            }
            let is_told = |next: Vec<Next>| {
                let shown = at_work(next, true);
                assert_eq!(shown.last(), Some(&closed("")), "it goes on listening");
                match &shown[shown.len() - 2] {
                    Moment::Open(open) => open.lost,
                    shown => panic!("{shown:?}"),
                }
            };
            let offline = |times| lost(Lost::Offline, times);
            assert!(!is_told(offline(2).collect()), "that was the film");
            assert!(is_told(offline(3).collect()));
            assert!(is_told(offline(9).collect()));
            let again = || [Next::Loses(None)].into_iter().chain(noise());
            assert!(!is_told(offline(3).chain(again()).collect()));
            let in_between = offline(2).chain(again()).chain(offline(2));
            assert!(!is_told(in_between.collect()));
        }
        let mut world = world([Next::Plays(true)].into_iter().chain(noise()).chain([STOP]));
        world.no_recognizer = true;
        world.works = true;
        let shown = run(world).0;
        assert!(
            matches!(shown.last(), Some(Moment::Closed { why, .. }) if why.ends_with(NOBODY_HEARS)),
            "{shown:?}"
        );
        // It began before the film did.
        let next = voice(5).chain([Next::Plays(true)]).chain(voice(3));
        let next = next.chain([Next::Hears(Heard::Lost(Lost::NoCredit))]);
        let shown = at_work(next.chain(room(13)), false);
        assert!(
            matches!(shown.last(), Some(Moment::Closed { why, .. }) if why.contains("credit")),
            "{shown:?}"
        );
    }

    /// Trying it again would lose the next sentence as well.
    #[test]
    fn what_no_second_try_can_change_ends_it_at_once() {
        for why in [Lost::CannotLoad, Lost::KeyRefused, Lost::NoCredit] {
            let sound = voice(5).chain([Next::Hears(Heard::Lost(why))]);
            let (shown, _) = run(world(sound));
            assert!(
                matches!(shown.last(), Some(Moment::Closed { why, pauses: false }) if !why.is_empty()),
                "{shown:?}"
            );
        }
        let crash = || {
            let sound = voice(5).chain([Next::Hears(Heard::Lost(Lost::Crashed))]);
            sound.chain(room(13))
        };
        let (shown, _) = run(world(crash().chain(crash()).chain(crash())));
        assert!(matches!(shown.last(), Some(Moment::Closed { why, .. }) if !why.is_empty()));
    }

    fn unheard() -> Moment {
        Moment::Open(Open {
            lost: true,
            ..Open::default()
        })
    }

    #[test]
    fn a_muted_microphone_is_told() {
        let (shown, _) = run(world([Next::Silence, Next::Room, STOP]));
        let muted = Moment::Open(Open {
            muted: true,
            ..Open::default()
        });
        assert!(shown.contains(&muted), "{shown:?}");
        assert_eq!(shown[shown.len() - 2], open());
    }

    #[test]
    fn whoever_closes_the_bar_in_the_middle_of_a_sentence_wants_nothing() {
        let next = voice(5).chain([so_far("delete all")]).chain([STOP]);
        let (shown, did) = run(world(next));
        assert_eq!(commands(&shown), [""; 0]);
        assert_eq!(shown.last(), Some(&closed("")));
        assert_eq!(count(&did, "finish"), 0);
        assert_eq!(did.last().unwrap(), "microphone off");
    }

    /// Whoever speaks into the room then may be anybody.
    #[test]
    fn behind_the_lock_screen_nobody_is_heard() {
        let next = voice(5).chain([so_far("close notes"), Next::Locked]);
        let (shown, did) = run(world(next.chain(room(20)).chain([STOP])));
        // Without words, so that a task that has paused for them goes on.
        assert_eq!(commands(&shown), [""]);
        assert_eq!(shown.last(), Some(&pauses(LOCKED)));
        assert_eq!(did.last().unwrap(), "microphone off");

        let world = world([Next::Room, STOP]);
        *world.locked.borrow_mut() = true;
        let (shown, did) = run(world);
        assert_eq!(shown, [pauses(LOCKED)]);
        assert_eq!(did, [""; 0]);
    }

    /// A headset that ran empty comes back. What the person ended themselves does not, and neither does what needs their hand.
    #[test]
    fn whoever_listens_again_knows_what_ended_it() {
        let without = |trouble| {
            let mut world = world([]);
            world.no_microphone = Some(trouble);
            world
        };
        let mut again = without(Trouble::Gone);
        again.had_microphone = true;
        // The bar has to know it as well, or it leaves and ends the waiting.
        for (world, ended, pauses) in [
            (world([Next::Room, STOP]), Ended::ForGood, false),
            (world([Next::Room, Next::Locked]), Ended::ForNow, true),
            (world([Next::Room, Next::Unplugged]), Ended::Unplugged, true),
            (
                world(voice(5).chain([so_far("see")]).chain([Next::Unplugged])),
                Ended::Unplugged,
                true,
            ),
            (again, Ended::Unplugged, true),
            // Nobody knows for which one to wait.
            (without(Trouble::Gone), Ended::ForGood, false),
            (without(Trouble::Busy), Ended::ForGood, false),
            (without(Trouble::NotAllowed), Ended::ForGood, false),
        ] {
            assert_eq!(world.ends_hands_free(), (ended, pauses));
        }
    }

    /// The system takes speech for nobody being there, and would lock the computer in the middle of the work.
    #[test]
    fn the_display_stays_on_exactly_as_long_as_it_listens() {
        let listens = world(room(20).chain([STOP]));
        let locked = world(room(20).chain([Next::Locked, STOP]));
        for (world, left) in [(listens, 0), (locked, 1)] {
            let (display, all) = (world.display.clone(), world.next.borrow().len());
            run(world);
            let told = [("stays awake", all), ("may sleep", left)];
            assert_eq!(*display.borrow(), told);
        }
        let mut without_microphone = world([]);
        without_microphone.no_microphone = Some(Trouble::Gone);
        let display = without_microphone.display.clone();
        run(without_microphone);
        assert_eq!(*display.borrow(), []);
    }

    /// After so many tenths of a second the display was held, and then let go, and so on.
    fn display(world: World) -> Vec<(&'static str, usize)> {
        let (display, all) = (world.display.clone(), world.next.borrow().len());
        run(world);
        let told = display.borrow().clone();
        told.into_iter()
            .map(|(what, left)| (what, all - left))
            .collect()
    }

    /// Music goes on for hours after the person has left, and then anybody could use their computer.
    #[test]
    fn without_a_word_for_long_the_computer_may_lock_itself() {
        let minutes = |many: usize| many * 600;
        let music = || [Next::Plays(true)].into_iter();
        let sounds: [Vec<Next>; 4] = [
            room(minutes(6)).collect(),
            music().chain(room(minutes(6))).collect(),
            music().chain(voice(minutes(6))).collect(),
            // Short sounds of a film are recognized, but none of them counts.
            (0..minutes(6) / 20)
                .flat_map(|_| voice(5).chain(room(15)))
                .collect(),
        ];
        for (place, sounds) in sounds.into_iter().enumerate() {
            let is_film = place == 3;
            let begin = is_film.then_some(Next::Plays(true));
            let mut world = world(begin.into_iter().chain(sounds).chain([STOP]));
            world.final_words = "the president";
            let told = display(world);
            let [("stays awake", 0), ("may sleep", after)] = told[..] else {
                panic!("{place}: {told:?}")
            };
            assert!(
                (minutes(5) - 5..minutes(5) + 30).contains(&after),
                "{place}: {after}"
            );
        }
    }

    #[test]
    fn with_each_word_that_counts_the_display_stays_on_again() {
        let minutes = |many: usize| many * 600;
        // They say something every four minutes.
        let next = || (0..3).flat_map(|_| room(4 * 600).chain(sentence("see you")));
        let told = display(world(next().chain([STOP])));
        assert_eq!(told.len(), 2, "{told:?}");
        assert!(told[1].1 > minutes(12), "{told:?}");
        // And here only after six, beside the music too.
        for plays in [false, true] {
            let next = [Next::Plays(plays)].into_iter().chain(room(minutes(6)));
            let next = next.chain(voice(5)).chain(room(minutes(1)));
            let mut world = world(next.chain([STOP]));
            world.final_words = "stop";
            let told = display(world);
            let [
                _,
                ("may sleep", _),
                ("stays awake", again),
                ("may sleep", end),
            ] = told[..]
            else {
                panic!("{plays}: {told:?}")
            };
            assert!(again > minutes(6) && end > minutes(7), "{plays}: {told:?}");
        }
    }

    /// Bluetooth takes a moment to turn on and off, and the first words of the person would be lost.
    #[test]
    fn holding_the_keys_finds_the_microphone_free() {
        let mut world = world([]);
        let (keys, changes) = channel();
        keys.send(Change::Cancel(Cancel::OtherKey)).unwrap();
        let mut shown = Vec::new();
        let wait = Duration::from_secs(60);
        listen_on(&mut world, &changes, wait, &mut |moment| shown.push(moment));
        assert_eq!(shown, [closed("")]);
        assert!(world.next.borrow().is_empty());
    }

    /// The bar is there for typing, too. A big message each time would be in the way.
    #[test]
    fn what_is_missing_is_one_line_and_not_a_problem() {
        let problem = Moment::Problem {
            title: "I can’t understand speech yet".into(),
            text: "The model is missing.".into(),
            fix: None,
        };
        let mut without_model = world([]);
        without_model.problem = Some(problem);
        let mut without_microphone = world([]);
        without_microphone.no_microphone = Some(Trouble::Gone);
        for (world, why) in [
            (
                without_model,
                "I can’t understand speech yet. The model is missing.",
            ),
            (without_microphone, "No microphone is connected."),
        ] {
            assert_eq!(run(world).0, [closed(why)]);
        }
    }

    #[test]
    fn what_was_said_before_something_broke_waits_for_the_person() {
        let broken = [Next::Unplugged, Next::Hears(Heard::Lost(Lost::KeyRefused))];
        for last in broken {
            let next = voice(5).chain([so_far("see you")]).chain([last]);
            let (shown, did) = run(world(next));
            let [.., Moment::Kept { words, why }, Moment::Closed { .. }] = &shown[..] else {
                panic!("{shown:?}");
            };
            assert!(words.starts_with("see you") && !why.is_empty());
            assert_eq!(did.last().unwrap(), "microphone off");
        }
        let (shown, _) = run(world([Next::Room, Next::Unplugged]));
        assert_eq!(shown.last(), Some(&pauses("No microphone is connected.")));
    }

    /// The words went nowhere, and a task waits for them. Without the reason nobody would know that they are not heard.
    #[test]
    fn whoever_is_cut_off_learns_that_nobody_listens_any_more() {
        let unplugged = voice(5).chain([so_far("no, the")]).chain([Next::Unplugged]);
        let too_long = voice(5).chain([so_far("and then")]).chain(voice(2000));
        for (next, why) in [
            (
                unplugged.collect::<Vec<_>>(),
                pauses("No microphone is connected."),
            ),
            (
                too_long.collect(),
                closed("Two minutes are the most for one time."),
            ),
        ] {
            let (shown, _) = run(world(next));
            assert!(matches!(&shown[shown.len() - 2], Moment::Kept { .. }));
            assert_eq!(shown.last(), Some(&why));
        }
    }

    #[test]
    fn someone_who_never_stops_is_not_heard_for_ever() {
        let mut world = world(voice(200).chain([so_far("and then")]).chain(voice(2000)));
        world.piece = 1600;
        let next = world.next.clone();
        let (shown, _) = run(world);
        assert!(
            matches!(&shown[shown.len() - 2], Moment::Kept { .. }),
            "{shown:?}"
        );
        assert!(next.borrow().len() > 900);
    }

    /// Nobody said a word, so there is nothing to wait for and no reason to turn it off.
    #[test]
    fn a_loud_room_does_not_end_it() {
        let mut loud = world(voice(1400).chain(room(13)).chain([STOP]));
        loud.final_words = "";
        let (shown, _) = run(loud);
        assert!(
            !shown.iter().any(|it| matches!(it, Moment::Kept { .. })),
            "{shown:?}"
        );
        assert_eq!(shown.last(), Some(&closed("")));
        assert!(quiets(&shown) > 0, "unless nobody is there any more");
    }
}
