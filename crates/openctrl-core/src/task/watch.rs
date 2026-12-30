//! Waits for something that takes long: a download, an export, somebody who writes. The AI is not asked meanwhile, so it costs
//! nothing, and the person can work in other windows, because openctrl only reads.

use super::Outcome;
use super::memory::Last;
use super::run::Run;
use crate::ai::Until;
use crate::scene::State;
use crate::screen::{Trouble, WindowId};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

/// From one look at the window to the next. A window that takes long to read is read less often.
const EVERY: Duration = Duration::from_secs(1);
const PART_OF_THE_TIME: u32 = 4;
/// So often in a row it has to look the same before it counts as finished. An AI that writes stops for a moment now and then.
const RESTS: u32 = 8;
/// A page that loads anew is empty in between, and a new number is not there for a moment.
const GONE: u32 = 2;
/// So often in a row a window may say nothing. Then it will not say anything later either.
const SILENT: u32 = 60;
/// So often in a row an answer has to look the same. Many people send two messages, one after the other.
const ANSWERED: u32 = 4;

/// What the looks at the window say so far.
struct Progress {
    until: Until,
    /// The words that are to go were there at some time.
    was_there: bool,
    in_a_row: u32,
    last: Option<u64>,
    silent: u32,
    /// What the window said at first, if something new is waited for.
    known: Option<HashSet<String>>,
}

#[derive(Debug, PartialEq)]
enum Now {
    Over,
    NotYet,
    /// The words that should go are not there from the beginning.
    Never,
    Unreadable,
}

fn plain(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").to_lowercase()
}

fn hash(texts: &[String]) -> u64 {
    let mut hash = DefaultHasher::new();
    texts.hash(&mut hash);
    hash.finish()
}

/// Without what a chat shows by itself: who is there, who types, and how far a message has got. Nothing if nothing is left.
fn without_signs(text: &str) -> Option<String> {
    const ALONE: [&str; 8] = [
        "online",
        "offline",
        "away",
        "connecting",
        "updating",
        "sending",
        "active now",
        "last seen recently",
    ];
    const STATES: [&str; 4] = ["sent", "delivered", "read", "seen"];
    const SHORT: usize = 5;
    let is_word = |c: char| c.is_alphanumeric();
    let mut words: Vec<_> = (text.split_whitespace())
        .map(|word| word.trim_matches(|c| !is_word(c)))
        .filter(|word| !word.is_empty())
        .collect();
    let all = words.join(" ");
    let types = |word: &&str| matches!(*word, "typing" | "recording");
    let is_sign = ALONE.contains(&all.as_str())
        || all.starts_with("last seen ")
        || all.starts_with("active ") && all.ends_with(" ago")
        || words.len() <= SHORT && words.iter().any(types);
    if is_sign {
        return None;
    }
    while words.last().is_some_and(|word| STATES.contains(word)) {
        words.pop();
    }
    let says_something = words.iter().any(|word| word.contains(char::is_alphabetic));
    // A smile is an answer as well.
    let has_picture = || words.is_empty() && all.is_empty() && !text.is_ascii();
    match says_something || has_picture() {
        true => Some(if words.is_empty() {
            text.to_owned()
        } else {
            words.join(" ")
        }),
        false => None,
    }
}

impl Progress {
    fn new(until: &Until) -> Progress {
        let words = |it: &Option<String>| it.as_deref().map(plain);
        Progress {
            until: Until {
                appears: words(&until.appears),
                gone: words(&until.gone),
                news: until.news,
            },
            was_there: false,
            in_a_row: 0,
            last: None,
            silent: 0,
            known: None,
        }
    }

    fn see(&mut self, texts: &[String]) -> Now {
        if texts.iter().all(|it| it.trim().is_empty()) {
            return self.see_nothing();
        }
        self.silent = 0;
        let has = |words: &str| texts.iter().any(|text| plain(text).contains(words));
        let Until { appears, gone, .. } = &self.until;
        if appears.as_deref().is_some_and(has) {
            return Now::Over;
        }
        if self.until.news {
            return self.see_news(texts);
        }
        let (is_so, enough) = match gone {
            Some(words) => {
                let is_there = has(words);
                self.was_there |= is_there;
                (!is_there, GONE)
            }
            None if appears.is_some() => return Now::NotYet,
            None => {
                let now = Some(hash(texts));
                (std::mem::replace(&mut self.last, now) == now, RESTS)
            }
        };
        self.in_a_row = if is_so { self.in_a_row + 1 } else { 0 };
        if self.in_a_row < enough {
            return Now::NotYet;
        }
        match gone {
            Some(_) if !self.was_there && appears.is_some() => Now::NotYet,
            Some(_) if !self.was_there => Now::Never,
            _ => Now::Over,
        }
    }

    /// Not as long as it still changes, because then somebody goes on writing.
    fn see_news(&mut self, texts: &[String]) -> Now {
        let texts = texts.iter().map(|text| plain(text));
        let texts: Vec<String> = texts.filter_map(|text| without_signs(&text)).collect();
        let now = Some(hash(&texts));
        let is_the_same = std::mem::replace(&mut self.last, now) == now;
        let known = (self.known).get_or_insert_with(|| texts.iter().cloned().collect());
        let has_news = texts.iter().any(|text| !known.contains(text));
        self.in_a_row = match has_news && is_the_same {
            true => self.in_a_row + 1,
            false => 0,
        };
        match self.in_a_row >= ANSWERED {
            true => Now::Over,
            false => Now::NotYet,
        }
    }

    /// The window is empty, busy, or put away.
    fn see_nothing(&mut self) -> Now {
        self.silent += 1;
        match self.silent >= SILENT {
            true => Now::Unreadable,
            false => Now::NotYet,
        }
    }
}

impl Run<'_, '_> {
    /// Looks at the window that the last step was in, also while the person works in another one.
    pub(super) fn watch(&mut self, until: &Until, time: Duration) -> Result<(), Outcome> {
        let newest = &self.memory.newest;
        let shown = newest.look.window.as_ref().map(|it| it.id);
        let Some(window) = shown.filter(|_| newest.hidden.is_none()) else {
            self.note(NO_WINDOW.into());
            return Ok(());
        };
        self.memory.record.spoil();
        self.memory.learned = true;
        let words = |it: &Option<String>| {
            let it = it.as_deref()?;
            Some(self.memory.masker.for_the_person(it))
        };
        let doing = match (words(&until.appears), words(&until.gone)) {
            (Some(words), _) => format!("Waiting for \u{201c}{words}\u{201d}"),
            (None, Some(words)) => format!("Waiting until \u{201c}{words}\u{201d} is gone"),
            (None, None) if until.news => "Waiting for an answer".into(),
            (None, None) => "Waiting until it is finished".into(),
        };
        self.begin(doing);
        // Until the next step that touches something, so that whoever works on hears the answer without pausing it.
        self.worker.signal.only_watches(true);
        let (worked, told) = self.look_until(until, window, time)?;
        let state = match worked {
            true => {
                self.memory.last = Last::Changed;
                self.memory.is_another_screen();
                State::Done(self.began.elapsed())
            }
            false => State::Failed,
        };
        self.end_step(state);
        self.note(told.replace("[window]", &format!("[window {}]", window.0)));
        Ok(())
    }

    /// Whether it is over, and what the AI hears.
    fn look_until(
        &mut self,
        until: &Until,
        window: WindowId,
        time: Duration,
    ) -> Result<(bool, &'static str), Outcome> {
        let fill = |words: &Option<String>| match words {
            Some(words) => self.memory.masker.fill_in(words).map(Some),
            None => Some(None),
        };
        let (Some(appears), Some(gone)) = (fill(&until.appears), fill(&until.gone)) else {
            return Ok((false, UNKNOWN_WORDS));
        };
        let mut progress = Progress::new(&Until {
            appears,
            gone,
            news: until.news,
        });
        let mut left = time;
        loop {
            self.hold()?;
            if self.hear_added() {
                return Ok((false, ADDED));
            }
            let began = Instant::now();
            let now = match self.worker.desktop.texts_in(window) {
                Ok(texts) => progress.see(&texts),
                Err(Trouble::Gone) => return Ok((false, CLOSED)),
                // What the person waits for goes on behind the lock.
                Err(Trouble::Locked) => Now::NotYet,
                Err(_) => progress.see_nothing(),
            };
            match now {
                Now::Over => return Ok((true, OVER)),
                Now::Never => return Ok((false, NEVER_THERE)),
                Now::Unreadable => return Ok((false, UNREADABLE)),
                Now::NotYet if left.is_zero() => return Ok((false, NOT_YET)),
                Now::NotYet => {}
            }
            let took = began.elapsed();
            let pause = EVERY.max(took * PART_OF_THE_TIME).min(left);
            self.worker.person.waits(pause, self.worker.signal);
            left = left.saturating_sub(pause + took);
        }
    }
}

const NO_WINDOW: &str = "Not watched: openctrl can read no window in front.";
const OVER: &str = "The wait is over: it has happened in the window that you watched, [window]. The person may work in another \
    one by now. If there is something left to do in the one that you watched, go back to it first. If they only wanted to know, \
    tell them.";
const NEVER_THERE: &str = "Not watched: the words of gone are not in the window, [window]. It may be over already. Look at what it says now.";
const CLOSED: &str = "The window that you watched is closed. That can mean that it is over. Look at what is there now.";
const UNREADABLE: &str =
    "Not watched any more: [window] has said nothing for a while. It may be put away or empty.";
const NOT_YET: &str = "The time is over, and it has not happened in [window]. Look at how far it is, and watch again if it goes on.";
const ADDED: &str = "You watched [window], and it was not over yet when the person added something. Read that first. If they still \
    want this, go back to that window and watch again.";
const UNKNOWN_WORDS: &str =
    "Not watched: openctrl does not know the private value that you wait for.";

#[cfg(test)]
mod tests {
    use super::super::fake::*;
    use super::super::real::real;
    use super::super::stage::{Stage, stage};
    use super::*;
    use crate::ai::Step;
    use crate::screen::Role;

    fn watch(appears: Option<&str>, gone: Option<&str>) -> Cue {
        let words = |it: Option<&str>| it.map(str::to_owned);
        let until = Until {
            appears: words(appears),
            gone: words(gone),
            news: false,
        };
        step(Step::Watch(until, Duration::from_secs(1800)))
    }

    fn gone(words: &str) -> Cue {
        watch(None, Some(words))
    }

    fn there(words: &str) -> Cue {
        watch(Some(words), None)
    }

    fn downloads<const N: usize>(replies: [Says; N]) -> Stage {
        let things = vec![
            text("Film.mov"),
            text("3 of 9 minutes left"),
            button("Show", Effect::Nothing),
        ];
        stage(vec![pane(2, "Browser", "Downloads", things)], replies)
    }

    fn letter() -> Pane {
        pane(3, "Letters", "To Kim", vec![text("Dear Kim")])
    }

    fn waited(stage: &Stage) -> usize {
        stage.person.waits.len()
    }

    #[track_caller]
    fn hears(stage: &Stage, part: &str) {
        let told = stage.told_ai(1);
        assert!(told.contains(part), "{part:?} is missing in {told}");
    }

    #[test]
    fn a_download_is_waited_for_without_asking_the_ai() {
        let there = says([done("The film is there.")]);
        let mut stage = downloads([says([gone("minutes left")]), there]);
        stage.after(400, Moment::Wait, |w| {
            w.thing("3 of 9 minutes left").control.name = "4.2 GB".into();
        });
        let report = stage.play("tell me when the download is over");
        assert_eq!(report.outcome, Outcome::Done("The film is there.".into()));
        assert_eq!(stage.requests(), 2);
        assert!((400..404).contains(&waited(&stage)), "{}", waited(&stage));
        hears(&stage, "The wait is over");
        let waits = "Waiting until \u{201c}minutes left\u{201d} is gone";
        assert!(stage.scenes().iter().any(|it| it == waits));
    }

    #[test]
    fn it_goes_on_while_the_person_works_somewhere_else() {
        let mut stage = downloads([says([there("finished")]), says([done("It is there.")])]);
        stage.after(5, Moment::Wait, |w| {
            w.show(letter());
            assert!(w.signal.is_only_watching());
        });
        stage.after(20, Moment::Wait, |w| {
            w.thing("Film.mov").control.name = "Download  Finished".into();
        });
        let report = stage.play("tell me when the download is over");
        assert_eq!(report.outcome, Outcome::Done("It is there.".into()));
        hears(
            &stage,
            "it has happened in the window that you watched, [window 2].",
        );
        assert!(stage.inputs().is_empty());
        // The answer is not to be paused by whoever works on.
        assert!(stage.world.borrow().signal.is_only_watching());
    }

    #[test]
    fn whoever_takes_the_mouse_gets_it_again_when_openctrl_goes_on() {
        let next = says([press("Show"), done("Shown.")]);
        let mut stage = downloads([says([there("finished")]), next]);
        stage.after(2, Moment::Wait, |w| {
            w.thing("Film.mov").control.name = "Finished".into();
        });
        stage.at(Moment::Act, |w| assert!(!w.signal.is_only_watching()));
        stage.play("show me the film when it is there");
        assert_eq!(stage.inputs(), ["Press Show in Downloads"]);
    }

    #[test]
    fn a_window_that_has_come_to_rest_is_finished() {
        let mut stage = downloads([says([watch(None, None)]), says([done("It has answered.")])]);
        for at in 0..30 {
            stage.after(at, Moment::Wait, move |w| {
                w.front_mut().things[1].control.name = format!("Word {at}");
            });
        }
        stage.play("wait until it has answered");
        assert!((36..42).contains(&waited(&stage)), "{}", waited(&stage));
        hears(&stage, "The wait is over");
    }

    #[test]
    fn stop_and_new_words_end_it_at_once() {
        let mut stopped = downloads([says([gone("minutes left")])]);
        stopped.after(3, Moment::Wait, |w| w.signal.stop());
        let report = stopped.play("wait for the download");
        assert_eq!(report.outcome, Outcome::Stopped);
        assert!(waited(&stopped) < 6);

        let mut stage = downloads([says([gone("minutes left")]), says([done("All right.")])]);
        let nothing = std::iter::repeat_n(vec![], 8);
        stage.person.adds = nothing.chain([vec!["never mind".into()]]).collect();
        stage.play("wait for the download");
        assert!((1..12).contains(&waited(&stage)), "{}", waited(&stage));
        hears(&stage, "never mind");
        hears(
            &stage,
            "it was not over yet when the person added something",
        );
    }

    #[test]
    fn it_ends_after_the_time_and_when_the_window_is_closed() {
        let mut late = downloads([says([there("finished")]), says([done("Not yet.")])]);
        late.play("wait for the download");
        assert!((1780..=1800).contains(&waited(&late)), "{}", waited(&late));
        hears(&late, "The time is over");

        let mut closed = downloads([says([there("finished")]), says([done("Closed.")])]);
        closed.after(3, Moment::Wait, |w| {
            w.panes.clear();
            w.show(letter());
        });
        closed.play("wait for the download");
        assert!((3..6).contains(&waited(&closed)));
        hears(&closed, "is closed");
    }

    #[test]
    fn nobody_waits_for_words_to_go_that_were_never_there() {
        let mut stage = downloads([says([gone("Exporting")]), says([done("Nothing runs.")])]);
        stage.play("tell me when the export is over");
        assert!(waited(&stage) < 4);
        hears(
            &stage,
            "the words of gone are not in the window, [window 2].",
        );
    }

    #[test]
    fn a_window_that_openctrl_may_not_read_is_not_watched() {
        let mut stage = downloads([says([there("finished")]), says([done("No.")])]);
        stage.world.borrow_mut().unreadable = Some(Trouble::NoAnswer);
        stage.play("wait for the download");
        assert_eq!(waited(&stage), 0);
        hears(&stage, "openctrl can read no window in front");

        // A closed page of the system settings can be left, and that is all.
        let row = |name| thing(Role::Row, name, Effect::Nothing);
        let mut settings = pane(6, "System Settings", "Privacy & Security", vec![]);
        settings.window.app.id = "com.apple.systempreferences".into();
        settings.things = vec![
            row("Appearance"),
            text("Allow apps to control your computer"),
        ];
        let mut closed = real(
            vec![settings],
            [says([there("finished")]), says([done("No.")])],
        );
        closed.play("tell me when it is finished");
        assert!(closed.told_ai(0).contains("\"Appearance\""));
        assert_eq!(waited(&closed), 0);
        hears(&closed, "openctrl can read no window in front");
    }

    fn sees(progress: &mut Progress, texts: &[&str]) -> Now {
        let texts: Vec<_> = texts.iter().map(|&it| it.to_owned()).collect();
        progress.see(&texts)
    }

    fn until(appears: Option<&str>, gone: Option<&str>) -> Progress {
        let words = |it: Option<&str>| it.map(str::to_owned);
        Progress::new(&Until {
            appears: words(appears),
            gone: words(gone),
            news: false,
        })
    }

    #[test]
    fn a_page_that_is_empty_for_a_moment_has_not_lost_its_words() {
        let mut progress = until(None, Some("Minutes  left"));
        for texts in [&["3 minutes left"][..], &[], &[""], &["Film"]] {
            assert_eq!(sees(&mut progress, texts), Now::NotYet, "{texts:?}");
        }
        assert_eq!(sees(&mut progress, &["2 minutes left"]), Now::NotYet);
        assert_eq!(sees(&mut progress, &["Film"]), Now::NotYet);
        assert_eq!(sees(&mut progress, &["Film"]), Now::Over);
    }

    #[test]
    fn of_two_things_the_first_one_counts() {
        let mut fails = until(Some("failed"), Some("exporting"));
        assert_eq!(sees(&mut fails, &["Exporting"]), Now::NotYet);
        assert_eq!(sees(&mut fails, &["Export failed"]), Now::Over);
        // It has not begun yet, and what appears can still come.
        let mut slow = until(Some("failed"), Some("exporting"));
        for _ in 0..5 {
            assert_eq!(sees(&mut slow, &["Ready"]), Now::NotYet);
        }
        assert_eq!(sees(&mut slow, &["Exporting"]), Now::NotYet);
        assert_eq!(sees(&mut slow, &["Ready"]), Now::NotYet);
        assert_eq!(sees(&mut slow, &["Ready"]), Now::Over);
    }

    #[test]
    fn a_window_that_never_says_anything_is_given_up() {
        let mut progress = until(Some("done"), None);
        for _ in 1..SILENT {
            assert_eq!(progress.see_nothing(), Now::NotYet);
        }
        assert_eq!(sees(&mut progress, &["Working"]), Now::NotYet);
        for _ in 1..SILENT {
            assert_eq!(progress.see_nothing(), Now::NotYet);
        }
        assert_eq!(progress.see_nothing(), Now::Unreadable);
    }

    fn for_news() -> Progress {
        Progress::new(&Until {
            news: true,
            ..Until::default()
        })
    }

    /// Two messages in a row are read together.
    #[test]
    fn an_answer_is_waited_for_until_it_is_whole() {
        let mut progress = for_news();
        let before = ["Sam", "Sunday?", "10:31"];
        assert_eq!(sees(&mut progress, &before), Now::NotYet);
        for _ in 0..50 {
            assert_eq!(sees(&mut progress, &before), Now::NotYet);
        }
        let one = ["Sam", "Sunday?", "10:31", "Fine"];
        let two = ["Sam", "Sunday?", "10:31", "Fine", "At nine?"];
        assert_eq!(sees(&mut progress, &one), Now::NotYet);
        for _ in 0..ANSWERED {
            assert_eq!(sees(&mut progress, &two), Now::NotYet);
        }
        assert_eq!(sees(&mut progress, &two), Now::Over);
    }

    /// Nobody has written anything by it.
    #[test]
    fn the_signs_of_a_chat_are_no_answer() {
        let mut progress = for_news();
        assert_eq!(sees(&mut progress, &["Sam", "Sunday? 10:31"]), Now::NotYet);
        for sign in [
            "online",
            "typing\u{2026}",
            "Sam is typing",
            "last seen today at 10:32",
        ] {
            for _ in 0..20 {
                let now = ["Sam", sign, "Sunday? 10:31, Delivered"];
                assert_eq!(sees(&mut progress, &now), Now::NotYet, "{sign}");
            }
        }
        for _ in 0..20 {
            let gone = ["Sam", "Sunday? 10:31, Read"];
            assert_eq!(sees(&mut progress, &gone), Now::NotYet);
        }
        let answered = ["Sam", "Sunday? 10:31, Read", "ok"];
        let last = (0..20).map(|_| sees(&mut progress, &answered)).last();
        assert_eq!(last, Some(Now::Over));
    }

    /// The page was still loading, or somebody scrolled.
    #[test]
    fn what_was_there_before_is_not_new() {
        let mut progress = for_news();
        assert_eq!(sees(&mut progress, &["Sam", "Hi", "Sunday?"]), Now::NotYet);
        for _ in 0..20 {
            assert_eq!(sees(&mut progress, &["Sunday?", "Sam"]), Now::NotYet);
        }
        for _ in 0..20 {
            assert_eq!(sees(&mut progress, &["Hi", "Sunday?", "Sam"]), Now::NotYet);
        }
    }
}
