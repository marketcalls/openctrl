//! Measures openctrl on this computer and prints a table.

#[cfg(target_os = "macos")]
fn main() -> std::io::Result<()> {
    use openctrl_bench::step1::{HEADER, measure};
    use std::path::Path;
    use std::time::Duration;

    let words: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let ["step1", openctrl, test_app, way, seconds] = words[..] else {
        eprintln!("Use: openctrl-bench step1 OPENCTRL TEST_APP keep|close SECONDS_TO_MEASURE");
        std::process::exit(2);
    };
    let seconds = seconds.parse().map_err(std::io::Error::other)?;
    let sample = Duration::from_secs(seconds);
    let run = measure(Path::new(openctrl), Path::new(test_app), way, sample)?;
    println!("{HEADER}\n{run}");
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("The benchmark runs only on macOS so far.");
}
