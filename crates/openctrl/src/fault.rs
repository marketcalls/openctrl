//! Starts openctrl once more after a fault that ends it. Somebody who only speaks could not do that.

use crate::update::{FAULT, LISTENS, WORKED};
use openctrl_update::{Installed, start};
use std::ffi::OsStr;
use std::time::{Duration, Instant};
use std::{panic, process, thread};

/// One that breaks sooner would only start and break again and again.
pub const RAN: Duration = Duration::from_secs(60);

/// Call it on the thread of the windows, because openctrl can do without any other. `ends` is what has to happen in any case before it
/// is gone, and `next` starts the new one.
pub fn starts_anew(
    ran: Duration,
    ends: impl Fn() + Send + Sync + 'static,
    next: impl Fn() + Send + Sync + 'static,
) {
    let (windows, since) = (thread::current().id(), Instant::now());
    let says = panic::take_hook();
    panic::set_hook(Box::new(move |fault| {
        says(fault);
        if thread::current().id() != windows {
            return;
        }
        ends();
        if since.elapsed() >= ran {
            next();
            // Mostly the fault itself does that, but two of them must never run.
            process::abort();
        }
    }));
}

/// `listens` says whether the person speaks to the bar without a key, and `works` whether a task runs.
pub fn start_the_next(listens: bool, works: bool) {
    let mut options = vec![OsStr::new(FAULT)];
    options.extend(listens.then_some(OsStr::new(LISTENS)));
    options.extend(works.then_some(OsStr::new(WORKED)));
    let started = Installed::this().map(|this| start(this.place(), &options));
    if !matches!(started, Ok(Ok(()))) {
        eprintln!("openctrl could not start itself again");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::{env, fs};

    const FILE: &str = "OPENCTRL_TEST_FAULT_FILE";
    const SOON: &str = "OPENCTRL_TEST_FAULT_SOON";

    /// Does nothing unless the test below starts it as a program of its own, because it breaks that program.
    #[test]
    fn breaks_where_it_does_no_harm() {
        let Some(file) = env::var_os(FILE).map(PathBuf::from) else {
            return;
        };
        let ran = match env::var_os(SOON) {
            Some(_) => RAN,
            None => Duration::ZERO,
        };
        let (started, is_here) = (file.clone(), Arc::new(AtomicBool::new(false)));
        let (here, has_ended) = (is_here.clone(), Arc::new(AtomicBool::new(false)));
        let (ended, before) = (has_ended.clone(), has_ended.clone());
        let ends = move || ended.store(true, Ordering::Relaxed);
        starts_anew(ran, ends, move || {
            let says = match [&here, &before].map(|it| it.load(Ordering::Relaxed)) {
                [true, true] => "started",
                [true, false] => "started before the other one ended",
                [false, _] => "started for nothing",
            };
            fs::write(&started, says).unwrap();
        });
        let elsewhere = thread::spawn(|| panic!("a fault elsewhere"));
        assert!(elsewhere.join().is_err());
        assert!(!has_ended.load(Ordering::Relaxed), "it goes on");
        is_here.store(true, Ordering::Relaxed);
        assert!(panic::catch_unwind(|| panic!("a fault")).is_err());
        assert!(has_ended.load(Ordering::Relaxed));
        fs::write(&file, "still runs").unwrap();
    }

    #[test]
    fn after_a_fault_that_ends_it_openctrl_starts_once_more() {
        for (soon, expected, ends) in [(false, "started", false), (true, "still runs", true)] {
            let name = format!("openctrl-fault-{}-{soon}", process::id());
            let file = env::temp_dir().join(name);
            let mut program = Command::new(env::current_exe().unwrap());
            program.args(["--exact", "fault::tests::breaks_where_it_does_no_harm"]);
            program.env(FILE, &file);
            if soon {
                program.env(SOON, "1");
            }
            let output = program.output().unwrap();
            let says = fs::read_to_string(&file);
            let _ = fs::remove_file(&file);
            assert_eq!(says.unwrap(), expected);
            assert_eq!(output.status.success(), ends);
        }
    }
}
