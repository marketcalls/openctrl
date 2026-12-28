//! Lets the engine into a build only if its libraries are the ones we know. The crate "sherpa-onnx" would load them itself
//! and check nothing.

#[path = "src/engine_files.rs"]
#[allow(dead_code)] // where they are loaded from
mod engine_files;

use engine_files::{ENGINE_FILES, wrong};
use std::env;
use std::path::PathBuf;

const HOW: &str = "Run \"cargo run -p openctrl-speech --example engine-files -- FOLDER\", and build with \
                   SHERPA_ONNX_LIB_DIR set to the folder that it prints.";

fn main() {
    println!("cargo::rerun-if-changed=src/engine_files.rs");
    println!("cargo::rerun-if-env-changed=SHERPA_ONNX_LIB_DIR");
    if env::var_os("CARGO_FEATURE_ENGINE").is_some()
        && let Err(problem) = check()
    {
        println!("cargo::error={problem}");
    }
}

fn check() -> Result<(), String> {
    let of_target = |name: &str| env::var(format!("CARGO_CFG_TARGET_{name}")).unwrap_or_default();
    let (os, arch) = (of_target("OS"), of_target("ARCH"));
    let mut known = ENGINE_FILES.iter();
    let files = known
        .find(|files| files.target == (os.as_str(), arch.as_str()))
        .ok_or_else(|| format!("The feature \"engine\" is not made for {os} on {arch} yet."))?;
    if os == "windows"
        && !of_target("FEATURE")
            .split(',')
            .any(|one| one == "crt-static")
    {
        return Err(
            "On Windows the engine needs RUSTFLAGS=\"-C target-feature=+crt-static\".".into(),
        );
    }
    let folder = env::var_os("SHERPA_ONNX_LIB_DIR").map(PathBuf::from);
    // Another build script reads the same setting from another folder.
    let folder = folder
        .filter(|folder| folder.is_absolute())
        .ok_or_else(|| format!("The libraries of the engine were not checked. {HOW}"))?;
    for (name, _) in &files.files {
        println!("cargo::rerun-if-changed={}", folder.join(name).display());
    }
    match wrong(files, &folder) {
        Some(name) => Err(format!("{name} is missing or not the one we know. {HOW}")),
        None => Ok(()),
    }
}
