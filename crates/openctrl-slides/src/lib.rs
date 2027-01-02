//! Turns a presentation into a file of the kind `.pptx`, which every presentation app opens and changes. Knows no system, writes
//! nothing to the disk and asks nobody: it gets the content and gives back the bytes.
//!
//! The way of a presentation through this crate:
//!
//! 1. `clean` takes out what the file cannot hold.
//! 2. `writing` finds out in which scripts and languages it is written.
//! 3. `place` gives every text its place and its size, and makes two slides of one that is too long.
//! 4. `file` writes that down and packs it.
//!
//! How it looks stands in [`openctrl_core::slides::look`], and only there.
//!
//! `seen` goes the other way, and only to compare: whether a file still shows what openctrl wrote.

mod clean;
mod divide;
mod file;
mod fonts;
mod layout;
mod measure;
mod picture;
mod place;
mod role;
mod script;
mod seen;
#[cfg(test)]
mod tests;
mod writing;

use file::{ToWrite, TooLarge};
use fonts::Fonts;
use measure::Measure;
use openctrl_core::screen::{Signal, Trouble};
use openctrl_core::slides::{Divided, Field, Picture, Presentation, Slide};
use openctrl_picture::Letters;
use picture::Shape;
use place::Page;
use std::collections::HashMap;
use std::fmt;
use writing::Writing;

pub use picture::PictureFile;
pub use seen::what_shows;

/// A finished file.
pub struct Made {
    pub bytes: Vec<u8>,
    /// As it stands in the file, so that the numbers of the slides are those that everybody sees there.
    pub presentation: Presentation,
    /// What became several slides, in order.
    pub divided: Vec<Divided>,
}

/// Why there is no file. For the AI, which can do something about the first two.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotMade {
    /// What is on this slide has no room together, or there is nothing on it.
    Slide {
        number: usize,
        why: String,
    },
    /// There is no such picture, or it is none that a presentation app can show.
    Picture {
        number: usize,
    },
    TooLarge,
    /// The person has stopped it, or taken over. Nothing of it is there, and a pause needs a new beginning.
    Halted(Trouble),
}

impl fmt::Display for NotMade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotMade::Slide { number, why } => write!(f, "Slide {number}: {why}"),
            NotMade::Picture { number } => write!(
                f,
                "Slide {number}: its picture cannot be read. Leave the picture out, or take another one."
            ),
            NotMade::Halted(_) => {
                f.write_str("The person has stopped it before the file was made.")
            }
            NotMade::TooLarge => f.write_str(
                "The presentation would be too large for one file. Use fewer or smaller pictures.",
            ),
        }
    }
}

impl std::error::Error for NotMade {}

/// Makes the file. The same presentation gives the same bytes on the same computer.
///
/// `picture` gives the picture that was put aside under a name, see [`Picture::Kept`]. Measuring the texts takes a moment, and seconds
/// for 200 slides that are full. So this does not belong on the UI thread, and `signal` is asked before each slide.
pub fn make(
    presentation: &Presentation,
    letters: &Letters,
    picture: &dyn Fn(&str) -> Option<PictureFile>,
    signal: &Signal,
) -> Result<Made, NotMade> {
    // First clean, because a title of signs that nobody can see is none.
    let mut presentation = clean::presentation(presentation);
    for (number, slide) in (1..).zip(&presentation.slides) {
        is_allowed(slide).map_err(|why| NotMade::Slide { number, why })?;
    }
    let pictures = pictures(&presentation.slides, picture)?;
    let measure = Measure::new(letters);
    let (mut pages, divided) =
        place::pages(&presentation, &measure, signal).map_err(NotMade::Halted)?;
    let writing = writing(&presentation.name, &mut pages, Fonts::of(letters));
    let content = ToWrite {
        name: &presentation.name,
        look: presentation.look,
        pages: &pages,
        pictures: &pictures,
        writing: &writing,
    };
    let bytes = file::write(&content).map_err(|TooLarge| NotMade::TooLarge)?;
    presentation.slides = pages.into_iter().map(|page| page.slide).collect();
    Ok(Made {
        bytes,
        presentation,
        divided,
    })
}

fn pictures(
    slides: &[Slide],
    picture: &dyn Fn(&str) -> Option<PictureFile>,
) -> Result<HashMap<String, (PictureFile, Shape)>, NotMade> {
    let mut found = HashMap::new();
    for (number, slide) in (1..).zip(slides) {
        let name = match &slide.picture {
            None => continue,
            // Which one is the newest is asked before anything is written, so nobody gets this far with it.
            Some(Picture::Newest) => return Err(NotMade::Picture { number }),
            Some(Picture::Kept(name)) => name,
        };
        if !found.contains_key(name) {
            let file = picture(name).ok_or(NotMade::Picture { number })?;
            let shape = Shape::of(&file.bytes).ok_or(NotMade::Picture { number })?;
            found.insert(name.clone(), (file, shape));
        }
    }
    Ok(found)
}

/// The limits of the core once more. Whoever builds a presentation without them would get a file with texts outside of its slides.
fn is_allowed(slide: &Slide) -> Result<(), String> {
    slide.goes_together()?;
    let slide = slide.clone();
    let fields = [
        Field::Title(slide.title),
        Field::Under(slide.under),
        Field::Points(slide.points),
        Field::Columns(slide.columns),
        Field::Number(slide.number),
        Field::Table(slide.table),
        Field::Notes(slide.notes),
    ];
    fields.iter().try_for_each(Field::fits)
}

/// Of the texts as they stand on the pages, where a title or a head can come twice. The next time that is all there is to count.
fn writing(name: &str, pages: &mut [Page], fonts: Fonts) -> Writing {
    let texts = pages.iter_mut().flat_map(|page| page.slide.texts());
    let texts = texts.map(|text| text.as_str());
    Writing::of(&texts.chain([name]).collect::<Vec<&str>>(), fonts)
}
