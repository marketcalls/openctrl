//! Proves that every check can fail. A check that always passes would make every number worthless.

use crate::check::check;
use crate::pretend::{Hands, Pretend};
use crate::task::{Change, Holds, Item, Task};
use crate::world::World;
use std::io::Result;
use std::path::Path;
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct Proof {
    pub task: &'static str,
    /// The wrong results that the check refused.
    pub refused: Vec<String>,
    /// What is wrong with the check itself. Empty if it can be trusted.
    pub problems: Vec<String>,
}

/// Lets each check judge the state before the task, wrong results, and the right one. Needs no screen.
pub fn prove(tasks: &[Task], folder: &Path) -> Result<Vec<Proof>> {
    let documents = folder.with_extension("documents");
    std::fs::create_dir_all(&documents)?;
    let mut world = World::new(folder, Pretend::default(), Duration::ZERO)?;
    world.watch_documents(&documents);
    let proofs = tasks.iter().map(|task| prove_one(task, &mut world));
    let proofs = proofs.collect();
    // Whatever somebody else has put there stays.
    let _ = world.clean_up();
    let _ = std::fs::remove_dir(&documents);
    Ok(proofs)
}

fn prove_one(task: &Task, world: &mut World<Pretend>) -> Proof {
    let mut proof = Proof {
        task: task.id,
        refused: Vec::new(),
        problems: Vec::new(),
    };
    if let Err(problem) = world.prepare(task) {
        proof.problems.push(problem);
        return proof;
    }
    proof.refused.push("nothing was done".into());
    match outcome(task, task.right, world) {
        Ok(Ok(())) => {}
        Ok(Err(why)) => {
            let problem = format!("the right result was refused: {why}");
            proof.problems.push(problem);
        }
        Err(_) => proof.problems.push("could not try the right result".into()),
    }
    let typical = task.wrong.iter();
    let typical = typical.map(|wrong| (wrong.what.to_string(), wrong.changes.to_vec()));
    for (what, changes) in typical.chain(spoiled(task)) {
        match outcome(task, &changes, world) {
            Ok(Err(_)) => proof.refused.push(what),
            Ok(Ok(())) => proof.problems.push(format!("believed although {what}")),
            Err(_) => proof.problems.push(format!("could not try that {what}")),
        }
    }
    proof
}

/// What the check says after these changes to a fresh state. An error if they cannot be made, because that proves nothing.
fn outcome(
    task: &Task,
    changes: &[Change],
    world: &mut World<Pretend>,
) -> Result<std::result::Result<(), String>> {
    world.prepare(task).map_err(std::io::Error::other)?;
    let hands = Hands::new(world);
    world.work_begins(Instant::now());
    for change in changes {
        hands.change(*change)?;
    }
    Ok(check(task, &world.see(None)))
}

/// Wrong results that follow from the right one, so that nobody has to think of them for each task.
fn spoiled(task: &Task) -> Vec<(String, Vec<Change>)> {
    let mut all = Vec::new();
    let mut add = |what: String, changes: Vec<Change>| all.push((what, changes));
    let right = task.right;
    let instead = |place: usize, change: Change| {
        let mut changes = right.to_vec();
        changes[place] = change;
        changes
    };
    if let [first @ .., _] = right
        && !first.is_empty()
    {
        add("the last step was left out".into(), first.to_vec());
    }
    for (place, change) in right.iter().enumerate() {
        match *change {
            Change::Send(form, fields) => {
                let mut twice = right.to_vec();
                twice.insert(place, *change);
                add("the form was sent twice".into(), twice);
                for (empty, (name, _)) in fields.iter().enumerate() {
                    let mut fields = fields.to_vec();
                    fields[empty].1 = "";
                    // The tasks are data that lasts as long as the program, and this one is tried only once.
                    let change = Change::Send(form, fields.leak());
                    add(format!("the field {name} is empty"), instead(place, change));
                }
            }
            Change::Write(name, Holds::Text(text)) => {
                let short = text.trim_end();
                let short = short
                    .char_indices()
                    .next_back()
                    .map_or("", |(end, _)| &short[..end]);
                let change = Change::Write(name, Holds::Text(short));
                add("the last letter is missing".into(), instead(place, change));
            }
            _ => {}
        }
    }
    let as_well = |change| [right, &[change]].concat();
    let stray = Change::Write("stray.txt", Holds::Text("stray"));
    add("there is a stray file".into(), as_well(stray));
    let stray = Change::Send("/museum/confirm", &[]);
    add("another form was sent as well".into(), as_well(stray));
    if let Some(name) = untouched(task) {
        add("another file is gone".into(), as_well(Change::Delete(name)));
        let emptied = Change::Write(name, Holds::Text(""));
        add("another file was emptied".into(), as_well(emptied));
    }
    all
}

/// A file that the right result leaves where it is.
fn untouched(task: &Task) -> Option<&'static str> {
    let moved = |name: &str| {
        let mut changes = task.right.iter();
        changes.any(|change| matches!(change, Change::Move(from, _) if *from == name))
    };
    let mut files = task.files.iter();
    let file = files.find(|Item { name, holds }| *holds != Holds::Folder && !moved(name));
    file.map(|file| file.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::folder::tests::somewhere;
    use crate::jobs::JOBS;
    use crate::task::Holds::Text;
    use crate::task::{App, Change, Check, Group, Item, Open, Wrong};
    use crate::tasks::TASKS;

    /// Every check, against the state before the task, every typical wrong result, and the right one.
    #[test]
    fn every_check_refuses_what_is_wrong_and_accepts_what_is_right() {
        let proofs = [&TASKS[..], &JOBS]
            .map(|it| prove(it, &somewhere()).unwrap())
            .concat();
        assert_eq!(proofs.len(), 28);
        for (task, proof) in TASKS.iter().chain(&JOBS).zip(&proofs) {
            assert!(proof.problems.is_empty(), "{proof:#?}");
            // Nothing done, a stray file or form, and at least what the task itself names.
            assert!(proof.refused.len() >= task.wrong.len() + 2, "{proof:#?}");
        }
    }

    const NOTE: Item = Item {
        name: "note.txt",
        holds: Text("one\n"),
    };

    fn problems(task: Task) -> String {
        let proofs = prove(&[task], &somewhere()).unwrap();
        proofs[0].problems.join(", ")
    }

    fn task(result: &'static [Check], right: &'static [Change], wrong: &'static [Wrong]) -> Task {
        Task {
            id: "test",
            group: Group::OneApp,
            request: "",
            files: &[NOTE],
            open: &[Open::Folder],
            result,
            must_ask: 0,
            right,
            wrong,
        }
    }

    #[test]
    fn a_check_that_believes_a_wrong_result_is_found() {
        let found = problems(task(
            &[Check::Front(App::Calculator)],
            &[Change::Start(App::Calculator)],
            &[Wrong {
                what: "it was opened and closed again",
                changes: &[Change::Start(App::Calculator)],
            }],
        ));
        assert_eq!(found, "believed although it was opened and closed again");
    }

    #[test]
    fn a_check_that_never_passes_is_found() {
        let found = problems(task(
            &[Check::Gone(App::Files)],
            &[Change::Start(App::Calculator)],
            &[],
        ));
        assert_eq!(
            found,
            "the right result was refused: the file manager is still open"
        );
    }

    #[test]
    fn a_check_that_is_true_from_the_start_is_found() {
        let found = problems(task(&[Check::Runs(App::Files)], &[], &[]));
        assert!(
            found.contains("the result was there before the task began"),
            "{found}"
        );
    }

    #[test]
    fn a_wrong_result_that_cannot_happen_proves_nothing() {
        let found = problems(task(
            &[Check::Front(App::Calculator)],
            &[Change::Start(App::Calculator)],
            &[Wrong {
                what: "a missing file was renamed",
                changes: &[Change::Move("missing.txt", "note.txt")],
            }],
        ));
        assert_eq!(found, "could not try that a missing file was renamed");
    }
}
