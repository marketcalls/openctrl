//! Listens without a key being held, sentence by sentence, for as long as the person wants. Only for the bar.

use super::{
    Body, Change, Heard, LOOK_AGAIN, Listening, Lost, MOST, Moment, Recognizer, STEP, kept, lost,
    no_sound, rescued,
};
use openctrl_core::Wish;
use openctrl_core::sentence::{Part, Sentences};
use openctrl_core::spoken::is_unfinished;
use openctrl_desktop::microphone::Event;
use openctrl_speech::SAMPLES_A_SECOND;
use openctrl_ui::Open;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::Duration;

/// So long nobody speaks at the end of a sentence. Shorter cuts people off, and longer feels slow.
const PAUSE: Duration = Duration::from_millis(900);
/// After "and" or "to".
const BREATH: Duration = Duration::from_secs(2);
/// Samples without a word, until it asks whether anybody is still there.
const QUIET: usize = 60 * SAMPLES_A_SECOND;

/// From opening the bar until it is closed. `changes` tells when nobody wants to be heard any more. Whoever presses the keys may
/// be about to hold them, and that needs the microphone for itself, so nothing is turned on before `wait` is over.
pub fn listen_on<B: Body>(
    body: &mut B,
    changes: &Receiver<Change>,
    wait: Duration,
    show: &mut dyn FnMut(Moment),
) {
    let why = match changes.recv_timeout(wait) {
        Err(RecvTimeoutError::Timeout) => attend(body, changes, show).unwrap_or_default(),
        _ => String::new(),
    };
    show(Moment::Closed { why });
}

/// Why it ended, if the person has to know that.
fn attend<B: Body>(
    body: &mut B,
    changes: &Receiver<Change>,
    show: &mut dyn FnMut(Moment),
) -> Option<String> {
    if let Some(problem) = body.problem() {
        return reason(problem);
    }
    let mut microphone = match body.microphone() {
        Ok(microphone) => microphone,
        Err(trouble) => return reason(no_sound(&trouble)),
    };
    let mut sentences = Sentences::default();
    let mut now = Now::Nothing;
    let mut open = Open::default();
    let mut shown = None;
    let mut quiet = 0;
    let mut since_look = 0;
    loop {
        if is_over(changes) {
            return None;
        }
        let samples = match microphone.next(STEP) {
            Some(Event::Sound { samples, level }) => {
                open.muted &= !microphone.hears();
                open.level = if sentences.speaks() { level } else { 0.0 };
                samples
            }
            Some(Event::OnlySilence) => {
                open.muted = true;
                Vec::new()
            }
            Some(Event::Ended(trouble)) => {
                let why = reason(no_sound(&trouble));
                let words = match now {
                    Now::Sentence(sentence) => sentence.now.words,
                    _ => return why,
                };
                if words.is_empty() {
                    return why;
                }
                show(kept(
                    words,
                    "The microphone was disconnected while you spoke.",
                ));
                return None;
            }
            None => {
                quiet += STEP.as_millis() as usize * SAMPLES_A_SECOND / 1000;
                Vec::new()
            }
        };
        quiet += samples.len();
        since_look += samples.len();
        for part in sentences.hear(&samples, now.pause()) {
            let looks = match part {
                Part::Begins(_) => true,
                // The pause is longer than that, so there is always a look after the last word.
                Part::GoesOn(_) => since_look >= LOOK_AGAIN,
                Part::Ends => false,
            };
            if looks {
                since_look = 0;
                if body.plays() {
                    now.drop_words(show);
                    now = Now::Ignored;
                }
            }
            match (part, &mut now) {
                (Part::Begins(sound), Now::Nothing) => match Sentence::begin(body) {
                    Ok(sentence) => {
                        sentence.recognizer.hear(&sound);
                        now = Now::Sentence(sentence);
                    }
                    Err(why) => return reason(lost(why)),
                },
                (Part::GoesOn(sound), Now::Sentence(sentence)) => {
                    sentence.recognizer.hear(&sound);
                    sentence.length += sound.len();
                }
                (Part::Ends, Now::Sentence(sentence)) => {
                    let end = sentence.end(changes, show)?;
                    now = Now::Nothing;
                    shown = None;
                    if end == End::Broken {
                        return None;
                    }
                }
                (Part::Ends, _) => now = Now::Nothing,
                _ => {}
            }
        }
        let is_too_long = matches!(&now, Now::Sentence(sentence) if sentence.length > MOST);
        if let Now::Sentence(sentence) = &mut now {
            sentence.now.level = open.level;
            match sentence.catch_up() {
                Caught::Nothing => {}
                Caught::Words => quiet = 0,
                Caught::Lost(why) => {
                    let words = std::mem::take(&mut sentence.now.words);
                    if words.is_empty() {
                        return reason(lost(why));
                    }
                    show(rescued(words, why));
                    return None;
                }
            }
            if is_too_long {
                let words = std::mem::take(&mut sentence.now.words);
                show(kept(words, "Two minutes are the most for one time."));
                return None;
            }
            sentence.show(show);
        }
        open.plays = matches!(now, Now::Ignored);
        let has_words = matches!(&now, Now::Sentence(sentence) if sentence.shown.is_some());
        if !has_words && (microphone.hears() || open.muted) && shown != Some(open) {
            show(Moment::Open(open));
            shown = Some(open);
        }
        if quiet >= QUIET {
            quiet = 0;
            show(Moment::Quiet);
        }
    }
}

enum Now {
    /// Nobody speaks.
    Nothing,
    Sentence(Sentence),
    /// Someone speaks, or the computer itself does.
    Ignored,
}

impl Now {
    fn pause(&self) -> Duration {
        match self {
            Now::Sentence(sentence) if is_unfinished(&sentence.now.words) => BREATH,
            _ => PAUSE,
        }
    }

    /// Whoever saw words waits for the end of them.
    fn drop_words(&self, show: &mut dyn FnMut(Moment)) {
        if matches!(self, Now::Sentence(sentence) if sentence.shown.is_some()) {
            show(Moment::Over(Wish::default()));
        }
    }
}

struct Sentence {
    recognizer: Box<dyn Recognizer>,
    heard: Receiver<Heard>,
    now: Listening,
    english: Option<String>,
    /// Nothing before the first word. A running task stops for words, but not for a door.
    shown: Option<Listening>,
    length: usize,
}

enum Caught {
    Nothing,
    Words,
    Lost(Lost),
}

#[derive(PartialEq)]
enum End {
    Good,
    /// The next sentence would end in the same way.
    Broken,
}

impl Sentence {
    fn begin(body: &mut impl Body) -> Result<Sentence, Lost> {
        let (tell, heard) = channel();
        let recognizer = body.recognize(Box::new(move |words| {
            let _ = tell.send(words); // nobody waits for them any more
        }));
        Ok(Sentence {
            recognizer: recognizer.ok_or(Lost::CannotLoad)?,
            heard,
            now: Listening::default(),
            english: None,
            shown: None,
            length: 0,
        })
    }

    /// Takes the words that were recognized meanwhile.
    fn catch_up(&mut self) -> Caught {
        let mut caught = Caught::Nothing;
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::Ready => {}
                Heard::English(text) => self.english = Some(text),
                Heard::SoFar(words) | Heard::Final(words) => {
                    self.now.words = words;
                    caught = Caught::Words;
                }
                Heard::Lost(why) => return Caught::Lost(why),
            }
        }
        caught
    }

    fn show(&mut self, show: &mut dyn FnMut(Moment)) {
        if !self.now.words.trim().is_empty() && self.shown.as_ref() != Some(&self.now) {
            show(Moment::Listening(self.now.clone()));
            self.shown = Some(self.now.clone());
        }
    }

    /// Nothing if the person closed the bar meanwhile. The recognizer has its own limits, so an answer always comes.
    fn end(&mut self, changes: &Receiver<Change>, show: &mut dyn FnMut(Moment)) -> Option<End> {
        self.recognizer.finish();
        loop {
            if is_over(changes) {
                return None;
            }
            match self.heard.recv_timeout(STEP) {
                Ok(Heard::Final(words)) => {
                    let wish = Wish::spoken(&words, self.english.as_deref());
                    self.now.words.clone_from(&wish.words);
                    self.show(show);
                    if self.shown.is_some() {
                        show(Moment::Over(wish));
                    }
                    return Some(End::Good);
                }
                Ok(Heard::SoFar(words)) => self.now.words = words,
                Ok(Heard::English(text)) => self.english = Some(text),
                Ok(Heard::Ready) | Err(RecvTimeoutError::Timeout) => {}
                Ok(Heard::Lost(why)) => {
                    show(rescued(self.now.words.clone(), why));
                    return Some(End::Broken);
                }
                Err(RecvTimeoutError::Disconnected) => {
                    show(rescued(self.now.words.clone(), Lost::Crashed));
                    return Some(End::Broken);
                }
            }
        }
    }
}

fn is_over(changes: &Receiver<Change>) -> bool {
    matches!(
        changes.try_recv(),
        Ok(Change::Cancel(_) | Change::End(_)) | Err(TryRecvError::Disconnected)
    )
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
    use openctrl_core::hold::Cancel;
    use openctrl_desktop::microphone::Trouble;
    use openctrl_speech::{Heard, Lost};
    use openctrl_ui::Open;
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
                Moment::Listening(now) => now.level = 0.0,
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

    fn closed(why: &str) -> Moment {
        Moment::Closed { why: why.into() }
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
            (without_model, "The model is missing."),
            (without_microphone, "No microphone is connected."),
        ] {
            assert_eq!(run(world).0, [closed(why)]);
        }
    }

    #[test]
    fn what_was_said_before_something_broke_waits_for_the_person() {
        let broken = [Next::Unplugged, Next::Hears(Heard::Lost(Lost::Crashed))];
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
        assert_eq!(shown.last(), Some(&closed("No microphone is connected.")));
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
}
