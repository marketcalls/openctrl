//! Measures how well a video plays in a window on this computer. It makes a video of its own, plays it without any sound in a window
//! that does not take the keyboard, says what it took, and deletes the video.
//!
//! cargo run --release -p openctrl-desktop --example play-video [SECONDS]

// Linux has no part for videos yet.
#![cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(unused))]

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod made;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod shown;
#[cfg(target_os = "macos")]
mod surfaces;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod used;

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn main() -> Result<(), openctrl_desktop::video::Trouble> {
    use std::{env, fs, process, time::Duration, time::Instant};
    let words: Vec<String> = env::args().skip(1).collect();
    let seconds = words.iter().find_map(|it| it.parse().ok()).unwrap_or(30);
    let as_surfaces = words.iter().any(|it| it == "surfaces");
    let file = env::temp_dir().join(format!("openctrl trial {}.mp4", process::id()));
    let began = Instant::now();
    let done = made::make(&file, Duration::from_secs(seconds.clamp(1, 600)));
    let size = fs::metadata(&file).map_or(0, |it| it.len()) / 1_000;
    println!("made in {:.1?}, {size} kB", began.elapsed());
    if done.is_err() {
        let _ = fs::remove_file(&file); // there may be none
        return done;
    }
    // On a Mac the program ends with its window, so the file is deleted there.
    shown::show(&file, as_surfaces);
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn main() {}
