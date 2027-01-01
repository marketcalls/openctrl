//! Everything beside the pictures of the screen: the sounds, the pointer, and the camera, which are on as long as somebody is there.

use super::Trouble;
use super::pieces::Pieces;
use super::recorder::{Job, Shared};
use super::source::{Opened, Sources};
use openctrl_core::film::{Source, What};
use std::sync::Arc;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

/// So long it waits until it tries again to open one.
const AGAIN: Duration = Duration::from_secs(3);
/// A camera that stops so often does not work, and the person would read of nothing else.
const LOSSES: u32 = 5;

pub(super) struct Beside {
    sources: Arc<dyn Sources>,
    shared: Arc<Shared>,
    /// The sound of the computer and the pointer. Nobody is heard or seen there.
    others: Vec<Opened>,
    /// Microphone and camera.
    person: Vec<Device>,
    /// Keeps the display on.
    awake: Option<Opened>,
    /// Ends the recording when the computer is locked or sleeps.
    watch: Option<Opened>,
}

/// It hears or sees the person.
struct Device {
    source: Source,
    open: Arc<dyn Fn() -> Result<Opened, Trouble> + Send + Sync>,
    /// Nothing while the person is away.
    on: Option<Opened>,
    losses: u32,
}

impl Beside {
    /// Nothing is heard or seen yet.
    pub fn new(
        shared: &Arc<Shared>,
        sources: &Arc<dyn Sources>,
        pieces: &Pieces,
    ) -> Result<Beside, Trouble> {
        Ok(Beside {
            sources: sources.clone(),
            shared: shared.clone(),
            others: Vec::new(),
            person: Vec::new(),
            awake: Some(sources.stay_awake()),
            watch: Some(sources.watch(pieces)?),
        })
    }

    /// Everything that the person wants and has allowed. Gives the size of the camera, if there is one.
    pub fn open(&mut self, job: &Job, pieces: &Pieces) -> Result<Option<(u32, u32)>, Trouble> {
        let with = job.with;
        if with.my_voice {
            let (sources, pieces) = (self.sources.clone(), pieces.clone());
            let microphone = job.devices.microphone.clone();
            let open = move || sources.voice(microphone.as_deref(), &pieces);
            if let Some(on) = if_allowed(&self.shared, open())? {
                self.person.push(Device::new(Source::Voice, on, open));
            }
        }
        if with.computer {
            let now = self.shared.clone();
            let rules = Box::new(move || now.lock().rules.clone());
            let computer = self.sources.computer(pieces, rules);
            self.others.extend(if_allowed(&self.shared, computer)?);
        }
        if self.person.is_empty() && self.others.is_empty() && job.what == What::OnlySound {
            let refused = match with.my_voice {
                true => Source::Voice,
                false => Source::Computer,
            };
            return Err(Trouble::NotAllowed(refused));
        }
        if with.pointer {
            let pointer = self.sources.pointer(pieces);
            self.others.extend(if_allowed(&self.shared, pointer)?);
        }
        match with.camera {
            true => self.open_camera(job, pieces),
            false => Ok(None),
        }
    }

    fn open_camera(&mut self, job: &Job, pieces: &Pieces) -> Result<Option<(u32, u32)>, Trouble> {
        let (sources, pieces) = (self.sources.clone(), pieces.clone());
        let camera = job.devices.camera.clone();
        let open = move || sources.camera(camera.as_deref(), &pieces);
        let Some(eye) = if_allowed(&self.shared, open())? else {
            return Ok(None);
        };
        let size = (eye.width, eye.height);
        // All pictures of one video have the same size.
        let again = move || match open()? {
            eye if (eye.width, eye.height) == size => Ok(eye.opened),
            _ => Err(Trouble::Missing(Source::Camera)),
        };
        let camera = Device::new(Source::Camera, eye.opened, again);
        self.person.push(camera);
        Ok(Some(size))
    }

    /// Say it again and again. As long as the person seems to be away, nobody hears or sees them, and the computer may lock itself as
    /// usual. Everything is on again a moment after they are back.
    pub fn person_is_away(&mut self, is_away: bool) {
        if is_away {
            self.awake = None;
            for device in &mut self.person {
                device.on = None;
            }
            return;
        }
        self.awake.get_or_insert_with(|| self.sources.stay_awake());
        for device in self.person.iter_mut().filter(|it| it.on.is_none()) {
            device.open_again(&self.shared, Duration::ZERO);
        }
    }

    /// This one gives nothing any more. Somebody may plug it in again. The microphone knows that itself.
    pub fn lost(&mut self, source: Source) {
        let is_camera = |it: &&mut Device| source == Source::Camera && it.source == source;
        if let Some(camera) = self.person.iter_mut().find(is_camera) {
            camera.losses += 1;
            if camera.losses < LOSSES {
                camera.open_again(&self.shared, AGAIN);
            }
        }
    }

    /// Nothing comes any more.
    pub fn close(&mut self) {
        self.others.clear();
        self.person.clear();
        (self.awake, self.watch) = (None, None);
    }
}

impl Device {
    fn new(
        source: Source,
        on: Opened,
        open: impl Fn() -> Result<Opened, Trouble> + Send + Sync + 'static,
    ) -> Device {
        Device {
            source,
            open: Arc::new(open),
            on: Some(on),
            losses: 0,
        }
    }

    /// On a thread of its own, because it can take some seconds, and until it works. The thread keeps it on.
    fn open_again(&mut self, shared: &Arc<Shared>, mut wait: Duration) {
        self.on = None;
        let (source, open, tell) = (self.source, self.open.clone(), shared.clone());
        let (end, ended) = channel::<()>();
        let work = move || {
            while ended.recv_timeout(wait) == Err(RecvTimeoutError::Timeout) {
                match open() {
                    Ok(_on) => {
                        tell.find(source, back(source).into());
                        let _ = ended.recv(); // nothing is ever sent there
                        return;
                    }
                    Err(why) => tell.lose(source, why.to_string()),
                }
                wait = AGAIN;
            }
        };
        let thread = thread::Builder::new().name("recording again".into());
        match thread.spawn(work) {
            Ok(_) => self.on = Some(Box::new(end)),
            Err(why) => shared.lose(source, why.to_string()),
        }
    }
}

fn back(source: Source) -> &'static str {
    match source {
        Source::Camera => "The camera is recorded again",
        _ => "Your voice is recorded again",
    }
}

/// Nothing if the person has not allowed it, and then they are told.
fn if_allowed<T>(shared: &Shared, opened: Result<T, Trouble>) -> Result<Option<T>, Trouble> {
    match opened {
        Err(Trouble::NotAllowed(source)) => {
            shared.lose(source, Trouble::NotAllowed(source).to_string());
            Ok(None)
        }
        opened => opened.map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::Devices;
    use crate::film::made_up::MadeUp;
    use openctrl_core::film::With;
    use openctrl_core::safety::Rules;
    use openctrl_core::screen::Signal;
    use std::time::Instant;

    const BOTH: [Source; 2] = [Source::Voice, Source::Camera];

    fn wait_for(what: impl Fn() -> bool) {
        let since = Instant::now();
        while !what() {
            assert!(since.elapsed() < Duration::from_secs(60), "it never came");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Or a pause that somebody forgot has the microphone and the camera on for an hour, and the computer never locks itself.
    #[test]
    fn nobody_is_heard_or_seen_while_they_are_away() {
        let with = With {
            my_voice: true,
            computer: true,
            camera: true,
            pointer: true,
        };
        let job = Job {
            what: What::Front,
            with,
            devices: Devices::default(),
            among: Default::default(), // nothing is written here
        };
        let signal = Signal::default();
        let shared = Shared::new(with, &Rules::default(), Duration::ZERO, &signal);
        let (pieces, shared) = (Pieces::new(shared.clock), Arc::new(shared));
        let made_up = MadeUp::default();
        let sources: Arc<dyn Sources> = Arc::new(made_up.clone());
        let mut beside = Beside::new(&shared, &sources, &pieces).unwrap();
        assert!(made_up.stays_awake() && made_up.on().is_empty());
        beside.open(&job, &pieces).unwrap();
        for _ in 0..2 {
            beside.person_is_away(false);
            assert!(made_up.stays_awake());
            wait_for(|| made_up.on() == BOTH);
            beside.person_is_away(true);
            assert!(!made_up.stays_awake());
            wait_for(|| made_up.on().is_empty());
        }
        beside.person_is_away(false);
        beside.close();
        wait_for(|| made_up.on().is_empty());
        assert!(!made_up.stays_awake());
        let notes = shared.state().notes;
        assert!(notes.is_empty(), "nothing was lost: {notes:?}");
    }
}
