//! Only one openctrl runs for a person. Two would type every spoken sentence twice, and undo each other's settings.

use openctrl_core::agent::SHOW;
use openctrl_desktop::link::{Line, Listener, Place};
use openctrl_update::Version;
use std::thread;
use std::time::Duration;

/// Long enough for a computer that has just started and is busy.
const LIMIT: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// What a start finds.
pub enum Begin {
    /// This one is the only one, and coding agents reach it here.
    Alone(Listener),
    /// Another one runs, and shows its bar now.
    Shown,
    /// The same, but it is older than this one, which the person wanted to open.
    Older,
    /// Something holds the line but does not answer.
    Unknown,
}

pub fn begin(place: &Place) -> Begin {
    match Listener::open(place) {
        Ok(listener) => Begin::Alone(listener),
        Err(_) => match show_the_other(place) {
            Some(answer) if is_older(&answer, Version::own()) => Begin::Older,
            Some(_) => Begin::Shown,
            None => Begin::Unknown,
        },
    }
}

/// What the one that runs answers after it was asked to show its bar.
pub fn shown() -> String {
    format!("{SHOW} {}", Version::own())
}

/// One that does not name its version is from before openctrl did that.
fn is_older(answer: &str, than: Version) -> bool {
    let version = answer.split_whitespace().nth(1);
    let version = version.and_then(|it| it.parse::<Version>().ok());
    version.is_none_or(|it| it < than)
}

/// Asks the openctrl that runs to show its bar, and returns its answer.
pub fn show_the_other(place: &Place) -> Option<String> {
    let ask = || -> std::io::Result<Option<String>> {
        let mut line = Line::call(place)?;
        line.let_it_come_to_the_front();
        line.send(SHOW)?;
        // Nobody would wait for an answer that never comes.
        match line.is_ready(LIMIT)? {
            true => line.receive(),
            false => Ok(None),
        }
    };
    ask().ok().flatten()
}

/// Takes the line as soon as it is free. During an update, the version before holds it until this one runs.
pub fn wait_for_line(place: &Place) -> Listener {
    loop {
        match Listener::open(place) {
            Ok(line) => return line,
            Err(_) => thread::sleep(LOOK_AGAIN),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    #[test]
    fn a_new_version_takes_over_the_line_when_the_old_one_ends() {
        let place = Place::for_test("takes-over").unwrap();
        let old = Listener::open(&place).unwrap();
        let (tell, told) = channel();
        let there = place.clone();
        thread::spawn(move || {
            let line = wait_for_line(&there);
            tell.send(()).unwrap();
            drop(line.accept());
        });
        look(&told);
        drop(old);
        Line::call(&place).unwrap();
    }

    fn look(told: &std::sync::mpsc::Receiver<()>) {
        use std::os::unix::fs::MetadataExt;
        let folder = std::env::temp_dir().join("openctrl-link");
        let file = |end: &str| folder.join(format!("{}-takes-over.{end}", std::process::id()));
        let number = |path: &std::path::Path| std::fs::metadata(path).map(|it| it.ino()).ok();
        let (lock, socket) = (file("lock"), file("sock"));
        let first = number(&lock);
        let handles = || {
            let all = std::fs::read_dir("/dev/fd").unwrap().flatten();
            let ours = all.filter(|it| number(&it.path()) == first).count();
            (ours, std::fs::read_dir("/dev/fd").unwrap().count())
        };
        let began = std::time::Instant::now();
        let mut last = String::new();
        while began.elapsed() < LOOK_AGAIN * 3 {
            let (ours, all) = handles();
            let now = format!(
                "lock {:?} socket {:?} folder {:?} handles of the lock {ours} (many: {}) got it {}",
                number(&lock) == first,
                number(&socket).is_some(),
                number(&folder),
                all > 200,
                told.try_recv().is_ok()
            );
            if now != last {
                eprintln!("LOOK {:?} {now} handles {all}", began.elapsed());
                last = now;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Or the person believes that they use the new one now, and it has already ended.
    #[test]
    fn one_that_is_older_is_noticed() {
        let place = Place::for_test("older").unwrap();
        let Begin::Alone(first) = begin(&place) else {
            panic!("nobody else is there");
        };
        let answers = [
            (shown(), false),
            ("show 0.0.9".into(), true),
            ("show 999.0.0".into(), false),
            // Whatever a later one adds.
            ("show 999.0.0 and more".into(), false),
            // From before it named its version.
            ("show".into(), true),
        ];
        let expected = answers.clone();
        thread::spawn(move || {
            let mut answers = answers.iter();
            while let Ok(mut line) = first.accept() {
                // Whoever only looks whether somebody is there says nothing.
                let Ok(Some(call)) = line.receive() else {
                    continue;
                };
                assert_eq!(call, "show", "that never changes");
                line.send(&answers.next().unwrap().0).unwrap();
            }
        });
        for (answer, is_older) in expected {
            let begun = begin(&place);
            assert_eq!(matches!(begun, Begin::Older), is_older, "{answer}");
            assert!(is_older || matches!(begun, Begin::Shown), "{answer}");
        }
    }

    #[test]
    fn the_first_one_is_alone_and_a_second_one_that_gets_no_answer_knows_it() {
        let place = Place::for_test("alone").unwrap();
        let Begin::Alone(first) = begin(&place) else {
            panic!("nobody else is there");
        };
        // It takes the call and leaves, like one that is about to end.
        thread::spawn(move || drop(first.accept()));
        assert!(matches!(begin(&place), Begin::Unknown));
    }
}
