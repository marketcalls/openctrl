//! Keeps the sound of hidden apps and of password managers out of the sound of the computer.
//!
//! A system can leave an app out, but openctrl has to notice first that one plays, and that takes a moment. So every sound waits until
//! somebody has looked once more after it, as the pictures do: what came since the last good look is thrown away if the next one finds
//! such an app.

use super::pieces::Piece;
use crate::apps;
use crate::video::Sound;
use openctrl_core::film::{RATE, Source, must_be_silent};
use openctrl_core::safety::Rules;
use openctrl_core::screen::{Running, visible};
use std::collections::{HashMap, HashSet, VecDeque};
use std::process;
use std::time::Duration;

#[cfg(target_os = "macos")]
use crate::mac::system::{running, started};
#[cfg(target_os = "windows")]
use crate::windows::system::{Programs, started};

#[cfg(target_os = "windows")]
fn running(process: u32) -> Running {
    Programs::default().running(process)
}

/// Sounds that nobody may hear yet, in the order of time.
#[derive(Default)]
pub(super) struct Held {
    waiting: VecDeque<Sound>,
    /// What began before this is not wanted.
    from: Duration,
}

impl Held {
    /// With two channels.
    pub fn add(&mut self, sound: Sound) {
        if sound.time >= self.from {
            self.waiting.push_back(sound);
        }
    }

    /// Somebody began to look at this moment, and nothing hidden could be heard. Gives everything that was over by then.
    pub fn fine(&mut self, at: Duration) -> Vec<Sound> {
        let is_over = |it: &Sound| {
            let seconds = it.samples.len() as f64 / 2.0 / f64::from(RATE);
            it.time + Duration::from_secs_f64(seconds) <= at
        };
        let count = self.waiting.iter().take_while(|it| is_over(it)).count();
        self.waiting.drain(..count).collect()
    }

    /// Something hidden could be heard since the last good look, and until it is left out. [`again_from`](Held::again_from) ends that.
    pub fn refuse(&mut self) {
        self.again_from(Duration::MAX);
    }

    /// From this moment on it is left out.
    pub fn again_from(&mut self, from: Duration) {
        self.waiting.clear();
        self.from = from;
    }
}

/// An app that nobody may hear, and that plays.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Hidden {
    /// The process that plays. A browser has one of its own for that.
    pub player: u32,
    pub app: Running,
}

/// Finds out to which app a process belongs that plays. Asking that ten times a second would take too long.
#[derive(Default)]
pub(super) struct Players {
    /// With the start of the process, because its number is used again.
    known: HashMap<u32, (Option<u64>, Vec<Running>)>,
}

impl Players {
    /// Those that nobody may hear, out of all processes that play now.
    pub fn hidden(&mut self, rules: &Rules, playing: &[u32]) -> Vec<Hidden> {
        self.known.retain(|process, _| playing.contains(process));
        let hidden = |player: &u32| {
            let started = started(*player);
            let known = self.known.entry(*player);
            let (at, apps) = known.or_insert_with(|| (started, apps_of(*player)));
            if *at != started {
                (*at, *apps) = (started, apps_of(*player));
            }
            first_hidden(rules, *player, apps)
        };
        playing.iter().filter_map(hidden).collect()
    }
}

/// What the process itself is, and the app that started it.
fn apps_of(process: u32) -> Vec<Running> {
    let itself = running(process);
    std::iter::once(itself)
        .chain(apps::of_process(process))
        .collect()
}

/// Never openctrl, which every system leaves out in its own way.
fn first_hidden(rules: &Rules, player: u32, apps: &[Running]) -> Option<Hidden> {
    let mut others = apps.iter().filter(|it| it.pid != process::id());
    let app = others.find(|it| must_be_silent(rules, it))?;
    Some(Hidden {
        player,
        app: app.clone(),
    })
}

/// Whom the person knows about, because the system cannot leave them out. Each is said once.
#[derive(Default)]
pub(super) struct Told(HashSet<u32>);

impl Told {
    pub fn has(&self, process: u32) -> bool {
        self.0.contains(&process)
    }

    /// Nothing if they know it already.
    pub fn tell(&mut self, process: u32, app: &Running) -> Option<Piece> {
        let system = match cfg!(target_os = "windows") {
            true => "Windows",
            false => "macOS",
        };
        self.0.insert(process).then(|| {
            let words = format!(
                "You can hear \u{201c}{}\u{201d} in this recording, although it is hidden, because {system} cannot leave it out",
                visible(&app.name)
            );
            Piece::Note(Source::Computer, words)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLI: fn(u64) -> Duration = Duration::from_millis;

    /// 10 ms long, and it says when it began.
    fn sound(at: u64) -> Sound {
        Sound {
            time: MILLI(at),
            samples: vec![0.0; RATE as usize / 100 * 2],
        }
    }

    fn times(sounds: &[Sound]) -> Vec<u128> {
        sounds.iter().map(|it| it.time.as_millis()).collect()
    }

    #[test]
    fn a_sound_waits_until_somebody_has_looked_after_it() {
        let mut held = Held::default();
        for at in [0, 10, 20, 30] {
            held.add(sound(at));
        }
        assert_eq!(times(&held.fine(MILLI(25))), [0, 10]);
        assert_eq!(times(&held.fine(MILLI(25))), []);
        held.add(sound(40));
        assert_eq!(times(&held.fine(MILLI(50))), [20, 30, 40]);
    }

    /// Somebody hidden began to play at 25. The last look was before that, so nobody knows exactly.
    #[test]
    fn nothing_since_the_last_good_look_is_heard() {
        let mut held = Held::default();
        for at in [0, 10, 20, 30] {
            held.add(sound(at));
        }
        assert_eq!(times(&held.fine(MILLI(10))), [0]);
        held.refuse();
        held.add(sound(40));
        assert_eq!(times(&held.fine(MILLI(200))), []);
        held.again_from(MILLI(60));
        for at in [50, 60, 70] {
            held.add(sound(at));
        }
        assert_eq!(times(&held.fine(MILLI(200))), [60, 70]);
    }

    fn app(id: &str, pid: u32) -> Running {
        Running {
            name: id.into(),
            id: format!("com.example.{id}"),
            pid,
        }
    }

    #[test]
    fn a_helper_is_as_hidden_as_its_app() {
        let rules = Rules {
            hidden: vec!["com.example.diary".into()],
            agent: None,
        };
        let hidden = |apps: &[Running]| first_hidden(&rules, 9, apps).map(|it| it.app.pid);
        assert_eq!(hidden(&[app("diary", 9)]), Some(9));
        assert_eq!(hidden(&[app("sound-part", 9), app("diary", 7)]), Some(7));
        assert_eq!(hidden(&[app("sound-part", 9), app("player", 7)]), None);
        assert_eq!(hidden(&[]), None);
        let own = Running {
            id: "io.github.marketcalls.openctrl".into(),
            ..app("", process::id())
        };
        assert_eq!(hidden(&[app("helper", 9), own]), None, "openctrl itself");
    }

    #[test]
    fn what_cannot_be_left_out_is_said_once() {
        let mut told = Told::default();
        assert!(!told.has(7));
        let Some(Piece::Note(Source::Computer, words)) = told.tell(7, &app("diary", 7)) else {
            panic!("nobody said it");
        };
        assert!(words.contains("diary"), "{words}");
        assert!(told.has(7) && told.tell(7, &app("diary", 7)).is_none());
        assert!(told.tell(8, &app("player", 8)).is_some());
    }

    /// Only reads who plays. Nothing is recorded.
    #[test]
    fn whoever_plays_now_belongs_to_an_app() {
        let mut players = Players::default();
        for _ in 0..2 {
            // Others begin and stop to play whenever they like, so only this list counts.
            let playing = crate::microphone::players();
            let since = std::time::Instant::now();
            let hidden = players.hidden(&Rules::default(), &playing);
            println!(
                "{} play, {} hidden, {:?}",
                playing.len(),
                hidden.len(),
                since.elapsed()
            );
            assert!(players.known.keys().all(|it| playing.contains(it)));
        }
        players.hidden(&Rules::default(), &[]);
        assert!(players.known.is_empty(), "nobody remembers them");
    }
}
