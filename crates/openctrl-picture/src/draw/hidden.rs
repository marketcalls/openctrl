//! What is hidden stays hidden, whoever looks at it.
//!
//! A blur, squares, bars and a magnifier all take their pixels from what is below them. If something there is hidden by another mark,
//! also by one that lies above them, they must not get to see it. Otherwise a magnifier would show what is below the black, and a blur
//! would spread it to the places beside.

use super::layer::{self, Layer, Region};
use super::marks::{self, Below, Paper};
use crate::mark::{Mark, Style};
use std::sync::Arc;
use tiny_skia::Pixmap;

/// A part of a picture that is being put together, at its own zoom.
pub struct Shown<'a> {
    pub pixels: &'a Pixmap,
    pub region: Region,
    /// All marks above, of which only those count that hide something.
    pub later: &'a [Arc<Mark>],
    pub paper: &'a Paper<'a>,
}

impl Below for Shown<'_> {
    fn seen(&self, region: Region, _zoom: f32) -> Option<Pixmap> {
        let mut part = layer::empty(region)?;
        layer::copy(self.pixels, self.region, &mut part, region, region);
        cover(&mut part, region, self.later, self.paper);
        Some(part)
    }
}

/// Puts all marks that hide something over a part of a picture, without their shadows. Each of them sees only what none of the
/// others hides, also not one above it.
pub fn cover(picture: &mut Pixmap, region: Region, marks: &[Arc<Mark>], paper: &Paper) {
    let paper = Paper {
        limit: region,
        ..*paper
    };
    let marks = marks
        .iter()
        .filter(|mark| marks::covers(mark) && marks::reach(mark, &paper).touches(&region));
    let marks: Vec<Mark> = marks.map(|mark| bare(mark)).collect();
    // What is black looks at nothing, so it can be there before all others look.
    for mark in marks.iter().filter(|mark| marks::blacks_out(mark)) {
        put(picture, region, &drawn(mark, picture, &paper));
    }
    if marks.iter().all(marks::blacks_out) {
        return;
    }
    // From above to below, so that each one sees what is hidden above it.
    let mut above = picture.clone();
    let mut first: Vec<Vec<Layer>> = Vec::with_capacity(marks.len());
    for mark in marks.iter().rev() {
        let layers = drawn(mark, &above, &paper);
        put(&mut above, region, &layers);
        first.push(layers);
    }
    // And now from below to above, so that it also sees what is hidden below it.
    for mark in &marks {
        first.pop();
        let mut source = picture.clone();
        first
            .iter()
            .rev()
            .for_each(|layers| put(&mut source, region, layers));
        put(picture, region, &drawn(mark, &source, &paper));
    }
}

fn bare(mark: &Mark) -> Mark {
    Mark {
        style: Style {
            shadow: None,
            ..mark.style.clone()
        },
        ..mark.clone()
    }
}

fn drawn(mark: &Mark, source: &Pixmap, paper: &Paper) -> Vec<Layer> {
    let shown = Shown {
        pixels: source,
        region: paper.limit,
        later: &[],
        paper,
    };
    marks::layers(mark, paper, &shown)
}

fn put(picture: &mut Pixmap, region: Region, layers: &[Layer]) {
    layers
        .iter()
        .for_each(|layer| layer.onto(picture, region, region));
}
