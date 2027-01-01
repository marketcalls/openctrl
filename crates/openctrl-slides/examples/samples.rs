//! Writes presentations with every layout in every set of colors into a folder, for people to open and look at:
//!
//! ```text
//! cargo run -p openctrl-slides --example samples -- FOLDER
//! ```
//!
//! A file with the same name is replaced.

#[path = "../src/tests/samples.rs"]
mod samples;

use openctrl_core::screen::Signal;
use openctrl_core::slides::Look;
use openctrl_picture::Letters;
use openctrl_slides::{PictureFile, make};
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let folder = PathBuf::from(std::env::args_os().nth(1).ok_or("Name a folder.")?);
    let letters = Letters::new();
    let river = samples::river().ok_or("The picture could not be drawn.")?;
    let picture = |name: &str| {
        (name == samples::RIVER).then(|| PictureFile {
            bytes: river.clone(),
            about: String::new(),
        })
    };
    for texts in samples::ALL {
        for look in Look::ALL {
            let made = make(
                &texts.presentation(look),
                &letters,
                &picture,
                &Signal::default(),
            )?;
            let name = format!("new-{}-{}.pptx", texts.language, look.word());
            std::fs::write(folder.join(&name), &made.bytes)?;
            let slides = made.presentation.slides.len();
            println!("{name}: {slides} slides, {} bytes", made.bytes.len());
        }
    }
    Ok(())
}
