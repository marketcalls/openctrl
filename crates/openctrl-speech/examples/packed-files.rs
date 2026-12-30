//! Loads and checks what the app brings along to understand speech, a model of 32 MB and a detector of 2 MB:
//!
//!     cargo run -p openctrl-speech --example packed-files -- target/tools/speech
//!
//! That is the folder where a build for trying things looks for them, and scripts/bundle-macos.sh takes them from there. They
//! stay in it, so the second time this only checks them.

use openctrl_speech::load_packed_files;
use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let Some(folder) = env::args_os().nth(1) else {
        eprintln!("Say into which folder.");
        return ExitCode::FAILURE;
    };
    let folder = Path::new(&folder);
    if fs::create_dir_all(folder).is_err() {
        eprintln!("This folder cannot be used.");
        return ExitCode::FAILURE;
    }
    match load_packed_files(folder) {
        Ok(()) => ExitCode::SUCCESS,
        Err(trouble) => {
            eprintln!("The files that the app brings along could not be loaded: {trouble:?}");
            ExitCode::FAILURE
        }
    }
}
