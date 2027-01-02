//! What openctrl did not finish before it ended the last time, because somebody closed it, or after a crash.

use super::Kit;
use openctrl_core::film::Recording;
use openctrl_desktop::film;
use openctrl_ui::{Pictures, Unfinished};

/// Each only once, and the newest last, because the person hears that one.
pub fn unfinished(kit: &Kit) -> Vec<Unfinished> {
    kit.store.trashes_what_was_deleted();
    let mut all = recordings(kit);
    let files = film::unfinished(kit.store.recordings().all());
    let files = files.into_iter().filter_map(|it| {
        let recording = it.recording.file_name()?.to_string_lossy();
        let of = kit.store.of_recording(&recording)?;
        Some(Unfinished::File { of, name: it.name })
    });
    // A recording that was cut short is worth more than a file that can be made again.
    let files: Vec<_> = files.collect();
    all.splice(0..0, files);
    all
}

/// Those that the library does not know yet.
fn recordings(kit: &Kit) -> Vec<Unfinished> {
    let all = Recording::all(kit.store.recordings().all());
    let new = all.iter().rev(); // the oldest first
    let new = new.filter(|it| kit.store.of_recording(&it.name()).is_none());
    let kept = new.filter_map(|it| {
        // One that nobody can read stays where it is. Another openctrl may be recording it at this moment.
        let recording = film::open(it.folder()).ok()?;
        let changes = recording.changes().ok()?;
        let id = kit.store.add_recording(&recording, &changes).ok()?;
        kit.store.small(&id);
        Some(Unfinished::Recording(id))
    });
    kept.collect()
}
