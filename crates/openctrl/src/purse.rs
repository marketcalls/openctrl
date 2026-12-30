//! What the AI has cost today, by the service's published prices. It outlives a restart, or the daily limit would mean little.

use crate::home;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Purse {
    file: PathBuf,
}

impl Purse {
    pub fn new(folder: &Path) -> Purse {
        Purse {
            file: folder.join("spent-today.json"),
        }
    }

    pub fn today(&self) -> f64 {
        self.on(&today())
    }

    pub fn add(&self, dollars: f64) {
        self.add_on(&today(), dollars);
    }

    fn on(&self, day: &str) -> f64 {
        let text = fs::read_to_string(&self.file).unwrap_or_default();
        let kept: Value = serde_json::from_str(&text).unwrap_or_default();
        let dollars = kept["dollars"].as_f64().filter(|_| kept["day"] == day);
        dollars.unwrap_or_default()
    }

    /// Less than nothing takes back what an estimate had too much. That can be from the day before.
    fn add_on(&self, day: &str, dollars: f64) {
        let dollars = (self.on(day) + dollars).max(0.0);
        let kept = json!({ "day": day, "dollars": dollars });
        // If the disk is full, the limit for a single command still holds.
        let _ = home::replace(&self.file, &kept.to_string());
    }
}

/// Where the person is, such as "2026-12-28".
fn today() -> String {
    jiff::Zoned::now().date().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ops::Deref;

    /// A purse in a folder of its own, which is gone at the end.
    struct Own {
        folder: PathBuf,
        purse: Purse,
    }

    fn purse(name: &str) -> Own {
        let folder = format!("openctrl-test-{}-purse-{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let purse = Purse::new(&folder.join("new"));
        Own { folder, purse }
    }

    impl Deref for Own {
        type Target = Purse;

        fn deref(&self) -> &Purse {
            &self.purse
        }
    }

    impl Drop for Own {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.folder);
        }
    }

    /// Other tests make one in a folder that is not theirs, such as the one for everything temporary.
    #[test]
    fn a_purse_that_is_gone_has_deleted_nothing() {
        let around =
            std::env::temp_dir().join(format!("openctrl-test-{}-gone", std::process::id()));
        fs::create_dir_all(&around).unwrap();
        let of_somebody_else = around.join("theirs");
        fs::write(&of_somebody_else, "").unwrap();
        drop(Purse::new(&around.join("openctrl")));
        let is_there = of_somebody_else.exists();
        let _ = fs::remove_dir_all(&around);
        assert!(is_there);
    }

    /// Both days are long gone, so neither can be today.
    #[test]
    fn a_day_adds_up_and_the_next_one_begins_at_zero() {
        let purse = purse("days");
        assert_eq!(purse.on("2026-01-01"), 0.0);
        purse.add_on("2026-01-01", 0.25);
        purse.add_on("2026-01-01", 0.5);
        // Another start of the app reads the same.
        assert_eq!(purse.on("2026-01-01"), 0.75);
        assert_eq!(purse.on("2026-01-02"), 0.0);
        purse.add_on("2026-01-02", 0.125);
        assert_eq!(purse.on("2026-01-02"), 0.125);
        purse.add(1.0);
        assert_eq!(purse.today(), 1.0);
    }

    /// openctrl can quit at any moment, also while it writes. Half a file would count as nothing.
    #[test]
    fn the_file_is_whole_at_any_moment() {
        let purse = purse("whole");
        purse.add_on("2020-01-01", 0.5);
        let before = purse.file.with_file_name("before");
        fs::hard_link(&purse.file, &before).unwrap();
        purse.add_on("2020-01-01", 0.25);
        let before = fs::read_to_string(before).unwrap();
        assert!(before.contains("0.5"), "it was written over: {before}");
        assert_eq!(purse.on("2020-01-01"), 0.75);
    }

    /// An estimate from before midnight can turn out too high after it.
    #[test]
    fn a_day_never_costs_less_than_nothing() {
        let purse = purse("less");
        purse.add_on("2020-01-01", 0.5);
        purse.add_on("2020-01-02", -0.25);
        assert_eq!(purse.on("2020-01-02"), 0.0);
        purse.add_on("2020-01-02", 0.5);
        assert_eq!(purse.on("2020-01-02"), 0.5);
    }

    #[test]
    fn a_damaged_file_is_no_reason_to_stop() {
        let purse = purse("damaged");
        fs::create_dir_all(purse.file.parent().unwrap()).unwrap();
        for text in ["", "{", "[1]", r#"{"day":"2020-01-01","dollars":"many"}"#] {
            fs::write(&purse.file, text).unwrap();
            assert_eq!(purse.on("2020-01-01"), 0.0);
        }
        purse.add_on("2020-01-01", 0.5);
        assert_eq!(purse.on("2020-01-01"), 0.5);
    }
}
