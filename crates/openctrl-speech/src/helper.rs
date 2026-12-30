//! The second process. It holds the model, so its memory comes back when it ends.

use crate::engine::{self, Ear, Engine};
use crate::language::LANGUAGES;
use crate::wire::{Answer, Request, send};
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::{env, io, process, thread};

/// The start argument that makes a program this helper. The rest of its arguments is for [`helper_main`] alone.
pub const HELPER: &str = "--speech-helper";

/// What a program does that was started with [`HELPER`] as its first argument. It has to come before everything else in
/// `main`, because the helper has no window. Returns when the app needs it no more.
pub fn helper_main() {
    leave_no_report();
    let arguments: Vec<PathBuf> = env::args_os().skip(2).map(PathBuf::from).collect();
    serve(|| engine::load(&arguments));
}

/// After a crash, Windows would show a window and may keep a part of the memory, and with it what was said.
fn leave_no_report() {
    #[cfg(windows)]
    {
        use windows::Win32::System::Diagnostics::Debug::{
            SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode,
        };
        // SAFETY: only changes a setting of this process.
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
    }
}

/// [`helper_main`] with another engine, for tests.
#[doc(hidden)]
pub fn serve(load: impl FnOnce() -> Option<Box<dyn Engine>>) {
    let (sender, requests) = channel();
    thread::spawn(move || {
        let mut from = BufReader::new(io::stdin().lock());
        while let Ok(request) = Request::read(&mut from) {
            if sender.send(request).is_err() {
                break;
            }
        }
        // The app is gone. Nobody waits for the rest, also not for a model that still loads.
        process::exit(0);
    });
    let Some(engine) = load() else {
        let _ = send(&mut io::stdout(), &Answer::CannotLoad.to_bytes());
        return;
    };
    let _ = work(&*engine, &requests, &mut |answer| {
        send(&mut io::stdout(), &answer.to_bytes()).ok()
    });
}

/// Ends when the engine or the way to the app is broken. The app sees that, and starts a new helper the next time.
fn work(
    engine: &dyn Engine,
    requests: &Receiver<Request>,
    answer: &mut dyn FnMut(Answer) -> Option<()>,
) -> Option<()> {
    answer(Answer::Ready)?;
    let mut now: Option<(u32, Ear)> = None;
    for request in requests {
        match request {
            Request::Start {
                number,
                language,
                names,
            } => {
                let mut known = LANGUAGES.iter().filter(|known| known.code == language);
                now = Some((number, Ear::open(engine, known.next()?, &names)?));
            }
            Request::Sound { number, samples } => {
                let text = match &mut now {
                    Some((this, ear)) if *this == number => {
                        let text = ear.hear(&samples)?;
                        if let Some(finished) = ear.finished() {
                            answer(Answer::Pause { number, finished })?;
                        }
                        text
                    }
                    _ => String::new(),
                };
                answer(Answer::SoFar { number, text })?;
            }
            Request::Finish { number } => {
                let text = match now.take_if(|(this, _)| *this == number) {
                    Some((_, ear)) => ear.finish()?,
                    None => String::new(),
                };
                answer(Answer::Final { number, text })?;
            }
            Request::Forget { number } => {
                now.take_if(|(this, _)| *this == number);
            }
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Hearing;
    use crate::language::Language;
    use std::cell::Cell;

    /// Says how much it heard, and which names it got. Every second sound ends a sentence. Counts the recordings that it still holds.
    #[derive(Default)]
    struct Counting {
        held: Cell<usize>,
    }

    struct Count<'a>(&'a Counting, String, usize);

    impl Engine for Counting {
        fn start(&self, language: &Language, names: &[String]) -> Box<dyn Hearing + '_> {
            self.held.set(self.held.get() + 1);
            let words = [&[language.code.to_string()], names].concat();
            Box::new(Count(self, words.join(" "), 0))
        }
    }

    impl Hearing for Count<'_> {
        fn hear(&mut self, samples: &[f32]) -> Option<String> {
            self.2 += samples.iter().filter(|sample| **sample != 0.0).count();
            Some(format!("{} {}", self.1, self.2))
        }

        fn finished(&mut self) -> Option<bool> {
            (self.2 % 20 == 0).then_some(self.2 % 40 == 0)
        }

        fn finish(mut self: Box<Self>) -> Option<String> {
            self.hear(&[])
        }
    }

    impl Drop for Count<'_> {
        fn drop(&mut self) {
            self.0.held.set(self.0.held.get() - 1);
        }
    }

    fn answers(requests: Vec<Request>) -> Vec<String> {
        answers_of(&Counting::default(), requests)
    }

    /// After every final text comes how many recordings the engine still holds.
    fn answers_of(engine: &Counting, requests: Vec<Request>) -> Vec<String> {
        let (sender, receiver) = channel();
        for request in requests {
            sender.send(request).unwrap();
        }
        drop(sender);
        let mut answers = Vec::new();
        let _ = work(engine, &receiver, &mut |answer| {
            answers.push(match answer {
                Answer::Ready => "ready".into(),
                Answer::CannotLoad => "cannot load".into(),
                Answer::Pause { number, finished } => format!("{number} finished: {finished}"),
                Answer::SoFar { number, text } => format!("{number} so far: {text}"),
                Answer::Final { number, text } => {
                    let held = engine.held.get();
                    format!("{number} final: {text}, holds {held}")
                }
            });
            Some(())
        });
        answers
    }

    fn start(number: u32) -> Request {
        Request::Start {
            number,
            language: "hi-IN".into(),
            names: Vec::new(),
        }
    }

    fn sound(number: u32) -> Request {
        let samples = vec![900; 10];
        Request::Sound { number, samples }
    }

    #[test]
    fn every_sound_and_every_end_gets_exactly_one_answer() {
        let finish = Request::Finish { number: 1 };
        let answers = answers(vec![start(1), sound(1), sound(1), finish]);
        let expected = [
            "ready",
            "1 so far: hi-IN 10",
            "1 finished: false",
            "1 so far: hi-IN 20",
            "1 final: hi-IN 20, holds 0",
        ];
        assert_eq!(answers, expected);
    }

    #[test]
    fn the_engine_gets_the_names() {
        let names = vec!["Photo Studio".into(), "Notes".into()];
        let language = "hi-IN".into();
        let start = Request::Start {
            number: 1,
            language,
            names,
        };
        let answers = answers(vec![start, sound(1)]);
        assert_eq!(answers[1], "1 so far: hi-IN Photo Studio Notes 10");
    }

    #[test]
    fn a_forgotten_recording_does_not_get_into_the_next_one() {
        let answers = answers(vec![
            start(1),
            sound(1),
            Request::Forget { number: 1 },
            sound(1),
            start(2),
            sound(1),
            sound(2),
            Request::Finish { number: 1 },
            Request::Finish { number: 2 },
        ]);
        let expected = [
            "ready",
            "1 so far: hi-IN 10",
            "1 so far: ",
            "1 so far: ",
            "2 so far: hi-IN 10",
            "1 final: , holds 1",
            "2 final: hi-IN 10, holds 0",
        ];
        assert_eq!(answers, expected);
    }

    #[test]
    fn the_sound_of_a_cancelled_recording_is_dropped_at_once() {
        let engine = Counting::default();
        let (sender, receiver) = channel();
        for request in [start(1), sound(1), Request::Forget { number: 1 }, sound(1)] {
            sender.send(request).unwrap();
        }
        drop(sender);
        let mut held = Vec::new();
        let _ = work(&engine, &receiver, &mut |_| {
            held.push(engine.held.get());
            Some(())
        });
        assert_eq!(held, [0, 1, 0]);
    }

    #[test]
    fn an_unknown_language_ends_the_helper_instead_of_guessing() {
        let language = "xx-XX".into();
        let answers = answers(vec![
            Request::Start {
                number: 1,
                language,
                names: Vec::new(),
            },
            sound(1),
        ]);
        assert_eq!(answers, ["ready"]);
    }
}
