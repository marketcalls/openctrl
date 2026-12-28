//! What the AI has cost today, by the service's published prices. It outlives a restart, or the daily limit would mean little.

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

    fn add_on(&self, day: &str, dollars: f64) {
        let kept = json!({ "day": day, "dollars": self.on(day) + dollars });
        if let Some(folder) = self.file.parent() {
            let _ = fs::create_dir_all(folder);
        }
        // If the disk is full, the limit for a single command still holds.
        let _ = fs::write(&self.file, kept.to_string());
    }
}

/// Where the person is, such as "2026-12-28".
fn today() -> String {
    jiff::Zoned::now().date().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn purse(name: &str) -> Purse {
        let folder = format!("openctrl-test-{}-purse-{name}", std::process::id());
        Purse::new(&std::env::temp_dir().join(folder).join("new"))
    }

    impl Drop for Purse {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.file.ancestors().nth(2).unwrap());
        }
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

    #[test]
    fn a_damaged_file_is_no_reason_to_stop() {
        let purse = purse("damaged");
        fs::create_dir_all(purse.file.parent().unwrap()).unwrap();
        for text in ["", "{", "[1]", r#"{"day":"2026-12-28","dollars":"many"}"#] {
            fs::write(&purse.file, text).unwrap();
            assert_eq!(purse.on("2026-12-28"), 0.0);
        }
        purse.add_on("2026-12-28", 0.5);
        assert_eq!(purse.on("2026-12-28"), 0.5);
    }
}
