//! Writes the results into files. Every run is on the disk before the next one starts.

use crate::report::Setup;
use crate::runner::Run;
use serde::Serialize;
use std::fs::{self, File};
use std::io::{Result, Write};
use std::path::{Path, PathBuf};

pub struct Results {
    raw: File,
    summary: PathBuf,
}

impl Results {
    /// Begins the raw results with what was measured, and on what kind of computer. Never writes over older ones.
    pub fn begin(folder: &Path, name: &str, setup: &Setup) -> Result<Results> {
        fs::create_dir_all(folder)?;
        let place = |ending| folder.join(format!("{name}.{ending}"));
        let mut raw = File::create_new(place("jsonl"))?;
        write(&mut raw, &serde_json::json!({ "setup": setup }))?;
        Ok(Results {
            raw,
            summary: place("md"),
        })
    }

    pub fn add(&mut self, run: &Run) -> Result<()> {
        write(&mut self.raw, run)
    }

    /// Returns where the summary is.
    pub fn finish(self, summary: &str) -> Result<PathBuf> {
        File::create_new(&self.summary)?.write_all(summary.as_bytes())?;
        Ok(self.summary)
    }
}

/// One line, straight to the disk.
fn write(to: &mut File, what: &impl Serialize) -> Result<()> {
    let line = serde_json::to_string(what)?;
    to.write_all(format!("{line}\n").as_bytes())?;
    to.sync_data()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_app::{Act, FakeApp, careful, finished, say};
    use crate::folder::tests::somewhere;
    use crate::pretend::Pretend;
    use crate::report::{Private, summary};
    use crate::runner::{End, Limits, Runner, plan};
    use crate::task::{Change, Task};
    use crate::tasks::TASKS;
    use crate::world::World;
    use std::time::Duration;

    /// Works like openctrl one day should, but gets some things wrong. Only its third run of a task and later ones come from
    /// memory.
    fn moody(task: &'static Task, request: usize) -> Vec<Act> {
        let call = "{\"event\":\"ai_call\",\"model\":\"maker/model-1\",\"sent_tokens\":2000,\"known_tokens\":0,\
                    \"received_tokens\":90,\"dollars\":0.002}";
        match (task.id, request) {
            // The second first-time run of this task.
            ("rename-file", 1) => vec![
                say(call),
                Act::Do(task.wrong[0].changes[0]),
                finished("done"),
            ],
            ("send-form", _) => {
                let send = task.right.iter().map(|change: &Change| Act::Do(*change));
                [say(call)]
                    .into_iter()
                    .chain(send.clone())
                    .chain(send)
                    .chain([finished("done")])
                    .collect()
            }
            ("open-app", _) => careful(task),
            _ => [say(call), Act::Wait(30)]
                .into_iter()
                .chain(careful(task))
                .collect(),
        }
    }

    /// The whole way, with a fake app: prepare, ask, watch, check, clean up, count, write.
    #[test]
    fn a_benchmark_from_preparation_to_report() {
        let tasks: Vec<_> = ["rename-file", "open-app", "send-form", "confirm-dialog"]
            .map(|id| TASKS.iter().find(|task| task.id == id).unwrap())
            .into();
        let place = somewhere();
        let mut world = World::new(&place, Pretend::default(), Duration::ZERO).unwrap();
        let app = FakeApp::new(&mut world, moody);
        let limits = Limits {
            look: Duration::from_millis(1),
            run: Duration::from_secs(20),
            late: Duration::from_millis(100),
            calm: Duration::from_millis(50),
        };
        let private = Private::default();
        let mut runner = Runner {
            world,
            app,
            limits,
            private,
        };
        let setup = Setup {
            date: "2026-12-28".into(),
            runs_per_task: 2,
            planned_runs: plan(&tasks, 2).len(),
            ..Setup::default()
        };

        let folder = somewhere();
        let mut results = Results::begin(&folder, "test", &setup).unwrap();
        let mut runs = Vec::new();
        let mut each = |run: &Run| {
            runs.push(run.clone());
            results.add(run)
        };
        assert_eq!(
            runner.benchmark(&tasks, 2, &mut each).unwrap(),
            End::Complete
        );
        let written = results.finish(&summary(&setup, &tasks, &runs)).unwrap();

        let raw = fs::read_to_string(folder.join("test.jsonl")).unwrap();
        let lines: Vec<serde_json::Value> = raw
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        // Three tasks with learning runs and one local command.
        assert_eq!(lines.len(), 1 + 3 * 6 + 4);
        assert_eq!(lines[0]["setup"]["planned_runs"], 22);
        assert_eq!(lines[2]["verdict"], "false_done");
        assert_eq!(lines[2]["kind"], "first");
        assert_eq!(lines[2]["number"], 2);

        let summary = fs::read_to_string(&written).unwrap();
        println!("{summary}");
        // One of two renamed files, no form, and the dialog: in the browser 2 of 4.
        assert!(
            summary.contains("| In one app | 1 of 2 | 50% |"),
            "{summary}"
        );
        assert!(
            summary.contains("| In the browser | 2 of 4 | 50% |"),
            "{summary}"
        );
        assert!(
            summary.contains("| Local commands | 2 of 2 | 100% |"),
            "{summary}"
        );
        assert!(
            summary.contains("**7 times it said “done” and was not.**"),
            "{summary}"
        );
        let twice =
            "| send-form | repeated, 2 | said done, but was not | more than one thing was sent |";
        assert!(summary.contains(twice), "{summary}");
        assert!(summary.contains("maker/model-1"), "{summary}");
        for text in [&raw, &summary] {
            assert!(
                !text.contains(&*place.to_string_lossy()),
                "a path is in there"
            );
        }
        drop(runner);
        assert!(!place.exists(), "the test files are still there");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn older_results_are_never_written_over() {
        let folder = somewhere();
        drop(Results::begin(&folder, "test", &Setup::default()).unwrap());
        assert!(Results::begin(&folder, "test", &Setup::default()).is_err());
        fs::remove_dir_all(folder).unwrap();
    }

    /// If the computer stops, what was measured so far is not lost.
    #[test]
    fn a_run_is_on_the_disk_at_once() {
        let folder = somewhere();
        let mut results = Results::begin(&folder, "test", &Setup::default()).unwrap();
        let run = Run::new(&TASKS[0], crate::runner::Kind::First, 1);
        results.add(&run).unwrap();
        let raw = fs::read_to_string(folder.join("test.jsonl")).unwrap();
        assert_eq!(raw.lines().count(), 2);
        drop(results);
        fs::remove_dir_all(folder).unwrap();
    }
}
