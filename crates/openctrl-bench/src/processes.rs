//! The processes of this user, and which of them belong to the benchmark. Only those are ever ended.

use crate::world::wait_for;
use std::collections::BTreeSet;
use std::io::{Error, Result};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The number alone is not enough, because the system uses it again later.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Process {
    pid: libc::pid_t,
    /// Since 1970.
    started: Duration,
}

/// What the benchmark started. Programs are named by how their place ends, such as `/Notes.app/Contents/MacOS/Notes`.
#[derive(Debug, Default)]
pub struct Own(BTreeSet<Process>);

/// After it was ended by force.
const PATIENCE: Duration = Duration::from_secs(10);

impl Own {
    /// Everything from this program that started at this moment or later belongs to the benchmark from now on.
    pub fn claim(&mut self, program: &str, since: SystemTime) {
        let since = since.duration_since(UNIX_EPOCH).unwrap_or(Duration::MAX);
        let started = at(program).into_iter().filter_map(Process::read);
        self.0.extend(started.filter(|it| it.started >= since));
    }

    pub fn has(&self, program: &str) -> bool {
        !self.of(program).is_empty()
    }

    /// Whether this program also runs without the benchmark having started it.
    pub fn is_not_alone(&self, program: &str) -> bool {
        at(program).into_iter().any(|pid| match Process::read(pid) {
            Some(process) => !self.0.contains(&process),
            // It has just ended, or nobody knows since when it runs.
            None => is_at(pid, program),
        })
    }

    /// Ends what belongs to the benchmark, by force if it takes longer than this, and waits until it is gone.
    pub fn end(&mut self, program: &str, patience: Duration) -> Result<()> {
        let ours = self.of(program);
        let left = || ours.iter().filter(|it| it.runs());
        for (signal, patience) in [(libc::SIGTERM, patience), (libc::SIGKILL, PATIENCE)] {
            for process in left() {
                // SAFETY: only sends a signal. It fails if the process has just ended.
                unsafe { libc::kill(process.pid, signal) };
            }
            if wait_for(patience, || left().next().is_none()) {
                self.0.retain(Process::runs);
                return Ok(());
            }
        }
        Err(Error::other("it does not end"))
    }

    fn of(&self, program: &str) -> Vec<Process> {
        let ours = self.0.iter().copied();
        ours.filter(|it| it.runs() && is_at(it.pid, program))
            .collect()
    }
}

impl Process {
    fn read(pid: libc::pid_t) -> Option<Process> {
        // SAFETY: only numbers, for which zero is a valid value.
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let size = size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let place = (&raw mut info).cast();
        // SAFETY: the pointer and the size describe the same place.
        let filled = unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, place, size) };
        let since = Duration::from_secs(info.pbi_start_tvsec);
        (filled == size).then_some(Process {
            pid,
            started: since + Duration::from_micros(info.pbi_start_tvusec),
        })
    }

    fn runs(&self) -> bool {
        Process::read(self.pid) == Some(*self)
    }
}

fn at(program: &str) -> Vec<libc::pid_t> {
    let mut processes = processes();
    processes.retain(|pid| is_at(*pid, program));
    processes
}

fn is_at(pid: libc::pid_t, program: &str) -> bool {
    self::program(pid).is_some_and(|place| place.ends_with(program))
}

/// Of this user only: someone else can be signed in at the same time.
pub fn processes() -> Vec<libc::pid_t> {
    /// `PROC_UID_ONLY` in `sys/proc_info.h`.
    const OF_USER: u32 = 4;
    let mut found = vec![0 as libc::pid_t; 8192];
    let size = size_of_val(found.as_slice()) as libc::c_int;
    // SAFETY: the pointer and the size describe the same buffer.
    let filled =
        unsafe { libc::proc_listpids(OF_USER, libc::geteuid(), found.as_mut_ptr().cast(), size) };
    let count = usize::try_from(filled).unwrap_or(0) / size_of::<libc::pid_t>();
    found.truncate(count);
    found.retain(|pid| *pid > 0);
    found
}

pub fn program(pid: libc::pid_t) -> Option<String> {
    let mut path = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the pointer and the size describe the same buffer.
    let length = unsafe { libc::proc_pidpath(pid, path.as_mut_ptr().cast(), path.len() as u32) };
    path.truncate(usize::try_from(length).ok().filter(|length| *length > 0)?);
    String::from_utf8(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::somewhere;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::thread;

    /// A copy of a harmless program at a place of its own. Only that one is ended: the apps of the owner stay.
    struct Copy {
        folder: PathBuf,
        children: Vec<Child>,
    }

    impl Copy {
        fn of(program: &str) -> Copy {
            let folder = somewhere();
            fs::create_dir(&folder).unwrap();
            fs::copy(program, folder.join("copy")).unwrap();
            Copy {
                folder,
                children: Vec::new(),
            }
        }

        /// Returns from when on it counts as started.
        fn run(&mut self, words: &[&str]) -> SystemTime {
            let since = SystemTime::now();
            let mut command = Command::new(self.folder.join("copy"));
            self.children.push(command.args(words).spawn().unwrap());
            let ending = self.ending();
            let count = self.children.len();
            assert!(wait_for(PATIENCE, || at(&ending).len() == count));
            since
        }

        fn ending(&self) -> String {
            let name = Path::new(self.folder.file_name().unwrap()).join("copy");
            format!("/{}", name.display())
        }

        fn is_gone(&mut self, child: usize) -> bool {
            wait_for(PATIENCE, || {
                self.children[child].try_wait().unwrap().is_some()
            })
        }

        fn runs(&mut self, child: usize) -> bool {
            self.children[child].try_wait().unwrap().is_none()
        }
    }

    impl Drop for Copy {
        fn drop(&mut self) {
            for child in &mut self.children {
                let _ = child.kill();
                let _ = child.wait();
            }
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    /// On its own thread, because the parent has to take notice of the end, or the process stays in the list.
    fn end(mut own: Own, program: String, patience: Duration) -> thread::JoinHandle<Result<Own>> {
        thread::spawn(move || own.end(&program, patience).map(|()| own))
    }

    #[test]
    fn an_app_is_found_by_its_program_and_ended_alone() {
        let mut one = Copy::of("/bin/sleep");
        let since = one.run(&["30"]);
        let mut other = Copy::of("/bin/sleep");
        other.run(&["30"]);
        let mut own = Own::default();
        own.claim(&one.ending(), since);
        own.claim(&other.ending(), since);
        let ended = end(own, one.ending(), PATIENCE);
        assert!(one.is_gone(0));
        let own = ended.join().unwrap().unwrap();
        assert!(other.runs(0) && own.has(&other.ending()) && !own.has(&one.ending()));
    }

    #[test]
    fn an_app_that_was_open_before_is_never_ended() {
        let mut copy = Copy::of("/bin/sleep");
        copy.run(&["30"]);
        let program = copy.ending();
        let mut own = Own::default();
        assert!(own.is_not_alone(&program) && !own.has(&program));
        let since = copy.run(&["30"]);
        own.claim(&program, since);
        assert!(own.is_not_alone(&program) && own.has(&program));
        let ended = end(own, program.clone(), PATIENCE);
        assert!(copy.is_gone(1));
        let own = ended.join().unwrap().unwrap();
        assert!(copy.runs(0), "it was ended");
        assert!(own.is_not_alone(&program) && !own.has(&program));
    }

    #[test]
    fn an_app_that_someone_opens_later_is_never_ended_either() {
        let mut copy = Copy::of("/bin/sleep");
        let since = copy.run(&["30"]);
        let program = copy.ending();
        let mut own = Own::default();
        own.claim(&program, since);
        assert!(!own.is_not_alone(&program));
        copy.run(&["30"]);
        assert!(own.is_not_alone(&program));
        let ended = end(own, program, PATIENCE);
        assert!(copy.is_gone(0));
        assert!(ended.join().unwrap().is_ok());
        assert!(copy.runs(1), "it was ended");
    }

    /// The system gives the number of an ended process to another one, which can be anything.
    #[test]
    fn another_process_with_the_same_number_is_left_alone() {
        let mut copy = Copy::of("/bin/sleep");
        copy.run(&["30"]);
        let program = copy.ending();
        let mut before = Process::read(at(&program)[0]).unwrap();
        before.started -= Duration::from_micros(1);
        let mut own = Own([before].into());
        assert!(!own.has(&program) && own.is_not_alone(&program));
        own.end(&program, PATIENCE).unwrap();
        assert!(copy.runs(0), "it was ended");
    }

    #[test]
    fn an_app_that_does_not_want_to_close_is_ended() {
        let mut stubborn = Copy::of("/bin/bash");
        let since = stubborn.run(&["-c", "trap '' TERM; while :; do sleep 0.1; done"]);
        let mut own = Own::default();
        own.claim(&stubborn.ending(), since);
        let ended = end(own, stubborn.ending(), Duration::from_millis(300));
        assert!(stubborn.is_gone(0));
        assert!(ended.join().unwrap().is_ok());
    }
}
