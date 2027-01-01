//! Tests that the pages in `docs` say what the code does. People and coding agents work with them without looking at the code.

use crate::preset::Way;
use crate::settings::Settings;
use crate::steps;
use serde_json::{Value, json};
use std::fs;
use std::path::PathBuf;

const FOLDERS: [&str; 3] = ["guide", "reference", "developers"];

fn docs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs")
}

fn page(name: &str) -> String {
    let text = fs::read_to_string(docs().join(name));
    // Git may give the lines another end on Windows.
    text.expect(name).replace("\r\n", "\n")
}

/// Every example of a page, as it stands there.
fn examples(text: &str) -> Vec<Value> {
    let parts = text.split("```json\n").skip(1);
    let read = |part: &str| {
        let example = part.split("```").next().unwrap();
        serde_json::from_str(example).unwrap_or_else(|why| panic!("{why}: {example}"))
    };
    parts.map(read).collect()
}

/// The names that stand first in the rows of the first table below this heading.
fn rows(text: &str, heading: &str) -> Vec<String> {
    let start = text.find(&format!("\n{heading}\n")).expect(heading);
    let lines = text[start..].lines().skip_while(|it| !it.starts_with('|'));
    let table = lines.take_while(|it| it.starts_with('|'));
    let first = |line: &str| Some(line.strip_prefix("| `")?.split('`').next()?.to_owned());
    table.filter_map(first).collect()
}

fn names(object: &Value) -> Vec<String> {
    object.as_object().unwrap().keys().cloned().collect()
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

#[test]
fn every_example_of_a_step_is_understood() {
    let mut steps = 0;
    for example in examples(&page("reference/steps.md")) {
        let list = match example {
            Value::Array(list) => list,
            one => vec![one],
        };
        for step in list {
            assert!(steps::read_step(&step).is_some(), "{step}");
            steps += 1;
        }
    }
    assert!(steps > 20, "{steps}");
}

#[test]
fn every_step_for_a_coding_agent_has_its_part() {
    let text = page("reference/steps.md");
    let offered = steps::list_of_actions();
    let kinds = offered["items"]["anyOf"].as_array().unwrap();
    assert!(kinds.len() > 15);
    for kind in kinds {
        let name = kind["properties"]["do"]["enum"][0].as_str().unwrap();
        assert!(text.contains(&format!("\n### {name}\n")), "{name}");
    }
}

#[test]
fn the_page_about_the_settings_file_has_every_entry() {
    let text = page("reference/settings-file.md");
    let first: Value = serde_json::from_str(&Settings::default().write()).unwrap();
    assert_eq!(sorted(rows(&text, "## All keys")), sorted(names(&first)));
    assert_eq!(
        sorted(rows(&text, "### Inside `speech`")),
        sorted(names(&first["speech"]))
    );
    let way = serde_json::to_value(Way::default()).unwrap();
    let heading = "### A way of taking pictures";
    assert_eq!(sorted(rows(&text, heading)), sorted(names(&way)));
}

#[test]
fn every_example_of_the_settings_file_is_read_without_damage() {
    let first: Value = serde_json::from_str(&Settings::default().write()).unwrap();
    let mut complete = 0;
    for example in examples(&page("reference/settings-file.md")) {
        let whole = match example.get("provider") {
            Some(_) => json!({ "ai": example }),
            None => example,
        };
        let (settings, damaged) = Settings::read(&whole.to_string());
        assert_eq!(damaged, Vec::<String>::new(), "{whole}");
        let written: Value = serde_json::from_str(&settings.write()).unwrap();
        for (name, value) in whole.as_object().unwrap() {
            assert_eq!(&written[name], value, "{name}");
        }
        complete += usize::from(names(&whole) == names(&first));
    }
    assert_eq!(complete, 1);
}

#[test]
fn both_lists_of_pages_name_every_page() {
    let (lists, root) = ([page("README.md"), page("llms.txt")], docs());
    for folder in FOLDERS {
        let files = fs::read_dir(root.join(folder)).unwrap();
        let files: Vec<_> = files.map(|it| it.unwrap().file_name()).collect();
        assert!(files.len() > 5, "{folder}");
        for file in files {
            let name = format!("{folder}/{}", file.to_str().unwrap());
            assert!(lists.iter().all(|it| it.contains(&name)), "{name}");
        }
    }
}
