//! Loads and checks the libraries that a build with the feature "engine" needs, and prints the folder they are in:
//!
//!     export SHERPA_ONNX_LIB_DIR="$(cargo run -p openctrl-speech --example engine-files -- FOLDER)"
//!     cargo build -p openctrl-speech --features engine
//!
//! They stay in FOLDER, so the second time it loads nothing.

use openctrl_speech::load_engine_files;
use std::path::absolute;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let Some(folder) = env::args_os().nth(1) else {
        eprintln!("Say into which folder.");
        return ExitCode::FAILURE;
    };
    let folder = fs::create_dir_all(&folder).and_then(|()| absolute(&folder));
    let Ok(folder) = folder else {
        eprintln!("This folder cannot be used.");
        return ExitCode::FAILURE;
    };
    match load_engine_files(&folder, (env::consts::OS, env::consts::ARCH)) {
        Ok(place) => {
            println!("{}", place.display());
            ExitCode::SUCCESS
        }
        Err(trouble) => {
            eprintln!("The libraries of the engine could not be loaded: {trouble:?}");
            ExitCode::FAILURE
        }
    }
}
