//! The engine for the large models with the real English one, in a real helper. Nothing here runs by itself, because the model
//! is 463 MB:
//!
//!     export OPENCTRL_SPEECH_FOLDER=FOLDER
//!     cargo test -p openctrl-speech --features engine --test engine -- --ignored --nocapture
//!
//! The model is loaded into FOLDER if it is not there. The voice of the system reads a sentence into a file, so nothing is
//! heard. Prints how long it took.
#![cfg(feature = "engine")]

mod sounds;

use openctrl_speech::{Cancel, Heard, Installed, Language, Model, Store};
use sounds::{AT_ONCE, recognize, speech, understands_a_clip_and_is_silent_when_nobody_speaks};
use std::path::PathBuf;
use std::{env, fs};

fn folder() -> PathBuf {
    let folder = env::var_os("OPENCTRL_SPEECH_FOLDER");
    folder
        .expect("OPENCTRL_SPEECH_FOLDER says where the model is")
        .into()
}

#[test]
#[ignore = "needs the model"]
fn the_large_english_model_understands_a_clip_and_is_silent_when_nobody_speaks() {
    let store = Store::new(folder());
    let model = Model::from_id("english-1").unwrap();
    let model = store.load(model, &Cancel::default(), &mut |_| {}).unwrap();
    understands_a_clip_and_is_silent_when_nobody_speaks(&model, &folder().join("clip.wav"));
    loads_from_a_folder_with_a_name_in_another_script(&model);
}

/// On Windows the name of a person is often part of the path, with letters that no old program expects.
fn loads_from_a_folder_with_a_name_in_another_script(place: &Installed) {
    let parent = folder().join("Größe हिंदी 名前");
    fs::create_dir_all(&parent).unwrap();
    // Moved and not copied, because it is large.
    let other = parent.join("english-1");
    fs::rename(place.folder(), &other).unwrap();
    let store = Store::new(&parent);
    let model = store.installed(place.model());
    let english = Language::read("en-US").unwrap();
    let result = model.map(|model| recognize(&speech(), &model, english, &[0.0; 1600], AT_ONCE).0);
    fs::rename(&other, place.folder()).unwrap();
    fs::remove_dir(&parent).unwrap();
    assert_eq!(result.unwrap(), [Heard::Ready, Heard::Final(String::new())]);
}
