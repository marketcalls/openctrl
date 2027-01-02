//! Tests that the pages in `docs` say what the code does. People and coding agents work with them without looking at the code.

mod said;

use crate::preset::Way;
use crate::safety::{Slides, slides_ordered};
use crate::settings::Settings;
use crate::slides;
use crate::steps;
use crate::{AboutMode, Mode, Wish, about_mode};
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
    let offered = steps::list_of_actions(true);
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

/// People say these sentences as they stand there. Each has to count as an order, or the AI may answer with an outline, and a page that
/// was read before could hold the slides back.
#[test]
fn every_sentence_of_the_page_about_presentations_orders_slides() {
    let text = page("guide/presentations.md");
    for (heading, ordered) in [
        ("## Make one", Slides::Makes),
        ("## Change it", Slides::Changes),
    ] {
        let sentences = quoted(&text, heading);
        assert!(sentences.len() > 6, "{heading}");
        for said in sentences {
            assert_eq!(slides_ordered(&said), ordered, "{said}");
        }
    }
}

#[test]
fn every_sentence_of_the_page_about_both_modes_does_what_it_says() {
    let text = page("reference/commands.md");
    let start = text.find("\n## YOLO mode and safe mode\n").unwrap();
    let part = text[start + 1..].split("\n## ").next().unwrap();
    let all_mean = |cell: &str, expected: Option<AboutMode>| {
        let sentences: Vec<_> = cell.split('"').skip(1).step_by(2).collect();
        for said in &sentences {
            let said = said.replace('\n', " ");
            assert_eq!(about_mode(&Wish::spoken(&said, None)), expected, "{said}");
        }
        sentences.len()
    };
    let (yolo, safe) = (AboutMode::Set(Mode::Yolo), AboutMode::Set(Mode::Safe));
    let mut count = 0;
    for row in part.lines().filter(|it| it.starts_with("| ")) {
        let cells: Vec<_> = row.trim_matches('|').split(" | ").map(str::trim).collect();
        count += match cells[..] {
            [said, what] if what.starts_with("YOLO mode") => all_mean(said, Some(yolo)),
            [said, what] if what.starts_with("Safe mode") => all_mean(said, Some(safe)),
            [said, what] if what.starts_with("Nothing changes") => {
                all_mean(said, Some(AboutMode::Which))
            }
            [said, what] if what.starts_with("Not clear enough") => {
                all_mean(said, Some(AboutMode::Unclear))
            }
            [_, starts, asks, which] => {
                all_mean(starts, Some(yolo))
                    + all_mean(asks, Some(safe))
                    + all_mean(which, Some(AboutMode::Which))
            }
            _ => 0, // what openctrl answers
        };
    }
    assert!(count > 60, "{count}");
    let others = part.split("These go to your AI").nth(1).unwrap();
    assert!(all_mean(others.split("\n- ").next().unwrap(), None) > 4);
}

#[test]
fn every_sentence_of_that_page_takes_back_or_brings_back() {
    let text = page("guide/presentations.md");
    let start = text.find("\n## Take it back\n").unwrap();
    let rows = text[start..].lines().filter(|it| it.starts_with("| \""));
    let rows: Vec<_> = rows.take(2).collect();
    for (row, is_meant) in rows.iter().zip([slides::goes_back, slides::comes_back]) {
        let said = row
            .split(" | ")
            .next()
            .unwrap()
            .split('"')
            .skip(1)
            .step_by(2);
        let said: Vec<_> = said.collect();
        assert!(said.len() > 3, "{row}");
        for said in said {
            assert!(is_meant(&Wish::spoken(said, None)), "{said}");
        }
    }
}

/// The words in quotes at the beginning of the rows of the first table below this heading.
fn quoted(text: &str, heading: &str) -> Vec<String> {
    let start = text.find(&format!("\n{heading}\n")).expect(heading);
    let lines = text[start..].lines().skip_while(|it| !it.starts_with('|'));
    let table = lines.take_while(|it| it.starts_with('|'));
    let said = |line: &str| Some(line.strip_prefix("| \"")?.split('"').next()?.to_owned());
    table.filter_map(said).collect()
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

/// What stands in bold at the beginning of a point below this heading, without the sign behind it.
fn bold_points(text: &str, heading: &str) -> Vec<String> {
    let start = text.find(&format!("\n{heading}\n")).expect(heading) + 1;
    let part = text[start..].split("\n## ").next().unwrap();
    let bold = |line: &str| Some(line.strip_prefix("- **")?.split("**").next()?.to_owned());
    let names = part.lines().filter_map(bold);
    names
        .map(|name| name.trim_end_matches(['.', ',']).to_owned())
        .collect()
}

/// The signs directly above a function, such as `#[test]`, for every function with this name.
fn signs_above(code: &str, name: &str) -> Vec<String> {
    let lines: Vec<_> = code.lines().map(str::trim).collect();
    let begins = format!("fn {name}(");
    let here = (0..lines.len()).filter(|at| lines[*at].starts_with(&begins));
    let above = |at: usize| {
        let signs = lines[..at].iter().rev();
        let signs = signs.take_while(|it| it.starts_with("#[") || it.starts_with("//"));
        signs.copied().collect::<Vec<_>>().join("\n")
    };
    here.map(above).collect()
}

/// Whether these signs stand above a test that is switched on. Those with a pretend window have a sign of their own.
fn runs(signs: &str) -> bool {
    let is_test = signs.contains("#[test]") || signs.contains("#[gpui::test");
    is_test && !signs.contains("#[ignore")
}

fn all_code(folder: PathBuf, code: &mut Vec<String>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all_code(path, code);
        } else if path.extension().is_some_and(|it| it == "rs") {
            code.push(fs::read_to_string(path).unwrap());
        }
    }
}

/// The owner does not want to say anything twice. So no order gets lost, and neither does a test that holds one.
#[test]
fn every_order_of_the_owner_has_the_tests_that_it_names() {
    let text = page("design/orders.md");
    let rows = text.lines().filter(|it| it.starts_with("| ")).skip(1);
    let cells = |line: &str| -> Vec<String> {
        let cells = line.trim_matches('|').split('|');
        cells.map(|cell| cell.trim().to_owned()).collect()
    };
    let rows: Vec<_> = rows.map(cells).collect();
    let mut orders: Vec<_> = rows.iter().map(|row| row[0].clone()).collect();
    orders.dedup();
    let rules = page("../CLAUDE.md");
    let said = bold_points(&rules, "## What the owner has ordered");
    assert!(said.len() > 5, "{said:?}");
    assert_eq!(orders, said, "both pages have the same orders");

    let mut code = Vec::new();
    all_code(docs().join("../crates"), &mut code);
    let mut named = 0;
    for row in &rows {
        let held_by = &row[2];
        if held_by == "open" || held_by.starts_with("not before ") {
            continue;
        }
        let tests: Vec<_> = held_by.split('`').skip(1).step_by(2).collect();
        assert!(!tests.is_empty(), "no test holds this: {row:?}");
        for test in tests {
            let signs: Vec<_> = code.iter().flat_map(|it| signs_above(it, test)).collect();
            assert!(
                signs.iter().any(|it| runs(it)),
                "{test} is gone or switched off"
            );
            named += 1;
        }
    }
    assert!(named > 3, "{named}");
}
